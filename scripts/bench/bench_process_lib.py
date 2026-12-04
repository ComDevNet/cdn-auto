#!/usr/bin/env python3
"""Exercise all process-lib batch parsers for rust-anything record/profile."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "data/process/lib"))

from castle_parse import parse_castle_lines
from dhub_parse import parse_dhub_lines
from log_parse import parse_access_log_lines
from logv2_parse import parse_logv2_lines
from logv6_parse import parse_logv6_lines
from modulegaze_parse import parse_session_lines

root = Path("00_DATA")

lines = (root / "bench_v4/access.log").read_text(encoding="utf-8").splitlines()
print("v4", len(parse_access_log_lines(lines)))

for name, fn in [
    ("v2", lambda: parse_logv2_lines((root / "bench_logv2/access.log").read_text(encoding="utf-8").splitlines())),
    ("v6", lambda: parse_logv6_lines((root / "bench_logv6/access.log").read_text(encoding="utf-8").splitlines())),
    ("dhub", lambda: parse_dhub_lines((root / "bench_dhub/access.log").read_text(encoding="utf-8").splitlines())),
    ("castle", lambda: parse_castle_lines((root / "bench_castle/access.log").read_text(encoding="utf-8").splitlines())),
    (
        "mg",
        lambda: parse_session_lines(
            (root / "bench_modulegaze/sessions.log").read_text(encoding="utf-8").splitlines(),
            {"math101": "Math 101"},
        ),
    ),
]:
    print(name, len(fn()))
