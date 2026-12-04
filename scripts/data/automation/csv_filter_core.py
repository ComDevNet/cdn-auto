"""Pure CSV row filtering helpers used by filter_time_based / filter_day / process_csv."""

from __future__ import annotations

from datetime import datetime


def _as_datetime(value) -> datetime | None:
    """Accept datetime, ISO strings, or rust-anything `$datetime` / `$date` markers."""
    if value is None:
        return None
    if isinstance(value, datetime):
        return value
    if isinstance(value, dict):
        for key in ("$datetime", "$date"):
            if key in value:
                raw = value[key]
                if isinstance(raw, str):
                    return datetime.fromisoformat(raw.replace("Z", ""))
        return None
    if isinstance(value, str):
        return datetime.fromisoformat(value.replace("Z", ""))
    return None


def column_index(header: list[str], column_name: str, fallback=None):
    normalized = [value.strip().lower() for value in header]
    try:
        return normalized.index(column_name.strip().lower())
    except ValueError:
        return fallback


def row_datetime(row: list[str], date_index: int, time_index: int | None) -> datetime | None:
    try:
        row_date_str = row[date_index]
        if time_index is not None and len(row) > time_index and row[time_index]:
            try:
                return datetime.strptime(
                    f"{row_date_str} {row[time_index]}", "%Y-%m-%d %H:%M:%S"
                )
            except (ValueError, IndexError):
                return datetime.strptime(row_date_str, "%Y-%m-%d")
        return datetime.strptime(row_date_str, "%Y-%m-%d")
    except (ValueError, IndexError):
        return None


def filter_rows_in_window(
    rows: list[list[str]],
    header: list[str],
    start: datetime,
    end: datetime,
) -> list[list[str]]:
    start = _as_datetime(start)
    end = _as_datetime(end)
    if start is None or end is None:
        raise TypeError("start and end must be datetime values")
    date_index = column_index(header, "Access Date", 1)
    time_index = column_index(header, "Access Time")
    out: list[list[str]] = []
    for row in rows:
        dt = row_datetime(row, date_index, time_index)
        if dt is not None and start <= dt <= end:
            out.append(row)
    return out


def filter_rows_by_month(
    rows: list[list[str]],
    header: list[str],
    month: int,
) -> tuple[list[list[str]], int | None]:
    date_index = column_index(header, "Access Date", 1)
    out: list[list[str]] = []
    latest_year: int | None = None
    for row in rows:
        try:
            date_obj = datetime.strptime(row[date_index], "%Y-%m-%d")
        except (ValueError, IndexError):
            continue
        if date_obj.month == month:
            out.append(row)
            if latest_year is None or date_obj.year > latest_year:
                latest_year = date_obj.year
    return out, latest_year
# >>> rust-anything: csv-filter-core-rs is on. `rust-anything disable ../../../rust/csv-filter-core-rs` removes this block.
def _rust_anything_csv_filter_core_rs():
    import importlib, os, sys
    mode = os.environ.get("RUST_ANYTHING_MODE")
    if mode == "old" or os.environ.get("RUST_ANYTHING_UNIT_CSV_FILTER_CORE") == "original":
        return
    at = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../rust/csv-filter-core-rs/python"))
    sys.path.insert(0, at)
    try:
        native = importlib.import_module("csv_filter_core_rs")
    except ImportError:
        if mode == "new":
            raise
        return
    finally:
        sys.path.remove(at)
    globals().update({name: getattr(native, name) for name in ["column_index", "row_datetime", "filter_rows_in_window", "filter_rows_by_month"]})


_rust_anything_csv_filter_core_rs()
del _rust_anything_csv_filter_core_rs
# <<< rust-anything: csv-filter-core-rs
