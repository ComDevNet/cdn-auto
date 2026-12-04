#!/usr/bin/env python3
"""Self-check for csv_filter_core — also feeds rust-anything --from-tests."""

from datetime import datetime

from csv_filter_core import (
    column_index,
    filter_rows_by_month,
    filter_rows_in_window,
    row_datetime,
)


def main() -> None:
    header = ["IP", "Access Date", "Access Time", "Module"]
    rows = [
        ["1.1.1.1", "2026-09-05", "10:00:00", "a"],
        ["1.1.1.2", "2026-09-08", "12:30:00", "b"],
        ["1.1.1.3", "2026-09-12", "09:00:00", "c"],
        ["1.1.1.4", "2026-10-01", "11:00:00", "d"],
        ["bad", "not-a-date", "x", "e"],
    ]

    assert column_index(header, "Access Date") == 1
    assert column_index(header, "access time") == 2
    assert column_index(header, "missing", 99) == 99
    assert column_index(header, "missing") is None

    assert row_datetime(rows[0], 1, 2) == datetime(2026, 9, 5, 10, 0, 0)
    assert row_datetime(["x", "2026-09-05"], 1, None) == datetime(2026, 9, 5, 0, 0, 0)
    assert row_datetime(["x", "nope"], 1, None) is None

    start = datetime(2026, 9, 5, 0, 0, 0)
    end = datetime(2026, 9, 10, 23, 59, 59)
    filtered = filter_rows_in_window(rows, header, start, end)
    assert len(filtered) == 2
    assert filtered[0][0] == "1.1.1.1"
    assert filtered[1][0] == "1.1.1.2"

    by_month, year = filter_rows_by_month(rows, header, 9)
    assert len(by_month) == 3
    assert year == 2026

    print("PASS: csv_filter_core")


if __name__ == "__main__":
    main()
