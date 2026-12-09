//! Static tables: weather icons, condition names and bundled fallback labels.

pub const ICON_SUN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><circle cx="24" cy="24" r="8" fill="#f59e0b"/><g stroke="#f59e0b" stroke-width="3" stroke-linecap="round"><path d="M24 6v6M24 36v6M6 24h6M36 24h6M12 12l4 4M32 32l4 4M36 12l-4 4M16 32l-4 4"/></g></svg>"##;
pub const ICON_PARTLY: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><circle cx="18" cy="16" r="6" fill="#f59e0b"/><g stroke="#f59e0b" stroke-width="2.4" stroke-linecap="round"><path d="M18 6v3M8 16h3M12 10l2 2M24 10l-2 2"/></g><path d="M14 36h20a6 6 0 0 0-.8-11.8A8 8 0 0 0 16 28a5 5 0 0 0-2 8z" fill="#e2e8f0"/></svg>"##;
pub const ICON_CLOUD: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><path d="M14 34h20a7 7 0 0 0-1-13.9A9 9 0 0 0 15 26a6 6 0 0 0-1 8z" fill="#94a3b8"/></svg>"##;
pub const ICON_FOG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><g stroke="#64748b" stroke-width="3" stroke-linecap="round"><path d="M10 18h28M8 24h32M12 30h24"/></g></svg>"##;
pub const ICON_RAIN: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><path d="M14 26h20a6 6 0 0 0-.8-11.8A8 8 0 0 0 16 18a5 5 0 0 0-2 8z" fill="#94a3b8"/><g stroke="#38bdf8" stroke-width="3" stroke-linecap="round"><path d="M18 32l-2 6M24 32l-2 6M30 32l-2 6"/></g></svg>"##;
pub const ICON_SNOW: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><path d="M14 24h20a6 6 0 0 0-.8-11.8A8 8 0 0 0 16 16a5 5 0 0 0-2 8z" fill="#94a3b8"/><g fill="#e2e8f0"><circle cx="18" cy="32" r="2"/><circle cx="24" cy="36" r="2"/><circle cx="30" cy="32" r="2"/></g></svg>"##;
pub const ICON_STORM: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48"><path d="M13 24h21a6 6 0 0 0-.9-11.8A8 8 0 0 0 15 16a5 5 0 0 0-2 8z" fill="#475569"/><path d="M22 24l-4 8h6l-3 8 10-12h-6l3-4z" fill="#fbbf24"/></svg>"##;

pub const ACTION_COPY_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/></svg>"#;
pub const ACTION_OPEN_ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 5h5v5M19 5l-9 9"/><path d="M13 7H6a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-7"/></svg>"#;

/// (wttr.in weather code, English name, Chinese name)
pub const CONDITIONS: &[(u32, &str, &str)] = &[
    (113, "Sunny", "晴"),
    (116, "Partly cloudy", "局部多云"),
    (119, "Cloudy", "多云"),
    (122, "Overcast", "阴"),
    (143, "Mist", "薄雾"),
    (149, "Haze", "霾"),
    (176, "Patchy rain nearby", "附近有小雨"),
    (179, "Patchy snow nearby", "附近有小雪"),
    (182, "Patchy sleet nearby", "附近有雨夹雪"),
    (185, "Patchy freezing drizzle", "附近有冻毛毛雨"),
    (200, "Thundery outbreaks nearby", "附近有雷暴"),
    (227, "Blowing snow", "吹雪"),
    (230, "Blizzard", "暴风雪"),
    (248, "Fog", "雾"),
    (260, "Freezing fog", "冻雾"),
    (263, "Patchy light drizzle", "局部小毛毛雨"),
    (266, "Light drizzle", "小毛毛雨"),
    (281, "Freezing drizzle", "冻毛毛雨"),
    (284, "Heavy freezing drizzle", "强冻毛毛雨"),
    (293, "Patchy light rain", "局部小雨"),
    (296, "Light rain", "小雨"),
    (299, "Moderate rain at times", "间歇中雨"),
    (302, "Moderate rain", "中雨"),
    (305, "Heavy rain at times", "间歇大雨"),
    (308, "Heavy rain", "大雨"),
    (311, "Light freezing rain", "小冻雨"),
    (314, "Moderate or heavy freezing rain", "中到大冻雨"),
    (317, "Light sleet", "小雨夹雪"),
    (320, "Moderate or heavy sleet", "中到大雨夹雪"),
    (323, "Patchy light snow", "局部小雪"),
    (326, "Light snow", "小雪"),
    (329, "Patchy moderate snow", "局部中雪"),
    (332, "Moderate snow", "中雪"),
    (335, "Patchy heavy snow", "局部大雪"),
    (338, "Heavy snow", "大雪"),
    (350, "Ice pellets", "冰丸"),
    (353, "Light rain shower", "小阵雨"),
    (356, "Moderate or heavy rain shower", "中到大阵雨"),
    (359, "Torrential rain shower", "暴雨"),
    (362, "Light sleet showers", "小阵性雨夹雪"),
    (365, "Moderate or heavy sleet showers", "中到大阵性雨夹雪"),
    (368, "Light snow showers", "小阵雪"),
    (371, "Moderate or heavy snow showers", "中到大阵雪"),
    (374, "Light showers of ice pellets", "小阵性冰丸"),
    (377, "Moderate or heavy showers of ice pellets", "中到大阵性冰丸"),
    (386, "Patchy light rain with thunder", "局部小雨伴雷"),
    (389, "Moderate or heavy rain with thunder", "中到大雨伴雷"),
    (392, "Patchy light snow with thunder", "局部小雪伴雷"),
    (395, "Moderate or heavy snow with thunder", "中到大雪伴雷"),
];

/// (i18n key, English fallback, Chinese fallback). Used when the host cannot translate a key.
pub const LABELS: &[(&str, &str, &str)] = &[
    ("date_locale", "en", "zh-CN"),
    ("today", "Today", "今天"),
    ("feels", "Feels {temp}", "体感 {temp}"),
    ("rain", "Rain {n}%", "降水 {n}%"),
    ("snow", "Snow {n}%", "降雪 {n}%"),
    ("humidity_name", "Humidity", "湿度"),
    ("weekday_0", "Sun", "周日"),
    ("weekday_1", "Mon", "周一"),
    ("weekday_2", "Tue", "周二"),
    ("weekday_3", "Wed", "周三"),
    ("weekday_4", "Thu", "周四"),
    ("weekday_5", "Fri", "周五"),
    ("weekday_6", "Sat", "周六"),
    ("wind_N", "N", "北"),
    ("wind_NNE", "NNE", "东北偏北"),
    ("wind_NE", "NE", "东北"),
    ("wind_ENE", "ENE", "东北偏东"),
    ("wind_E", "E", "东"),
    ("wind_ESE", "ESE", "东南偏东"),
    ("wind_SE", "SE", "东南"),
    ("wind_SSE", "SSE", "东南偏南"),
    ("wind_S", "S", "南"),
    ("wind_SSW", "SSW", "西南偏南"),
    ("wind_SW", "SW", "西南"),
    ("wind_WSW", "WSW", "西南偏西"),
    ("wind_W", "W", "西"),
    ("wind_WNW", "WNW", "西北偏西"),
    ("wind_NW", "NW", "西北"),
    ("wind_NNW", "NNW", "西北偏北"),
    ("notify_copied", "Copied", "已复制"),
    ("notify_copy_failed", "Could not copy", "复制失败"),
    ("notify_open_failed", "Could not open wttr.in", "无法打开 wttr.in"),
];

pub const MONTHS_EN: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
