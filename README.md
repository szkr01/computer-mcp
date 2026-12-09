# Computer MCP

Windows task-tray MCP server for a personal Gemini Connected App (Rust). Public Streamable HTTP on 127.0.0.1:18765 through Tailscale Funnel; management API and embedded single-file HTML on 127.0.0.1:18766, never routed through Funnel.

## Install

Requires Rust (MSVC), Tailscale, PowerShell 5.1/7, uv for smoke verification. Run from the repository:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
```

The app starts at Windows logon with non-elevated interactive scheduled task "Computer MCP". Click the Computer MCP tray icon to open the dashboard, or use http://127.0.0.1:18766/. Connection displays URL and passphrase; enter URL in Gemini Settings > Connected Apps > Custom apps (or Gemini Developer Mode), then enter the passphrase. DCR registers the OAuth client. Existing connections from a different server may require removal and re-registration. The server requires PKCE S256, Google callback allowlist, one-time codes, cookie-bound consent, and rotating refresh tokens. Passphrase and token state are stored under %LOCALAPPDATA%\ComputerMCP with restricted ACL.

## Dashboard

- Dashboard: tool calls, success rate, distinct recorded folders and execution time for today or the last 7/30 days; hourly/daily chart, result breakdown, tool ranks, frequent folders and recent commands.
- Activity: individual event timeline with chronological order and elapsed-time views; drag to highlight events and rows without filtering history, searchable paginated history, readable initialization instructions, syntax-highlighted JSON, tool schema and timing tabs. Image results received after this update are stored in SQLite and can be previewed after the original file is removed. Only server-observable MCP events are displayed; no hidden model thoughts or chat text.
- Calendar: monthly tool-call counts, errors and daily history.
- Statistics: selectable date ranges, daily/hourly activity, tool rankings, explicit folder path and command rankings. Folder information comes from recorded tool parameters and working directories, not filesystem monitoring.
- Tools: enable/disable individual actions. Disabled tools are rejected on the server even if the client uses a cached schema.
- Instructions: edit the global initialize.instructions string. Changes take effect when the client initializes again; reconnect if cached.
- Processes: persistent shell sessions and status.
- Connection: endpoint, passphrase, Funnel status, OAuth clients, revocation.

The single HTML embeds compiled Tailwind utilities for layout and the neutral design tokens in DESIGN_0020.md. No external JS/CSS is loaded by the management page.

## Tools

`take_screenshot` captures the visible Windows desktop as a PNG MCP image content block, with `display: "all"` (default) or `"primary"`. The image is saved only in the local Activity history database; no screenshot file is created. Available when an interactive Windows desktop can be captured. The tool returns the visible screen, which may contain sensitive information; disable it in Tools if not needed.


File/read/multiple/write/edit, directory/list/metadata/move, DOCX text/XML read/write/edit, Excel cell range read and XLSX creation, image content blocks, PDF text extraction and Latin text PDF creation/append, synchronous and persistent background search, single shell execution, persistent process stdin/stdout pagination, ConPTY interactive terminals and termination, OS process list/kill, non-secret config, tool activity, and usage statistics. Device/account/support tools from the commercial Desktop Commander service are intentionally not reproduced. Windows user rights apply; authorized shell commands are equivalent to local execution.

## Verify

```powershell
uv run --no-project python verify.py
uv run --no-project python verify.py --public
uv run --no-project python verify-history.py
node verify-ui.mjs
```

To remove autostart and public exposure, run `uninstall.ps1`. OAuth state can be removed manually after stopping the app. The source repository is retained.

## References

- https://modelcontextprotocol.io/specification/2025-11-25/basic/transports
- https://developers.google.com/connected-apps/mcp/oauth
- https://developers.google.com/connected-apps/mcp/server-optimization
- https://github.com/desktop-commander/remote-desktop-commander
- https://tailscale.com/docs/reference/tailscale-cli/funnel