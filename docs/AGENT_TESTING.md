# Ixo Browser — Agent Testing & Universal MCP Guide

Ixo ships a zero-overhead, opt-in developer control socket (`IXO_DEBUG_IPC=1`) plus two pure-Python stdlib helper scripts (`scripts/ixo-ctl.py` and `scripts/ixo-mcp.py`) so **any AI agent** (Antigravity, OpenCode, Claude Code, Cursor, or shell-based agents) can inspect UI state, take screenshots, click, hover, scroll, type, and evaluate JS inside CEF webviews.

- **Normal users (`IXO_DEBUG_IPC` unset):** 0 MB extra RAM, 0% CPU, no socket created, no background thread spawned.
- **Zero extra Rust/Node/pip dependencies:** Everything outside the small `src/ui/debug_ipc/` module uses Python 3 stdlib.

---

## 1. Launch Ixo in Testing Mode

```bash
IXO_DEBUG_IPC=1 IXO_CDP_PORT=1 cargo run
```

Or with a compiled release binary:

```bash
IXO_DEBUG_IPC=1 IXO_CDP_PORT=1 ./target/release/ixo
```

- `IXO_DEBUG_IPC=1` binds an owner-only (`0600`) Unix socket at `${XDG_DATA_HOME:-~/.local/share}/ixo/debug.sock`.
- `IXO_CDP_PORT=1` enables Chromium's loopback DevTools TCP port (auto-discovered by `ixo-ctl.py` via `state.cdp_port`).

> **Security:** Only set `IXO_DEBUG_IPC=1` and `IXO_CDP_PORT=1` during development/testing — not for sensitive daily browsing.

---

## 2. Optional Host Tools for Real OS-Level Clicks & Typing (Hyprland / Wayland)

On Arch Linux + Hyprland:

```bash
sudo pacman -S grim ydotool wtype
systemctl --user enable --now ydotool
```

- `hyprctl` + `grim`: pixel-exact composited screenshots (captures both Iced chrome and CEF webviews).
- `hyprctl dispatch movecursor` + `ydotool`: real mouse movement, clicks, and wheel scrolling.
- `wtype`: native Wayland text typing and key combos (`ctrl+l`, `escape`, `enter`, etc.).

---

## 3. Connect Any MCP Agent (`scripts/ixo-mcp.py`)

Add this stdio MCP server entry to your agent's MCP config (Antigravity, OpenCode, Claude Code, Cursor, etc.):

```json
{
  "mcpServers": {
    "ixo-browser": {
      "command": "python3",
      "args": ["/mnt/sata/Projects/Web/rust/ixo-browser/scripts/ixo-mcp.py"]
    }
  }
}
```

*(Adjust the path if your repo is cloned elsewhere.)*

### Exposed MCP Tools
| Tool | Layer | Description |
| :--- | :--- | :--- |
| `ixo_state` | Debug IPC | Window geometry, focus, `cdp_port`, theme, sidebar, active drawer, settings, overlays, and tab list |
| `ixo_screenshot` | Hyprland / Iced / CDP | Saves PNG (`mode: "hypr" \| "iced" \| "cdp"`) and optionally returns base64 PNG inline |
| `ixo_open_url`, `ixo_new_tab`, `ixo_close_tab`, `ixo_switch_tab` | Debug IPC | Semantic tab lifecycle control |
| `ixo_open_settings`, `ixo_close_settings`, `ixo_toggle_drawer`, `ixo_close_overlays`, `ixo_resize`, `ixo_focus` | Debug IPC | Semantic Iced chrome navigation & layout testing |
| `ixo_window_geo`, `ixo_click`, `ixo_move`, `ixo_scroll`, `ixo_type`, `ixo_key` | Hyprland / Wayland | Real cursor movement, hover, clicks, scrolling, typing, and keyboard shortcuts (window-relative coordinates by default) |
| `ixo_cdp_targets`, `ixo_cdp_eval` | CEF CDP | Inspect web page targets and evaluate JS without stealing OS focus |

---

## 4. Direct CLI Cheat Sheet (`scripts/ixo-ctl.py`)

```bash
# Inspect UI state
python3 scripts/ixo-ctl.py state

# Open Settings -> Appearance and take a native Iced screenshot
python3 scripts/ixo-ctl.py open-settings Appearance
python3 scripts/ixo-ctl.py screenshot /tmp/ixo-iced.png

# Take a full composited Hyprland screenshot (Iced + CEF)
python3 scripts/ixo-ctl.py shot-hypr /tmp/ixo-hypr.png

# Toggle drawers & resize window
python3 scripts/ixo-ctl.py drawer bookmarks
python3 scripts/ixo-ctl.py resize 1280 720

# Real mouse & keyboard input (coordinates relative to Ixo window top-left)
python3 scripts/ixo-ctl.py click 320 42
python3 scripts/ixo-ctl.py key ctrl+l
python3 scripts/ixo-ctl.py type "https://example.com"
python3 scripts/ixo-ctl.py key enter

# Evaluate JS in active CEF web page (requires IXO_CDP_PORT=1)
python3 scripts/ixo-ctl.py cdp-targets
python3 scripts/ixo-ctl.py cdp-eval "document.title"
```
