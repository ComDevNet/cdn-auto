"""Pure helpers for Server v6 (log-v6) JSON access-log parsing."""

from __future__ import annotations

import json
import re
from datetime import datetime

from ua_family import ua_os_browser

_LOG_PATTERN = re.compile(
    r"(?P<ip>[\d.:]+)\s(?:user=(?P<user>\S+)\s)?-\s(?:-\s)?\["
    r"(?P<timestamp>[^\]]+)\]\s\""
    r"(?P<request>GET|POST)\s"
    r"(?P<path>[^\s]+)\sHTTP/1\.1\"\s"
    r"(?P<status_code>\d+|-)\s"
    r"(?P<size>\d+|-)\s"
    r'"(?P<referrer>[^"]*)"\s'
    r'"(?P<user_agent>[^"]*)"'
)


def _module_from_path(path: str) -> str:
    if "/uploads/modules/" in path:
        parts = path.split("/uploads/modules/")[1].split("/")
        if len(parts) >= 2:
            return parts[1]
    elif "/modules/" in path:
        parts = path.split("/modules/")[1].split("/")
        if len(parts) >= 2:
            return parts[1]
    elif "/uploads/other-modules/" in path:
        parts = path.split("/uploads/other-modules/")[1].split("/")
        if len(parts) >= 1:
            return parts[0]
    return "none"


def parse_logv6_line(line: str) -> list | None:
    try:
        message = json.loads(line.replace("\0", "")).get("message", "")
    except Exception:
        return None
    match = _LOG_PATTERN.search(message)
    if not match:
        return None
    g = match.groupdict()
    ip = g["ip"]
    if ip.startswith("::ffff:"):
        ip = ip[7:]
    ts = g["timestamp"]
    if ts.endswith("Z") and "T" in ts:
        timestamp = datetime.strptime(ts, "%Y-%m-%dT%H:%M:%S.%fZ")
    else:
        timestamp = datetime.strptime(ts, "%Y-%m-%d %H:%M:%S.%f")
    user = g.get("user") or "anonymous"
    device, browser = ua_os_browser(g["user_agent"])
    raw = g["size"]
    size_bytes = int(raw) if raw.isdigit() else 0
    size_gb = f"{size_bytes / 1073741824:.10f}"
    return [
        ip,
        timestamp.strftime("%Y-%m-%d"),
        timestamp.strftime("%H:%M:%S"),
        user,
        _module_from_path(g["path"]),
        g["status_code"],
        size_gb,
        device,
        browser,
    ]


def parse_logv6_lines(lines: list[str]) -> list[list]:
    out: list[list] = []
    for line in lines:
        row = parse_logv6_line(line)
        if row is not None:
            out.append(row)
    return out
# >>> rust-anything: process-lib-rs is on. `rust-anything disable ../../../../rust/process-lib-rs` removes this block.
def _rust_anything_process_lib_rs():
    import importlib, os, sys
    mode = os.environ.get("RUST_ANYTHING_MODE")
    if mode == "old" or os.environ.get("RUST_ANYTHING_UNIT_PROCESS_LIB") == "original":
        return
    at = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../rust/process-lib-rs/python"))
    sys.path.insert(0, at)
    try:
        native = importlib.import_module("process_lib_rs")
    except ImportError:
        if mode == "new":
            raise
        return
    finally:
        sys.path.remove(at)
    globals().update({name: getattr(native, name) for name in ["parse_logv6_lines"]})


_rust_anything_process_lib_rs()
del _rust_anything_process_lib_rs
# <<< rust-anything: process-lib-rs
