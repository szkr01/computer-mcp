# Computer MCP

Windows task-tray MCP server for a personal Gemini Connected App (Rust). Public Streamable HTTP runs on `127.0.0.1:18765` through Tailscale Funnel; the management API and embedded single-file HTML dashboard run on `127.0.0.1:18766` and are never routed through Funnel.

## Repository Structure

```text
computer-mcp/
├── src/                  # Rust MCP server, OAuth, history DB, tray, and Windows tools
│   ├── main.rs           # Entry point, HTTP routers, config, SSE updates
│   ├── auth.rs           # OAuth 2.1 (PKCE S256, DCR, rotating refresh tokens)
│   ├── tools.rs          # MCP tool catalog and Windows execution handlers
│   ├── documents.rs      # PDF, DOCX, and Excel/XLSX handlers
│   ├── screenshot.rs     # Native Windows desktop screenshot capture
│   ├── history.rs        # SQLite activity history and analytics queries
│   └── tray.rs           # Windows system tray integration
├── ui/
│   └── index.html        # Embedded single-file management dashboard UI
├── scripts/
│   ├── install.ps1       # Release build, scheduled task setup, smoke test, Funnel
│   └── uninstall.ps1     # Stop scheduled task and disable Tailscale Funnel
├── tests/
│   ├── verify.py         # End-to-end OAuth and MCP smoke verification
│   ├── verify-history.py # Activity history and image artifact verification
│   └── verify-ui.mjs     # Headless Chrome DevTools UI verification
├── docs/
│   └── DESIGN_0020.md    # Neutral UI design tokens and layout reference
└── .github/workflows/
    └── ci.yml            # Windows CI (rustfmt, cargo check, cargo test)
```

## Install

Requires Rust (MSVC), Tailscale, PowerShell 5.1/7, and `uv` for smoke verification. Run from the repository root:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1
```

The app starts at Windows logon via the non-elevated interactive scheduled task `"Computer MCP"`. Click the Computer MCP tray icon to open the dashboard, or visit `http://127.0.0.1:18766/`.

In **Connection**, copy the MCP URL and passphrase, then enter the URL in Gemini `Settings > Connected Apps > Custom apps` (or Gemini Developer Mode) and complete the passphrase consent screen. Dynamic Client Registration (DCR) registers the OAuth client automatically. Existing connections from a different server may require removal and re-registration.

The server enforces PKCE S256, Google callback allowlist, one-time authorization codes, cookie-bound consent, and rotating refresh tokens. Passphrase and token state are stored under `%LOCALAPPDATA%\ComputerMCP` with restricted ACLs.

To remove autostart and public Funnel exposure:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\uninstall.ps1
```

OAuth state can be removed manually after stopping the app. The source repository is retained.

## Dashboard

- **Dashboard**: Tool calls, success rate, distinct recorded folders, and execution time for today or the last 7/30 days; hourly/daily charts, result breakdown, tool rankings, frequent folders, and recent commands.
- **Activity**: Individual event timeline with chronological order and elapsed-time views, DAW-style zoom/pan controls, continuous virtual scrolling, readable initialization instructions, syntax-highlighted JSON, tool schema, and timing tabs. Image results are stored in SQLite and can be previewed after the original file is removed. Only server-observable MCP events are displayed.
- **Calendar**: Monthly tool-call counts, errors, and daily history.
- **Statistics**: Selectable date ranges, daily/hourly activity, tool rankings, explicit folder path, and command rankings. Folder information comes from recorded tool parameters and working directories, not filesystem monitoring.
- **Tools**: Enable or disable individual tools. Disabled tools are rejected on the server even if the client uses a cached schema.
- **Instructions**: Full-height Markdown editor for the global `initialize.instructions` string. Changes take effect on the next client initialization; reconnect if cached.
- **Processes**: Persistent shell sessions and status.
- **Connection**: Endpoint URL, passphrase, Tailscale Funnel status, authorized OAuth clients, and revocation.

`ui/index.html` embeds compiled Tailwind utilities and the neutral design tokens documented in `docs/DESIGN_0020.md`. No external JS/CSS is loaded by the management page.

## Tools

- **Screen capture**: `take_screenshot` captures the visible Windows desktop as a PNG MCP image content block (`display: "all"` default, or `"primary"`). Saved only in the local Activity history database; no screenshot file is created. Disable it in **Tools** if not needed.
- **Files & documents**: Text/binary/URL reading (`read_file`, `read_multiple_files`), writing/editing (`write_file`, `edit_file`), directory listing/metadata/move, DOCX text/XML read/write/edit, Excel cell-range read and XLSX creation, PDF text extraction and Latin text PDF creation/append, and synchronous/background regex search.
- **Shell & processes**: Single PowerShell execution (`shell`), persistent process stdin/stdout pagination, ConPTY interactive terminals, OS process listing/termination.
- **Server introspection**: Non-secret config, recent tool activity, and usage statistics.

Device/account/support tools from the commercial Desktop Commander service are intentionally not reproduced. Windows user rights apply; authorized shell commands are equivalent to local execution.

## Development & Verification

Check formatting and compilation locally without disturbing the running release binary:

```powershell
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo test --locked
```

Run end-to-end verification against the running local server (or `--public` via Funnel):

```powershell
uv run --no-project python tests/verify.py
uv run --no-project python tests/verify.py --public
uv run --no-project python tests/verify-history.py
node tests/verify-ui.mjs
```

## References

- https://modelcontextprotocol.io/specification/2025-11-25/basic/transports
- https://developers.google.com/connected-apps/mcp/oauth
- https://developers.google.com/connected-apps/mcp/server-optimization
- https://github.com/desktop-commander/remote-desktop-commander
- https://tailscale.com/docs/reference/tailscale-cli/funnel
