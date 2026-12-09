# Wox.Plugin.Weather

Current weather and a 7-day forecast from [wttr.in](https://wttr.in), as a Rust WASM plugin for [Wox](https://github.com/Wox-launcher/Wox).

## Usage

- `weather` or `wt` — weather for your network location
- `weather Beijing` / `wt London` — weather for a city, region or airport code

The first row is the current weather; the following rows are the forecast days. Actions: copy a summary, open the wttr.in page.
Results are cached for 10 minutes. The plugin also exposes a `get_weather` plugin tool (`location` optional).

## Settings

- **Temperature unit** — Celsius (km/h) or Fahrenheit (mph).

## Build

```
make test      # cargo test
make package   # builds wasm32-wasip1 and creates wox.plugin.weather.wox
```

Requires the `wasm32-wasip1` Rust target (`rustup target add wasm32-wasip1`).
