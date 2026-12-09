# Computer MCP インストール手順（エージェント／手動共通）

このドキュメントは、AI コーディングエージェントおよびユーザーが `computer-mcp` を Windows PC に安全にセットアップするための手順書です。上から順に実行し、各ステップの **確認条件** を満たしてから次へ進んでください。

## 事前確認（エージェント向けルール）

- **対象 OS**: Windows 10 / 11（PowerShell 5.1 または PowerShell 7）
- **ユーザー確認が必要な操作**: 以下の環境変更を行う前に、実行内容をユーザーへ提示して同意を得てください。
  1. Windows タスクスケジューラへの常駐タスク登録 (`Computer MCP`)
  2. Tailscale Funnel によるポート `18765` の HTTPS 公開 (`tailscale funnel --bg --https=443`)
  3. 必要なツール（Rust / Tailscale / uv）のインストール（未導入の場合）
- **機密情報の扱い**: `%LOCALAPPDATA%\ComputerMCP\config.json` にはパスフレーズやトークンが保存されます。内容を外部へ送信したり、リポジトリへコミットしたりしないでください。

---

## Step 1: 前提ツールの確認

PowerShell で以下を実行し、必要なツールが揃っているか確認します。

```powershell
rustc --version
cargo --version
tailscale status --json | ConvertFrom-Json | Select-Object -ExpandProperty Self | Select-Object DNSName
uv --version
```

**確認条件**:
- `rustc` / `cargo` が利用可能であること（MSVC ツールチェーン: `x86_64-pc-windows-msvc`）
- `tailscale` がログイン済みで、`DNSName` が空でないこと
- `uv` が利用可能であること（スモークテスト実行に使用）

未導入のものがある場合は、ユーザーに確認したうえで導入してください（例: `winget install Rustlang.Rustup`、`winget install Tailscale.Tailscale`、`winget install astral-sh.uv`）。

---

## Step 2: リポジトリの取得

まだクローンしていない場合、作業用フォルダへ取得します（プライベートリポジトリのため、`gh` または Git の認証が必要です）。

```powershell
git clone https://github.com/szkr01/computer-mcp.git
cd computer-mcp
```

**確認条件**:
- カレントディレクトリに `Cargo.toml` と `scripts\install.ps1` が存在すること

---

## Step 3: ビルド・常駐登録・ローカル検証・Funnel 公開

ユーザーに「リリースビルド、Windows ログオン時自動起動タスクの登録、Tailscale Funnel の有効化を行うこと」を確認したうえで、以下を実行します。

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1
```

このスクリプトは内部で次を順番に実行します。
1. `%LOCALAPPDATA%\ComputerMCP` を作成し、アクセス権（ACL）を現在のユーザー・SYSTEM・Administrators に制限
2. `cargo build --release --locked` でリリースバイナリをビルド
3. タスクスケジューラ `Computer MCP`（非昇格・ログオン時自動起動）を登録して起動
4. `http://127.0.0.1:18765/health` で起動を確認
5. `uv run --no-project python tests\verify.py` で OAuth・MCP のローカル検証を実行
6. `tailscale funnel --bg --https=443 "http://127.0.0.1:18765"` で外部公開を設定

**確認条件**:
- コマンドが終了コード `0` で完了すること
- 標準出力に `MCP URL: https://<your-host>.ts.net/mcp` と `Dashboard: http://127.0.0.1:18766/` が表示されること

---

## Step 4: 公開エンドポイントの確認（任意・推奨）

Tailscale Funnel 経由の公開疎通を確認します。

```powershell
uv run --no-project python tests/verify.py --public
```

**確認条件**:
- 終了コード `0` で完了すること

---

## Step 5: Gemini への接続案内

ここからはユーザーのブラウザ操作になります。以下を案内してください。

1. ブラウザで `http://127.0.0.1:18766/` を開く（またはタスクトレイの **Computer MCP** アイコンをクリック）。
2. **Connection** タブに表示される **MCP URL** と **Passphrase** を確認する。
3. Gemini の `設定 > Connected Apps > Custom apps`（または Developer Mode）に **MCP URL** を登録する。
4. ブラウザで開く同意画面に **Passphrase** を入力して認可を完了する。

---

## トラブルシューティング

| 症状 | 原因・確認ポイント | 対処 |
| --- | --- | --- |
| `Tailscale is not connected.` | Tailscale 未起動または未ログイン | Tailscale を起動・ログインしてから再実行する |
| `MCP or admin port is in use.` | ポート `18765` または `18766` が別プロセスで使用中 | `Get-NetTCPConnection -LocalPort 18765,18766 -State Listen` で該当 PID を確認し、ユーザー確認のうえ停止する |
| `Rust build failed.` | Visual Studio C++ Build Tools (MSVC) が不足 | Visual Studio Build Tools の「C++ によるデスクトップ開発」を導入する |
| `MCP did not start.` | 起動時エラー | `%LOCALAPPDATA%\ComputerMCP\startup-error.txt` を確認する |
| `Funnel setup failed.` | Tailnet 側で Funnel が未許可 | Tailscale 管理コンソールで Funnel / HTTPS Certificates を有効にする |
| `Local verification failed` | スモークテスト失敗 | `uv run --no-project python tests\verify.py` を単体実行してエラー詳細を確認する |

---

## アンインストール

自動起動タスクと Tailscale Funnel 公開設定を解除する場合：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\uninstall.ps1
```

設定や履歴データも完全に削除する場合は、アンインストール後に `%LOCALAPPDATA%\ComputerMCP` を手動で削除してください。
