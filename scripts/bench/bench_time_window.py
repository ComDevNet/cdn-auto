#!/usr/bin/env python3
import sys
from datetime import datetime
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "data/automation"))
from time_window import build_filename, compute_window

now = datetime(2026, 9, 15, 12, 34, 56)
for st in ("hourly", "daily", "weekly", "monthly", "yearly", "near_realtime", "custom"):
    for _ in range(5000):
        w = compute_window(st, now=now, run_interval_seconds=900)
        build_filename(
            "site", st, "access_logs", now=now, window=w, run_interval_seconds=900
        )
print("ok")
