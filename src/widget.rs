use super::{
    condition_label, day_title, display_title, forecast_date, format_feels, format_range,
    format_temp, format_wind, icon_svg, join_parts, js_round, precip_tail, report_key,
    report_request, translate_or, Labels, Report, WeatherError, WeatherPlugin, FAHRENHEIT,
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use wox_plugin::{
    Context, GetWidgetSnapshotsOption, GetWidgetSnapshotsResult, HttpFetchBatchOption, PlainQuery,
    RunWidgetActionOption, WidgetAction, WidgetEmptyState, WidgetMetric, WidgetReason,
    WidgetSnapshot, WoxApi,
};

const ID: &str = "weather";
const VIEW: &str = "view-forecast";

fn location(settings: &HashMap<String, String>) -> &str {
    settings.get("location").map_or("", |s| s.trim())
}

/// Wox gives the entire batch five seconds. Fetch distinct cache misses together
/// and keep each card's configured spelling even when several share a report.
pub(super) fn snapshots(
    plugin: &mut WeatherPlugin,
    ctx: &Context,
    api: &WoxApi,
    option: GetWidgetSnapshotsOption,
) -> GetWidgetSnapshotsResult {
    let manual = option.refresh_reason() == Some(WidgetReason::Manual);
    let labels = plugin.labels(ctx, api);
    let use_f = FAHRENHEIT.load(Ordering::Relaxed);
    let mut reports = HashMap::new();
    let mut pending = HashMap::new();
    let mut cards = Vec::new();
    for instance in option.instances.iter().filter(|i| i.widget_id == ID) {
        let place = location(&instance.settings);
        let key = report_key(place, labels.lang());
        cards.push((&instance.instance_id, place, key.clone()));
        if reports.contains_key(&key) || pending.contains_key(&key) {
            continue;
        }
        if !manual {
            if let Some(saved) = plugin.cached_report(ctx, api, &key) {
                reports.insert(key, Ok(saved));
                continue;
            }
        }
        pending.insert(key, report_request(place, labels.lang()).timeout_ms(4000));
    }
    if !pending.is_empty() {
        let (keys, requests): (Vec<_>, Vec<_>) = pending.into_iter().unzip();
        let batch = api.http_fetch_batch(ctx, HttpFetchBatchOption::new(requests));
        for (key, response) in keys.into_iter().zip(batch.results) {
            let result = plugin.store_response(ctx, api, &key, response);
            reports.insert(key, result);
        }
    }

    let mut snapshots = Vec::with_capacity(cards.len());
    for (instance_id, place, key) in cards {
        let mut card = match reports.get(&key) {
            Some(Ok((at, report))) => weather_card(report, place, *at, &labels, use_f),
            Some(Err(WeatherError::NotFound)) => WidgetSnapshot {
                empty_state: Some(WidgetEmptyState {
                    title: "i18n:not_found_title".into(),
                    subtitle: Some("i18n:not_found_subtitle".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            // A transient failure must leave the host's last successful snapshot visible.
            Some(Err(WeatherError::Unavailable(_))) | None => WidgetSnapshot {
                error: Some(translate_or(
                    ctx,
                    api,
                    "error_title",
                    "Weather is unavailable",
                )),
                ..Default::default()
            },
        };
        card.instance_id = instance_id.clone();
        snapshots.push(card);
    }
    GetWidgetSnapshotsResult { snapshots }
}

/// The first metric stays useful on a one-column card. Wox paginates the remaining days.
fn weather_card(
    report: &Report,
    place: &str,
    at: i64,
    labels: &Labels,
    use_f: bool,
) -> WidgetSnapshot {
    let current = &report.current;
    let condition = condition_label(&current.point, labels.is_zh());
    let label = join_parts(&[condition, format_feels(current, use_f, labels)]);
    let humidity = current
        .humidity
        .map(|n| format!("{} {}%", labels.get("humidity_name"), js_round(n)))
        .unwrap_or_default();
    let current_icon = format!("svg:{}", icon_svg(&current.point.code));
    let mut stats = vec![WidgetMetric {
        icon: Some(current_icon.clone()),
        value: Some(format_temp(current.temp_c, current.temp_f, use_f)),
        tooltip: Some(join_parts(&[
            label.clone(),
            humidity,
            format_wind(current, use_f, labels),
        ])),
        label: Some(label),
        ..Default::default()
    }];
    for (index, day) in report.days.iter().enumerate() {
        let range = format_range(day, use_f);
        if range.is_empty() {
            continue;
        }
        let date = if index == 0 {
            labels.get("today")
        } else {
            forecast_date(&day.date, labels).map_or(day.date.as_str(), |(_, _, week)| week)
        };
        let condition = condition_label(&day.point, labels.is_zh());
        let precip = precip_tail(day, labels)
            .map(|(text, _)| text)
            .unwrap_or_default();
        stats.push(WidgetMetric {
            icon: Some(format!("svg:{}", icon_svg(&day.point.code))),
            value: Some(range),
            label: Some(join_parts(&[date.to_owned(), condition.clone()])),
            tooltip: Some(join_parts(&[
                day_title(&day.date, labels, index),
                condition,
                precip,
            ])),
            ..Default::default()
        });
    }
    WidgetSnapshot {
        title: Some(display_title(report, place)),
        title_icon: Some(current_icon),
        updated_at_ms: Some(at),
        stats: Some(stats),
        card_action_ids: Some(vec![VIEW.into()]),
        actions: Some(vec![WidgetAction {
            id: VIEW.into(),
            title: "i18n:widget_view_forecast".into(),
            ..Default::default()
        }]),
        ..Default::default()
    }
}

/// Resolve the user's current keyword at click time, including after an on-demand restart.
pub(super) fn action_query(option: &RunWidgetActionOption) -> Option<PlainQuery> {
    if option.widget_id != ID || option.action_id != VIEW {
        return None;
    }
    // This SDK revision exposes GetTriggerKeywords only through its generic ABI.
    #[derive(Default, Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Keywords {
        trigger_keywords: Vec<String>,
    }
    let keywords: Keywords =
        wox_plugin::abi::call_wox_api("GetTriggerKeywords", &()).unwrap_or_default();
    let trigger = keywords
        .trigger_keywords
        .iter()
        .map(|s| s.trim())
        .find(|s| !s.is_empty() && *s != "*")
        .unwrap_or("weather");
    Some(PlainQuery::input(format!(
        "{trigger} {}",
        location(&option.settings)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{now_ms, tests::sample, CACHE_TTL_MS};
    use serde_json::{json, Value};
    use wox_plugin::WoxPlugin;

    #[test]
    fn manifest_and_action_agree_with_the_provider() {
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let widget = &manifest["Widgets"][0];
        assert_eq!(widget["Id"], ID);
        assert_eq!(widget["Template"], "stats");
        assert_eq!(widget["RefreshIntervalSeconds"], CACHE_TTL_MS / 1000);
        let setting = &widget["SettingDefinitions"][0]["Value"];
        assert_eq!(setting["Key"], "location");
        assert_eq!(setting["DefaultValue"], "");
        let card = weather_card(&sample(), "", 123, &Labels::builtin(false), false);
        let action = &card.actions.as_ref().unwrap()[0];
        assert_eq!(action.id, VIEW);
        assert_eq!(card.card_action_ids.unwrap(), [VIEW]);
        for locale in ["zh_CN", "en_US"] {
            for text in [
                widget["Name"].as_str().unwrap(),
                widget["Description"].as_str().unwrap(),
                setting["Label"].as_str().unwrap(),
                setting["Tooltip"].as_str().unwrap(),
                &action.title,
            ] {
                let key = text.strip_prefix("i18n:").unwrap();
                assert!(!manifest["I18n"][locale][key].as_str().unwrap().is_empty());
            }
        }
    }

    #[test]
    fn uses_localized_weather_and_the_selected_unit() {
        let report = sample();
        let card = weather_card(&report, "", 123, &Labels::builtin(true), true);
        assert_eq!(card.title.as_deref(), Some("London"));
        assert_eq!(card.title_icon.unwrap(), format!("svg:{}", icon_svg("116")));
        assert_eq!(card.updated_at_ms, Some(123));
        let stats = card.stats.unwrap();
        assert_eq!(stats.len(), 3);
        assert_eq!(stats[0].value.as_deref(), Some("70°F"));
        assert_eq!(stats[0].label.as_deref(), Some("局部多云 · 体感 68°F"));
        assert!(stats[0]
            .tooltip
            .as_ref()
            .unwrap()
            .contains("湿度 55% · 东北偏北 7 mph"));
        assert_eq!(stats[1].label.as_deref(), Some("今天 · 小雨"));
        assert_eq!(stats[1].value.as_deref(), Some("57–72°F"));
        assert!(stats[1].tooltip.as_ref().unwrap().contains("降水 62%"));
        assert_eq!(stats[2].label.as_deref(), Some("周二 · 小雪"));
    }

    #[test]
    fn forecast_icons_follow_the_visible_condition_when_now_is_overcast() {
        let mut report = sample();
        report.current.point.code = "122".into();
        let card = weather_card(&report, "Soochow", 123, &Labels::builtin(false), false);
        let stats = card.stats.unwrap();
        assert_eq!(stats[0].icon, card.title_icon);
        for (metric, code) in stats.iter().zip(["122", "296", "326"]) {
            assert_eq!(
                metric.icon.as_ref().unwrap(),
                &format!("svg:{}", icon_svg(code))
            );
        }
        assert_ne!(stats[0].icon, stats[1].icon);
        assert_ne!(stats[1].icon, stats[2].icon);
    }

    #[test]
    fn partial_report_keeps_the_current_reading_and_omits_missing_ranges() {
        let mut report = sample();
        report.current.temp_f = None;
        report.current.feels_c = None;
        report.current.feels_f = None;
        report.days = vec![Default::default()];
        let card = weather_card(&report, "LHR", 1, &Labels::builtin(false), true);
        assert_eq!(card.title.as_deref(), Some("LHR"));
        let stats = card.stats.unwrap();
        assert_eq!(stats.len(), 1);
        assert_eq!(stats[0].value.as_deref(), Some("70°F"));
        assert_eq!(stats[0].label.as_deref(), Some("Partly cloudy"));
    }

    #[test]
    fn batches_instances_without_mixing_locations_or_resetting_cache_age() {
        let mut plugin = WeatherPlugin::default();
        let at = now_ms() - 5000;
        plugin
            .memory
            .insert(report_key("London", "en"), (at, sample()));
        let mut local = sample();
        local.name = "Boston".into();
        local.current.temp_c = Some(-3.0);
        plugin.memory.insert(report_key("", "en"), (at, local));
        let option = serde_json::from_value(json!({
            "Reason": "open",
            "Instances": [
                {"InstanceId": "one", "WidgetId": ID, "Settings": {"location":" London "}},
                {"InstanceId": "local", "WidgetId": ID, "Settings":null},
                {"InstanceId": "other", "WidgetId": "unknown"},
                {"InstanceId": "two", "WidgetId": ID, "Settings": {"location":"LONDON"}},
                {"InstanceId": "offline", "WidgetId": ID, "Settings": {"location":"Paris"}}
            ]
        }))
        .unwrap();
        let cards = plugin
            .get_widget_snapshots(&Context::default(), &WoxApi, option)
            .unwrap()
            .snapshots;
        assert_eq!(cards.len(), 4);
        assert_eq!(cards[0].instance_id, "one");
        assert_eq!(cards[0].updated_at_ms, Some(at));
        assert_eq!(cards[0].title.as_deref(), Some("London"));
        assert_eq!(cards[1].title.as_deref(), Some("Boston"));
        assert_eq!(
            cards[1].stats.as_ref().unwrap()[0].value.as_deref(),
            Some("-3°C")
        );
        assert_eq!(cards[2].instance_id, "two");
        assert_eq!(cards[2].title.as_deref(), Some("LONDON"));
        assert!(cards[3].error.is_some());
        assert!(cards[3].stats.is_none());
    }

    #[test]
    fn manual_refresh_bypasses_fresh_cache_without_erasing_it_on_failure() {
        let mut plugin = WeatherPlugin::default();
        let key = report_key("", "en");
        let at = now_ms();
        plugin.memory.insert(key.clone(), (at, sample()));
        let mut option: GetWidgetSnapshotsOption = serde_json::from_value(json!({
            "Reason": "manual",
            "Instances": [{"InstanceId": "local", "WidgetId": ID}]
        }))
        .unwrap();
        // The native test SDK has no network bridge, so only cache hits succeed.
        let manual = snapshots(&mut plugin, &Context::default(), &WoxApi, option.clone());
        assert!(manual.snapshots[0].error.is_some());
        option.reason = "open".into();
        let cached = snapshots(&mut plugin, &Context::default(), &WoxApi, option.clone());
        assert_eq!(cached.snapshots[0].updated_at_ms, Some(at));
        plugin.memory.insert(key, (at - CACHE_TTL_MS, sample()));
        let expired = snapshots(&mut plugin, &Context::default(), &WoxApi, option);
        assert!(expired.snapshots[0].error.is_some());
    }

    #[test]
    fn action_uses_instance_settings_even_on_cold_start() {
        let mut option = RunWidgetActionOption {
            widget_id: ID.into(),
            action_id: VIEW.into(),
            ..Default::default()
        };
        assert_eq!(action_query(&option).unwrap().query_text, "weather ");
        option
            .settings
            .insert("location".into(), " New York ".into());
        assert_eq!(
            action_query(&option).unwrap().query_text,
            "weather New York"
        );
        option.widget_id = "unknown".into();
        assert!(action_query(&option).is_none());
        option.widget_id = ID.into();
        option.action_id = "unknown".into();
        assert!(action_query(&option).is_none());
    }
}
