use std::{env, error::Error, fs, path::PathBuf};

use crossterm::style::Color;
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct Config {
    pub format: String,
    pub tick_ms: u64,
    pub digit_spacing: u16,
    pub glyph_on: String,
    pub glyph_off: String,
    pub show_off_segments: bool,
    pub blink_colon: bool,
    pub font: FontKind,
    pub padding: Padding,
    pub alignment: Alignment,
    pub colors: Colors,
    pub weather: WeatherConfig,
}

#[derive(Debug, Clone)]
pub struct Padding {
    pub horizontal: u16,
    pub vertical: u16,
}

#[derive(Debug, Clone)]
pub struct Alignment {
    pub horizontal: HorizontalAlign,
    pub vertical: VerticalAlign,
}

#[derive(Debug, Clone)]
pub enum HorizontalAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone)]
pub enum VerticalAlign {
    Top,
    Center,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub foreground: Option<Color>,
    pub background: Option<Color>,
    pub accent: Option<Color>,
    pub secondary: Option<Color>,
    pub duotone: bool,
}

#[derive(Debug, Clone, Copy)]
pub enum TempUnit {
    C,
    F,
}

#[derive(Debug, Clone)]
pub struct WeatherConfig {
    pub enabled: bool,
    pub latitude: f64,
    pub longitude: f64,
    pub refresh_secs: u64,
    pub unit: TempUnit,
    pub animate_ascii: bool,
    pub show_ascii: bool,
    pub show_icon: bool,
    pub show_summary: bool,
    pub show_location: bool,
    pub location_name: Option<String>,
    pub auto_locate: bool,
    pub geocode_query: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum FontKind {
    Rounded,
    Slim,
    Block,
    Mini,
}

#[derive(Debug, Deserialize)]
struct RawConfig {
    format: Option<String>,
    tick_ms: Option<u64>,
    digit_spacing: Option<u16>,
    glyph_on: Option<String>,
    glyph_off: Option<String>,
    show_off_segments: Option<bool>,
    blink_colon: Option<bool>,
    font: Option<String>,
    padding: Option<RawPadding>,
    alignment: Option<RawAlignment>,
    colors: Option<RawColors>,
    weather: Option<RawWeather>,
}

#[derive(Debug, Deserialize)]
struct RawPadding {
    horizontal: Option<u16>,
    vertical: Option<u16>,
}

impl Default for RawPadding {
    fn default() -> Self {
        Self {
            horizontal: Some(0),
            vertical: Some(0),
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawAlignment {
    horizontal: Option<String>,
    vertical: Option<String>,
}

impl Default for RawAlignment {
    fn default() -> Self {
        Self {
            horizontal: Some("center".to_string()),
            vertical: Some("center".to_string()),
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawColors {
    foreground: Option<String>,
    background: Option<String>,
    accent: Option<String>,
    secondary: Option<String>,
    duotone: Option<bool>,
}

impl Default for RawColors {
    fn default() -> Self {
        Self {
            foreground: Some("cyan".to_string()),
            background: None,
            accent: Some("yellow".to_string()),
            secondary: None,
            duotone: Some(false),
        }
    }
}

impl Default for RawConfig {
    fn default() -> Self {
        Self {
            format: Some("%H:%M:%S".to_string()),
            tick_ms: Some(1000),
            digit_spacing: Some(1),
            glyph_on: Some("█".to_string()),
            glyph_off: Some("░".to_string()),
            show_off_segments: Some(false),
            blink_colon: Some(true),
            font: Some("rounded".to_string()),
            padding: Some(RawPadding::default()),
            alignment: Some(RawAlignment::default()),
            colors: Some(RawColors::default()),
            weather: Some(RawWeather::default()),
        }
    }
}

impl Config {
    pub fn load(path: Option<&str>) -> Result<Self, Box<dyn Error>> {
        if let Some(p) = path {
            return Self::load_from_path(PathBuf::from(p));
        }

        if let Some(default_path) = default_config_path() {
            if default_path.exists() {
                return Self::load_from_path(default_path);
            }
        }

        if let Some(local_fallback) = local_fallback_path() {
            if local_fallback.exists() {
                return Self::load_from_path(local_fallback);
            }
        }

        Ok(Self::from_raw(RawConfig::default()))
    }

    fn from_raw(raw: RawConfig) -> Self {
        let padding_raw = raw.padding.unwrap_or_default();
        let alignment_raw = raw.alignment.unwrap_or_default();
        let colors_raw = raw.colors.unwrap_or_default();
        let weather_raw = raw.weather.unwrap_or_default();

        Self {
            format: raw.format.unwrap_or_else(|| "%H:%M:%S".to_string()),
            tick_ms: raw.tick_ms.unwrap_or(1000),
            digit_spacing: raw.digit_spacing.unwrap_or(1),
            glyph_on: raw.glyph_on.unwrap_or_else(|| "█".to_string()),
            glyph_off: raw.glyph_off.unwrap_or_else(|| "░".to_string()),
            show_off_segments: raw.show_off_segments.unwrap_or(false),
            blink_colon: raw.blink_colon.unwrap_or(true),
            font: parse_font(raw.font.as_deref()),
            padding: Padding {
                horizontal: padding_raw.horizontal.unwrap_or(0),
                vertical: padding_raw.vertical.unwrap_or(0),
            },
            alignment: Alignment {
                horizontal: match alignment_raw
                    .horizontal
                    .unwrap_or_else(|| "center".to_string())
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "left" => HorizontalAlign::Left,
                    "right" => HorizontalAlign::Right,
                    _ => HorizontalAlign::Center,
                },
                vertical: match alignment_raw
                    .vertical
                    .unwrap_or_else(|| "center".to_string())
                    .to_ascii_lowercase()
                    .as_str()
                {
                    "top" => VerticalAlign::Top,
                    "bottom" => VerticalAlign::Bottom,
                    _ => VerticalAlign::Center,
                },
            },
            colors: Colors {
                foreground: colors_raw.foreground.as_deref().and_then(parse_color),
                background: colors_raw.background.as_deref().and_then(parse_color),
                accent: colors_raw.accent.as_deref().and_then(parse_color),
                secondary: colors_raw.secondary.as_deref().and_then(parse_color),
                duotone: colors_raw.duotone.unwrap_or(false),
            },
            weather: WeatherConfig::from_raw(weather_raw),
        }
    }

    fn load_from_path(path: PathBuf) -> Result<Self, Box<dyn Error>> {
        let content = fs::read_to_string(&path)?;
        let raw: RawConfig = toml::from_str(&content)?;
        Ok(Self::from_raw(raw))
    }
}

fn default_config_path() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(PathBuf::from(xdg).join("ru-clock/ru-clock.conf"));
        }
    }

    if let Ok(home) = env::var("HOME") {
        return Some(PathBuf::from(home).join(".config/ru-clock/ru-clock.conf"));
    }

    None
}

fn local_fallback_path() -> Option<PathBuf> {
    for name in ["ru-clock.conf", "clock.toml"] {
        let candidate = PathBuf::from(name);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

fn parse_color(value: &str) -> Option<Color> {
    let lower = value.trim().to_ascii_lowercase();
    match lower.as_str() {
        "black" => Some(Color::Black),
        "red" => Some(Color::Red),
        "green" => Some(Color::Green),
        "yellow" => Some(Color::Yellow),
        "blue" => Some(Color::Blue),
        "magenta" => Some(Color::Magenta),
        "cyan" => Some(Color::Cyan),
        "white" => Some(Color::White),
        "grey" | "gray" => Some(Color::Grey),
        "darkgrey" | "darkgray" => Some(Color::DarkGrey),
        _ => {
            // Hex colors: #RRGGBB
            if let Some(stripped) = lower.strip_prefix('#') {
                if stripped.len() == 6 {
                    if let (Ok(r), Ok(g), Ok(b)) = (
                        u8::from_str_radix(&stripped[0..2], 16),
                        u8::from_str_radix(&stripped[2..4], 16),
                        u8::from_str_radix(&stripped[4..6], 16),
                    ) {
                        return Some(Color::Rgb { r, g, b });
                    }
                }
            }
            None
        }
    }
}

fn parse_font(value: Option<&str>) -> FontKind {
    match value
        .unwrap_or("rounded")
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "slim" | "thin" => FontKind::Slim,
        "block" | "square" => FontKind::Block,
        "mini" | "tiny" => FontKind::Mini,
        _ => FontKind::Rounded,
    }
}

#[derive(Debug, Deserialize)]
struct RawWeather {
    enabled: Option<bool>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    refresh_secs: Option<u64>,
    unit: Option<String>,
    animate_ascii: Option<bool>,
    show_ascii: Option<bool>,
    show_icon: Option<bool>,
    show_summary: Option<bool>,
    show_location: Option<bool>,
    location_name: Option<String>,
    auto_locate: Option<bool>,
    geocode_query: Option<String>,
}

impl Default for RawWeather {
    fn default() -> Self {
        Self {
            enabled: Some(false),
            latitude: Some(0.0),
            longitude: Some(0.0),
            refresh_secs: Some(900),
            unit: Some("c".to_string()),
            animate_ascii: Some(true),
            show_ascii: Some(true),
            show_icon: Some(true),
            show_summary: Some(true),
            show_location: Some(false),
            location_name: None,
            auto_locate: Some(false),
            geocode_query: None,
        }
    }
}

impl WeatherConfig {
    fn from_raw(raw: RawWeather) -> Self {
        Self {
            enabled: raw.enabled.unwrap_or(false),
            latitude: raw.latitude.unwrap_or(0.0),
            longitude: raw.longitude.unwrap_or(0.0),
            refresh_secs: raw.refresh_secs.unwrap_or(900),
            unit: parse_unit(raw.unit.as_deref()),
            animate_ascii: raw.animate_ascii.unwrap_or(true),
            show_ascii: raw.show_ascii.unwrap_or(true),
            show_icon: raw.show_icon.unwrap_or(true),
            show_summary: raw.show_summary.unwrap_or(true),
            show_location: raw.show_location.unwrap_or(false),
            location_name: raw.location_name,
            auto_locate: raw.auto_locate.unwrap_or(false),
            geocode_query: raw.geocode_query,
        }
    }
}

fn parse_unit(value: Option<&str>) -> TempUnit {
    match value.unwrap_or("c").trim().to_ascii_lowercase().as_str() {
        "f" | "fahrenheit" => TempUnit::F,
        _ => TempUnit::C,
    }
}
