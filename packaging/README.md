# インストールパッケージ

ランタイムとモデルを同梱した配布パッケージの作り方。

## 同梱するもの

- `SmoothUp.exe`（Rust検証アプリ、First Preview v0.0.1）
- Real-CUGAN up2xモデル5種（ノイズ除去5段階、SHA-256固定、合計約26MB）
- `tools/m1_benchmark.py`（M1計測ハーネス）
- `check-prereqs.ps1`（OSビルド／Intel NPU／VC++ランタイムの確認）
- 任意: ONNX Runtime + OpenVINO EPのDLL一式（`-RuntimeDir`で指定）

## 同梱しないもの

- Intel NPUドライバ本体。PCメーカー／Intelのドライバパッケージで入れる前提で、
  インストーラー側では存在確認だけ行う。
- Python本体。M1計測ハーネスをPythonで回す場合は、対象PCで
  `pip install "onnxruntime>=1.23" onnxruntime-ep-openvino numpy` が必要（旧方式の `onnxruntime-openvino` は非推奨。計測ハーネスは旧方式しか無い環境ではフォールバックする）。
  将来Rust側（ort）に推論を組み込んだら、DLL同梱だけで完結する。

## 作り方（Windows）

```powershell
# 配布フォルダ + zip
.\packaging\build-package.ps1

# ランタイムDLLも同梱する場合
.\packaging\build-package.ps1 -RuntimeDir C:\path\to\ort-openvino-dlls

# インストーラー（Inno Setup 6が必要）
ISCC.exe packaging\installer.iss
```

生成物は `dist/` 以下に出る。

## 注意

- コード署名をしていないため、配布時はWindows SmartScreenの警告が出る。
  広く配る段階で署名証明書を検討する。
- OpenVINO EPは現在プラグインEP方式への移行が進んでいるため、
  同梱するDLLの組み合わせ（ONNX Runtime本体／EP／OpenVINO）は
  バージョンを固定し、対象機で起動確認してから配布する。
