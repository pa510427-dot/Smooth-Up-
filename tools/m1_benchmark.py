#!/usr/bin/env python3
"""M1 benchmark: Real-CUGAN up2x on Intel NPU via ONNX Runtime + OpenVINO EP.

Downloads the five Real-CUGAN 2x ONNX variants (pinned by SHA-256),
maps them to this project's denoise levels, and measures inference time
across the input-resolution ladder.

Level mapping (5 steps):
  Lv1 = no-denoise, Lv2 = conservative, Lv3 = denoise1x,
  Lv4 = denoise2x,  Lv5 = denoise3x
Denoise off uses Lv1 (upscale only).

Usage on the target PC (Intel Core Ultra 7 258V):
  pip install "onnxruntime>=1.23" onnxruntime-ep-openvino numpy
  python tools/m1_benchmark.py

The standalone OpenVINO plugin EP is preferred (the legacy built-in EP
shipped as onnxruntime-openvino is deprecated). If the plugin package is
absent but the legacy provider is available, that is used as a fallback.
  python tools/m1_benchmark.py --sizes 1440x900 --levels 2 --iterations 20
  python tools/m1_benchmark.py --provider cpu   # sanity check only

Results are printed and saved to m1-results.json next to this script's
working directory. Send that file back for analysis.
"""

import argparse
import hashlib
import json
import statistics
import sys
import time
import urllib.request
from pathlib import Path

import numpy as np
import onnxruntime as ort

BASE_URL = "https://huggingface.co/hugglyberry/upscale-and-refine-models/resolve/main"

# level -> (variant, {filename: sha256})
MODELS = {
    1: ("no-denoise", {
        "realcugan-2x-no-denoise.onnx": "0977c97fa6d175d380bc30428d27fe724c071c3a73cac4e22b7cbeaa09c30fd8",
        "realcugan-2x-no-denoise.onnx.data": "3a3a54d8d80fb356d3fe8b84498764ad59584d0bcfcb1e70eb6259825fa9be97",
    }),
    2: ("conservative", {
        "realcugan-2x-conservative.onnx": "fd5c4d19df08d2e722c3a497ed31d9f0c9594f0b7c6609bc9f57e38a858bd4d9",
        "realcugan-2x-conservative.onnx.data": "ea46f6ea5b88b24774bd58df084c6b0497b343bcb703694c1edf6ce6537f4009",
    }),
    3: ("denoise1x", {
        "realcugan-2x-denoise1x.onnx": "1727d1bf26eadc34ccaa71d2f7ee123fefe99e06a6fcb4366788932f18e4fcba",
        "realcugan-2x-denoise1x.onnx.data": "d9dde9d0db6b21ba0376cd1e496ab64988852c6307919a85b399996520ac238c",
    }),
    4: ("denoise2x", {
        "realcugan-2x-denoise2x.onnx": "f818db3208fa2577572f57bbfde28d80efcf5feed6f648b9474c09d517ab354a",
        "realcugan-2x-denoise2x.onnx.data": "559670364e0e20e2029b769947d9b65cc35cfef3049ed8947cb9dcad352a0c0f",
    }),
    5: ("denoise3x", {
        "realcugan-2x-denoise3x.onnx": "c747bf1eef66d4b8088163a1f3755d340158a267ec78bf46baa92f973a50932c",
        "realcugan-2x-denoise3x.onnx.data": "f4c895aa6add259fd0552939b157b40087bf0671dd632eca65bc918d07fcf383",
    }),
}


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def ensure_models(model_dir: Path, levels: list[int]) -> None:
    model_dir.mkdir(parents=True, exist_ok=True)
    for level in levels:
        _, files = MODELS[level]
        for name, expected in files.items():
            path = model_dir / name
            if path.exists() and sha256_of(path) == expected:
                continue
            url = f"{BASE_URL}/{name}"
            print(f"downloading {name} ...")
            urllib.request.urlretrieve(url, path)
            actual = sha256_of(path)
            if actual != expected:
                raise SystemExit(
                    f"SHA-256 mismatch for {name}:\n  expected {expected}\n  actual   {actual}"
                )


_PLUGIN_REGISTERED = False
EP_MODE = None
EP_DEVICE = None


def _plugin_device(target: str):
    """Return the OpenVINO plugin EP device for target, or None if the
    plugin package is not installed. Raises if it is installed but the
    requested device is missing, so a benchmark never silently falls
    back to the wrong hardware."""
    global _PLUGIN_REGISTERED
    try:
        import onnxruntime_ep_openvino as openvino_ep
    except ImportError:
        return None
    if not _PLUGIN_REGISTERED:
        ort.register_execution_provider_library(
            "openvino_ep", openvino_ep.get_library_path()
        )
        _PLUGIN_REGISTERED = True
    ep_name = openvino_ep.get_ep_name()
    devices = [d for d in ort.get_ep_devices() if d.ep_name == ep_name]
    seen = [str(d.ep_metadata.get("ov_device", "?")) for d in devices]
    print(f"  OpenVINO plugin EP devices: {seen}")
    for device in devices:
        ov_device = str(device.ep_metadata.get("ov_device", "")).upper()
        if ov_device == target or ov_device.startswith(target + "."):
            return device
    raise SystemExit(
        f"OpenVINO plugin EP is installed but no {target} device was "
        f"found (saw: {seen}). Check that this is an Intel PC "
        "with the Intel NPU driver installed, then retry."
    )


def make_session(model_path: Path, provider: str) -> ort.InferenceSession:
    global EP_MODE, EP_DEVICE
    if provider == "cpu":
        EP_MODE, EP_DEVICE = "onnxruntime-cpu", "CPU"
        session = ort.InferenceSession(
            str(model_path), providers=["CPUExecutionProvider"]
        )
        print(f"  active providers: {session.get_providers()}")
        return session
    target = {"npu": "NPU", "gpu": "GPU", "ov-cpu": "CPU"}[provider]
    device = _plugin_device(target)
    if device is not None:
        EP_MODE = "openvino-plugin-ep"
        EP_DEVICE = str(device.ep_metadata.get("ov_device", target))
        options = ort.SessionOptions()
        options.add_provider_for_devices([device], {})
        session = ort.InferenceSession(str(model_path), sess_options=options)
    elif "OpenVINOExecutionProvider" in ort.get_available_providers():
        EP_MODE, EP_DEVICE = "openvino-legacy-ep", target
        session = ort.InferenceSession(
            str(model_path),
            providers=[("OpenVINOExecutionProvider", {"device_type": target})],
        )
    else:
        raise SystemExit(
            "No OpenVINO EP found. Install it with: "
            'pip install "onnxruntime>=1.23" onnxruntime-ep-openvino numpy'
        )
    active = session.get_providers()
    print(f"  active providers: {active} (mode={EP_MODE}, device={EP_DEVICE})")
    if "OpenVINOExecutionProvider" not in active:
        raise SystemExit(
            "OpenVINO EP is not active in the session; refusing to "
            "benchmark on a fallback provider."
        )
    return session


def benchmark(session: ort.InferenceSession, width: int, height: int,
              iterations: int, warmup: int) -> dict:
    rng = np.random.default_rng(42)
    x = rng.random((1, 3, height, width), dtype=np.float32)
    input_name = session.get_inputs()[0].name
    out_shape = None
    for _ in range(warmup):
        out_shape = session.run(None, {input_name: x})[0].shape
    samples = []
    for _ in range(iterations):
        start = time.perf_counter()
        y = session.run(None, {input_name: x})[0]
        samples.append((time.perf_counter() - start) * 1000.0)
        out_shape = y.shape
    samples.sort()
    return {
        "input": f"{width}x{height}",
        "output_shape": list(out_shape),
        "iterations": iterations,
        "avg_ms": round(statistics.fmean(samples), 2),
        "median_ms": round(statistics.median(samples), 2),
        "p95_ms": round(samples[min(len(samples) - 1, int(len(samples) * 0.95))], 2),
        "max_ms": round(samples[-1], 2),
        "fps_at_avg": round(1000.0 / statistics.fmean(samples), 1),
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--provider", choices=["npu", "gpu", "ov-cpu", "cpu"], default="npu")
    parser.add_argument("--sizes", default="720x450,1280x800,1440x900",
                        help="comma-separated input sizes, e.g. 1440x900")
    parser.add_argument("--levels", default="1,2,3,4,5",
                        help="comma-separated denoise levels 1..5")
    parser.add_argument("--iterations", type=int, default=10)
    parser.add_argument("--warmup", type=int, default=2)
    parser.add_argument("--model-dir", default="models/real-cugan")
    parser.add_argument("--out", default="m1-results.json")
    args = parser.parse_args()

    sizes = []
    for item in args.sizes.split(","):
        w, h = item.lower().split("x")
        sizes.append((int(w), int(h)))
    levels = [int(v) for v in args.levels.split(",")]
    for level in levels:
        if level not in MODELS:
            parser.error(f"level must be 1..5, got {level}")

    print(f"onnxruntime {ort.__version__}, available providers: {ort.get_available_providers()}")
    model_dir = Path(args.model_dir)
    ensure_models(model_dir, levels)

    results = {
        "provider_requested": args.provider,
        "onnxruntime": ort.__version__,
        "available_providers": ort.get_available_providers(),
        "ep_mode": None,
        "ep_device": None,
        "runs": [],
    }
    for level in levels:
        variant, files = MODELS[level]
        model_name = next(name for name in files if name.endswith(".onnx"))
        print(f"Lv{level} ({variant}): {model_name}")
        session = make_session(model_dir / model_name, args.provider)
        results["ep_mode"] = EP_MODE
        results["ep_device"] = EP_DEVICE
        for width, height in sizes:
            result = benchmark(session, width, height, args.iterations, args.warmup)
            result.update({"level": level, "variant": variant})
            results["runs"].append(result)
            print(
                f"  {result['input']} -> {result['output_shape'][3]}x{result['output_shape'][2]}: "
                f"avg {result['avg_ms']} ms ({result['fps_at_avg']} fps), "
                f"p95 {result['p95_ms']} ms"
            )

    Path(args.out).write_text(json.dumps(results, indent=2), encoding="utf-8")
    print(f"saved {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
