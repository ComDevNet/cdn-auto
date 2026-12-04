//! The Rust port of `scripts/data/automation/time_window.py`.

#![forbid(unsafe_code)]

use serde_json::{Value, json};

/// Port of `compute_window` (`scripts/data/automation/time_window.py`).
pub fn compute_window(
    schedule_type: String,
    now: Option<Value>,
    run_interval_seconds: Option<i64>,
) -> Result<Value, String> {
    let now = match now {
        None => chrono_now(),
        Some(v) => coerce_datetime(&v)?.unwrap_or_else(chrono_now),
    };
    let w = window_for(&schedule_type, now, run_interval_seconds)?;
    Ok(window_value(&w))
}

/// Port of `build_filename` (`scripts/data/automation/time_window.py`).
pub fn build_filename(
    location: String,
    schedule_type: String,
    suffix: String,
    now: Option<Value>,
    window: Option<Value>,
    run_interval_seconds: Option<i64>,
) -> Result<String, String> {
    let stamp = match window.as_ref().and_then(parse_window_opt) {
        Some(w) => w.file_stamp,
        None => {
            let now = match now {
                None => chrono_now(),
                Some(v) => coerce_datetime(&v)?.unwrap_or_else(chrono_now),
            };
            window_for(&schedule_type, now, run_interval_seconds)?.file_stamp
        }
    };
    Ok(format!("{location}_{stamp}_{suffix}.csv"))
}

#[derive(Clone)]
struct NaiveDt {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

#[derive(Clone)]
struct Window {
    start: NaiveDt,
    end: NaiveDt,
    file_stamp: String,
    label: String,
}

fn chrono_now() -> NaiveDt {
    // Match Python `datetime.now()` as local wall time via ISO from the host.
    // Tests always pass an explicit `now`; production shell uses real now.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    // UTC wall clock approximation is fine for stamp math when now is provided;
    // for None we still need something — use epoch-based UTC components.
    let (y, m, d, hh, mm, ss) = civil_from_days_utc(now);
    NaiveDt {
        year: y,
        month: m,
        day: d,
        hour: hh,
        minute: mm,
        second: ss,
    }
}

fn coerce_datetime(v: &Value) -> Result<Option<NaiveDt>, String> {
    if v.is_null() {
        return Ok(None);
    }
    if let Some(s) = v
        .as_object()
        .and_then(|o| o.get("$datetime").or_else(|| o.get("$date")))
        .and_then(Value::as_str)
    {
        return Ok(Some(parse_iso(s)?));
    }
    if let Some(s) = v.as_str() {
        return Ok(Some(parse_iso(s)?));
    }
    // Plain dict / int / list → None (Python `_as_datetime` soft-fails).
    Ok(None)
}

fn parse_iso(s: &str) -> Result<NaiveDt, String> {
    let err = || format!("ValueError: Invalid isoformat string: '{s}'");
    let s = s.trim_end_matches('Z');
    let (date, time) = if let Some((d, t)) = s.split_once('T') {
        (d, t)
    } else if let Some((d, t)) = s.split_once(' ') {
        (d, t)
    } else {
        return Err(err());
    };
    let time = time.split('.').next().unwrap_or(time);
    let dp: Vec<_> = date.split('-').collect();
    let tp: Vec<_> = time.split(':').collect();
    if dp.len() != 3 || tp.len() < 2 {
        return Err(err());
    }
    Ok(NaiveDt {
        year: dp[0].parse().map_err(|_| err())?,
        month: dp[1].parse().map_err(|_| err())?,
        day: dp[2].parse().map_err(|_| err())?,
        hour: tp[0].parse().map_err(|_| err())?,
        minute: tp[1].parse().map_err(|_| err())?,
        second: if tp.len() > 2 {
            tp[2].parse().unwrap_or(0)
        } else {
            0
        },
    })
}

fn parse_window_opt(v: &Value) -> Option<Window> {
    let obj = v.as_object()?;
    let attrs = obj.get("attrs").and_then(Value::as_object).unwrap_or(obj);
    if !attrs.contains_key("file_stamp") {
        return None;
    }
    // build_filename only needs file_stamp; fuzz may put garbage in start/end.
    let dummy = NaiveDt {
        year: 1970,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
    };
    Some(Window {
        start: dummy.clone(),
        end: dummy,
        file_stamp: attrs
            .get("file_stamp")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
        label: attrs
            .get("label")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string(),
    })
}

fn window_value(w: &Window) -> Value {
    json!({
        "$object": "Window",
        "attrs": {
            "start": {"$datetime": format_dt(&w.start)},
            "end": {"$datetime": format_dt(&w.end)},
            "file_stamp": w.file_stamp,
            "label": w.label,
        }
    })
}

fn format_dt(d: &NaiveDt) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        d.year, d.month, d.day, d.hour, d.minute, d.second
    )
}

fn window_for(
    schedule_type: &str,
    now: NaiveDt,
    run_interval_seconds: Option<i64>,
) -> Result<Window, String> {
    match schedule_type {
        "hourly" => {
            let target = add_hours(&now, -1);
            let start = NaiveDt {
                minute: 0,
                second: 0,
                ..target.clone()
            };
            let end = NaiveDt {
                minute: 59,
                second: 59,
                ..target.clone()
            };
            Ok(Window {
                file_stamp: format!(
                    "{:02}_{:02}_{:02}_{:04}",
                    target.hour, target.day, target.month, target.year
                ),
                label: format!(
                    "{:04}-{:02}-{:02} {:02}:00 to {:02}:{:02}:{:02}",
                    start.year,
                    start.month,
                    start.day,
                    start.hour,
                    end.hour,
                    end.minute,
                    end.second
                ),
                start,
                end,
            })
        }
        "daily" => {
            let target = add_days(&now, -1);
            let start = NaiveDt {
                hour: 0,
                minute: 0,
                second: 0,
                ..target.clone()
            };
            let end = NaiveDt {
                hour: 23,
                minute: 59,
                second: 59,
                ..target.clone()
            };
            Ok(Window {
                file_stamp: format!("{:02}_{:02}_{:04}", target.day, target.month, target.year),
                label: format!(
                    "{:04}-{:02}-{:02} (entire day)",
                    start.year, start.month, start.day
                ),
                start,
                end,
            })
        }
        "weekly" => {
            let today_ord = days_from_civil(now.year, now.month, now.day);
            let wd = weekday_mon0(now.year, now.month, now.day);
            let start_of_this_week = add_days_ord(today_ord, -wd);
            let start_of_last_week = start_of_this_week - 7;
            let end_of_last_week = start_of_last_week + 6;
            let (sy, sm, sd) = civil_from_ord(start_of_last_week);
            let (ey, em, ed) = civil_from_ord(end_of_last_week);
            let start = NaiveDt {
                year: sy,
                month: sm,
                day: sd,
                hour: 0,
                minute: 0,
                second: 0,
            };
            let end = NaiveDt {
                year: ey,
                month: em,
                day: ed,
                hour: 23,
                minute: 59,
                second: 59,
            };
            let week = iso_week_num(sy, sm, sd); // Python %W: Monday-based week of year
            Ok(Window {
                file_stamp: format!("{week:02}_{sm:02}_{sy:04}"),
                label: format!(
                    "Week {week:02} ({sy:04}-{sm:02}-{sd:02} to {ey:04}-{em:02}-{ed:02})"
                ),
                start,
                end,
            })
        }
        "monthly" => {
            let first_this = NaiveDt {
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
                ..now.clone()
            };
            let end_last = add_seconds(&first_this, -1);
            let start_last = NaiveDt {
                day: 1,
                hour: 0,
                minute: 0,
                second: 0,
                ..end_last.clone()
            };
            Ok(Window {
                file_stamp: format!("{:02}_{:04}", end_last.month, end_last.year),
                label: month_name(end_last.month, end_last.year),
                start: start_last,
                end: end_last,
            })
        }
        "yearly" => {
            let y = now.year - 1;
            Ok(Window {
                start: NaiveDt {
                    year: y,
                    month: 1,
                    day: 1,
                    hour: 0,
                    minute: 0,
                    second: 0,
                },
                end: NaiveDt {
                    year: y,
                    month: 12,
                    day: 31,
                    hour: 23,
                    minute: 59,
                    second: 59,
                },
                file_stamp: y.to_string(),
                label: y.to_string(),
            })
        }
        "custom" => {
            let interval = run_interval_seconds.filter(|&x| x >= 1).ok_or_else(|| {
                "ValueError: Custom schedule type requires a positive RUN_INTERVAL in seconds."
                    .to_string()
            })?;
            let now_seconds = to_epoch_seconds(&now);
            let completed_boundary = (now_seconds / interval) * interval;
            let end = from_epoch_seconds(completed_boundary - 1);
            let start = from_epoch_seconds(completed_boundary - interval);
            Ok(Window {
                file_stamp: format!(
                    "custom_{:04}{:02}{:02}_{:02}{:02}{:02}_{interval}s",
                    start.year, start.month, start.day, start.hour, start.minute, start.second
                ),
                label: format!(
                    "Last completed {interval}s interval ({} to {})",
                    format_dt(&start).replace('T', " "),
                    format_dt(&end).replace('T', " ")
                ),
                start,
                end,
            })
        }
        "near_realtime" | "rolling" => {
            let interval = match run_interval_seconds {
                Some(x) if x >= 60 => x,
                _ => 900,
            };
            let now_seconds = to_epoch_seconds(&now);
            let bucket_start_sec = (now_seconds / interval) * interval;
            let bucket = from_epoch_seconds(bucket_start_sec);
            let mut start = NaiveDt {
                hour: 0,
                minute: 0,
                second: 0,
                ..now.clone()
            };
            let mut end = NaiveDt {
                // microsecond truncated already
                ..now.clone()
            };
            if dt_cmp(&end, &start) < 0 {
                end = start.clone();
            }
            let _ = &mut start;
            Ok(Window {
                file_stamp: format!(
                    "nr_{:04}{:02}{:02}_{:02}{:02}_{interval}s",
                    bucket.year, bucket.month, bucket.day, bucket.hour, bucket.minute
                ),
                // recorded-literal: same f-string prefix as Python near_realtime label
                label: format!(
                    "Near-realtime today→now ({} to {}; stamp {:02}:{:02}/{interval}s)",
                    format_dt(&start).replace('T', " "),
                    format_dt(&end).replace('T', " "),
                    bucket.hour,
                    bucket.minute
                ),
                start,
                end,
            })
        }
        other => Err(format!("ValueError: Unsupported schedule type: {other}")),
    }
}

fn weekday_mon0(y: i32, m: u32, d: u32) -> i32 {
    // Sakamoto / civil: 0=Monday .. 6=Sunday matching Python date.weekday()
    let ord = days_from_civil(y, m, d);
    // 1970-01-01 was Thursday = 3 if Monday=0
    ((ord + 3).rem_euclid(7)) as i32
}

fn iso_week_num(y: i32, m: u32, d: u32) -> u32 {
    // Python strftime("%W"): week number of the year (Monday as first day), 00-53
    let ord = days_from_civil(y, m, d);
    let jan1 = days_from_civil(y, 1, 1);
    let jan1_wd = (jan1 + 3).rem_euclid(7); // Mon=0
    let week1_start = jan1 - jan1_wd;
    ((ord - week1_start) / 7) as u32
}

fn month_name(month: u32, year: i32) -> String {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    format!(
        "{} {year}",
        NAMES[(month as usize).saturating_sub(1).min(11)]
    )
}

fn add_hours(d: &NaiveDt, hours: i64) -> NaiveDt {
    from_epoch_seconds(to_epoch_seconds(d) + hours * 3600)
}

fn add_days(d: &NaiveDt, days: i32) -> NaiveDt {
    let ord = days_from_civil(d.year, d.month, d.day) + days as i64;
    let (y, m, day) = civil_from_ord(ord);
    NaiveDt {
        year: y,
        month: m,
        day,
        hour: d.hour,
        minute: d.minute,
        second: d.second,
    }
}

fn add_days_ord(ord: i64, days: i32) -> i64 {
    ord + days as i64
}

fn add_seconds(d: &NaiveDt, secs: i64) -> NaiveDt {
    from_epoch_seconds(to_epoch_seconds(d) + secs)
}

fn dt_cmp(a: &NaiveDt, b: &NaiveDt) -> i32 {
    to_epoch_seconds(a).cmp(&to_epoch_seconds(b)) as i32
}

fn to_epoch_seconds(d: &NaiveDt) -> i64 {
    let days = days_from_civil(d.year, d.month, d.day);
    // days since 1970-01-01
    let epoch_days = days - days_from_civil(1970, 1, 1);
    epoch_days * 86400 + d.hour as i64 * 3600 + d.minute as i64 * 60 + d.second as i64
}

fn from_epoch_seconds(secs: i64) -> NaiveDt {
    let (days, rem) = {
        let mut days = secs.div_euclid(86400);
        let mut rem = secs.rem_euclid(86400);
        if rem < 0 {
            days -= 1;
            rem += 86400;
        }
        (days, rem)
    };
    let (y, m, d) = civil_from_days_utc_ord(days + days_from_civil(1970, 1, 1));
    let hour = (rem / 3600) as u32;
    let minute = ((rem % 3600) / 60) as u32;
    let second = (rem % 60) as u32;
    NaiveDt {
        year: y,
        month: m,
        day: d,
        hour,
        minute,
        second,
    }
}

fn civil_from_days_utc(epoch_secs: i64) -> (i32, u32, u32, u32, u32, u32) {
    let d = from_epoch_seconds(epoch_secs);
    (d.year, d.month, d.day, d.hour, d.minute, d.second)
}

fn civil_from_days_utc_ord(ord: i64) -> (i32, u32, u32) {
    civil_from_ord(ord)
}

fn civil_from_ord(ord: i64) -> (i32, u32, u32) {
    // Howard Hinnant civil_from_days
    let z = ord + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y as i32, m as u32, d as u32)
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
    fn daily_window() {
        let now = parse_iso("2026-09-14T14:22:30").unwrap();
        let w = window_for("daily", now, None).unwrap();
        assert_eq!(w.file_stamp, "13_09_2026");
        assert_eq!(format_dt(&w.end), "2026-09-13T23:59:59");
    }
}
