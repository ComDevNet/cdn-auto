#!/usr/bin/env python3
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "data/process/lib"))
from modulegaze_parse import parse_session_lines

lines = Path("00_DATA/bench_modulegaze/sessions.log").read_text(encoding="utf-8").splitlines()
print(len(parse_session_lines(lines, {"math101": "Math 101"})))
