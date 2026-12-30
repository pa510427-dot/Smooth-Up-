# GitHub Releases テスト配布手順

1. GitHubにリポジトリを作成する（名前は将来リネーム方針どおり smoothup 推奨）。
2. このフォルダをpushする。モデル重み・target・結果ファイルは .gitignore で除外済み。
3. テスト配布のタグを打つ。例: `git tag v0.0.1-test.1 && git push origin v0.0.1-test.1`
4. GitHub ActionsがWindowsでビルドし、zipとSHA-256をReleasesへ
   プレリリースとして公開する（.github/workflows/release.yml）。
5. リリースノートに以下を明記する:
   - Intel系Copilot+ PCのみ対応、検証版であること
   - コード署名なしのためSmartScreen警告が出ること
   - モデル重みは同梱せず取得スクリプトでダウンロードすること
   - 学習データ共有は既定オフで、協力は任意であること
6. フィードバックはIssueテンプレートで受ける。

実際の公開はリポジトリ所有者のアカウントで行う。ここでは準備まで。
