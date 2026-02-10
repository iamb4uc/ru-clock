use std::time::Duration;

use reqwest::blocking::Client;
use serde::Deserialize;

use crate::config::{TempUnit, WeatherConfig};

#[derive(Debug, Clone)]
pub struct WeatherData {
    pub temp_c: f64,
    pub code: i32,
}

pub fn fetch(config: &WeatherConfig) -> Result<WeatherData, String> {
    let client = Client::builder()
        .user_agent("ru-clock/0.1 (+https://github.com/)")
        .timeout(Duration::from_secs(6))
        .build()
        .map_err(|e| format!("client: {e}"))?;

    let url = "https://api.open-meteo.com/v1/forecast";
    let resp = client
        .get(url)
        .query(&[
            ("latitude", config.latitude.to_string()),
            ("longitude", config.longitude.to_string()),
            (
                "current",
                "temperature_2m,apparent_temperature,weather_code".to_string(),
            ),
            ("timezone", "auto".to_string()),
        ])
        .send()
        .map_err(|e| format!("network: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        return Err(format!("http {status}"));
    }

    let body: ApiResponse = resp.json().map_err(|e| format!("parse: {e}"))?;
    let (temp_c, code) = body
        .current
        .and_then(|c| Some((c.temperature_2m?, c.weather_code?)))
        .or_else(|| {
            body.current_weather
                .and_then(|c| Some((c.temperature?, c.weathercode?)))
        })
        .ok_or_else(|| "missing fields".to_string())?;

    Ok(WeatherData { temp_c, code })
}

pub fn render_lines(
    data: Option<&WeatherData>,
    cfg: &WeatherConfig,
    error: Option<&str>,
    tick: u64,
) -> Vec<String> {
    if let Some(err) = error {
        return vec![format!("weather: {err}")];
    }

    if let Some(data) = data {
        let mut out: Vec<String> = Vec::new();

        if cfg.show_ascii {
            let block = ascii_block(data.code, tick, cfg.animate_ascii);
            for line in block {
                out.push(line);
            }
        }

        let temp = match cfg.unit {
            TempUnit::C => data.temp_c,
            TempUnit::F => c_to_f(data.temp_c),
        };
        let unit_label = match cfg.unit {
            TempUnit::C => "°C",
            TempUnit::F => "°F",
        };
        let desc = describe_code(data.code);

        let mut parts: Vec<String> = Vec::new();
        if cfg.show_icon {
            parts.push(ascii_icon(data.code).to_string());
        }
        parts.push(format!("{temp:.1}{unit_label}"));
        if cfg.show_summary {
            parts.push(desc.to_string());
        }
        if cfg.show_location {
            let loc = cfg
                .location_name
                .clone()
                .unwrap_or_else(|| format!("{:.2},{:.2}", cfg.latitude, cfg.longitude));
            parts.push(loc);
        }

        out.push(parts.join("  "));
        return out;
    }

    vec!["weather: …".to_string()]
}

fn c_to_f(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

#[derive(Debug, Deserialize)]
struct ApiResponse {
    current: Option<Current>,
    current_weather: Option<CurrentWeather>,
}

#[derive(Debug, Deserialize)]
struct Current {
    temperature_2m: Option<f64>,
    weather_code: Option<i32>,
}

#[derive(Debug, Deserialize)]
struct CurrentWeather {
    temperature: Option<f64>,
    weathercode: Option<i32>,
}

fn describe_code(code: i32) -> &'static str {
    match code {
        0 => "Clear sky",
        1 | 2 => "Mostly clear",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 => "Snow",
        77 => "Snow grains",
        80 | 81 | 82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm + hail",
        _ => "Weather",
    }
}

fn ascii_icon(code: i32) -> &'static str {
    match code {
        0 => "SUN",
        1 | 2 => "SUN/CLD",
        3 => "CLOUD",
        45 | 48 => "FOG",
        51 | 53 | 55 => "DRZL",
        56 | 57 => "FZ DRZL",
        61 | 63 | 65 => "RAIN",
        66 | 67 => "FZ RAIN",
        71 | 73 | 75 => "SNOW",
        77 => "SNW GRN",
        80 | 81 | 82 => "SHWRS",
        85 | 86 => "SN SHW",
        95 => "T-STORM",
        96 | 99 => "TSTORM+",
        _ => "WX",
    }
}

fn ascii_block(code: i32, tick: u64, animate: bool) -> Vec<String> {
    let kind = categorize(code);
    let frame = if animate { (tick % 4) as usize } else { 0 };
    match kind {
        WeatherKind::Clear => vec![
            "   \\   /   ".to_string(),
            "    .-.    ".to_string(),
            "-- (   ) --".to_string(),
            "    `-`    ".to_string(),
            "   /   \\   ".to_string(),
        ],
        WeatherKind::Partly => vec![
            "   \\  /    ".to_string(),
            " _ /\"\".-.  ".to_string(),
            "   \\_(   ).".to_string(),
            "   /(___(__)".to_string(),
            "            ".to_string(),
        ],
        WeatherKind::Cloudy => vec![
            "     .--.   ".to_string(),
            "  .-(    ). ".to_string(),
            " (___.__)__)".to_string(),
            "            ".to_string(),
            "            ".to_string(),
        ],
        WeatherKind::Rain => {
            let drops_a = "  '  '  '  ";
            let drops_b = "   ' ' '   ";
            let drops = if frame % 2 == 0 { drops_a } else { drops_b };
            vec![
                "     .--.   ".to_string(),
                "  .-(    ). ".to_string(),
                " (___.__)__)".to_string(),
                drops.to_string(),
                drops.to_string(),
            ]
        }
        WeatherKind::Snow => {
            let flake_a = "  *  *  *  ";
            let flake_b = " *  *  *   ";
            let flakes = if frame % 2 == 0 { flake_a } else { flake_b };
            vec![
                "     .--.   ".to_string(),
                "  .-(    ). ".to_string(),
                " (___.__)__)".to_string(),
                flakes.to_string(),
                flakes.to_string(),
            ]
        }
        WeatherKind::Thunder => {
            let bolt = if frame % 2 == 0 {
                "    ⚡⚡⚡    "
            } else {
                "     ⚡     "
            };
            let trail = if frame % 2 == 0 {
                "   / / /    "
            } else {
                "    / /     "
            };
            vec![
                "     .--.   ".to_string(),
                "  .-(    ). ".to_string(),
                " (___.__)__)".to_string(),
                trail.to_string(),
                bolt.to_string(),
            ]
        }
        WeatherKind::Fog => {
            let base = ["~  ~  ~  ~ ", " ~  ~  ~  ~"];
            let top = base[(frame % 2) as usize];
            let mid = base[((frame + 1) % 2) as usize];
            vec![
                top.to_string(),
                mid.to_string(),
                top.to_string(),
                mid.to_string(),
                top.to_string(),
            ]
        }
        WeatherKind::Unknown => vec![
            "   ???     ".to_string(),
            "   ???     ".to_string(),
            "   ???     ".to_string(),
            "           ".to_string(),
            "           ".to_string(),
        ],
    }
}

#[derive(Debug, Clone, Copy)]
enum WeatherKind {
    Clear,
    Partly,
    Cloudy,
    Rain,
    Thunder,
    Snow,
    Fog,
    Unknown,
}

fn categorize(code: i32) -> WeatherKind {
    match code {
        0 => WeatherKind::Clear,
        1 | 2 => WeatherKind::Partly,
        3 => WeatherKind::Cloudy,
        45 | 48 => WeatherKind::Fog,
        51 | 53 | 55 | 56 | 57 | 61 | 63 | 65 | 66 | 67 | 80 | 81 | 82 => WeatherKind::Rain,
        71 | 73 | 75 | 77 | 85 | 86 => WeatherKind::Snow,
        95 | 96 | 99 => WeatherKind::Thunder,
        _ => WeatherKind::Unknown,
    }
}
