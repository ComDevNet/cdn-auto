#!/usr/bin/env python3
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "data/process/lib"))
from logv2_parse import parse_logv2_lines

lines = Path("00_DATA/bench_logv2/access.log").read_text(encoding="utf-8").splitlines()
print(len(parse_logv2_lines(lines)))
