#!/usr/bin/env python3
"""Unified CLI & library for controlling Ixo Browser during UI testing and agent workflows.

Combines three backends using pure Python 3 stdlib (zero pip dependencies):
  1. Debug IPC socket (<data_dir>/debug.sock, enabled via IXO_DEBUG_IPC=1)
     - Structured UI state JSON, semantic Iced actions, native iced::window::screenshot
  2. Hyprland / Wayland OS-level tools (hyprctl, grim, ydotool, wtype)
     - Pixel-exact composited screenshots, real cursor movement/clicks/scroll, real typing
  3. CEF Chrome DevTools Protocol (enabled via IXO_CDP_PORT=1)
     - Web page targets, JS evaluation, and DOM-level screenshots without stealing focus
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import time
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Any


# ---------------------------------------------------------------------------
# 1. Debug IPC socket (<data_dir>/debug.sock)
# ---------------------------------------------------------------------------

def default_socket_path() -> Path:
    override = os.environ.get("IXO_DEBUG_SOCK", "").strip()
    if override:
        return Path(override)
    xdg = os.environ.get("XDG_DATA_HOME", "").strip()
    if xdg and os.path.isabs(xdg):
        return Path(xdg) / "ixo" / "debug.sock"
    return Path.home() / ".local" / "share" / "ixo" / "debug.sock"


def send_debug_cmd(payload: dict[str, Any], timeout: float = 12.0) -> dict[str, Any]:
    sock_path = default_socket_path()
    if not sock_path.exists():
        raise RuntimeError(
            f"Debug socket not found at {sock_path}. "
            "Start Ixo with IXO_DEBUG_IPC=1 (e.g. IXO_DEBUG_IPC=1 IXO_CDP_PORT=1 cargo run)."
        )

    raw_req = (json.dumps(payload, separators=(",", ":")) + "\n").encode("utf-8")
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
        sock.settimeout(timeout)
        try:
            sock.connect(str(sock_path))
        except OSError as exc:
            raise RuntimeError(
                f"Could not connect to {sock_path}: {exc}. "
                "Ensure Ixo is running with IXO_DEBUG_IPC=1."
            ) from exc
        sock.sendall(raw_req)
        chunks: list[bytes] = []
        while True:
            chunk = sock.recv(65536)
            if not chunk:
                break
            chunks.append(chunk)
            if b"\n" in chunk:
                break

    line = b"".join(chunks).decode("utf-8", errors="replace").strip()
    if not line:
        raise RuntimeError("Empty reply from Ixo debug socket")
    reply = json.loads(line)
    if not reply.get("ok"):
        raise RuntimeError(reply.get("error") or f"Debug IPC command failed: {reply}")
    return reply.get("data", {})


def ping() -> dict[str, Any]:
    return send_debug_cmd({"cmd": "ping"})


def get_state() -> dict[str, Any]:
    return send_debug_cmd({"cmd": "state"})


def screenshot_iced(path: str) -> dict[str, Any]:
    abs_path = str(Path(path).expanduser().resolve())
    return send_debug_cmd({"cmd": "screenshot", "path": abs_path})


def open_url(url: str) -> dict[str, Any]:
    return send_debug_cmd({"cmd": "open_url", "url": url})


def new_tab() -> dict[str, Any]:
    return send_debug_cmd({"cmd": "new_tab"})


def close_tab(tab_id: int | None = None) -> dict[str, Any]:
    payload: dict[str, Any] = {"cmd": "close_tab"}
    if tab_id is not None:
        payload["tab_id"] = tab_id
    return send_debug_cmd(payload)


def switch_tab(tab_id: int | None = None, index: int | None = None) -> dict[str, Any]:
    payload: dict[str, Any] = {"cmd": "switch_tab"}
    if tab_id is not None:
        payload["tab_id"] = tab_id
    if index is not None:
        payload["index"] = index
    return send_debug_cmd(payload)


def open_settings(category: str | None = None) -> dict[str, Any]:
    payload: dict[str, Any] = {"cmd": "open_settings"}
    if category:
        payload["category"] = category
    return send_debug_cmd(payload)


def close_settings() -> dict[str, Any]:
    return send_debug_cmd({"cmd": "close_settings"})


def toggle_drawer(name: str) -> dict[str, Any]:
    return send_debug_cmd({"cmd": "toggle_drawer", "name": name})


def close_overlays() -> dict[str, Any]:
    return send_debug_cmd({"cmd": "close_overlays"})


def resize_window(width: float, height: float) -> dict[str, Any]:
    return send_debug_cmd({"cmd": "resize", "width": float(width), "height": float(height)})


def focus_ipc() -> dict[str, Any]:
    return send_debug_cmd({"cmd": "focus"})


# ---------------------------------------------------------------------------
# 2. Hyprland / Wayland OS-level control (hyprctl, grim, ydotool, wtype)
# ---------------------------------------------------------------------------

def _require_bin(name: str, install_hint: str = "") -> str:
    found = shutil.which(name)
    if not found:
        hint = f" ({install_hint})" if install_hint else ""
        raise RuntimeError(f"Required binary '{name}' not found in PATH{hint}")
    return found


def _run_cmd(args: list[str], env: dict[str, str] | None = None) -> str:
    proc = subprocess.run(
        args,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        env=env,
        check=False,
    )
    if proc.returncode != 0:
        err = proc.stderr.strip() or proc.stdout.strip() or f"exit code {proc.returncode}"
        raise RuntimeError(f"Command failed ({' '.join(args)}): {err}")
    return proc.stdout


def _ydotool_env() -> dict[str, str]:
    env = os.environ.copy()
    if not env.get("YDOTOOL_SOCKET"):
        uid = os.getuid()
        candidates = [
            f"/run/user/{uid}/.ydotool_socket",
            "/tmp/.ydotool_socket",
        ]
        for cand in candidates:
            if os.path.exists(cand):
                env["YDOTOOL_SOCKET"] = cand
                break
    return env


def hypr_find_window() -> dict[str, Any]:
    _require_bin("hyprctl", "Hyprland required")
    raw = _run_cmd(["hyprctl", "clients", "-j"])
    clients = json.loads(raw)
    ixo_clients = [
        c
        for c in clients
        if (c.get("class") or "").lower() == "ixo"
        or (c.get("initialClass") or "").lower() == "ixo"
    ]
    if not ixo_clients:
        raise RuntimeError("No running Ixo window found in Hyprland (class == 'ixo')")
    # Prefer the most recently focused window (lowest focusHistoryID)
    ixo_clients.sort(key=lambda c: c.get("focusHistoryID", 9999))
    win = ixo_clients[0]
    at = win.get("at", [0, 0])
    size = win.get("size", [0, 0])
    return {
        "address": win.get("address", ""),
        "title": win.get("title", ""),
        "x": int(at[0]),
        "y": int(at[1]),
        "width": int(size[0]),
        "height": int(size[1]),
        "workspace": (win.get("workspace") or {}).get("id"),
        "pid": win.get("pid"),
    }


def hypr_focus() -> dict[str, Any]:
    win = hypr_find_window()
    addr = win["address"]
    try:
        _run_cmd(["hyprctl", "dispatch", f'hl.dsp.focus({{ window = "address:{addr}" }})'])
    except RuntimeError:
        _run_cmd(["hyprctl", "dispatch", "focuswindow", f"address:{addr}"])
    time.sleep(0.05)
    return win


def screenshot_hypr(path: str, focus_first: bool = True) -> dict[str, Any]:
    _require_bin("grim", "install grim for Wayland screenshots")
    win = hypr_focus() if focus_first else hypr_find_window()
    abs_path = Path(path).expanduser().resolve()
    abs_path.parent.mkdir(parents=True, exist_ok=True)
    geom = f"{win['x']},{win['y']} {win['width']}x{win['height']}"
    _run_cmd(["grim", "-g", geom, str(abs_path)])
    return {
        "path": str(abs_path),
        "width": win["width"],
        "height": win["height"],
        "x": win["x"],
        "y": win["y"],
        "mode": "hypr",
    }


def _resolve_abs_coords(x: int, y: int, relative: bool) -> tuple[int, int]:
    if not relative:
        return int(x), int(y)
    win = hypr_find_window()
    return win["x"] + int(x), win["y"] + int(y)


def os_move(x: int, y: int, relative: bool = True) -> dict[str, Any]:
    abs_x, abs_y = _resolve_abs_coords(x, y, relative)
    if shutil.which("hyprctl"):
        try:
            _run_cmd(["hyprctl", "dispatch", f"hl.dsp.cursor.move({{ x = {abs_x}, y = {abs_y} }})"])
        except RuntimeError:
            _run_cmd(["hyprctl", "dispatch", "movecursor", str(abs_x), str(abs_y)])
    else:
        _require_bin("ydotool", "install ydotool and start ydotoold")
        _run_cmd(
            ["ydotool", "mousemove", "--absolute", "--", str(abs_x), str(abs_y)],
            env=_ydotool_env(),
        )
    return {"x": abs_x, "y": abs_y, "relative": relative}


_BUTTON_CODES = {
    "left": "0xC0",
    "right": "0xC1",
    "middle": "0xC2",
}


def os_click(
    x: int,
    y: int,
    button: str = "left",
    clicks: int = 1,
    relative: bool = True,
    focus_first: bool = True,
) -> dict[str, Any]:
    _require_bin("ydotool", "install ydotool and run: systemctl --user enable --now ydotool")
    code = _BUTTON_CODES.get(button.lower())
    if not code:
        raise RuntimeError(f"Unsupported mouse button '{button}' (use left, right, middle)")
    if focus_first and shutil.which("hyprctl"):
        hypr_focus()
    pos = os_move(x, y, relative=relative)
    time.sleep(0.03)
    cmd = ["ydotool", "click"]
    if clicks > 1:
        cmd.extend(["--repeat", str(int(clicks))])
    cmd.append(code)
    _run_cmd(cmd, env=_ydotool_env())
    return {**pos, "button": button.lower(), "clicks": int(clicks)}


def os_scroll(dx: int = 0, dy: int = 0, focus_first: bool = False) -> dict[str, Any]:
    _require_bin("ydotool", "install ydotool and run: systemctl --user enable --now ydotool")
    if focus_first and shutil.which("hyprctl"):
        hypr_focus()
    _run_cmd(
        ["ydotool", "mousemove", "--wheel", "--", str(int(dx)), str(int(dy))],
        env=_ydotool_env(),
    )
    return {"dx": int(dx), "dy": int(dy)}


def os_type(text: str, focus_first: bool = True) -> dict[str, Any]:
    if focus_first and shutil.which("hyprctl"):
        hypr_focus()
    if shutil.which("wtype"):
        _run_cmd(["wtype", "--", text])
        backend = "wtype"
    else:
        _require_bin("ydotool", "install wtype or ydotool")
        _run_cmd(["ydotool", "type", "--", text], env=_ydotool_env())
        backend = "ydotool"
    return {"typed": len(text), "backend": backend}


_WTYPE_MODS = {
    "ctrl": "ctrl",
    "control": "ctrl",
    "shift": "shift",
    "alt": "alt",
    "altgr": "altgr",
    "super": "logo",
    "meta": "logo",
    "win": "logo",
    "logo": "logo",
}

_WTYPE_KEYS = {
    "enter": "Return",
    "return": "Return",
    "esc": "Escape",
    "escape": "Escape",
    "tab": "Tab",
    "backspace": "BackSpace",
    "bs": "BackSpace",
    "del": "Delete",
    "delete": "Delete",
    "space": "space",
    "up": "Up",
    "down": "Down",
    "left": "Left",
    "right": "Right",
    "home": "Home",
    "end": "End",
    "pageup": "Prior",
    "pgup": "Prior",
    "pagedown": "Next",
    "pgdn": "Next",
}


def os_key(combo: str, focus_first: bool = True) -> dict[str, Any]:
    _require_bin("wtype", "install wtype for Wayland key shortcuts")
    if focus_first and shutil.which("hyprctl"):
        hypr_focus()
    parts = [p.strip() for p in combo.split("+") if p.strip()]
    if not parts:
        raise RuntimeError("Empty key combo")

    mods: list[str] = []
    keys: list[str] = []
    for p in parts:
        low = p.lower()
        if low in _WTYPE_MODS and len(parts) > 1:
            mods.append(_WTYPE_MODS[low])
        else:
            keys.append(_WTYPE_KEYS.get(low, p))

    if not keys:
        raise RuntimeError(f"Key combo '{combo}' must include a non-modifier key")

    args = ["wtype"]
    for m in mods:
        args.extend(["-M", m])
    for k in keys:
        args.extend(["-k", k])
    for m in reversed(mods):
        args.extend(["-m", m])
    _run_cmd(args)
    return {"combo": combo, "args": args}


# ---------------------------------------------------------------------------
# 3. CEF Chrome DevTools Protocol (IXO_CDP_PORT=1) — pure Python stdlib WS
# ---------------------------------------------------------------------------

def resolve_cdp_port(port: int | None = None) -> int:
    if port is not None and port > 0:
        return int(port)
    env_port = os.environ.get("IXO_CDP_PORT_NUM", "").strip()
    if env_port.isdigit() and int(env_port) > 0:
        return int(env_port)
    try:
        st = get_state()
        detected = int(st.get("cdp_port") or 0)
        if detected > 0:
            return detected
    except Exception:
        pass
    raise RuntimeError(
        "CDP TCP port is not active (cdp_port == 0). "
        "Start Ixo with IXO_CDP_PORT=1 (e.g. IXO_DEBUG_IPC=1 IXO_CDP_PORT=1 cargo run) "
        "or pass --port <PORT>."
    )


def cdp_targets(port: int | None = None) -> list[dict[str, Any]]:
    p = resolve_cdp_port(port)
    url = f"http://127.0.0.1:{p}/json/list"
    with urllib.request.urlopen(url, timeout=5.0) as resp:
        return json.loads(resp.read().decode("utf-8"))


def _ws_read_exact(sock: socket.socket, n: int) -> bytes:
    buf = bytearray()
    while len(buf) < n:
        chunk = sock.recv(n - len(buf))
        if not chunk:
            raise RuntimeError("WebSocket closed unexpectedly")
        buf.extend(chunk)
    return bytes(buf)


def _ws_send_text(sock: socket.socket, text: str) -> None:
    payload = text.encode("utf-8")
    mask = os.urandom(4)
    header = bytearray([0x81])
    length = len(payload)
    if length < 126:
        header.append(0x80 | length)
    elif length < 65536:
        header.append(0x80 | 126)
        header.extend(struct.pack("!H", length))
    else:
        header.append(0x80 | 127)
        header.extend(struct.pack("!Q", length))
    header.extend(mask)
    masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
    sock.sendall(bytes(header) + masked)


def _ws_recv_frame(sock: socket.socket) -> tuple[int, bytes]:
    b1, b2 = _ws_read_exact(sock, 2)
    opcode = b1 & 0x0F
    masked = (b2 & 0x80) != 0
    length = b2 & 0x7F
    if length == 126:
        length = struct.unpack("!H", _ws_read_exact(sock, 2))[0]
    elif length == 127:
        length = struct.unpack("!Q", _ws_read_exact(sock, 8))[0]
    mask = _ws_read_exact(sock, 4) if masked else b""
    payload = _ws_read_exact(sock, length)
    if masked:
        payload = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
    return opcode, payload


def cdp_call(ws_url: str, method: str, params: dict[str, Any] | None = None, timeout: float = 10.0) -> dict[str, Any]:
    parsed = urllib.parse.urlparse(ws_url)
    host = parsed.hostname or "127.0.0.1"
    port = parsed.port or 80
    path = parsed.path or "/"
    if parsed.query:
        path += "?" + parsed.query

    ws_key = base64.b64encode(os.urandom(16)).decode("ascii")
    expected_accept = base64.b64encode(
        hashlib.sha1((ws_key + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode("ascii")).digest()
    ).decode("ascii")

    req = (
        f"GET {path} HTTP/1.1\r\n"
        f"Host: {host}:{port}\r\n"
        "Upgrade: websocket\r\n"
        "Connection: Upgrade\r\n"
        f"Sec-WebSocket-Key: {ws_key}\r\n"
        "Sec-WebSocket-Version: 13\r\n\r\n"
    ).encode("ascii")

    with socket.create_connection((host, port), timeout=timeout) as sock:
        sock.settimeout(timeout)
        sock.sendall(req)
        raw_hdr = bytearray()
        while b"\r\n\r\n" not in raw_hdr:
            chunk = sock.recv(4096)
            if not chunk:
                raise RuntimeError("CDP WebSocket handshake failed")
            raw_hdr.extend(chunk)
        hdr_text = raw_hdr.split(b"\r\n\r\n", 1)[0].decode("latin-1")
        if "101" not in hdr_text.splitlines()[0] or expected_accept not in hdr_text:
            raise RuntimeError(f"Unexpected CDP handshake response: {hdr_text.splitlines()[0]}")

        msg_id = 1
        _ws_send_text(sock, json.dumps({"id": msg_id, "method": method, "params": params or {}}))
        while True:
            opcode, payload = _ws_recv_frame(sock)
            if opcode == 0x8:
                raise RuntimeError("CDP WebSocket closed by browser")
            if opcode == 0x9:
                # Pong
                sock.sendall(b"\x8A\x00")
                continue
            if opcode != 0x1:
                continue
            msg = json.loads(payload.decode("utf-8"))
            if msg.get("id") == msg_id:
                if "error" in msg:
                    raise RuntimeError(f"CDP error: {msg['error']}")
                return msg.get("result", {})


def _select_page_target(target_index: int = 0, port: int | None = None) -> dict[str, Any]:
    targets = [t for t in cdp_targets(port) if t.get("type") == "page" and t.get("webSocketDebuggerUrl")]
    if not targets:
        raise RuntimeError("No inspectable CEF page targets found (open a web page tab first)")
    if target_index < 0 or target_index >= len(targets):
        raise RuntimeError(f"target_index {target_index} out of range (0..{len(targets) - 1})")
    return targets[target_index]


def cdp_eval(expression: str, target_index: int = 0, port: int | None = None) -> dict[str, Any]:
    target = _select_page_target(target_index=target_index, port=port)
    res = cdp_call(
        target["webSocketDebuggerUrl"],
        "Runtime.evaluate",
        {"expression": expression, "returnByValue": True, "awaitPromise": True},
    )
    return {
        "target_url": target.get("url"),
        "result": res.get("result", {}),
        "exceptionDetails": res.get("exceptionDetails"),
    }


def cdp_screenshot(path: str, target_index: int = 0, port: int | None = None) -> dict[str, Any]:
    target = _select_page_target(target_index=target_index, port=port)
    res = cdp_call(target["webSocketDebuggerUrl"], "Page.captureScreenshot", {"format": "png"})
    data_b64 = res.get("data", "")
    if not data_b64:
        raise RuntimeError("CDP Page.captureScreenshot returned empty data")
    abs_path = Path(path).expanduser().resolve()
    abs_path.parent.mkdir(parents=True, exist_ok=True)
    abs_path.write_bytes(base64.b64decode(data_b64))
    return {"path": str(abs_path), "target_url": target.get("url"), "mode": "cdp"}


# ---------------------------------------------------------------------------
# CLI entrypoint
# ---------------------------------------------------------------------------

def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Control & inspect a running Ixo Browser instance.")
    sub = p.add_subparsers(dest="cmd", required=True)

    sub.add_parser("ping", help="Check Debug IPC connectivity")
    sub.add_parser("state", help="Dump structured Ixo UI state as JSON")

    sc = sub.add_parser("screenshot", help="Capture native Iced window screenshot to PNG")
    sc.add_argument("path", help="Output PNG path")

    ou = sub.add_parser("open-url", help="Open URL in a new tab")
    ou.add_argument("url")

    sub.add_parser("new-tab", help="Open a new tab")

    ct = sub.add_parser("close-tab", help="Close active tab or specific tab_id")
    ct.add_argument("--tab-id", type=int, default=None)

    st = sub.add_parser("switch-tab", help="Switch tab by --index or --tab-id")
    st.add_argument("--tab-id", type=int, default=None)
    st.add_argument("--index", type=int, default=None)

    oset = sub.add_parser("open-settings", help="Open Settings (optional category)")
    oset.add_argument("category", nargs="?", default=None)

    sub.add_parser("close-settings", help="Close Settings tab(s)")

    dr = sub.add_parser("drawer", help="Toggle drawer (bookmarks|history|passwords|customize|scratchpad|ai|reminders|close)")
    dr.add_argument("name")

    sub.add_parser("close-overlays", help="Dismiss open overlays/popovers")

    rs = sub.add_parser("resize", help="Resize active Ixo window")
    rs.add_argument("width", type=float)
    rs.add_argument("height", type=float)

    sub.add_parser("focus", help="Focus Ixo window (Hyprland if available, else Debug IPC)")
    sub.add_parser("window-geo", help="Print Ixo window geometry from Hyprland")

    sh = sub.add_parser("shot-hypr", help="Capture OS-composited Ixo window via hyprctl + grim")
    sh.add_argument("path")
    sh.add_argument("--no-focus", action="store_true")

    cl = sub.add_parser("click", help="Click at (x, y) relative to Ixo window origin")
    cl.add_argument("x", type=int)
    cl.add_argument("y", type=int)
    cl.add_argument("--button", default="left", choices=["left", "right", "middle"])
    cl.add_argument("--clicks", type=int, default=1)
    cl.add_argument("--absolute", action="store_true")
    cl.add_argument("--no-focus", action="store_true")

    mv = sub.add_parser("move", help="Move cursor to (x, y) relative to Ixo window origin")
    mv.add_argument("x", type=int)
    mv.add_argument("y", type=int)
    mv.add_argument("--absolute", action="store_true")

    scr = sub.add_parser("scroll", help="Scroll mouse wheel (dx, dy)")
    scr.add_argument("dx", type=int)
    scr.add_argument("dy", type=int)

    tp = sub.add_parser("type", help="Type text into focused Ixo window")
    tp.add_argument("text")
    tp.add_argument("--no-focus", action="store_true")

    ky = sub.add_parser("key", help="Send key combo (e.g. ctrl+l, escape, enter)")
    ky.add_argument("combo")
    ky.add_argument("--no-focus", action="store_true")

    ctarg = sub.add_parser("cdp-targets", help="List CEF DevTools targets (requires IXO_CDP_PORT=1)")
    ctarg.add_argument("--port", type=int, default=None)

    cev = sub.add_parser("cdp-eval", help="Evaluate JS in active CEF page target")
    cev.add_argument("expression")
    cev.add_argument("--target", type=int, default=0)
    cev.add_argument("--port", type=int, default=None)

    csh = sub.add_parser("cdp-shot", help="Capture CEF page screenshot via CDP")
    csh.add_argument("path")
    csh.add_argument("--target", type=int, default=0)
    csh.add_argument("--port", type=int, default=None)

    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        c = args.cmd
        if c == "ping":
            out = ping()
        elif c == "state":
            out = get_state()
        elif c == "screenshot":
            out = screenshot_iced(args.path)
        elif c == "open-url":
            out = open_url(args.url)
        elif c == "new-tab":
            out = new_tab()
        elif c == "close-tab":
            out = close_tab(args.tab_id)
        elif c == "switch-tab":
            out = switch_tab(args.tab_id, args.index)
        elif c == "open-settings":
            out = open_settings(args.category)
        elif c == "close-settings":
            out = close_settings()
        elif c == "drawer":
            out = toggle_drawer(args.name)
        elif c == "close-overlays":
            out = close_overlays()
        elif c == "resize":
            out = resize_window(args.width, args.height)
        elif c == "focus":
            out = hypr_focus() if shutil.which("hyprctl") else focus_ipc()
        elif c == "window-geo":
            out = hypr_find_window()
        elif c == "shot-hypr":
            out = screenshot_hypr(args.path, focus_first=not args.no_focus)
        elif c == "click":
            out = os_click(
                args.x,
                args.y,
                button=args.button,
                clicks=args.clicks,
                relative=not args.absolute,
                focus_first=not args.no_focus,
            )
        elif c == "move":
            out = os_move(args.x, args.y, relative=not args.absolute)
        elif c == "scroll":
            out = os_scroll(args.dx, args.dy)
        elif c == "type":
            out = os_type(args.text, focus_first=not args.no_focus)
        elif c == "key":
            out = os_key(args.combo, focus_first=not args.no_focus)
        elif c == "cdp-targets":
            out = cdp_targets(args.port)
        elif c == "cdp-eval":
            out = cdp_eval(args.expression, target_index=args.target, port=args.port)
        elif c == "cdp-shot":
            out = cdp_screenshot(args.path, target_index=args.target, port=args.port)
        else:
            raise RuntimeError(f"Unknown command: {c}")

        print(json.dumps(out, indent=2))
        return 0
    except Exception as exc:
        print(json.dumps({"ok": False, "error": str(exc)}), file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
