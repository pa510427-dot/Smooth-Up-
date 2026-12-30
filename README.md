# SmoothUp — First Preview v0.0.1

Windows向けNPUスケーリング検証用アプリ。

Built with Muse.

Intel系Copilot+ PC向けに、NPUでノイズ除去＋超解像を行うアプリの検証用雛形。
設計の詳細は `DESIGN.md` を参照。

最終的にはバックグラウンド常駐アプリを目指すが、現段階は動作検証のため
通常アプリとして開発する。コアのクレートは将来の常駐版と共通化できる形に
してあり、差し替えるのはアプリの殻（プレビュー表示 → トレイ＋オーバーレイ）だけ。

## 構成

- `crates/config` — 設定（モード、解像度、ノイズ除去5段階、fps上限）。OS非依存
- `crates/frame` — フレーム型、固定バッファプール、最新フレームのみ保持するスロット
- `crates/capture` — フレーム入力（テストパターン実装済み、ウィンドウキャプチャはM2）
- `crates/infer` — 推論（CPUスタブ実装済み、ONNX Runtime + OpenVINO EPはM1）
- `crates/present` — 表示境界（プレビュー／将来のオーバーレイ）
- `crates/app` — 検証用アプリ本体（現状はCLI、ウィンドウUIはM2/M3）

## 開発対象機

- Intel Core Ultra 7 258V（NPU 47 TOPS、Arc 140V）
- ディスプレイ 2880x1800 / 120Hz
- 既定値: 1440x900入力 → 2880x1800出力、fps上限60、ノイズ除去Lv2（ゲーム）

## ビルドと実行（Windows）

Rustツールチェーン（stable、x64）をインストールしたうえで:

```powershell
cargo test
cargo run --release -p app
cargo run --release -p app -- --benchmark
cargo run --release -p app -- --denoise 3
cargo run --release -p app -- --no-denoise
cargo run --release -p app -- --preview preview-v0.0.1
```

デバッグビルドではCPUスタブが非常に遅いため、実行は `--release` を推奨。現状の推論はCPUスタブ（最近傍拡大＋軽いぼかし）のため、性能・画質の
参考にはならない。パイプラインと計測の骨格を確認するためのもの。

## 次のステップ

1. M1: ONNX Runtime + OpenVINO EPで統合モデルをIntel NPUで実行し、推論時間を実測
2. M2: Windows Graphics Captureで対象ウィンドウを取得し、プレビュー表示
3. M3: キャプチャ→推論→表示を接続し、実映像で検証
4. M4: 検証アプリ完成（比較表示、ベンチマーク保存、計測表示）
5. 将来: トレイ常駐＋クリック透過オーバーレイ化、1/2解像度補完フレーム生成

## M1ベンチマーク（Real-CUGAN up2x、Intel NPU）

対象機（Core Ultra 7 258V）で実行する。モデル5種をSHA-256固定で
ダウンロードし、ONNX Runtime + OpenVINO EP（NPU）で
入力720x450 / 1280x800 / 1440x900 × ノイズ除去5段階を測る。

```powershell
pip install "onnxruntime>=1.23" onnxruntime-ep-openvino numpy
python tools/m1_benchmark.py
```

結果は `m1-results.json` に保存される。そのファイルを共有してもらえれば、
目標fps上限と入力解像度を確定できる。

## 現状と制限

- 対象はIntel系Copilot+ PCのみ。現状は検証用で、推論はCPUスタブのため性能・画質の参考にはならない
- 本ソフトウェアはApache License 2.0のもと「現状のまま」無保証で提供される（LICENSE参照）

## 制作者

y_s_r_f (Y's racIng factory)

## ライセンス

Apache License, Version 2.0（LICENSE参照）。第三者コンポーネントについては
THIRD_PARTY_NOTICES.mdを参照。モデル重みはこのリポジトリに同梱せず、
SHA-256固定で各自ダウンロードする。

Built with Muse.
