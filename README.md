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

タスクトレイに常駐し、Tailscale Funnel 経由で Gemini Connected App と接続します。

![Computer MCP のアクティビティ履歴画面](assets/activity.png)

## MCPツール一覧

| カテゴリ | ツール |
| --- | --- |
| **ファイル・文書** | `read_file`、`read_multiple_files`、`write_file`、`edit_file`、`write_pdf` |
| **ファイル・ディレクトリ管理** | `create_directory`、`list_directory`、`get_file_info`、`move_file` |
| **検索** | `search_files`、`start_search`、`get_more_search_results`、`list_searches`、`stop_search` |
| **シェル・プロセス** | `shell`、`start_process`、`interact_with_process`、`read_process_output`、`list_sessions`、`force_terminate`、`list_processes`、`kill_process` |
| **画面キャプチャ** | `take_screenshot` |
| **設定・利用状況** | `get_config`、`get_recent_tool_calls`、`get_usage_stats` |

## インストール

### AI エージェントに任せる（推奨）

AI コーディングエージェントに以下を入力してください。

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

OAuth 2.1（PKCE）による接続認証に対応しています。

## アンインストール

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\uninstall.ps1
```

自動起動タスクと Tailscale Funnel の公開設定を解除します（ソースコードと `%LOCALAPPDATA%\ComputerMCP` のデータは保持されます）。

<details>
<summary>開発・検証コマンド</summary>

```powershell
# フォーマット・ビルド・ユニットテスト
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
