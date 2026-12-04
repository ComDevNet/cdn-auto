"""Pure helpers for Cape Coast Castle JSON access-log parsing."""

from __future__ import annotations

import json
import re
from datetime import datetime
from urllib.parse import unquote

from ua_family import ua_os_browser

_LOG_MESSAGE_PATTERN = re.compile(
    r"^(\S+)\s-"
    r"\s\[(.*?)\]\s"
    r'"(.*?)"\s'
    r"(\d{3})\s"
    r"(\S+)\s"
    r'"(.*?)"\s'
    r'"(.*?)"$'
)
_REQUEST_PATH_PATTERN = re.compile(r"^[A-Z]+\s+(.*?)\s+HTTP/\d\.\d$")
_MODULES_PATTERN = re.compile(r"/modules/([^/]+)/")
_MODULES_LOCATION_PATTERN = re.compile(r"/modules/[^/]+/([^/]+)\.\w+$")
_INTERACTIVE_MAP_PATTERN = re.compile(r"/interactive-map/(\d+-[^/]+)")
_GIGABYTE = 1024**3


def parse_castle_line(line: str) -> list | None:
    line = line.strip()
    if not line:
        return None
    try:
        message = json.loads(line).get("message", "")
    except json.JSONDecodeError:
        return None
    match = _LOG_MESSAGE_PATTERN.match(message)
    if not match:
        return None
    ip_address, timestamp_str, request, status_code, size_bytes, _, ua_string = match.groups()
    if ip_address.startswith("::ffff:"):
        ip_address = ip_address[7:]
    try:
        timestamp = datetime.strptime(timestamp_str, "%Y-%m-%dT%H:%M:%S.%fZ")
    except ValueError:
        return None
    path_match = _REQUEST_PATH_PATTERN.match(request)
    path = path_match.group(1) if path_match else ""
    cleaned_path = unquote(path)
    module_name = "none"
    location_viewed = "none"
    if modules_match := _MODULES_PATTERN.search(cleaned_path):
        module_name = modules_match.group(1)
        if location_match := _MODULES_LOCATION_PATTERN.search(cleaned_path):
            location_viewed = location_match.group(1)
            if location_viewed.lower() == "index":
                location_viewed = "Home Page"
    elif interactive_match := _INTERACTIVE_MAP_PATTERN.search(cleaned_path):
        module_name = "interactive-map"
        location_viewed = interactive_match.group(1)
    if location_viewed.lower() == "card":
        location_viewed = "none"
    os_family, browser_name = ua_os_browser(ua_string or "", unknown="Unknown")
    response_size_gb = (int(size_bytes) / _GIGABYTE) if size_bytes.isdigit() else 0.0
    return [
        ip_address,
        timestamp.strftime("%Y-%m-%d"),
        timestamp.strftime("%H:%M:%S"),
        module_name,
        location_viewed,
        status_code,
        f"{response_size_gb:.5f}",
        os_family.lower(),
        browser_name,
    ]


def parse_castle_lines(lines: list[str]) -> list[list]:
    out: list[list] = []
    for line in lines:
        row = parse_castle_line(line)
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
    globals().update({name: getattr(native, name) for name in ["parse_castle_lines"]})


_rust_anything_process_lib_rs()
del _rust_anything_process_lib_rs
# <<< rust-anything: process-lib-rs
