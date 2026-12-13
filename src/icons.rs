//! Shared weather artwork for result rows and homepage readings.

// Keep the silhouette close to the viewBox edges and separate the precipitation
// from the cloud so it remains visible in a 14-unit widget header.
const SUN: &str = r##"<circle cx="12" cy="12" r="6.5" fill="#ffbc20"/>
<path d="M12 1v2 M12 21v2 M1 12h2 M21 12h2 M4.2 4.2l1.5 1.5 M18.3 18.3l1.5 1.5 M4.2 19.8l1.5-1.5 M18.3 5.7l1.5-1.5" stroke="#f59e0b" stroke-width="2.1" stroke-linecap="round"/>"##;
const PEEKING_SUN: &str = r##"<circle cx="7.5" cy="8" r="4.5" fill="#ffbf26"/>
<path d="M7.5 1v.7 M1 8h.7 M2.6 3.1l.6.6 M12.4 3.1l-.6.6" stroke="#f59e0b" stroke-width="2" stroke-linecap="round"/>"##;
const CLOUD: &str = r##"<path d="M6 16C-.2 16-.2 7.5 5.6 7.1C7.6.6 17 .5 18.6 7.4C24.6 7.7 24.6 16 18.6 16Z" fill="#f1f6fc" stroke="#94abc1" stroke-width="1.1"/>"##;
const SHADE: &str = r##"<path d="M5 13C-.5 13-.5 5.4 4.7 5.1C6.5.1 14 .1 15.7 5.6C20.2 6.3 20.2 13 15 13Z" fill="#91a5bd"/>"##;
const DRIZZLE: &str = r##"<g fill="#22b4f5"><circle cx="6" cy="20" r="1.6"/><circle cx="12" cy="21.5" r="1.6"/><circle cx="18" cy="20" r="1.6"/></g>"##;
const RAIN: &str = r##"<path d="M7 19l-1.4 3 M13 19l-1.4 3 M19 19l-1.4 3" stroke="#129fec" stroke-width="2.7" stroke-linecap="round"/>"##;
const SLEET: &str = r##"<path d="M7 19l-1.4 3 M19 19l-1.4 3" stroke="#129fec" stroke-width="2.5" stroke-linecap="round"/><circle cx="12" cy="20.5" r="2" fill="#90d7ff"/>"##;
const SNOW: &str = r##"<path d="M12 14v9 M8 16l8 5 M8 21l8-5" stroke="#5dbdfb" stroke-width="2" stroke-linecap="round"/><g fill="#8dd0ff"><circle cx="4" cy="19" r="1.6"/><circle cx="20" cy="19" r="1.6"/></g>"##;
const LIGHTNING: &str = r##"<path d="M12 10h5l-4 5h4L8 24l2.5-7H7Z" fill="#ffb31a" stroke="#e8910c" stroke-width=".6"/>"##;
const FOG: &str = r##"<path d="M2 7h15 M7 12h15 M2 17h15" stroke="#8da8bf" stroke-width="3" stroke-linecap="round"/>"##;

/// Combine layers using the same wttr.in code that supplies the displayed condition.
pub(super) fn icon_svg(code: &str) -> String {
    let layers: &[&str] = match code.trim().parse::<u32>().unwrap_or_default() {
        113 => &[SUN],
        116 => &[
            PEEKING_SUN,
            r#"<g transform="translate(3 5) scale(.85)">"#,
            CLOUD,
            "</g>",
        ],
        122 => &[
            SHADE,
            r#"<g transform="translate(2 5) scale(.9)">"#,
            CLOUD,
            "</g>",
        ],
        143 | 149 | 248 | 260 => &[FOG],
        263 | 266 => &[
            PEEKING_SUN,
            r#"<g transform="translate(3 2) scale(.85)">"#,
            CLOUD,
            "</g>",
            DRIZZLE,
        ],
        176 | 293 | 353 => &[
            PEEKING_SUN,
            r#"<g transform="translate(3 2) scale(.85)">"#,
            CLOUD,
            "</g>",
            RAIN,
        ],
        281 | 284 => &[CLOUD, DRIZZLE],
        296 | 299 | 302 | 305 | 308 | 311 | 314 | 356 | 359 => &[CLOUD, RAIN],
        182 | 185 | 317 | 320 | 350 | 362 | 365 | 374 | 377 => &[CLOUD, SLEET],
        179 | 227 | 230 | 323 | 326 | 329 | 332 | 335 | 338 | 368 | 371 => &[CLOUD, SNOW],
        200 | 386 | 389 | 392 | 395 => &[CLOUD, LIGHTNING],
        _ => &[r#"<g transform="translate(0 3)">"#, CLOUD, "</g>"],
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24">{}</svg>"#,
        layers.concat()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_conditions_without_relying_on_translated_text() {
        let cases = [
            ("113", SUN),
            ("116", PEEKING_SUN),
            ("119", CLOUD),
            ("122", SHADE),
            ("248", FOG),
            ("266", DRIZZLE),
            ("296", RAIN),
            ("317", SLEET),
            ("338", SNOW),
            ("389", LIGHTNING),
        ];
        let mut distinct = std::collections::HashSet::new();
        for (code, layer) in cases {
            let svg = icon_svg(code);
            assert!(svg.contains(layer), "{code}");
            assert!(distinct.insert(svg), "{code}");
        }
        assert_eq!(icon_svg("999"), icon_svg("119"));
        assert_ne!(icon_svg("353"), icon_svg("296"));
    }
}
