#!/usr/bin/env python3
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "data/process/lib"))
from dhub_parse import parse_dhub_lines

lines = Path("00_DATA/bench_dhub/access.log").read_text(encoding="utf-8").splitlines()
print(len(parse_dhub_lines(lines)))
