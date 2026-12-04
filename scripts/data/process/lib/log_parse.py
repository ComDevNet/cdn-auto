"""Pure helpers for Apache (v4) access-log line parsing — hot path for log.py."""

from __future__ import annotations

import re
from datetime import datetime
from urllib.parse import unquote

from user_agents import parse

_LINE_RE = re.compile(
    r'^(.*?) - - \[(.*?)\] "(.*?)" (\d+) (\d+) "(.*?)" "(.*?)"$'
)
_GET_PATH_RE = re.compile(r"^GET (.*) HTTP/1.1$")
_MODULE_RE = re.compile(r"/modules/([^/]+)/")


def parse_access_log_line(line: str) -> list | None:
    """Parse one Apache combined log line into the CSV row fields, or None if unmatched."""
    match = _LINE_RE.match(line)
    if not match:
        return None

    (
        ip_address,
        timestamp,
        request,
        status_code,
        response_size_bytes,
        _,
        user_agent_string,
    ) = match.groups()

    timestamp = datetime.strptime(timestamp, "%d/%b/%Y:%H:%M:%S %z").strftime(
        "%Y-%m-%d"
    )

    path_to_modules = _GET_PATH_RE.sub(r"\1", request)
    decoded_path = unquote(path_to_modules)
    module_name_match = _MODULE_RE.search(decoded_path)
    module_name = module_name_match.group(1) if module_name_match else "none"

    user_agent = parse(user_agent_string)
    device_type = user_agent.os.family
    browser_name = user_agent.browser.family if user_agent.browser.family else "unknown"

    response_size_gb = format(int(response_size_bytes) / 1073741824, ".5f")

    return [
        ip_address,
        timestamp,
        module_name,
        status_code,
        response_size_gb,
        device_type,
        browser_name,
    ]


def parse_access_log_lines(lines: list[str]) -> list[list]:
    """Parse many log lines; skips lines that do not match."""
    log_data: list[list] = []
    for line in lines:
        row = parse_access_log_line(line)
        if row is not None:
            log_data.append(row)
    return log_data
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
    globals().update({name: getattr(native, name) for name in ["parse_access_log_lines"]})


_rust_anything_process_lib_rs()
del _rust_anything_process_lib_rs
# <<< rust-anything: process-lib-rs
