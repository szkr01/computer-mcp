<p align="left">
  <img src="assets/icon.png" width="56" height="56" alt="Computer MCP">
</p>

# Computer MCP

Gemini から自分の Windows PC を直接操作・確認できるようにする、個人向けの常駐 MCP サーバーです。タスクトレイに常駐し、Tailscale Funnel 経由で安全に Gemini Connected App と接続できます。

## できること

- **ファイル・ドキュメント操作**: テキスト・画像・URL の読み書き、正確な差分編集、ディレクトリ操作、正規表現による高速ファイル／内容検索。Word (`.docx`)・Excel (`.xlsx`)・PDF の読み書きにも対応しています。
- **コマンド・プロセス実行**: PowerShell コマンドの単発実行、対話型セッション（ConPTY）を含む常駐プロセスの起動・入出力、OS プロセスの一覧確認・終了。
- **画面キャプチャ**: 現在の Windows デスクトップ（全モニター／プライマリ）をスクリーンショットとして取得。画像はローカル履歴 DB のみに保存され、不要なファイルは残しません。
- **ローカル管理ダッシュボード**: タスクトレイまたは `http://127.0.0.1:18766/` から利用状況・アクティビティ履歴・統計を確認でき、ツール単位の ON/OFF、共通システム指示（Markdown）の編集、接続クライアントの失効を行えます。

> **セキュリティ設計**: 管理画面 (`127.0.0.1:18766`) はローカル専用で外部には公開されません。外部公開される MCP エンドポイント (`127.0.0.1:18765` → Tailscale Funnel) は OAuth 2.1（PKCE S256・ワンタイムコード・パスフレーズ同意・ローテーション付きリフレッシュトークン）で保護されます。

## インストール

### AI エージェントに任せる（推奨）

お使いの AI コーディングエージェント（Claude Code / Codex / Gemini CLI / Cursor など）に、以下をそのままコピーして貼り付けてください。同梱の [`INSTALL.md`](INSTALL.md) に沿って環境確認からセットアップまで進めます。

```text
https://github.com/szkr01/computer-mcp の INSTALL.md を読んで、このPCにインストールとセットアップを行ってください。環境変更を伴う手順の前は確認してください。
```

### 手動でインストールする場合

Windows 環境に Rust (MSVC)・Tailscale・`uv` が入っている状態で、リポジトリルートから実行します（詳しい前提条件やトラブルシューティングは [`INSTALL.md`](INSTALL.md) を参照してください）。

```powershell
git clone https://github.com/szkr01/computer-mcp.git
cd computer-mcp
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1
```

## Gemini との接続

1. インストール完了後、タスクトレイの **Computer MCP** アイコンをクリックするか、ブラウザで `http://127.0.0.1:18766/` を開きます。
2. **Connection** タブに表示される **MCP URL** と **Passphrase** を確認します。
3. Gemini の `設定 > Connected Apps > Custom apps`（または Developer Mode）に **MCP URL** を入力し、認可画面で **Passphrase** を入力すると接続が完了します。

## アンインストール

自動起動（タスクスケジューラ）と Tailscale Funnel の公開設定を解除します。ソースコードや `%LOCALAPPDATA%\ComputerMCP` のデータは残ります。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\uninstall.ps1
```

## 開発・検証

稼働中のリリースバイナリに影響を与えずに、フォーマット・コンパイル・テストを確認できます。

```powershell
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo test --locked
```

稼働中サーバーに対する E2E 検証スクリプトは `tests/` にあります。

```powershell
uv run --no-project python tests/verify.py
uv run --no-project python tests/verify.py --public
uv run --no-project python tests/verify-history.py
node tests/verify-ui.mjs
```

## ライセンス

[MIT](LICENSE)
