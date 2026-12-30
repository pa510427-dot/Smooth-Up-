# 統合モデル候補（M1選定メモ）

> 2026年12月29日決定: 軽量モデル（SAFMN/SPAN級）で設計を進める。Real-CUGANはM1計測の物差しとしてのみ継続。


作成: 2026-12-27朝（Museの事前調査。実測前の見積もりを含む）

前提: Intel Core Ultra 7 258V（NPU 47 TOPS INT8）、2880×1800 / 120Hz、
ノイズ除去＋超解像の統合モデル、オン／オフ＋5段階、ONNX Runtime + OpenVINO EP。

## 結論（推奨するM1の順序）

1. **第一候補（まず測る）: Real-CUGAN up2x** — 1440×900→2880×1800の×2に一致し、
   ノイズ除去の強さ別にちょうど5種の重み（conservative / no-denoise / denoise1x / 2x / 3x）がある。
   本プロジェクトの「5段階」仕様にそのまま対応付けられる。MITライセンス、fp16で約2.6MB。
   注意: アニメ画像で学習されたモデルなので、ゲーム／実写での画質は要検証。
   速度の物差し（M1ベンチマーク基準）としては最適。
2. **比較候補: Real-ESRGAN realesr-general-x4v3（SRVGGNetCompact）** — 一般画像向け。
   32層の畳み込み、約1.2Mパラメータ、BSD-3-Clause。デノイズ用重み
   （realesr-general-wdn-x4v3）との重みブレンドで強さ0〜1を調整できるため、
   5段階はブレンド率0 / 0.25 / 0.5 / 0.75 / 1.0の事前ブレンド済みモデル5種で実現できる。
   ただし×4モデルなので入力は720×450→2880×1800が前提。動画モード向き。
3. **将来の自前学習候補: SAFMN / SPAN系の軽量アーキテクチャ** — ×2で228K〜481Kパラメータと
   桁違いに軽い。ただし公開重みは通常の超解像用で、ノイズ除去の強さ条件入力はない。
   統合モデルとして使うなら、劣化（ノイズ＋圧縮）込みの学習／ファインチューニングが前提。
   ライセンスは採用時に要確認。

## 演算量の粗い見積もり（実測で置き換えること）

258VのNPUは47 TOPS（INT8）。1 MAC = 2 ops換算だとピーク約23.5 TMAC/sで、
実効はその40〜60%（約9〜14 TMAC/s）と見るのが現実的。

| 構成 | GMAC/frame（概算） | 30fps | 40fps | 60fps |
|---|---|---|---|---|
| SRVGG x4v3、720×450入力 | 約392 | 11.8 TMAC/s | 15.7 | 23.5 |
| SPAN級×2、1440×900入力（上限見積もり） | 約622 | 18.7 | 24.9 | 37.3 |
| SAFMN級×2、1440×900入力（上限見積もり） | 約298 | 8.9 | 11.9 | 17.9 |
| Real-CUGAN×2、1440×900入力（U-Netのため実効は要実測） | 要実測 | — | — | — |

示唆:
- 1440×900→2880×1800を60fpsで回すのは、軽量モデルでも厳しい可能性が高い。
- 120Hzパネルなので、表示上限40fps（3リフレッシュに1フレーム）や
  入力1280×800への切り下げが現実的な落としどころになり得る。
- 動画モード（24/30fps）はSRVGG x4v3でも射程内。

※パラメータ数からの上限見積もりは1×1畳み込みや分岐で過大になる。M1の実測が正。

## M1で測ること

- Real-CUGAN up2x（5種）とSRVGG x4v3（ブレンド5種）をONNX化し、固定形状で
  OpenVINO EP（NPU）コンパイルが通るか。通らない演算（転置畳み込み等）があれば記録。
- 入力解像度ラダー（720×450 / 1280×800 / 1440×900）× fps上限（30 / 40 / 60）で推論時間。
- INT8量子化（NNCF）前後での速度と画質劣化。
- ゲーム画面・動画フレームの実素材で、Real-CUGANのアニメ寄り画質が許容できるか。

## 出典

- Real-CUGAN: https://github.com/ZHCSOFT/Real-CUGAN （×2は5種の重み、MIT）
- Real-ESRGAN general-x4v3 ONNX: https://huggingface.co/Tbs4y/Real-ESRGAN
  （SRVGGNetCompact 32 conv、デノイズ強さ0.5のブレンド例、BSD-3-Clause）
- SPAN: https://arxiv.org/html/2311.12770v3 （×2で481K params、SAFMN 228K paramsとの比較表）
- Intel BSRGAN on AI Boost NPU: https://www.intel.com/content/www/us/en/developer/articles/technical/enhance-ai-upscaling-with-intel-ai-boost-npu.html
  （OpenVINO + NNCFでNPU向けに量子化する公式手順。NPUは静的形状が前提）
