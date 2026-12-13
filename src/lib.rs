mod data;
mod icons;
mod widget;

use data::*;
use icons::icon_svg;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use wox_plugin::{
    export_wox_plugin, Context, CopyParams, HttpFetchOption, HttpFetchResult, InitParams,
    InvokePluginToolHandlerOption, InvokePluginToolHandlerResult, OpenUrlOption, PluginResult,
    Query, QueryResponse, QueryResult, QueryResultRestore, QueryResultTail, ReadCacheOption,
    RestoreQueryResultRequest, ShowToastMsgOption, WoxApi, WoxImage, WoxPlugin, WriteCacheOption,
};

const CACHE_TTL_MS: i64 = 10 * 60 * 1000;
const SETTING_UNIT: &str = "unit";

/// Unit setting shared with the setting-changed callback, which cannot borrow the plugin.
static FAHRENHEIT: AtomicBool = AtomicBool::new(false);

// ---------------------------------------------------------------------------
// Data model
// ---------------------------------------------------------------------------

/// One weather description from wttr.in with all translations it offered.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Point {
    code: String,
    english: String,
    langs: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Current {
    point: Point,
    temp_c: Option<f64>,
    temp_f: Option<f64>,
    feels_c: Option<f64>,
    feels_f: Option<f64>,
    humidity: Option<f64>,
    wind_kmph: Option<f64>,
    wind_miles: Option<f64>,
    wind_dir: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Day {
    point: Point,
    date: String,
    max_c: Option<f64>,
    min_c: Option<f64>,
    max_f: Option<f64>,
    min_f: Option<f64>,
    rain: i64,
    snow: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Report {
    name: String,
    region: String,
    country: String,
    latitude: Option<f64>,
    longitude: Option<f64>,
    current: Current,
    days: Vec<Day>,
    /// The text the user typed; empty for the network location.
    requested: String,
}

#[derive(Debug, Clone, PartialEq)]
enum WeatherError {
    NotFound,
    Unavailable(String),
}

impl WeatherError {
    fn message(&self) -> String {
        match self {
            WeatherError::NotFound => "not_found".to_string(),
            WeatherError::Unavailable(detail) => detail.clone(),
        }
    }
}

/// Translated UI strings with bundled English/Chinese fallbacks.
#[derive(Debug, Clone, Default)]
struct Labels(HashMap<String, String>);

impl Labels {
    fn builtin(zh: bool) -> Self {
        Labels(
            LABELS
                .iter()
                .map(|(k, en, zh_text)| (k.to_string(), if zh { zh_text } else { en }.to_string()))
                .collect(),
        )
    }

    fn get(&self, key: &str) -> &str {
        self.0.get(key).map(String::as_str).unwrap_or("")
    }

    fn locale(&self) -> &str {
        self.get("date_locale")
    }

    fn is_zh(&self) -> bool {
        self.locale().to_lowercase().starts_with("zh")
    }

    /// wttr.in language code matching the active Wox language.
    fn lang(&self) -> &'static str {
        if self.is_zh() {
            "zh-cn"
        } else {
            "en"
        }
    }
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

/// Rounds half up like JavaScript's Math.round.
fn js_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

/// Mirrors encodeURIComponent.
fn encode_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'('
            | b')' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn fill(template: &str, pairs: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (key, value) in pairs {
        out = out.replace(&format!("{{{key}}}"), value);
    }
    out
}

fn join_parts(parts: &[String]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" · ")
}

fn normalize_unit_is_fahrenheit(value: &str) -> bool {
    let text = value.trim().trim_matches('"').to_lowercase();
    text == "fahrenheit" || text == "f"
}

/// Builds the wttr.in JSON endpoint. An empty place uses the caller's network location.
fn build_wttr_url(location: &str, lang: &str) -> String {
    let place = location.trim();
    let route = if place.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", encode_component(place))
    };
    format!("https://wttr.in{route}?format=j1&lang={}", encode_component(lang))
}

fn report_key(location: &str, lang: &str) -> String {
    let key = format!("{lang}\n{}", location.trim().to_lowercase());
    format!("wttr-{:016x}", fnv1a(&key))
}

fn report_request(location: &str, lang: &str) -> HttpFetchOption {
    HttpFetchOption::new(build_wttr_url(location, lang))
        .header("User-Agent", "curl/8.7.1")
        .header("Accept", "application/json")
}

// ---------------------------------------------------------------------------
// JSON parsing
// ---------------------------------------------------------------------------

/// Reads a string, or the first string / `{value}` of an array, trimmed.
fn text_value(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(items)) => match items.first() {
            Some(Value::String(s)) => s.trim().to_string(),
            Some(Value::Object(obj)) => obj
                .get("value")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .unwrap_or_default(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

/// wttr.in encodes numbers as strings; blanks are treated as missing.
fn finite_number(value: Option<&Value>) -> Option<f64> {
    let number = match value? {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    number.is_finite().then_some(number)
}

fn value_to_string(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn point_from(row: Option<&Value>) -> Point {
    let mut langs = HashMap::new();
    if let Some(Value::Object(obj)) = row {
        for (key, value) in obj {
            if let Some(code) = key.strip_prefix("lang_") {
                langs.insert(code.to_lowercase(), text_value(Some(value)));
            }
        }
    }
    Point {
        code: value_to_string(row.and_then(|r| r.get("weatherCode"))).trim().to_string(),
        english: text_value(row.and_then(|r| r.get("weatherDesc"))),
        langs,
    }
}

/// Picks the hourly entry that best represents a day.
fn representative_hour(day: &Value) -> Option<&Value> {
    let hours = day.get("hourly").and_then(Value::as_array)?;
    for time in ["1200", "1500", "900", "1800", "600"] {
        if let Some(found) = hours
            .iter()
            .find(|h| value_to_string(h.get("time")) == time)
        {
            return Some(found);
        }
    }
    hours.first()
}

fn max_chance(day: &Value, key: &str) -> i64 {
    let mut max = 0.0_f64;
    if let Some(hours) = day.get("hourly").and_then(Value::as_array) {
        for hour in hours {
            if let Some(v) = finite_number(hour.get(key)) {
                if v > max {
                    max = v;
                }
            }
        }
    }
    js_round(max)
}

/// Reads wttr.in format=j1. Unknown places come back as plain text, not JSON.
fn parse_wttr_response(status: i64, body: &str) -> Result<Report, WeatherError> {
    let text = body.trim();
    let lower = text.to_lowercase();
    if !text.starts_with('{') {
        if status == 404 || lower.contains("unknown location") || lower.contains("location not found") {
            return Err(WeatherError::NotFound);
        }
        let detail: String = text.chars().take(180).collect();
        return Err(WeatherError::Unavailable(if detail.is_empty() {
            format!("HTTP {status}")
        } else {
            detail
        }));
    }
    let payload: Value = serde_json::from_str(text)
        .map_err(|_| WeatherError::Unavailable("invalid JSON".to_string()))?;
    let row = payload
        .get("current_condition")
        .and_then(|v| v.get(0))
        .ok_or_else(|| WeatherError::Unavailable("missing current condition".to_string()))?;
    let area = payload.get("nearest_area").and_then(|v| v.get(0));
    let current = Current {
        point: point_from(Some(row)),
        temp_c: finite_number(row.get("temp_C")),
        temp_f: finite_number(row.get("temp_F")),
        feels_c: finite_number(row.get("FeelsLikeC")),
        feels_f: finite_number(row.get("FeelsLikeF")),
        humidity: finite_number(row.get("humidity")),
        wind_kmph: finite_number(row.get("windspeedKmph")),
        wind_miles: finite_number(row.get("windspeedMiles")),
        wind_dir: text_value(row.get("winddir16Point")),
    };
    if current.temp_c.is_none() && current.temp_f.is_none() {
        return Err(WeatherError::Unavailable("missing temperature".to_string()));
    }
    let days = payload
        .get("weather")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .take(7)
                .map(|day| Day {
                    point: point_from(representative_hour(day)),
                    date: text_value(day.get("date")),
                    max_c: finite_number(day.get("maxtempC")),
                    min_c: finite_number(day.get("mintempC")),
                    max_f: finite_number(day.get("maxtempF")),
                    min_f: finite_number(day.get("mintempF")),
                    rain: max_chance(day, "chanceofrain"),
                    snow: max_chance(day, "chanceofsnow"),
                })
                .filter(|d| !d.date.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Ok(Report {
        name: text_value(area.and_then(|a| a.get("areaName"))),
        region: text_value(area.and_then(|a| a.get("region"))),
        country: text_value(area.and_then(|a| a.get("country"))),
        latitude: finite_number(area.and_then(|a| a.get("latitude"))),
        longitude: finite_number(area.and_then(|a| a.get("longitude"))),
        current,
        days,
        requested: String::new(),
    })
}

// ---------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------

/// Localized condition name, falling back to wttr.in's own translation then English.
fn condition_label(point: &Point, zh: bool) -> String {
    if let Ok(code) = point.code.parse::<u32>() {
        if let Some((_, en, zh_name)) = CONDITIONS.iter().find(|(c, _, _)| *c == code) {
            return if zh { zh_name } else { en }.to_string();
        }
    }
    if zh {
        let translated = point
            .langs
            .get("zh-cn")
            .or_else(|| point.langs.get("zh"))
            .cloned()
            .unwrap_or_default();
        if !translated.is_empty() && translated != point.english {
            return translated;
        }
    }
    point.english.clone()
}

fn format_temp(celsius: Option<f64>, fahrenheit: Option<f64>, use_f: bool) -> String {
    // A valid report may contain only one unit. Keep the primary widget reading usable.
    let value = if use_f {
        fahrenheit.or_else(|| celsius.map(|c| c * 1.8 + 32.0))
    } else {
        celsius.or_else(|| fahrenheit.map(|f| (f - 32.0) / 1.8))
    };
    match value {
        Some(v) => format!("{}{}", js_round(v), if use_f { "°F" } else { "°C" }),
        None => String::new(),
    }
}

/// Omit the complete label when the source has no apparent temperature.
fn format_feels(current: &Current, use_f: bool, labels: &Labels) -> String {
    let feels = format_temp(current.feels_c, current.feels_f, use_f);
    if feels.is_empty() {
        return String::new();
    }
    fill(labels.get("feels"), &[("temp", feels)])
}

fn format_range(day: &Day, use_f: bool) -> String {
    let low = format_temp(day.min_c, day.min_f, use_f);
    let high = format_temp(day.max_c, day.max_f, use_f);
    if low.is_empty() || high.is_empty() {
        return if low.is_empty() { high } else { low };
    }
    format!("{}–{}", low.replace("°C", "").replace("°F", ""), high)
}

fn format_wind(current: &Current, use_f: bool, labels: &Labels) -> String {
    let speed = if use_f { current.wind_miles } else { current.wind_kmph };
    let translated = labels.get(&format!("wind_{}", current.wind_dir));
    let direction = if translated.is_empty() { current.wind_dir.as_str() } else { translated };
    let Some(speed) = speed else {
        return direction.to_string();
    };
    let unit = if use_f { "mph" } else { "km/h" };
    join_plain(&[direction.to_string(), format!("{} {unit}", js_round(speed))])
}

fn join_plain(parts: &[String]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
}

fn place_key(report: &Report) -> String {
    if let (Some(lat), Some(lon)) = (report.latitude, report.longitude) {
        return format!("{lat:.2},{lon:.2}");
    }
    let name = report.name.trim().to_lowercase();
    if name.is_empty() {
        "unknown".to_string()
    } else {
        name
    }
}

fn display_title(report: &Report, requested: &str) -> String {
    let requested = requested.trim();
    if !requested.is_empty() {
        return requested.to_string();
    }
    if !report.name.is_empty() {
        return report.name.clone();
    }
    if !report.country.is_empty() {
        return report.country.clone();
    }
    "Weather".to_string()
}

fn place_detail(report: &Report) -> String {
    let requested = report.requested.trim();
    let name = report.name.trim();
    let region = report.region.trim();
    let country = report.country.trim();
    let extra_region = if !region.is_empty() && region.to_lowercase() != name.to_lowercase() {
        region
    } else {
        ""
    };
    let join = |parts: &[&str]| {
        parts
            .iter()
            .filter(|p| !p.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(", ")
    };
    if !requested.is_empty() && !name.is_empty() && requested.to_lowercase() != name.to_lowercase() {
        return join(&[name, extra_region, country]);
    }
    if requested.is_empty() && !extra_region.is_empty() {
        return join(&[extra_region, country]);
    }
    String::new()
}

/// Days since 1970-01-01 for a proleptic Gregorian civil date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// 0 = Sunday for a civil date.
fn weekday_of(year: i64, month: i64, day: i64) -> usize {
    (days_from_civil(year, month, day) + 4).rem_euclid(7) as usize
}

/// Use the forecast's local calendar date even when the user's timezone differs.
fn forecast_date<'a>(date: &str, labels: &'a Labels) -> Option<(i64, i64, &'a str)> {
    let parts: Vec<i64> = date
        .split('-')
        .map(|p| p.trim().parse::<i64>().unwrap_or(0))
        .collect();
    if parts.len() < 3 || parts.contains(&0) || !(1..=12).contains(&parts[1]) {
        return None;
    }
    let weekday = weekday_of(parts[0], parts[1], parts[2]);
    let week = labels.get(&format!("weekday_{weekday}"));
    Some((parts[1], parts[2], week))
}

/// Formats "Today · Mon, Jan 5" (en) or "今天 · 1月5日 周一" (zh).
fn day_title(date: &str, labels: &Labels, index: usize) -> String {
    let Some((month, day, week)) = forecast_date(date, labels) else {
        return date.to_string();
    };
    let main = if labels.locale() == "zh-CN" {
        format!(
            "{}月{}日{}",
            month,
            day,
            if week.is_empty() {
                String::new()
            } else {
                format!(" {week}")
            }
        )
    } else {
        format!(
            "{}{} {}",
            if week.is_empty() {
                String::new()
            } else {
                format!("{week}, ")
            },
            MONTHS_EN[(month - 1) as usize],
            day
        )
    };
    if index == 0 && !labels.get("today").is_empty() {
        return format!("{} · {main}", labels.get("today"));
    }
    main
}

/// Text and warning flag of the rain/snow tail, if the chance is worth showing.
fn precip_tail(day: &Day, labels: &Labels) -> Option<(String, bool)> {
    if day.snow >= 10 && day.snow >= day.rain {
        return Some((fill(labels.get("snow"), &[("n", day.snow.to_string())]), day.snow >= 50));
    }
    if day.rain >= 10 {
        return Some((fill(labels.get("rain"), &[("n", day.rain.to_string())]), day.rain >= 50));
    }
    None
}

fn page_url(report: &Report, lang: &str) -> String {
    let lang = encode_component(lang);
    if let (Some(lat), Some(lon)) = (report.latitude, report.longitude) {
        return format!("https://wttr.in/{lat},{lon}?lang={lang}");
    }
    format!("https://wttr.in/{}?lang={lang}", encode_component(&report.name))
}

// ---------------------------------------------------------------------------
// Row specs (pure) -> QueryResult (needs host api)
// ---------------------------------------------------------------------------

struct TailSpec {
    text: String,
    warning: bool,
    tooltip: String,
}

impl TailSpec {
    fn plain(text: String) -> Self {
        TailSpec { text, warning: false, tooltip: String::new() }
    }
}

struct RowSpec {
    identity: String,
    title: String,
    subtitle: String,
    icon_code: String,
    score: i64,
    group: &'static str,
    group_score: i64,
    tails: Vec<TailSpec>,
    copy_text: String,
    url: String,
    data: HashMap<String, String>,
}

/// Keeps the current condition and each forecast day on their own rows.
fn build_rows(report: &Report, labels: &Labels, use_f: bool) -> Vec<RowSpec> {
    let zh = labels.is_zh();
    let key = place_key(report);
    let title = display_title(report, &report.requested);
    let condition = condition_label(&report.current.point, zh);
    let detail = place_detail(report);
    let temp = format_temp(report.current.temp_c, report.current.temp_f, use_f);
    let feels_text = format_feels(&report.current, use_f, labels);
    let wind = format_wind(&report.current, use_f, labels);
    let humidity = report
        .current
        .humidity
        .map(|h| format!("{}%", js_round(h)))
        .unwrap_or_default();
    let open = page_url(report, labels.lang());
    let data_for = |kind: &str, date: &str| {
        HashMap::from([
            ("placeKey".to_string(), key.clone()),
            ("kind".to_string(), kind.to_string()),
            ("date".to_string(), date.to_string()),
            ("name".to_string(), report.name.clone()),
            ("location".to_string(), report.requested.clone()),
        ])
    };

    // A result row shows at most three tails. Humidity stays in the copied summary.
    let mut tails = Vec::new();
    if !temp.is_empty() {
        tails.push(TailSpec::plain(temp.clone()));
    }
    if !feels_text.is_empty() {
        tails.push(TailSpec::plain(feels_text.clone()));
    }
    if !wind.is_empty() {
        tails.push(TailSpec::plain(wind.clone()));
    }
    if tails.len() < 3 && !humidity.is_empty() {
        tails.push(TailSpec {
            text: humidity.clone(),
            warning: false,
            tooltip: "i18n:humidity_name".to_string(),
        });
    }
    let mut rows = vec![RowSpec {
        identity: format!("weather:{key}:now"),
        title: title.clone(),
        subtitle: join_parts(&[condition.clone(), detail.clone()]),
        icon_code: report.current.point.code.clone(),
        score: 100,
        group: "i18n:group_now",
        group_score: 100,
        tails,
        copy_text: join_parts(&[
            title,
            condition,
            detail,
            temp,
            feels_text,
            humidity,
            wind,
        ]),
        url: open.clone(),
        data: data_for("now", ""),
    }];

    for (index, day) in report.days.iter().enumerate() {
        let day_condition = condition_label(&day.point, zh);
        let title = day_title(&day.date, labels, index);
        let range = format_range(day, use_f);
        let precip = precip_tail(day, labels);
        let mut tails = Vec::new();
        if !range.is_empty() {
            tails.push(TailSpec::plain(range.clone()));
        }
        if let Some((text, warning)) = &precip {
            tails.push(TailSpec { text: text.clone(), warning: *warning, tooltip: String::new() });
        }
        rows.push(RowSpec {
            identity: format!("weather:{key}:{}", day.date),
            title: title.clone(),
            subtitle: day_condition.clone(),
            icon_code: day.point.code.clone(),
            score: 90 - index as i64,
            group: "i18n:group_forecast",
            group_score: 50,
            tails,
            copy_text: join_parts(&[
                title,
                day_condition,
                range,
                precip.map(|p| p.0).unwrap_or_default(),
            ]),
            url: open.clone(),
            data: data_for("day", &day.date),
        });
    }
    rows
}

fn translate_or(ctx: &Context, api: &WoxApi, key: &str, fallback: &str) -> String {
    let v = api.get_translation(ctx, key);
    if v.is_empty() || v == key || v.starts_with("i18n:") {
        fallback.to_string()
    } else {
        v
    }
}

fn toast(ctx: &Context, api: &WoxApi, key: &str, fallback: &str) {
    let _ = api.show_toast_msg(ctx, ShowToastMsgOption::new(translate_or(ctx, api, key, fallback)));
}

/// Converts a pure row spec into a host QueryResult with copy/open actions.
fn row_to_result(ctx: &Context, api: &WoxApi, row: RowSpec) -> QueryResult {
    let copy_text = row.copy_text.clone();
    let copy_action = api
        .action(ctx, "i18n:action_copy", move |c, a, _| {
            a.copy(c, CopyParams::text(&copy_text));
            toast(c, a, "notify_copied", "Copied");
        })
        .with_icon(WoxImage::svg(ACTION_COPY_ICON))
        .with_default(true)
        .with_context_data(row.data.clone());
    let url = row.url.clone();
    let open_action = api
        .action(ctx, "i18n:action_open", move |c, a, _| {
            if !a.open_url(c, OpenUrlOption::new(&url)).success {
                toast(c, a, "notify_open_failed", "Could not open wttr.in");
            }
        })
        .with_icon(WoxImage::svg(ACTION_OPEN_ICON))
        .with_context_data(row.data.clone());
    let tails = row
        .tails
        .iter()
        .map(|spec| {
            let mut tail = QueryResultTail::text(spec.text.clone());
            if spec.warning {
                tail.text_category = "warning".to_string();
            }
            tail.tooltip = spec.tooltip.clone();
            tail
        })
        .collect();
    QueryResult::new(row.title)
        .with_subtitle(row.subtitle)
        .with_icon(WoxImage::svg(icon_svg(&row.icon_code)))
        .with_score(row.score)
        .with_identity_key(row.identity)
        .with_group(row.group, row.group_score)
        .with_tails(tails)
        .with_actions(vec![copy_action, open_action])
        .with_restore(QueryResultRestore::new().with_data(row.data))
}

fn message_result(title: &str, subtitle: &str) -> QueryResult {
    QueryResult::new(title)
        .with_subtitle(subtitle)
        .with_icon(WoxImage::svg(icon_svg("")))
        .with_score(1)
}

/// JSON shape returned by the get_weather plugin tool.
fn tool_output(report: &Report, zh: bool) -> serde_json::Map<String, Value> {
    let value = serde_json::json!({
        "name": report.name,
        "region": report.region,
        "country": report.country,
        "latitude": report.latitude,
        "longitude": report.longitude,
        "current": {
            "tempC": report.current.temp_c,
            "tempF": report.current.temp_f,
            "feelsC": report.current.feels_c,
            "feelsF": report.current.feels_f,
            "humidity": report.current.humidity,
            "windKmph": report.current.wind_kmph,
            "windMiles": report.current.wind_miles,
            "windDir": report.current.wind_dir,
            "code": report.current.point.code,
            "description": condition_label(&report.current.point, zh),
        },
        "days": report.days.iter().map(|day| serde_json::json!({
            "date": day.date,
            "maxC": day.max_c,
            "minC": day.min_c,
            "maxF": day.max_f,
            "minF": day.min_f,
            "rainChance": day.rain,
            "snowChance": day.snow,
            "code": day.point.code,
            "description": condition_label(&day.point, zh),
        })).collect::<Vec<_>>(),
    });
    match value {
        Value::Object(map) => map,
        _ => serde_json::Map::new(),
    }
}

// ---------------------------------------------------------------------------
// Plugin
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct WeatherPlugin {
    /// In-memory copy of recent responses keyed by lang + location.
    memory: HashMap<String, (i64, Report)>,
    labels: Option<Labels>,
}

impl WeatherPlugin {
    /// Loads translated labels, reusing the previous set while the locale is unchanged.
    fn labels(&mut self, ctx: &Context, api: &WoxApi) -> Labels {
        let locale = translate_or(ctx, api, "date_locale", "en").replace('_', "-");
        if let Some(cached) = &self.labels {
            if cached.locale() == locale {
                return cached.clone();
            }
        }
        let zh = locale.to_lowercase().starts_with("zh");
        let mut labels = Labels::builtin(zh);
        for (key, _, _) in LABELS {
            let fallback = labels.get(key).to_string();
            labels.0.insert(key.to_string(), translate_or(ctx, api, key, &fallback));
        }
        labels.0.insert("date_locale".to_string(), locale);
        self.labels = Some(labels.clone());
        labels
    }

    /// Keep the original fetch time across plugin restarts for both expiry and widget age.
    fn cached_report(&mut self, ctx: &Context, api: &WoxApi, key: &str) -> Option<(i64, Report)> {
        let now = now_ms();
        if let Some(saved) = self.memory.get(key) {
            if now - saved.0 < CACHE_TTL_MS {
                return Some(saved.clone());
            }
        }
        let stored = api.read_cache(ctx, ReadCacheOption::new(key));
        if !stored.success || !stored.found {
            return None;
        }
        let saved: (i64, Report) = serde_json::from_str(&stored.data).ok()?;
        if now - saved.0 >= CACHE_TTL_MS {
            return None;
        }
        self.memory.insert(key.to_owned(), saved.clone());
        Some(saved)
    }

    /// Only successful responses replace the last report shared by queries, tools and widgets.
    fn store_response(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        key: &str,
        resp: HttpFetchResult,
    ) -> Result<(i64, Report), WeatherError> {
        if !resp.success {
            return Err(WeatherError::Unavailable(if resp.err_msg.is_empty() {
                "network".to_string()
            } else {
                resp.err_msg
            }));
        }
        let report = parse_wttr_response(resp.status_code as i64, &resp.body)?;
        let saved = (now_ms(), report);
        self.memory.insert(key.to_owned(), saved.clone());
        if let Ok(data) = serde_json::to_string(&saved) {
            let _ = api.write_cache(ctx, WriteCacheOption::new(key, data));
        }
        Ok(saved)
    }

    /// The same cached place may be requested with different spelling or capitalization.
    fn load_report(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        location: &str,
        lang: &str,
    ) -> Result<Report, WeatherError> {
        let key = report_key(location, lang);
        let (_, mut report) = match self.cached_report(ctx, api, &key) {
            Some(saved) => saved,
            None => {
                let resp = api.http_fetch(ctx, report_request(location, lang).timeout_ms(10_000));
                self.store_response(ctx, api, &key, resp)?
            }
        };
        report.requested = location.trim().to_owned();
        Ok(report)
    }
}

impl WoxPlugin for WeatherPlugin {
    fn init(&mut self, ctx: &Context, api: &WoxApi, _params: InitParams) -> PluginResult<()> {
        FAHRENHEIT.store(
            normalize_unit_is_fahrenheit(&api.get_setting(ctx, SETTING_UNIT)),
            Ordering::Relaxed,
        );
        api.on_setting_changed(ctx, |_, _, key, value| {
            if key == SETTING_UNIT {
                FAHRENHEIT.store(normalize_unit_is_fahrenheit(&value), Ordering::Relaxed);
            }
        });
        Ok(())
    }

    fn query(&mut self, ctx: &Context, api: &WoxApi, query: Query) -> PluginResult<QueryResponse> {
        let search = query.search.trim().to_string();
        let labels = self.labels(ctx, api);
        let results = match self.load_report(ctx, api, &search, labels.lang()) {
            Ok(report) => build_rows(&report, &labels, FAHRENHEIT.load(Ordering::Relaxed))
                .into_iter()
                .map(|row| row_to_result(ctx, api, row))
                .collect(),
            Err(WeatherError::NotFound) => {
                vec![message_result("i18n:not_found_title", "i18n:not_found_subtitle")]
            }
            Err(err) => {
                api.log(
                    ctx,
                    wox_plugin::LogLevel::Error,
                    format!("weather {} failed: {}", if search.is_empty() { "@ip" } else { &search }, err.message()),
                );
                vec![message_result("i18n:error_title", "i18n:error_subtitle")]
            }
        };
        Ok(QueryResponse::from_results(results))
    }

    fn get_widget_snapshots(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        option: wox_plugin::GetWidgetSnapshotsOption,
    ) -> PluginResult<wox_plugin::GetWidgetSnapshotsResult> {
        Ok(widget::snapshots(self, ctx, api, option))
    }

    fn run_widget_action(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        option: wox_plugin::RunWidgetActionOption,
    ) -> PluginResult<wox_plugin::RunWidgetActionResult> {
        let query = widget::action_query(&option);
        let success = query.is_some();
        if let Some(query) = query {
            api.change_query(ctx, query);
        }
        Ok(wox_plugin::RunWidgetActionResult { success })
    }

    fn restore_query_result(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        request: RestoreQueryResultRequest,
    ) -> PluginResult<Option<QueryResult>> {
        let location = request.data.get("location").cloned().unwrap_or_default();
        let labels = self.labels(ctx, api);
        // Normally served from the 10-minute cache; falls back to a fetch when it expired.
        let Ok(report) = self.load_report(ctx, api, &location, labels.lang()) else {
            return Ok(None);
        };
        let place = request.data.get("placeKey").cloned().unwrap_or_default();
        let identity = if request.data.get("kind").map(String::as_str) == Some("day") {
            request.data.get("date").cloned().unwrap_or_default()
        } else {
            "now".to_string()
        };
        let wanted = format!("weather:{place}:{identity}");
        Ok(build_rows(&report, &labels, FAHRENHEIT.load(Ordering::Relaxed))
            .into_iter()
            .find(|row| row.identity == wanted)
            .map(|row| row_to_result(ctx, api, row)))
    }

    fn on_manifest_tool(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        handler: &str,
        option: InvokePluginToolHandlerOption,
    ) -> InvokePluginToolHandlerResult {
        if handler != "get_weather" {
            return InvokePluginToolHandlerResult::err(
                "TOOL_NOT_FOUND",
                format!("unhandled manifest tool handler: {handler}"),
            );
        }
        let location = option
            .arguments
            .get("location")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let labels = self.labels(ctx, api);
        match self.load_report(ctx, api, &location, labels.lang()) {
            Ok(report) => InvokePluginToolHandlerResult::ok(tool_output(&report, labels.is_zh())),
            Err(err) => {
                let code = if err == WeatherError::NotFound { "LOCATION_NOT_FOUND" } else { "WEATHER_UNAVAILABLE" };
                InvokePluginToolHandlerResult::err(code, err.message())
            }
        }
    }
}

export_wox_plugin!(WeatherPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "current_condition":[{"temp_C":"21","temp_F":"70","FeelsLikeC":"20","FeelsLikeF":"68","humidity":"55",
        "windspeedKmph":"12","windspeedMiles":"7","winddir16Point":"NNE","weatherCode":"116",
        "weatherDesc":[{"value":"Partly cloudy"}],"lang_zh-cn":[{"value":"局部多云"}]}],
      "nearest_area":[{"areaName":[{"value":"London"}],"region":[{"value":"City of London"}],
        "country":[{"value":"United Kingdom"}],"latitude":"51.517","longitude":"-0.106"}],
      "weather":[
        {"date":"2026-01-05","maxtempC":"22","mintempC":"14","maxtempF":"72","mintempF":"57",
         "hourly":[{"time":"0","chanceofrain":"5","chanceofsnow":"0","weatherCode":"113","weatherDesc":[{"value":"Sunny"}]},
                   {"time":"1200","chanceofrain":"62","chanceofsnow":"0","weatherCode":"296","weatherDesc":[{"value":"Light rain"}]}]},
        {"date":"2026-01-06","maxtempC":"9","mintempC":"-1","maxtempF":"48","mintempF":"30",
         "hourly":[{"time":"900","chanceofrain":"20","chanceofsnow":"30","weatherCode":"326","weatherDesc":[{"value":"Light snow"}]}]}
      ]}"#;

    pub(super) fn sample() -> Report {
        parse_wttr_response(200, SAMPLE).expect("sample parses")
    }

    #[test]
    fn parses_current_days_and_place() {
        let r = sample();
        assert_eq!(r.name, "London");
        assert_eq!(r.current.temp_c, Some(21.0));
        assert_eq!(r.current.wind_dir, "NNE");
        assert_eq!(r.days.len(), 2);
        assert_eq!(r.days[0].point.code, "296"); // noon hour is representative
        assert_eq!(r.days[0].rain, 62);
        assert_eq!(r.days[1].snow, 30);
        assert_eq!(place_key(&r), "51.52,-0.11");
    }

    #[test]
    fn unknown_location_and_errors() {
        assert_eq!(parse_wttr_response(404, "Unknown location; please try"), Err(WeatherError::NotFound));
        assert_eq!(parse_wttr_response(200, "Unknown location"), Err(WeatherError::NotFound));
        assert!(matches!(parse_wttr_response(503, ""), Err(WeatherError::Unavailable(d)) if d == "HTTP 503"));
        assert!(matches!(parse_wttr_response(200, "{bad"), Err(WeatherError::Unavailable(_))));
        assert!(parse_wttr_response(200, r#"{"current_condition":[{}]}"#).is_err());
    }

    #[test]
    fn builds_urls() {
        assert_eq!(build_wttr_url("", "en"), "https://wttr.in/?format=j1&lang=en");
        assert_eq!(build_wttr_url(" New York ", "zh-cn"), "https://wttr.in/New%20York?format=j1&lang=zh-cn");
        assert_eq!(page_url(&sample(), "en"), "https://wttr.in/51.517,-0.106?lang=en");
    }

    #[test]
    fn localizes_conditions() {
        let p = Point { code: "296".into(), english: "Light rain".into(), ..Default::default() };
        assert_eq!(condition_label(&p, true), "小雨");
        let unknown = Point {
            code: "999".into(),
            english: "Odd".into(),
            langs: HashMap::from([("zh-cn".to_string(), "奇怪".to_string())]),
        };
        assert_eq!(condition_label(&unknown, true), "奇怪");
        assert_eq!(condition_label(&unknown, false), "Odd");
    }

    #[test]
    fn formats_day_titles() {
        let en = Labels::builtin(false);
        let zh = Labels::builtin(true);
        assert_eq!(day_title("2026-01-05", &en, 0), "Today · Mon, Jan 5");
        assert_eq!(day_title("2026-01-06", &en, 1), "Tue, Jan 6");
        assert_eq!(day_title("2026-01-05", &zh, 0), "今天 · 1月5日 周一");
        assert_eq!(day_title("bad", &en, 1), "bad");
        assert_eq!(weekday_of(1970, 1, 1), 4);
        assert_eq!(weekday_of(2000, 2, 29), 2);
    }

    #[test]
    fn formats_units_and_rounding() {
        let r = sample();
        let en = Labels::builtin(false);
        assert_eq!(js_round(-1.5), -1);
        assert_eq!(js_round(2.5), 3);
        assert_eq!(format_temp(Some(21.4), None, false), "21°C");
        assert_eq!(format_range(&r.days[1], false), "-1–9°C");
        assert_eq!(format_range(&r.days[1], true), "30–48°F");
        assert_eq!(format_wind(&r.current, false, &en), "NNE 12 km/h");
        assert_eq!(format_wind(&r.current, true, &Labels::builtin(true)), "东北偏北 7 mph");
    }

    #[test]
    fn precip_tails() {
        let en = Labels::builtin(false);
        let r = sample();
        assert_eq!(precip_tail(&r.days[0], &en), Some(("Rain 62%".to_string(), true)));
        assert_eq!(precip_tail(&r.days[1], &en), Some(("Snow 30%".to_string(), false)));
        let dry = Day { rain: 5, ..Default::default() };
        assert_eq!(precip_tail(&dry, &en), None);
    }

    #[test]
    fn builds_grouped_rows() {
        let mut r = sample();
        r.requested = "ldn".to_string();
        let rows = build_rows(&r, &Labels::builtin(false), false);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].group, "i18n:group_now");
        assert_eq!(rows[0].title, "ldn");
        assert_eq!(rows[0].subtitle, "Partly cloudy · London, City of London, United Kingdom");
        assert_eq!(rows[0].tails.len(), 3);
        assert_eq!(rows[0].identity, "weather:51.52,-0.11:now");
        assert_eq!(rows[0].data["location"], "ldn");
        assert_eq!(rows[1].group, "i18n:group_forecast");
        assert_eq!(rows[1].identity, "weather:51.52,-0.11:2026-01-05");
        assert_eq!(rows[1].tails[0].text, "14–22°C");
        assert!(rows[1].tails[1].warning);
        assert_eq!(rows[2].score, 89);
        assert!(rows[0].copy_text.contains("55%"));
    }

    #[test]
    fn tool_output_shape() {
        let out = tool_output(&sample(), false);
        assert_eq!(out["name"], "London");
        assert_eq!(out["current"]["description"], "Partly cloudy");
        assert_eq!(out["days"][0]["rainChance"], 62);
    }

    #[test]
    fn report_cache_round_trips() {
        let r = sample();
        let text = serde_json::to_string(&(123_i64, &r)).unwrap();
        let back: (i64, Report) = serde_json::from_str(&text).unwrap();
        assert_eq!(back.1.days.len(), 2);
        assert!(normalize_unit_is_fahrenheit("\"Fahrenheit\""));
        assert!(!normalize_unit_is_fahrenheit("celsius"));
    }
}
