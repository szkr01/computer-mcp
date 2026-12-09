<div align="center">
  <img src="assets/icon.png" width="88" height="88" alt="Computer MCP" />
  <h1>Computer MCP</h1>
  <p><strong>Gemini から自分の Windows PC を直接操作・確認できる、個人向けの常駐 MCP サーバー</strong></p>
  <p>
    <img src="https://img.shields.io/badge/Windows-10%2F11-0078D4?style=flat-square&logo=windows&logoColor=white" alt="Windows 10/11" />
    <img src="https://img.shields.io/badge/Rust-2024-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust" />
    <img src="https://img.shields.io/badge/Protocol-MCP%202025--11--25-4176E6?style=flat-square" alt="MCP" />
    <img src="https://img.shields.io/badge/License-MIT-22C55E?style=flat-square" alt="MIT License" />
  </p>
</div>

<br />

タスクトレイに常駐し、Tailscale Funnel 経由で Gemini Connected App と安全に接続します。管理ダッシュボードはローカル (`127.0.0.1:18766`) のみで動作し、外部には公開されません。

![Computer MCP のアクティビティ履歴画面](assets/activity.png)

## できること

| カテゴリ | 機能 |
| --- | --- |
| **ファイル・文書** | テキスト・画像・URL の読み書き、差分編集、正規表現検索、Word (`.docx`)・Excel (`.xlsx`)・PDF の読み書き |
| **シェル・プロセス** | PowerShell 単発実行、ConPTY 対話セッションを含む常駐プロセス管理、OS プロセス一覧・終了 |
| **画面キャプチャ** | デスクトップ（全モニター／プライマリ）の PNG 取得（ローカル履歴 DB のみに保存） |
| **ローカル管理画面** | アクティビティ履歴・統計、ツール単位の ON/OFF、共通指示 (Markdown) 編集、OAuth クライアント管理 |

## インストール

### AI エージェントに任せる（推奨）

お使いの AI コーディングエージェント（Claude Code / Codex / Gemini CLI / Cursor など）に、以下をそのままコピーして貼り付けてください。同梱の [`INSTALL.md`](INSTALL.md) に沿ってセットアップを進めます。

```text
https://github.com/szkr01/computer-mcp の INSTALL.md を読んで、このPCにインストールとセットアップを行ってください。環境変更を伴う手順の前は確認してください。
```

### 手動でインストール

Rust (MSVC)・Tailscale・`uv` が入った Windows 環境で実行します（詳細は [`INSTALL.md`](INSTALL.md)）。

```powershell
git clone https://github.com/szkr01/computer-mcp.git
cd computer-mcp
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1
```

## Gemini との接続

1. タスクトレイの **Computer MCP** アイコン、または `http://127.0.0.1:18766/` を開く
2. **Connection** タブの **MCP URL** と **Passphrase** を確認する
3. Gemini の `設定 > Connected Apps > Custom apps` に **MCP URL** を登録し、認可画面で **Passphrase** を入力する

## セキュリティ

- **管理画面はローカル限定**: `127.0.0.1:18766` は Funnel に公開されません
- **OAuth 2.1 認証**: PKCE S256・Google コールバック許可リスト・ワンタイムコード・パスフレーズ同意・ローテーション付きリフレッシュトークンを強制
- **権限と制御**: 認証情報は `%LOCALAPPDATA%\ComputerMCP` に制限付き ACL で保存され、不要なツールはダッシュボードから個別に無効化可能

## アンインストール

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\uninstall.ps1
```

自動起動タスクと Tailscale Funnel の公開設定を解除します（ソースコードと `%LOCALAPPDATA%\ComputerMCP` のデータは保持されます）。

<details>
<summary>開発・検証コマンド</summary>

```powershell
# フォーマット・ビルド・ユニットテスト（稼働中バイナリに影響なし）
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo test --locked

# 稼働中サーバーへの E2E 検証
uv run --no-project python tests/verify.py
uv run --no-project python tests/verify.py --public
uv run --no-project python tests/verify-history.py
node tests/verify-ui.mjs
```

</details>
