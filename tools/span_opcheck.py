"""Build a SPAN-like reduced model graph and verify its ONNX ops.

Purpose: check that every op is a plain, NPU-friendly operator
(Conv / Sigmoid / Mul / Add / DepthToSpace) before real training.
Weights are random; this verifies graph structure and op coverage,
not image quality.

Architecture (reduced SPAN):
  input RGB + denoise-strength map (4ch) -> head conv 4->32
  -> 6 SPAB-like blocks (conv, sigmoid attention, conv, residual)
  -> tail conv 32->12 -> DepthToSpace x2 -> output RGB
"""
import numpy as np
import onnx
from onnx import TensorProto, helper, numpy_helper

C = 32          # feature channels (SPAN original: 48)
BLOCKS = 6
rng = np.random.default_rng(0)


def conv(nodes, inits, x, cin, cout, name):
    w = (rng.standard_normal((cout, cin, 3, 3)) * 0.05).astype(np.float32)
    b = np.zeros(cout, dtype=np.float32)
    inits.append(numpy_helper.from_array(w, name + ".weight"))
    inits.append(numpy_helper.from_array(b, name + ".bias"))
    nodes.append(helper.make_node(
        "Conv", [x, name + ".weight", name + ".bias"], [name + ".out"],
        pads=[1, 1, 1, 1]))
    return name + ".out"


def build(path):
    nodes, inits = [], []
    x = conv(nodes, inits, "input", 4, C, "head")
    for i in range(BLOCKS):
        y = conv(nodes, inits, x, C, C, f"block{i}.conv1")
        nodes.append(helper.make_node("Sigmoid", [y], [f"block{i}.att"]))
        nodes.append(helper.make_node("Mul", [y, f"block{i}.att"],
                                      [f"block{i}.gated"]))
        y = conv(nodes, inits, f"block{i}.gated", C, C, f"block{i}.conv2")
        nodes.append(helper.make_node("Add", [x, y], [f"block{i}.out"]))
        x = f"block{i}.out"
    y = conv(nodes, inits, x, C, 12, "tail")
    nodes.append(helper.make_node("DepthToSpace", [y], ["output"],
                                  blocksize=2))
    graph = helper.make_graph(
        nodes, "smoothup-span-reduced",
        [helper.make_tensor_value_info("input", TensorProto.FLOAT,
                                       [1, 4, "h", "w"])],
        [helper.make_tensor_value_info("output", TensorProto.FLOAT,
                                       [1, 3, "h2", "w2"])],
        inits)
    model = helper.make_model(graph, opset_imports=[helper.make_opsetid("", 17)])
    onnx.checker.check_model(model)
    onnx.save(model, path)
    return sorted({n.op_type for n in nodes})


def macs_per_pixel():
    head = 4 * C * 9
    blocks = BLOCKS * 2 * C * C * 9
    tail = C * 12 * 9
    return head + blocks + tail


if __name__ == "__main__":
    ops = build("smoothup-span-reduced.onnx")
    print("ops:", ", ".join(ops))
    mac = macs_per_pixel()
    print(f"MACs/input pixel: {mac:,}")
    for w, h in [(1280, 800), (1440, 900)]:
        gmac = mac * w * h / 1e9
        print(f"{w}x{h}: {gmac:.1f} GMAC/frame, "
              f"40fps={gmac*40/1000:.2f} TMAC/s "
              f"({gmac*40*2/47/10:.0f}% of 47 TOPS peak), "
              f"with 1/4 keyframe+tile (~40%): {gmac*40*2/47/10*0.4:.0f}%")
    import onnxruntime as ort
    sess = ort.InferenceSession("smoothup-span-reduced.onnx",
                                providers=["CPUExecutionProvider"])
    inp = rng.random((1, 4, 160, 256), dtype=np.float32)
    out = sess.run(None, {"input": inp})[0]
    print("CPU run ok:", inp.shape, "->", out.shape)
