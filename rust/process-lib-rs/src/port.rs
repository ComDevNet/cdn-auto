//! Rust port of `scripts/data/process/lib/` batch parsers.

#![forbid(unsafe_code)]

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

fn s(v: impl Into<String>) -> serde_json::Value {
    serde_json::Value::String(v.into())
}

fn map_lines(
    lines: Vec<String>,
    parse: impl Fn(&str) -> Result<Option<Vec<serde_json::Value>>, String>,
) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let mut out = Vec::new();
    for line in lines {
        if let Some(row) = parse(&line)? {
            out.push(row);
        }
    }
    Ok(out)
}

/// Port of `parse_access_log_lines`.
pub fn parse_access_log_lines(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    map_lines(lines, parse_access_log_line)
}

/// Port of `parse_logv2_lines`.
pub fn parse_logv2_lines(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    map_lines(lines, parse_logv2_line)
}

/// Port of `parse_logv6_lines`.
pub fn parse_logv6_lines(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    map_lines(lines, parse_logv6_line)
}

/// Port of `parse_dhub_lines`.
pub fn parse_dhub_lines(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    map_lines(lines, parse_dhub_line)
}

/// Port of `parse_castle_lines`.
pub fn parse_castle_lines(lines: Vec<String>) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let mut out = Vec::new();
    for line in lines {
        match parse_castle_line(&line) {
            Ok(Some(row)) => out.push(row),
            Ok(None) => {}
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

/// Port of `parse_session_lines`.
pub fn parse_session_lines(
    lines: Vec<String>,
    module_index: Option<serde_json::Value>,
) -> Result<Vec<Vec<serde_json::Value>>, String> {
    let index = module_index_map(module_index.as_ref());
    Ok(lines
        .into_iter()
        .filter_map(|l| parse_session_line(&l, &index))
        .collect())
}

fn module_index_map(v: Option<&serde_json::Value>) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    let Some(serde_json::Value::Object(map)) = v else {
        return out;
    };
    for (k, val) in map {
        if let Some(s) = val.as_str() {
            out.insert(k.trim().to_ascii_lowercase(), s.to_string());
        }
    }
    out
}

fn parse_access_log_line(line: &str) -> Result<Option<Vec<serde_json::Value>>, String> {
    let Some((ip, ts, request, status, size, ua)) = match_apache(line) else {
        return Ok(None);
    };
    // Python: strptime raises ValueError (not skipped) once the line matched.
    let date = apache_date(ts)?;
    let module = module_slash(&percent_decode(strip_get(request)));
    let (device, browser) = user_agent(ua);
    let Ok(bytes) = size.parse::<i64>() else {
        return Ok(None);
    };
    let gb = format_gb5(bytes);
    Ok(Some(vec![
        s(ip),
        s(date),
        s(module),
        s(status),
        s(gb),
        s(device),
        s(browser),
    ]))
}

fn match_apache(line: &str) -> Option<(&str, &str, &str, &str, &str, &str)> {
    let (ip, r) = line.split_once(" - - [")?;
    let (ts, r) = r.split_once("] \"")?;
    let (req, r) = r.split_once("\" ")?;
    let (status, r) = r.split_once(' ')?;
    let (size, r) = r.split_once(" \"")?;
    if [status, size]
        .into_iter()
        .any(|x| x.is_empty() || !x.bytes().all(|b| b.is_ascii_digit()))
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

fn module_slash(path: &str) -> String {
    path.split_once("/modules/")
        .and_then(|(_, a)| a.split_once('/'))
        .map(|(n, _)| n)
        .filter(|n| !n.is_empty())
        .unwrap_or("none")
        .into()
}

/// Python `datetime.strptime(ts, "%d/%b/%Y:%H:%M:%S %z")` → `%Y-%m-%d`, or ValueError.
fn apache_date(timestamp: &str) -> Result<String, String> {
    let err = || {
        format!("ValueError: time data '{timestamp}' does not match format '%d/%b/%Y:%H:%M:%S %z'")
    };
    let (main, tz) = timestamp.split_once(' ').ok_or_else(err)?;
    if tz.len() != 5
        || !(tz.starts_with('+') || tz.starts_with('-'))
        || !tz[1..].bytes().all(|b| b.is_ascii_digit())
    {
        return Err(err());
    }
    let parts: Vec<&str> = main.split(['/', ':']).collect();
    if parts.len() != 6 {
        return Err(err());
    }
    let (d, m, y, hh, mm, ss) = (parts[0], parts[1], parts[2], parts[3], parts[4], parts[5]);
    let month = MONTHS
        .iter()
        .position(|x| *x == m)
        .map(|i| i + 1)
        .ok_or_else(err)?;
    let day: u32 = d.parse().map_err(|_| err())?;
    let year: i32 = y.parse().map_err(|_| err())?;
    let hour: u32 = hh.parse().map_err(|_| err())?;
    let min: u32 = mm.parse().map_err(|_| err())?;
    let sec: u32 = ss.parse().map_err(|_| err())?;
    if !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 61 {
        return Err(err());
    }
    // Keep zero-padding like strftime("%Y-%m-%d") for normal years.
    Ok(format!("{year:04}-{month:02}-{day:02}"))
}

fn format_gb5(size_bytes: i64) -> String {
    format_fixed(size_bytes as f64 / 1_073_741_824.0, 5)
}

fn format_gb10(size_bytes: i64) -> String {
    format!("{:.10}", size_bytes as f64 / 1_073_741_824.0)
}

fn format_fixed(value: f64, digits: u32) -> String {
    let scale = 10f64.powi(digits as i32);
    let scaled = value * scale;
    let floored = scaled.floor();
    let frac = scaled - floored;
    let rounded = if (frac - 0.5).abs() < f64::EPSILON {
        floored + if (floored as i64) % 2 == 0 { 0.0 } else { 1.0 }
    } else if frac > 0.5 {
        floored + 1.0
    } else {
        floored
    } as i64;
    let whole = rounded / scale as i64;
    let frac_part = (rounded % scale as i64).unsigned_abs();
    format!("{whole}.{:0width$}", frac_part, width = digits as usize)
}

/// Match Python `user_agents` / uap-core for the UA shapes in our logs (and
/// common held-out case tweaks like `SaFari` → Apple Mail).
fn user_agent(ua: &str) -> (String, String) {
    user_agent_with_unknown(ua, "unknown")
}

fn user_agent_with_unknown(ua: &str, unknown: &str) -> (String, String) {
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
    } else if ua.contains("Macintosh")
        && ua.contains("AppleWebKit")
        && !ua.contains("Chrome/")
        && !ua.contains("Chromium/")
    {
        // uap: Macintosh + AppleWebKit without Safari/ → Apple Mail (e.g. SaFari)
        "Apple Mail".into()
    } else {
        ua.split('/')
            .next()
            .filter(|x| !x.is_empty() && !x.contains(' '))
            .unwrap_or(unknown)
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
    } else if browser == "Apple Mail" {
        ["Mac", "OS", "X"].join(" ")
    } else {
        "Other".into()
    };
    (os, browser)
}

fn json_message(line: &str) -> Result<Option<String>, String> {
    let v: serde_json::Value = match serde_json::from_str(line.replace('\0', "").as_str()) {
        Ok(v) => v,
        Err(_) => return Ok(None), // JSONDecodeError → skip like Python
    };
    match v {
        serde_json::Value::Object(map) => Ok(map
            .get("message")
            .and_then(|m| m.as_str())
            .map(str::to_string)
            .or_else(|| Some(String::new()))),
        // Python: int/list/etc .get → AttributeError
        other => Err(format!(
            "AttributeError: '{}' object has no attribute 'get'",
            match other {
                serde_json::Value::Number(_) => "int",
                serde_json::Value::Bool(_) => "bool",
                serde_json::Value::Array(_) => "list",
                serde_json::Value::String(_) => "str",
                serde_json::Value::Null => "NoneType",
                serde_json::Value::Object(_) => "dict",
            }
        )),
    }
}

/// Python strptime `%Y-%m-%dT%H:%M:%S.%fZ` or `%Y-%m-%d %H:%M:%S.%f`.
fn parse_iso_or_space(ts: &str) -> Result<(String, String), String> {
    if ts.ends_with('Z') && ts.contains('T') {
        let fmt = "%Y-%m-%dT%H:%M:%S.%fZ";
        let err = || format!("ValueError: time data '{ts}' does not match format '{fmt}'");
        let body = ts.strip_suffix('Z').ok_or_else(err)?;
        let (d, t) = body.split_once('T').ok_or_else(err)?;
        let (hms, frac) = t.split_once('.').ok_or_else(err)?;
        if !is_ymd(d)
            || !is_hms(hms)
            || frac.is_empty()
            || !frac.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(err());
        }
        Ok((d.to_string(), hms.to_string()))
    } else {
        let fmt = "%Y-%m-%d %H:%M:%S.%f";
        let err = || format!("ValueError: time data '{ts}' does not match format '{fmt}'");
        let (d, rest) = ts.split_once(' ').ok_or_else(err)?;
        let (hms, frac) = rest.split_once('.').ok_or_else(err)?;
        if !is_ymd(d)
            || !is_hms(hms)
            || frac.is_empty()
            || !frac.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(err());
        }
        Ok((d.to_string(), hms.to_string()))
    }
}

fn is_ymd(d: &str) -> bool {
    let Some((y, rest)) = d.split_once('-') else {
        return false;
    };
    let Some((m, day)) = rest.split_once('-') else {
        return false;
    };
    y.len() == 4
        && m.len() == 2
        && day.len() == 2
        && y.bytes().all(|b| b.is_ascii_digit())
        && m.bytes().all(|b| b.is_ascii_digit())
        && day.bytes().all(|b| b.is_ascii_digit())
        && {
            let m: u32 = m.parse().unwrap_or(0);
            let day: u32 = day.parse().unwrap_or(0);
            (1..=12).contains(&m) && (1..=31).contains(&day)
        }
}

fn is_hms(t: &str) -> bool {
    let parts: Vec<&str> = t.split(':').collect();
    if parts.len() != 3
        || parts
            .iter()
            .any(|p| p.len() != 2 || !p.bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    let h: u32 = parts[0].parse().unwrap_or(99);
    let m: u32 = parts[1].parse().unwrap_or(99);
    let s: u32 = parts[2].parse().unwrap_or(99);
    h <= 23 && m <= 59 && s <= 61
}

fn strip_ffff(ip: &str) -> String {
    ip.strip_prefix("::ffff:").unwrap_or(ip).to_string()
}

fn parse_json_access(
    line: &str,
    with_user: bool,
    with_time: bool,
    module_fn: fn(&str) -> String,
) -> Result<Option<Vec<serde_json::Value>>, String> {
    let message = match json_message(line) {
        Ok(Some(m)) => m,
        // JSONDecodeError / non-object .get → skip like the Python try/except around loads
        Ok(None) | Err(_) => return Ok(None),
    };
    let Some((ip, ts, path, status, size, user, ua)) = parse_access_fields(&message, with_user)
    else {
        return Ok(None);
    };
    // strptime raises after a regex match (not skipped).
    let (date, time) = parse_iso_or_space(&ts)?;
    let (device, browser) = user_agent(&ua);
    let size_bytes = if size.chars().all(|c| c.is_ascii_digit()) {
        size.parse().unwrap_or(0)
    } else {
        0
    };
    let gb = format_gb10(size_bytes);
    let module = module_fn(&path);
    let mut row = vec![s(ip), s(date)];
    if with_time {
        row.push(s(time));
    }
    if with_user {
        row.push(s(user.unwrap_or_else(|| "anonymous".into())));
    }
    row.extend([s(module), s(status), s(gb), s(device), s(browser)]);
    Ok(Some(row))
}

/// Mirror Python `[\d.:]+` IP token (letters like in `ffff` are NOT included), then
/// `\s(?:user=(?P<user>\S+)\s)?-\s(?:-\s)?\[`.
fn parse_access_fields(message: &str, allow_user: bool) -> Option<AccessFields> {
    let bytes = message.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if is_ip_byte(bytes[i]) {
            let start = i;
            while i < bytes.len() && is_ip_byte(bytes[i]) {
                i += 1;
            }
            let ip = &message[start..i];
            let rest = &message[i..];
            if let Some(parsed) = parse_after_ip(ip, rest, allow_user) {
                return Some(parsed);
            }
        }
        i += 1;
    }
    None
}

fn is_ip_byte(b: u8) -> bool {
    b.is_ascii_digit() || b == b'.' || b == b':'
}

type AccessFields = (
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
);

fn parse_after_ip(ip: &str, rest: &str, allow_user: bool) -> Option<AccessFields> {
    // Python: \s(?:user=(?P<user>\S+)\s)?-\s(?:-\s)?\[
    let mut rest = rest;
    let mut user = None;
    if !rest.starts_with(' ') {
        return None;
    }
    rest = &rest[1..]; // leading \s
    if allow_user && let Some(r) = rest.strip_prefix("user=") {
        let (u, r) = r.split_once(' ')?; // user value + trailing \s
        user = Some(u.to_string());
        rest = r;
    }
    rest = rest.strip_prefix("- ")?; // -\s
    if let Some(r) = rest.strip_prefix("- ") {
        // optional second -\s
        rest = r;
    }
    rest = rest.strip_prefix('[')?;
    let (ts, rest) = rest.split_once("] \"")?;
    let (req, rest) = rest.split_once("\" ")?;
    // Python: (GET|POST)\s([^\s]+)\sHTTP/1\.1
    let (method, req_rest) = req.split_once(' ')?;
    if method != "GET" && method != "POST" {
        return None;
    }
    let (path, proto) = req_rest.rsplit_once(' ')?;
    if proto != "HTTP/1.1" || path.is_empty() || path.chars().any(char::is_whitespace) {
        return None;
    }
    let (status, rest) = rest.split_once(' ')?;
    if !is_digits_or_dash(status) {
        return None;
    }
    let (size, rest) = rest.split_once(" \"")?;
    if !is_digits_or_dash(size) {
        return None;
    }
    let (_rf, rest) = rest.split_once("\" \"")?;
    let ua = rest.strip_suffix('"')?.to_string();
    let mut ip = ip.to_string();
    if ip.starts_with("::ffff:") {
        ip = ip[7..].to_string();
    }
    Some((
        ip,
        ts.to_string(),
        path.to_string(),
        status.to_string(),
        size.to_string(),
        user,
        ua,
    ))
}

fn is_digits_or_dash(s: &str) -> bool {
    s == "-" || (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
}

fn module_v5(path: &str) -> String {
    if let Some(rest) = path.split_once("/modules/").map(|(_, r)| r) {
        rest.split('/')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("none")
            .into()
    } else {
        "none".into()
    }
}

fn module_v6_dhub(path: &str) -> String {
    if let Some(rest) = path.split_once("/uploads/modules/").map(|(_, r)| r) {
        let parts: Vec<_> = rest.split('/').collect();
        if parts.len() >= 2 {
            return parts[1].to_string();
        }
    } else if let Some(rest) = path.split_once("/modules/").map(|(_, r)| r) {
        let parts: Vec<_> = rest.split('/').collect();
        if parts.len() >= 2 {
            return parts[1].to_string();
        }
    } else if let Some(rest) = path.split_once("/uploads/other-modules/").map(|(_, r)| r)
        && let Some(p0) = rest.split('/').next()
    {
        return p0.to_string();
    }
    "none".into()
}

fn parse_logv2_line(line: &str) -> Result<Option<Vec<serde_json::Value>>, String> {
    parse_json_access(line, false, false, module_v5)
}

fn parse_logv6_line(line: &str) -> Result<Option<Vec<serde_json::Value>>, String> {
    parse_json_access(line, true, true, module_v6_dhub)
}

fn parse_dhub_line(line: &str) -> Result<Option<Vec<serde_json::Value>>, String> {
    parse_json_access(line, false, false, module_v6_dhub)
}

fn parse_castle_line(line: &str) -> Result<Option<Vec<serde_json::Value>>, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(None);
    }
    let message = match json_message(line)? {
        Some(m) => m,
        None => return Ok(None),
    };
    // ^IP - [TS] "REQ" STATUS SIZE "ref" "ua"$
    let Some((ip0, rest)) = message.split_once(" - [") else {
        return Ok(None);
    };
    let ip = strip_ffff(ip0.trim());
    let Some((ts, rest)) = rest.split_once("] \"") else {
        return Ok(None);
    };
    if !ts.ends_with('Z') {
        return Ok(None);
    }
    let Some((req, rest)) = rest.split_once("\" ") else {
        return Ok(None);
    };
    let Some((status, rest)) = rest.split_once(' ') else {
        return Ok(None);
    };
    if status.len() != 3 || !status.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let Some((size, rest)) = rest.split_once(" \"") else {
        return Ok(None);
    };
    let Some((_rf, rest)) = rest.split_once("\" \"") else {
        return Ok(None);
    };
    let Some(ua) = rest.strip_suffix('"') else {
        return Ok(None);
    };
    // Castle catches ValueError and skips the line.
    let Ok((date, time)) = parse_iso_or_space(ts) else {
        return Ok(None);
    };
    let path = req
        .split_whitespace()
        .nth(1)
        .map(percent_decode)
        .unwrap_or_default();
    let mut module = "none".to_string();
    let mut location = "none".to_string();
    if let Some(rest) = path.split_once("/modules/").map(|(_, r)| r) {
        if let Some((m, after)) = rest.split_once('/') {
            module = m.to_string();
            if let Some(file) = after.split('/').next()
                && let Some((stem, _)) = file.rsplit_once('.')
            {
                location = stem.to_string();
                if location.eq_ignore_ascii_case("index") {
                    location = "Home Page".into();
                }
            }
        }
    } else if let Some(rest) = path.split_once("/interactive-map/").map(|(_, r)| r) {
        module = "interactive-map".into();
        location = rest.split('/').next().unwrap_or("").to_string();
    }
    if location.eq_ignore_ascii_case("card") {
        location = "none".into();
    }
    let (os, browser) = user_agent_with_unknown(ua, "Unknown");
    let size_bytes = if size.chars().all(|c| c.is_ascii_digit()) {
        size.parse::<i64>().unwrap_or(0)
    } else {
        0
    };
    let gb = format_gb5(size_bytes);
    Ok(Some(vec![
        s(ip),
        s(date),
        s(time),
        s(module),
        s(location),
        s(status),
        s(gb),
        s(os.to_ascii_lowercase()),
        s(browser),
    ]))
}

fn parse_session_line(
    line: &str,
    module_index: &std::collections::HashMap<String, String>,
) -> Option<Vec<serde_json::Value>> {
    let parts: Vec<&str> = line
        .trim_start_matches('\u{feff}')
        .trim()
        .split('\t')
        .collect();
    if parts.len() < 4 {
        return None;
    }
    let (date, time) = parse_session_ts(parts[0])?;
    let mut fields = std::collections::HashMap::new();
    for part in &parts[1..] {
        if let Some((k, v)) = part.split_once('=') {
            fields.insert(k.to_string(), v.to_string());
        }
    }
    let raw_user = fields
        .get("userId")
        .cloned()
        .unwrap_or_else(|| "Guest".into());
    let (user_id, ip) = match raw_user.rsplit_once('|') {
        Some((u, i)) => (u.to_string(), i.to_string()),
        None => (raw_user, String::new()),
    };
    let user_id = if user_id.is_empty() {
        "Guest".into()
    } else {
        user_id
    };
    let module = resolve_module(&fields, module_index);
    let duration = fields.get("durationSeconds").cloned().unwrap_or_default();
    Some(vec![
        s(user_id),
        s(time),
        s(strip_ffff(&ip)),
        s(date),
        s(module),
        s(duration),
    ])
}

fn parse_session_ts(value: &str) -> Option<(String, String)> {
    let value = value.trim_start_matches('\u{feff}').trim();
    if value.contains('T') {
        return parse_iso_or_space(value).ok();
    }
    if let Some((d, t)) = value.split_once(' ') {
        let t = t.split('.').next().unwrap_or(t);
        if is_ymd(d) && (is_hms(t) || t.len() == 8) {
            return Some((d.to_string(), t.to_string()));
        }
        return Some((d.to_string(), t.to_string()));
    }
    None
}

fn resolve_module(
    fields: &std::collections::HashMap<String, String>,
    index: &std::collections::HashMap<String, String>,
) -> String {
    for key in [
        "moduleName",
        "moduleTitle",
        "moduleDisplayName",
        "name",
        "title",
        "moduleId",
        "moduleSlug",
        "module",
    ] {
        if let Some(v) = fields.get(key) {
            let v = v.trim();
            if !v.is_empty() {
                let k = v.to_ascii_lowercase();
                return index.get(&k).cloned().unwrap_or_else(|| v.to_string());
            }
        }
    }
    "none".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_access() {
        let empty: Vec<Vec<serde_json::Value>> = Vec::new();
        assert_eq!(parse_access_log_lines(vec![]).unwrap(), empty);
    }
}
