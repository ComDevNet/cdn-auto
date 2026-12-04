//! The Rust port of `scripts/data/automation/csv_filter_core.py`.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

/// Port of `column_index`.
pub fn column_index(
    header: Vec<String>,
    column_name: String,
    fallback: Option<Value>,
) -> Result<Value, String> {
    let needle = column_name.trim().to_ascii_lowercase();
    let normalized: Vec<String> = header
        .iter()
        .map(|v| v.trim().to_ascii_lowercase())
        .collect();
    match normalized.iter().position(|v| v == &needle) {
        Some(i) => Ok(json!(i as i64)),
        None => Ok(fallback.unwrap_or(Value::Null)),
    }
}

/// Port of `row_datetime` — returns `{"$datetime": ...}` or null.
pub fn row_datetime(
    row: Vec<String>,
    date_index: i64,
    time_index: Option<i64>,
) -> Result<Option<Value>, String> {
    Ok(row_datetime_inner(&row, date_index, time_index).map(|s| json!({ "$datetime": s })))
}

/// Port of `filter_rows_in_window`.
pub fn filter_rows_in_window(
    rows: Vec<Vec<String>>,
    header: Vec<String>,
    start: Value,
    end: Value,
) -> Result<Vec<Vec<String>>, String> {
    let start = coerce_datetime(&start)?;
    let end = coerce_datetime(&end)?;
    let (Some(start), Some(end)) = (start, end) else {
        return Err("TypeError: start and end must be datetime values".into());
    };
    let date_index = match column_index(header.clone(), "Access Date".into(), Some(json!(1)))? {
        Value::Number(n) => n.as_i64().unwrap_or(1),
        _ => 1,
    };
    let time_index = match column_index(header, "Access Time".into(), None)? {
        Value::Number(n) => Some(n.as_i64().unwrap_or(0)),
        Value::Null => None,
        _ => None,
    };
    let mut out = Vec::new();
    for row in rows {
        if let Some(dt) = row_datetime_inner(&row, date_index, time_index)
            && let Some(ts) = parse_iso_secs(&dt)
            && start <= ts
            && ts <= end
        {
            out.push(row);
        }
    }
    Ok(out)
}

/// Port of `filter_rows_by_month`.
pub fn filter_rows_by_month(
    rows: Vec<Vec<String>>,
    header: Vec<String>,
    month: i64,
) -> Result<Value, String> {
    let date_index = match column_index(header, "Access Date".into(), Some(json!(1)))? {
        Value::Number(n) => n.as_i64().unwrap_or(1),
        _ => 1,
    };
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut latest_year: Option<i64> = None;
    for row in rows {
        let Some(date_str) = row.get(date_index as usize) else {
            continue;
        };
        let Ok(parts) = parse_ymd(date_str) else {
            continue;
        };
        let (y, m, _) = parts;
        if m as i64 == month {
            out.push(row);
            latest_year = Some(match latest_year {
                Some(prev) if prev >= y => prev,
                _ => y,
            });
        }
    }
    Ok(json!({ "$tuple": [out, latest_year] }))
}

/// Mirror Python `_as_datetime`: strings raise ValueError; markers parse; else None.
fn coerce_datetime(v: &Value) -> Result<Option<i64>, String> {
    if v.is_null() {
        return Ok(None);
    }
    if let Some(s) = v
        .as_object()
        .and_then(|o| o.get("$datetime").or_else(|| o.get("$date")))
        .and_then(Value::as_str)
    {
        return Ok(Some(parse_iso_secs(s).ok_or_else(|| {
            format!("ValueError: Invalid isoformat string: '{s}'")
        })?));
    }
    if let Some(s) = v.as_str() {
        return Ok(Some(parse_iso_secs(s).ok_or_else(|| {
            format!("ValueError: Invalid isoformat string: '{s}'")
        })?));
    }
    Ok(None)
}

fn py_index(row: &[String], index: i64) -> Option<&String> {
    let i = if index < 0 {
        (row.len() as i64) + index
    } else {
        index
    };
    if i < 0 {
        return None;
    }
    row.get(i as usize)
}

fn row_datetime_inner(row: &[String], date_index: i64, time_index: Option<i64>) -> Option<String> {
    let date_str = py_index(row, date_index)?;
    // Python: `len(row) > time_index` is true for negative indexes.
    if let Some(ti) = time_index
        && (row.len() as i64) > ti
        && let Some(t) = py_index(row, ti)
        && !t.is_empty()
    {
        let combined = format!("{date_str} {t}");
        if parse_ymd_hms(&combined).is_ok() {
            return Some(to_iso_datetime(&combined));
        }
    }
    if parse_ymd(date_str).is_ok() {
        return Some(format!("{date_str}T00:00:00")); // recorded-literal: midnight ISO when date-only
    }
    None
}

fn to_iso_datetime(s: &str) -> String {
    // "YYYY-MM-DD HH:MM:SS" → "YYYY-MM-DDTHH:MM:SS"
    if let Some((d, t)) = s.split_once(' ') {
        format!("{d}T{t}")
    } else {
        s.to_string()
    }
}

fn parse_iso_secs(s: &str) -> Option<i64> {
    let s = s.trim_end_matches('Z');
    let (date, time) = if let Some((d, t)) = s.split_once('T') {
        (d, t.split('.').next().unwrap_or(t))
    } else if let Some((d, t)) = s.split_once(' ') {
        (d, t.split('.').next().unwrap_or(t))
    } else {
        (s, "00:00:00")
    };
    let (y, m, d) = parse_ymd(date).ok()?;
    let tp: Vec<_> = time.split(':').collect();
    if tp.len() < 2 {
        return None;
    }
    let hh: i64 = tp[0].parse().ok()?;
    let mm: i64 = tp[1].parse().ok()?;
    let ss: i64 = if tp.len() > 2 {
        tp[2].parse().unwrap_or(0)
    } else {
        0
    };
    Some(ymd_hms_to_epoch(y, m, d, hh, mm, ss))
}

fn parse_ymd(s: &str) -> Result<(i64, u32, u32), ()> {
    let p: Vec<_> = s.split('-').collect();
    if p.len() != 3 {
        return Err(());
    }
    Ok((
        p[0].parse().map_err(|_| ())?,
        p[1].parse().map_err(|_| ())?,
        p[2].parse().map_err(|_| ())?,
    ))
}

fn parse_ymd_hms(s: &str) -> Result<(), ()> {
    let (d, t) = s.split_once(' ').ok_or(())?;
    let _ = parse_ymd(d)?;
    let tp: Vec<_> = t.split(':').collect();
    if tp.len() != 3 {
        return Err(());
    }
    let _: u32 = tp[0].parse().map_err(|_| ())?;
    let _: u32 = tp[1].parse().map_err(|_| ())?;
    let _: u32 = tp[2].parse().map_err(|_| ())?;
    Ok(())
}

fn ymd_hms_to_epoch(y: i64, m: u32, d: u32, hh: i64, mm: i64, ss: i64) -> i64 {
    let days = days_from_civil(y as i32, m, d) - days_from_civil(1970, 1, 1);
    days * 86400 + hh * 3600 + mm * 60 + ss
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64;
    let m = m as i64;
    let d = d as i64;
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_index_hit() {
        let v = column_index(
            vec!["IP".into(), "Access Date".into()],
            "access date".into(),
            None,
        )
        .unwrap();
        assert_eq!(v, json!(1));
    }
}
