# Wox.Plugin.Weather

Current weather and up to seven days of forecasts from [wttr.in](https://wttr.in), as a Rust WASM plugin for [Wox](https://github.com/Wox-launcher/Wox).

## Usage

- `weather` or `wt` — weather for your network location
- `weather Beijing` / `wt London` — weather for a city, region or airport code

The first row shows current conditions. Each following row shows the forecast for one day. You can copy a summary or open the wttr.in page.
Results are cached for 10 minutes. The plugin also exposes a `get_weather` plugin tool (`location` optional).

## Homepage widget

In a Wox build with homepage widgets, open **Settings → UI → Homepage → Manage widgets** and add **Weather and forecast**. Enter a city, region or airport code in **Location**, or leave it blank to use your network location. Add a separate card for each place.

The card shows the current temperature and conditions first, followed by daily lows and highs. On Wox builds with per-reading icons, the header follows the visible day on narrow cards. Wider cards show the matching weather icon beside each reading. Hover for wind, humidity or precipitation chances. Click the card or press Enter to open the full forecast in Wox.

Cards use the plugin’s temperature unit and refresh every 10 minutes. Manual refresh requests new data. A temporary network failure keeps the last successful reading visible.

## Settings

- **Temperature unit** — Celsius (km/h) or Fahrenheit (mph).

## Build

```
make test      # cargo test
make package   # builds wasm32-wasip1 and creates wox.plugin.weather.wox
```

Requires the `wasm32-wasip1` Rust target (`rustup target add wasm32-wasip1`). Cargo uses a pinned Wox Git revision for the homepage widget API, which is missing from the published 0.1.2 SDK.
