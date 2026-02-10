mod config;
mod digits;
mod geocode;
mod weather;

use std::{
    error::Error,
    io::{Write, stdout},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use chrono::Timelike;
use config::{Config, FontKind};
use crossterm::{
    ExecutableCommand, QueueableCommand, cursor,
    event::{self, Event, KeyCode, KeyEvent},
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal,
};
use digits::{Line, Segment, content_dimensions, render_segments};
use weather::{WeatherData, render_lines};

struct CliArgs {
    config_path: Option<String>,
}

struct UiState {
    compact_backup: Option<Config>,
    profile_idx: usize,
}

struct FrameCache {
    lines: Vec<String>,
    size: (u16, u16),
    colors: config::Colors,
    start: (u16, u16),
}

struct Profile {
    _name: &'static str,
    fg: Color,
    secondary: Option<Color>,
    accent: Color,
    bg: Option<Color>,
    font: FontKind,
    glyph_on: &'static str,
    glyph_off: &'static str,
    duotone: bool,
}

struct WeatherState {
    last_fetch: Option<Instant>,
    data: Option<WeatherData>,
    error: Option<String>,
}

impl WeatherState {
    fn new() -> Self {
        Self {
            last_fetch: None,
            data: None,
            error: None,
        }
    }

    fn should_fetch(&self, cfg: &Config) -> bool {
        if !cfg.weather.enabled {
            return false;
        }
        match self.last_fetch {
            None => true,
            Some(t) => t.elapsed() >= Duration::from_secs(cfg.weather.refresh_secs.max(60)),
        }
    }

    fn fetch_now(&mut self, cfg: &Config) {
        match weather::fetch(&cfg.weather) {
            Ok(data) => {
                self.data = Some(data);
                self.error = None;
            }
            Err(err) => {
                self.error = Some(err);
            }
        }
        self.last_fetch = Some(Instant::now());
    }

    fn lines(&self, cfg: &Config, tick: u64) -> Option<Vec<Line>> {
        if !cfg.weather.enabled {
            return None;
        }
        let lines = render_lines(
            self.data.as_ref(),
            &cfg.weather,
            self.error.as_deref(),
            tick,
        );
        let converted: Vec<Line> = lines
            .into_iter()
            .map(|text| {
                vec![Segment {
                    text,
                    accent: false,
                    alt: false,
                }]
            })
            .collect();
        Some(converted)
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = parse_args();
    let mut cfg = Config::load(cli.config_path.as_deref())?;
    if cfg.weather.auto_locate {
        if let Some(msg) = try_geocode(&mut cfg) {
            eprintln!("{msg}");
        }
    }

    let profiles = profiles();
    let mut ui = UiState {
        compact_backup: None,
        profile_idx: 0,
    };
    let mut weather_state = WeatherState::new();

    let _guard = TerminalGuard;
    terminal::enable_raw_mode()?;

    let mut stdout = stdout();
    stdout.execute(cursor::Hide)?;
    if let Some(bg) = cfg.colors.background {
        stdout.execute(SetBackgroundColor(bg))?;
    }
    stdout.execute(terminal::Clear(terminal::ClearType::All))?;

    let shutdown = Arc::new(AtomicBool::new(false));
    {
        let shutdown = shutdown.clone();
        ctrlc::set_handler(move || {
            shutdown.store(true, Ordering::SeqCst);
        })?;
    }

    let tick = Duration::from_millis(cfg.tick_ms.max(16));
    let mut frame: u64 = 0;
    let mut cache: Option<FrameCache> = None;

    while !shutdown.load(Ordering::SeqCst) {
        if event::poll(Duration::from_millis(0))? {
            if let Event::Key(KeyEvent { code, .. }) = event::read()? {
                match code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char(c) => {
                        apply_hotkey(&mut cfg, &mut ui, &profiles, c, &mut weather_state)
                    }
                    _ => {}
                }
            }
        }

        let now = chrono::Local::now();
        let display = now.format(&cfg.format).to_string();
        let colon_on = if cfg.blink_colon {
            now.second() % 2 == 0
        } else {
            true
        };

        if weather_state.should_fetch(&cfg) {
            weather_state.fetch_now(&cfg);
        }

        let mut lines = render_segments(&display, &cfg, colon_on);

        if let Some(weather_lines) = weather_state.lines(&cfg, frame) {
            // spacer row for breathing room
            lines.push(vec![Segment {
                text: String::new(),
                accent: false,
                alt: false,
            }]);
            lines.extend(weather_lines);
        }

        draw(&mut stdout, &lines, &cfg, &mut cache)?;

        stdout.flush()?;
        thread::sleep(tick);
        frame = frame.wrapping_add(1);
    }

    Ok(())
}

fn draw<W: Write>(
    out: &mut W,
    lines: &[Line],
    cfg: &Config,
    cache: &mut Option<FrameCache>,
) -> std::io::Result<()> {
    let (term_w, term_h) = terminal::size()?;
    let (content_w, content_h) = content_dimensions(lines);

    let usable_w = term_w.saturating_sub(cfg.padding.horizontal.saturating_mul(2));
    let usable_h = term_h.saturating_sub(cfg.padding.vertical.saturating_mul(2));

    let x_inside = match cfg.alignment.horizontal {
        config::HorizontalAlign::Left => 0,
        config::HorizontalAlign::Right => usable_w.saturating_sub(content_w),
        config::HorizontalAlign::Center => usable_w.saturating_sub(content_w) / 2,
    };
    let y_inside = match cfg.alignment.vertical {
        config::VerticalAlign::Top => 0,
        config::VerticalAlign::Bottom => usable_h.saturating_sub(content_h),
        config::VerticalAlign::Center => usable_h.saturating_sub(content_h) / 2,
    };

    let start_x = cfg.padding.horizontal.saturating_add(x_inside);
    let start_y = cfg.padding.vertical.saturating_add(y_inside);

    let flat: Vec<String> = lines
        .iter()
        .map(|line| line.iter().map(|s| s.text.clone()).collect())
        .collect();

    if let Some(prev) = cache {
        if prev.size == (term_w, term_h)
            && prev.start == (start_x, start_y)
            && prev.colors == cfg.colors
            && prev.lines == flat
        {
            return Ok(());
        }
    }

    let need_full = match cache {
        None => true,
        Some(prev) => {
            prev.size != (term_w, term_h)
                || prev.start != (start_x, start_y)
                || prev.colors != cfg.colors
                || prev.lines.len() != flat.len()
        }
    };

    if need_full {
        if let Some(bg) = cfg.colors.background {
            out.queue(SetBackgroundColor(bg))?;
        }
        out.queue(cursor::MoveTo(0, 0))?;
        out.queue(terminal::Clear(terminal::ClearType::All))?;
        for (row_idx, line) in lines.iter().enumerate() {
            draw_line(out, line, cfg, start_x, start_y + row_idx as u16)?;
        }
    } else if let Some(prev) = cache {
        for (row_idx, line) in lines.iter().enumerate() {
            let new_txt = &flat[row_idx];
            if prev
                .lines
                .get(row_idx)
                .map(|s| s != new_txt)
                .unwrap_or(true)
            {
                draw_line(out, line, cfg, start_x, start_y + row_idx as u16)?;
            }
        }
    }

    *cache = Some(FrameCache {
        lines: flat,
        size: (term_w, term_h),
        colors: cfg.colors,
        start: (start_x, start_y),
    });

    out.queue(ResetColor)?;
    Ok(())
}

fn draw_line<W: Write>(
    out: &mut W,
    line: &Line,
    cfg: &Config,
    x: u16,
    y: u16,
) -> std::io::Result<()> {
    out.queue(cursor::MoveTo(x, y))?;
    out.queue(terminal::Clear(terminal::ClearType::CurrentLine))?;
    let mut current_fg = None;
    for segment in line {
        let target_fg = if segment.accent {
            cfg.colors.accent.or(cfg.colors.foreground)
        } else if cfg.colors.duotone && segment.alt {
            cfg.colors.secondary.or(cfg.colors.foreground)
        } else {
            cfg.colors.foreground
        };

        if target_fg != current_fg {
            match target_fg {
                Some(color) => out.queue(SetForegroundColor(color))?,
                None => out.queue(ResetColor)?,
            };
            current_fg = target_fg;
        }

        out.queue(Print(&segment.text))?;
    }
    Ok(())
}

fn parse_args() -> CliArgs {
    let mut args = std::env::args().skip(1);
    let mut config_path = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-c" | "--config" => {
                if let Some(path) = args.next() {
                    config_path = Some(path);
                } else {
                    eprintln!("Error: --config <path> is required when using --config.");
                    eprintln!("{}", usage());
                    std::process::exit(1);
                }
            }
            "-h" | "--help" => {
                println!("{}", usage());
                std::process::exit(0);
            }
            _ => {
                eprintln!("Unknown argument: {arg}\n");
                eprintln!("{}", usage());
                std::process::exit(1);
            }
        }
    }

    CliArgs { config_path }
}

fn usage() -> String {
    "ru-clock\n\nUsage:\n  ru-clock [--config <path>]\n\nFlags:\n  -c, --config <path>   point to a config file (.conf/.toml)\n  -h, --help            this message\n\nWhere it looks for config:\n  1) --config if you set it\n  2) $XDG_CONFIG_HOME/ru-clock/ru-clock.conf (or ~/.config/ru-clock/ru-clock.conf)\n  3) ru-clock.conf or clock.toml in the current dir\n  4) built-in defaults\n\nWeather: set [weather] in the config (Open-Meteo, no API key). show_ascii/icon/summary/location/animate toggles are all fair game.\n".to_string()
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
        let mut stdout = stdout();
        let _ = stdout.execute(cursor::Show);
        let _ = stdout.execute(ResetColor);
        let _ = stdout.execute(terminal::Clear(terminal::ClearType::All));
        let _ = stdout.execute(cursor::MoveTo(0, 0));
    }
}

fn apply_hotkey(
    cfg: &mut Config,
    ui: &mut UiState,
    profiles: &[Profile],
    ch: char,
    weather_state: &mut WeatherState,
) {
    match ch.to_ascii_lowercase() {
        'b' => cfg.blink_colon = !cfg.blink_colon,
        'f' => cfg.font = cycle_font(cfg.font),
        'w' => {
            cfg.weather.enabled = !cfg.weather.enabled;
            if cfg.weather.enabled {
                weather_state.last_fetch = None;
            }
        }
        'a' => cfg.weather.show_ascii = !cfg.weather.show_ascii,
        'm' => cfg.weather.animate_ascii = !cfg.weather.animate_ascii,
        'i' => cfg.weather.show_icon = !cfg.weather.show_icon,
        's' => cfg.weather.show_summary = !cfg.weather.show_summary,
        'l' => cfg.weather.show_location = !cfg.weather.show_location,
        'x' => toggle_compact(cfg, ui),
        'p' => {
            ui.profile_idx = (ui.profile_idx + 1) % profiles.len();
            apply_profile(cfg, &profiles[ui.profile_idx]);
        }
        'g' => {
            if let Some(msg) = try_geocode(cfg) {
                weather_state.error = Some(msg);
            } else {
                weather_state.last_fetch = None;
            }
        }
        _ => {}
    }
}

fn cycle_font(current: FontKind) -> FontKind {
    match current {
        FontKind::Rounded => FontKind::Slim,
        FontKind::Slim => FontKind::Block,
        FontKind::Block => FontKind::Mini,
        FontKind::Mini => FontKind::Rounded,
    }
}

fn toggle_compact(cfg: &mut Config, ui: &mut UiState) {
    if ui.compact_backup.is_none() {
        ui.compact_backup = Some(cfg.clone());
        cfg.font = FontKind::Mini;
        cfg.digit_spacing = 1;
        cfg.weather.show_ascii = false;
        cfg.weather.show_summary = true;
        cfg.weather.show_icon = true;
        cfg.weather.show_location = false;
    } else if let Some(old) = ui.compact_backup.take() {
        *cfg = old;
    }
}

fn apply_profile(cfg: &mut Config, profile: &Profile) {
    cfg.colors.foreground = Some(profile.fg);
    cfg.colors.secondary = profile.secondary;
    cfg.colors.accent = Some(profile.accent);
    cfg.colors.background = profile.bg;
    cfg.colors.duotone = profile.duotone;
    cfg.font = profile.font;
    cfg.glyph_on = profile.glyph_on.to_string();
    cfg.glyph_off = profile.glyph_off.to_string();
}

fn profiles() -> Vec<Profile> {
    vec![
        Profile {
            _name: "Mono Minimal",
            fg: Color::White,
            secondary: None,
            accent: Color::Grey,
            bg: None,
            font: FontKind::Slim,
            glyph_on: "█",
            glyph_off: " ",
            duotone: false,
        },
        Profile {
            _name: "Synthwave",
            fg: Color::Cyan,
            secondary: Some(Color::Magenta),
            accent: Color::Yellow,
            bg: None,
            font: FontKind::Rounded,
            glyph_on: "█",
            glyph_off: " ",
            duotone: true,
        },
        Profile {
            _name: "High Contrast",
            fg: Color::White,
            secondary: Some(Color::Yellow),
            accent: Color::Red,
            bg: Some(Color::Black),
            font: FontKind::Block,
            glyph_on: "█",
            glyph_off: "░",
            duotone: true,
        },
    ]
}

fn try_geocode(cfg: &mut Config) -> Option<String> {
    let query = cfg
        .weather
        .geocode_query
        .clone()
        .or_else(|| cfg.weather.location_name.clone())
        .unwrap_or_default();
    if query.trim().is_empty() {
        return Some("geocode: set weather.geocode_query or location_name to use 'g'".to_string());
    }
    match geocode::geocode(&query) {
        Ok(Some((lat, lon, name))) => {
            cfg.weather.latitude = lat;
            cfg.weather.longitude = lon;
            if cfg.weather.show_location {
                cfg.weather.location_name = Some(name);
            }
            None
        }
        Ok(None) => Some("geocode: no results".to_string()),
        Err(e) => Some(format!("geocode: {e}")),
    }
}
