"""Pure helpers for ModuleGaze session-line parsing (no API / filesystem)."""

from __future__ import annotations

from datetime import datetime

MODULE_ID_KEYS = ("moduleId", "moduleSlug", "module")
MODULE_NAME_KEYS = ("moduleName", "moduleTitle", "moduleDisplayName", "name", "title")


def normalize_lookup_key(value: str) -> str:
    return value.strip().lower()


def parse_timestamp(value: str) -> datetime:
    value = value.lstrip("\ufeff").strip()
    formats = [
        "%Y-%m-%dT%H:%M:%S.%fZ",
        "%Y-%m-%dT%H:%M:%SZ",
        "%Y-%m-%dT%H:%M:%S.%f%z",
        "%Y-%m-%dT%H:%M:%S%z",
        "%Y-%m-%d %H:%M:%S.%f",
        "%Y-%m-%d %H:%M:%S",
    ]
    for fmt in formats:
        try:
            parsed = datetime.strptime(value, fmt)
            return parsed.replace(tzinfo=None)
        except ValueError:
            continue
    raise ValueError(f"Unsupported timestamp: {value}")


def normalize_ip(ip: str) -> str:
    if ip.startswith("::ffff:"):
        return ip[7:]
    return ip


def resolve_module_viewed(fields: dict, module_index: dict) -> str:
    for key in MODULE_NAME_KEYS:
        value = (fields.get(key) or "").strip()
        if value:
            return module_index.get(normalize_lookup_key(value), value)
    for key in MODULE_ID_KEYS:
        value = (fields.get(key) or "").strip()
        if value:
            return module_index.get(normalize_lookup_key(value), value)
    return "none"


def parse_session_line(line: str, module_index: dict | None = None) -> list | None:
    module_index = module_index or {}
    parts = line.lstrip("\ufeff").strip().split("\t")
    if len(parts) < 4:
        return None
    try:
        timestamp = parse_timestamp(parts[0])
    except ValueError:
        return None
    fields = {}
    for part in parts[1:]:
        if "=" in part:
            key, value = part.split("=", 1)
            fields[key] = value
    user_id = fields.get("userId", "Guest")
    ip = ""
    if "|" in user_id:
        user_id, ip = user_id.rsplit("|", 1)
    return [
        user_id or "Guest",
        timestamp.strftime("%H:%M:%S"),
        normalize_ip(ip),
        timestamp.strftime("%Y-%m-%d"),
        resolve_module_viewed(fields, module_index),
        fields.get("durationSeconds", ""),
    ]


def parse_session_lines(lines: list[str], module_index: dict | None = None) -> list[list]:
    module_index = module_index or {}
    out: list[list] = []
    for line in lines:
        row = parse_session_line(line, module_index)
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
    globals().update({name: getattr(native, name) for name in ["parse_session_lines"]})


_rust_anything_process_lib_rs()
del _rust_anything_process_lib_rs
# <<< rust-anything: process-lib-rs
