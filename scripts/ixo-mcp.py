#!/usr/bin/env python3
"""Universal zero-dependency stdio MCP server for Ixo Browser.

Works with any MCP-capable AI agent (Antigravity, OpenCode, Claude Code, Cursor, etc.).
Wraps scripts/ixo-ctl.py so all three control layers (Debug IPC, Hyprland/Wayland input,
and CEF CDP) are exposed as typed MCP tools without adding any crate to Cargo.toml.
"""

from __future__ import annotations

import base64
import importlib.util
import json
import sys
import tempfile
from pathlib import Path
from typing import Any


def _load_ctl():
    ctl_path = Path(__file__).resolve().parent / "ixo-ctl.py"
    spec = importlib.util.spec_from_file_location("ixo_ctl", ctl_path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"Cannot load {ctl_path}")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


ctl = _load_ctl()

SERVER_INFO = {
    "name": "ixo-browser",
    "version": "1.0.0",
}

SUPPORTED_PROTOCOL_VERSIONS = ("2025-03-26", "2024-11-05")

TOOLS: list[dict[str, Any]] = [
    {
        "name": "ixo_state",
        "description": "Return structured JSON state of the running Ixo Browser window (size, focus, cdp_port, theme, sidebar, active drawer, settings, overlays, and tabs).",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "ixo_screenshot",
        "description": "Capture a PNG screenshot of Ixo Browser. mode='hypr' captures the exact composited frame (Iced + CEF); mode='iced' uses iced::window::screenshot; mode='cdp' captures the active CEF page.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Optional output PNG path (defaults to /tmp/ixo-mcp-shot.png)."},
                "mode": {"type": "string", "enum": ["hypr", "iced", "cdp"], "default": "hypr"},
                "return_image": {"type": "boolean", "default": True, "description": "Also return base64 PNG image content inline."},
                "focus_first": {"type": "boolean", "default": True},
            },
        },
    },
    {
        "name": "ixo_open_url",
        "description": "Open a URL in a new Ixo tab (supports https://, file://, ixo://start, ixo://settings).",
        "inputSchema": {
            "type": "object",
            "properties": {"url": {"type": "string"}},
            "required": ["url"],
        },
    },
    {
        "name": "ixo_new_tab",
        "description": "Open a new tab in Ixo.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "ixo_close_tab",
        "description": "Close the active tab or a specific tab by tab_id.",
        "inputSchema": {
            "type": "object",
            "properties": {"tab_id": {"type": "integer"}},
        },
    },
    {
        "name": "ixo_switch_tab",
        "description": "Switch to a tab by 0-based index or tab_id.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "index": {"type": "integer"},
                "tab_id": {"type": "integer"},
            },
        },
    },
    {
        "name": "ixo_open_settings",
        "description": "Open Ixo Settings and optionally jump to a category (HomeStartup, Search, PrivacySecurity, PasswordsAutofill, Appearance, Downloads, TabsBrowsing, Shortcuts, AiAssistant).",
        "inputSchema": {
            "type": "object",
            "properties": {"category": {"type": "string"}},
        },
    },
    {
        "name": "ixo_close_settings",
        "description": "Close open Settings tab(s).",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "ixo_toggle_drawer",
        "description": "Toggle a sidebar drawer (bookmarks, history, passwords, customize, scratchpad, ai, reminders, or close).",
        "inputSchema": {
            "type": "object",
            "properties": {"name": {"type": "string"}},
            "required": ["name"],
        },
    },
    {
        "name": "ixo_close_overlays",
        "description": "Dismiss any open popovers or overlays.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "ixo_resize",
        "description": "Resize the active Ixo window to (width, height) logical pixels.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "width": {"type": "number"},
                "height": {"type": "number"},
            },
            "required": ["width", "height"],
        },
    },
    {
        "name": "ixo_focus",
        "description": "Bring the Ixo Browser window to focus.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "ixo_window_geo",
        "description": "Get Ixo window screen coordinates and dimensions from Hyprland.",
        "inputSchema": {"type": "object", "properties": {}},
    },
    {
        "name": "ixo_click",
        "description": "Move cursor and click inside Ixo at (x, y). Coordinates default to relative to the Ixo window's top-left corner.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "x": {"type": "integer"},
                "y": {"type": "integer"},
                "button": {"type": "string", "enum": ["left", "right", "middle"], "default": "left"},
                "clicks": {"type": "integer", "default": 1},
                "relative": {"type": "boolean", "default": True},
                "focus_first": {"type": "boolean", "default": True},
            },
            "required": ["x", "y"],
        },
    },
    {
        "name": "ixo_move",
        "description": "Move cursor to (x, y) to test hover states (relative to Ixo window by default).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "x": {"type": "integer"},
                "y": {"type": "integer"},
                "relative": {"type": "boolean", "default": True},
            },
            "required": ["x", "y"],
        },
    },
    {
        "name": "ixo_scroll",
        "description": "Scroll the mouse wheel by (dx, dy) steps.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "dx": {"type": "integer", "default": 0},
                "dy": {"type": "integer", "default": 0},
            },
        },
    },
    {
        "name": "ixo_type",
        "description": "Type real keyboard text into the focused Ixo window via wtype/ydotool.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "text": {"type": "string"},
                "focus_first": {"type": "boolean", "default": True},
            },
            "required": ["text"],
        },
    },
    {
        "name": "ixo_key",
        "description": "Send a keyboard shortcut or named key (e.g. 'ctrl+l', 'ctrl+t', 'escape', 'enter', 'tab').",
        "inputSchema": {
            "type": "object",
            "properties": {
                "combo": {"type": "string"},
                "focus_first": {"type": "boolean", "default": True},
            },
            "required": ["combo"],
        },
    },
    {
        "name": "ixo_cdp_targets",
        "description": "List inspectable CEF web targets (requires Ixo started with IXO_CDP_PORT=1).",
        "inputSchema": {
            "type": "object",
            "properties": {"port": {"type": "integer"}},
        },
    },
    {
        "name": "ixo_cdp_eval",
        "description": "Evaluate a JavaScript expression inside an open CEF web page without stealing focus (requires IXO_CDP_PORT=1).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "expression": {"type": "string"},
                "target_index": {"type": "integer", "default": 0},
                "port": {"type": "integer"},
            },
            "required": ["expression"],
        },
    },
]


def _call_tool(name: str, args: dict[str, Any]) -> dict[str, Any]:
    if name == "ixo_state":
        data = ctl.get_state()
        return {"content": [{"type": "text", "text": json.dumps(data, indent=2)}]}

    if name == "ixo_screenshot":
        path = args.get("path") or str(Path(tempfile.gettempdir()) / "ixo-mcp-shot.png")
        mode = args.get("mode", "hypr")
        if mode == "hypr":
            meta = ctl.screenshot_hypr(path, focus_first=bool(args.get("focus_first", True)))
        elif mode == "iced":
            meta = ctl.screenshot_iced(path)
        elif mode == "cdp":
            meta = ctl.cdp_screenshot(path)
        else:
            raise ValueError(f"Invalid screenshot mode: {mode}")

        content: list[dict[str, Any]] = [{"type": "text", "text": json.dumps(meta, indent=2)}]
        if args.get("return_image", True):
            raw = Path(meta["path"]).read_bytes()
            content.append(
                {
                    "type": "image",
                    "data": base64.b64encode(raw).decode("ascii"),
                    "mimeType": "image/png",
                }
            )
        return {"content": content}

    dispatch = {
        "ixo_open_url": lambda a: ctl.open_url(a["url"]),
        "ixo_new_tab": lambda _a: ctl.new_tab(),
        "ixo_close_tab": lambda a: ctl.close_tab(a.get("tab_id")),
        "ixo_switch_tab": lambda a: ctl.switch_tab(a.get("tab_id"), a.get("index")),
        "ixo_open_settings": lambda a: ctl.open_settings(a.get("category")),
        "ixo_close_settings": lambda _a: ctl.close_settings(),
        "ixo_toggle_drawer": lambda a: ctl.toggle_drawer(a["name"]),
        "ixo_close_overlays": lambda _a: ctl.close_overlays(),
        "ixo_resize": lambda a: ctl.resize_window(a["width"], a["height"]),
        "ixo_focus": lambda _a: ctl.hypr_focus() if ctl.shutil.which("hyprctl") else ctl.focus_ipc(),
        "ixo_window_geo": lambda _a: ctl.hypr_find_window(),
        "ixo_click": lambda a: ctl.os_click(
            a["x"],
            a["y"],
            button=a.get("button", "left"),
            clicks=int(a.get("clicks", 1)),
            relative=bool(a.get("relative", True)),
            focus_first=bool(a.get("focus_first", True)),
        ),
        "ixo_move": lambda a: ctl.os_move(
            a["x"], a["y"], relative=bool(a.get("relative", True))
        ),
        "ixo_scroll": lambda a: ctl.os_scroll(int(a.get("dx", 0)), int(a.get("dy", 0))),
        "ixo_type": lambda a: ctl.os_type(
            a["text"], focus_first=bool(a.get("focus_first", True))
        ),
        "ixo_key": lambda a: ctl.os_key(
            a["combo"], focus_first=bool(a.get("focus_first", True))
        ),
        "ixo_cdp_targets": lambda a: ctl.cdp_targets(a.get("port")),
        "ixo_cdp_eval": lambda a: ctl.cdp_eval(
            a["expression"],
            target_index=int(a.get("target_index", 0)),
            port=a.get("port"),
        ),
    }

    handler = dispatch.get(name)
    if handler is None:
        raise ValueError(f"Unknown tool: {name}")
    data = handler(args)
    return {"content": [{"type": "text", "text": json.dumps(data, indent=2)}]}


def _write_msg(obj: dict[str, Any]) -> None:
    sys.stdout.write(json.dumps(obj, separators=(",", ":")) + "\n")
    sys.stdout.flush()


def _handle_request(req: dict[str, Any]) -> dict[str, Any] | None:
    req_id = req.get("id")
    method = req.get("method", "")
    params = req.get("params") or {}

    # Notifications (no id) require no response
    if req_id is None:
        return None

    if method == "initialize":
        client_ver = params.get("protocolVersion")
        chosen = client_ver if client_ver in SUPPORTED_PROTOCOL_VERSIONS else SUPPORTED_PROTOCOL_VERSIONS[-1]
        return {
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "protocolVersion": chosen,
                "capabilities": {"tools": {}},
                "serverInfo": SERVER_INFO,
            },
        }

    if method == "ping":
        return {"jsonrpc": "2.0", "id": req_id, "result": {}}

    if method == "tools/list":
        return {"jsonrpc": "2.0", "id": req_id, "result": {"tools": TOOLS}}

    if method == "tools/call":
        tool_name = params.get("name", "")
        tool_args = params.get("arguments") or {}
        try:
            res = _call_tool(tool_name, tool_args)
            return {"jsonrpc": "2.0", "id": req_id, "result": res}
        except Exception as exc:
            return {
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "isError": True,
                    "content": [{"type": "text", "text": str(exc)}],
                },
            }

    return {
        "jsonrpc": "2.0",
        "id": req_id,
        "error": {"code": -32601, "message": f"Method not found: {method}"},
    }


def main() -> int:
    try:
        for line in sys.stdin:
            line = line.strip()
            if not line:
                continue
            try:
                req = json.loads(line)
            except json.JSONDecodeError as exc:
                _write_msg(
                    {
                        "jsonrpc": "2.0",
                        "id": None,
                        "error": {"code": -32700, "message": f"Parse error: {exc}"},
                    }
                )
                continue

            resp = _handle_request(req)
            if resp is not None:
                _write_msg(resp)
    except BrokenPipeError:
        return 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
