#!/usr/bin/env python3
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "data/process/lib"))
from castle_parse import parse_castle_lines

lines = Path("00_DATA/bench_castle/access.log").read_text(encoding="utf-8").splitlines()
print(len(parse_castle_lines(lines)))
