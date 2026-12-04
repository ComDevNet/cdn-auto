#!/usr/bin/env python3
import csv
import sys
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "data/automation"))
from csv_filter_core import filter_rows_by_month, filter_rows_in_window

path = Path("00_DATA/00_PROCESSED/bench_filter/summary.csv")
with path.open(encoding="utf-8", newline="") as f:
    reader = csv.reader(f)
    header = next(reader)
    rows = list(reader)
start = datetime(2026, 9, 5, 0, 0, 0)
end = datetime(2026, 9, 10, 23, 59, 59)
for _ in range(20):
    a = filter_rows_in_window(rows, header, start, end)
    b, year = filter_rows_by_month(rows, header, 9)
print(len(a), len(b), year)
