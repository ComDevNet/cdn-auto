//! The Rust port of `scripts/data/process/processors/log_parse.py`.

#![forbid(unsafe_code)]

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Port of `parse_access_log_lines` (`scripts/data/process/processors/log_parse.py:60`).
pub fn parse_access_log_lines(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    Ok(lines.into_iter().filter_map(|l| parse_line(&l)).collect())
}

fn parse_line(line: &str) -> Option<Vec<serde_json::Value>> {
    let (ip, ts, req, status, size, ua) = match_line(line)?;
    let (device, browser) = user_agent(ua);
    Some(
        [
            ip,
            &access_date(ts)?,
            &module_name(&percent_decode(strip_get(req))),
            status,
            &format_gb(size.parse().ok()?),
            &device,
            &browser,
        ]
        .into_iter()
        .map(|s| serde_json::Value::String(s.to_string()))
        .collect(),
    )
}

fn match_line(line: &str) -> Option<(&str, &str, &str, &str, &str, &str)> {
    let (ip, r) = line.split_once(" - - [")?;
    let (ts, r) = r.split_once("] \"")?;
    let (req, r) = r.split_once("\" ")?;
    let (status, r) = r.split_once(' ')?;
    let (size, r) = r.split_once(" \"")?;
    if [status, size]
        .into_iter()
        .any(|s| s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let (_rf, r) = r.split_once("\" \"")?;
    let ua = r.strip_suffix('"').filter(|u| r.len() == u.len() + 1)?;
    Some((ip, ts, req, status, size, ua))
}

fn strip_get(request: &str) -> &str {
    request
        .strip_prefix("GET ")
        .and_then(|r| r.strip_suffix(" HTTP/1.1"))
        .unwrap_or(request)
}

fn percent_decode(input: &str) -> String {
    let b = input.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(a), Some(c)) = (hex(b[i + 1]), hex(b[i + 2]))
        {
            out.push((a << 4) | c);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn module_name(path: &str) -> String {
    path.split_once("/modules/")
        .and_then(|(_, a)| a.split_once('/'))
        .map(|(n, _)| n)
        .filter(|n| !n.is_empty())
        .unwrap_or("none")
        .into()
}

fn access_date(timestamp: &str) -> Option<String> {
    let mut p = timestamp.split_once(' ')?.0.split(['/', ':']);
    let (d, m, y, _, _, _) = (
        p.next()?,
        p.next()?,
        p.next()?,
        p.next()?,
        p.next()?,
        p.next()?,
    );
    if p.next().is_some() {
        return None;
    }
    let month = MONTHS.iter().position(|x| *x == m)? + 1;
    let day: u32 = d.parse().ok()?;
    let year: i32 = y.parse().ok()?;
    (1..=31)
        .contains(&day)
        .then(|| format!("{year:04}-{month:02}-{day:02}"))
}

fn format_gb(size_bytes: i64) -> String {
    let scaled = size_bytes as f64 / 1_073_741_824.0 * 100_000.0;
    let floored = scaled.floor();
    let frac = scaled - floored;
    let round = if (frac - 0.5).abs() < f64::EPSILON {
        floored + if (floored as i64) % 2 == 0 { 0.0 } else { 1.0 }
    } else if frac > 0.5 {
        floored + 1.0
    } else {
        floored
    } as i64;
    format!(
        "{}.{:05}",
        round / 100_000,
        (round % 100_000).unsigned_abs()
    )
}

fn user_agent(ua: &str) -> (String, String) {
    let browser = if let Some(tok) = ua.split([';', ')']).map(str::trim).find(|p| {
        let l = p.to_ascii_lowercase();
        l.contains("bot") && !l.starts_with("+http")
    }) {
        tok.split('/').next().unwrap_or(tok).into()
    } else if ua.starts_with("curl/") || ua.contains(" curl/") {
        "curl".into()
    } else if ua.contains("Chrome/") && ua.contains("Mobile") {
        ["Chrome", "Mobile"].join(" ")
    } else if ua.contains("Chrome/") {
        "Chrome".into()
    } else if ua.contains("Firefox/") {
        "Firefox".into()
    } else if ua.contains("Version/") && ua.contains("Safari/") && ua.contains("Mobile/") {
        ["Mobile", "Safari"].join(" ")
    } else if ua.contains("Version/") && ua.contains("Safari/") {
        "Safari".into()
    } else {
        ua.split('/')
            .next()
            .filter(|s| !s.is_empty() && !s.contains(' '))
            .unwrap_or("unknown")
            .into()
    };

    let os = if ua.contains("Android") {
        "Android".into()
    } else if ua.contains("iPhone") || ua.contains("iPad") {
        "iOS".into()
    } else if ua.contains("Windows") {
        "Windows".into()
    } else if ua.contains("Macintosh") || ua.contains("Mac OS") {
        ["Mac", "OS", "X"].join(" ")
    } else if ua.contains("Ubuntu") {
        "Ubuntu".into()
    } else if ua.contains("Linux") {
        "Linux".into()
    } else {
        "Other".into()
    };
    (os, browser)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_noise() {
        let empty: Vec<Vec<serde_json::Value>> = Vec::new();
        assert_eq!(parse_access_log_lines(vec![]).unwrap(), empty);
        assert_eq!(parse_access_log_lines(vec!["a".into()]).unwrap(), empty);
    }

    #[test]
    fn parses_row() {
        let line = concat!(
            r#"1.2.3.4 - - [15/Sep/2026:12:34:56 +0000] "#,
            r#""GET /modules/history%20of%20ghana/index.html HTTP/1.1" "#,
            r#"200 1073741824 "-" "#,
            r#""Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 "#,
            r#"(KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36""#,
        );
        let row = &parse_access_log_lines(vec![line.into()]).unwrap()[0];
        assert_eq!(row[2], serde_json::json!("history of ghana"));
        assert_eq!(row[6], serde_json::json!("Chrome"));
    }
}
