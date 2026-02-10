use crate::config::{Config, FontKind};

#[derive(Clone, Copy)]
pub struct FontSpec {
    digits: &'static [&'static [&'static [u8]]; 10],
    colon: &'static [&'static [u8]],
    height: usize,
}

#[derive(Debug, Clone)]
pub struct Segment {
    pub text: String,
    pub accent: bool,
    pub alt: bool,
}

pub type Line = Vec<Segment>;

pub fn render_segments(display: &str, cfg: &Config, colon_on: bool) -> Vec<Line> {
    let font = font_spec(cfg.font);
    let spacing = " ".repeat(cfg.digit_spacing as usize);
    let mut lines: Vec<Line> = vec![Vec::new(); font.height];

    for (idx, ch) in display.chars().enumerate() {
        if idx > 0 && !spacing.is_empty() {
            for line in &mut lines {
                line.push(Segment {
                    text: spacing.clone(),
                    accent: false,
                    alt: false,
                });
            }
        }

        match ch {
            '0'..='9' => append_digit(&mut lines, ch, cfg, &font, idx),
            ':' => append_colon(&mut lines, cfg, &font, colon_on),
            ' ' => append_space(&mut lines, &font),
            _ => append_unknown(&mut lines, cfg, &font),
        }
    }

    lines
}

pub fn content_dimensions(lines: &[Line]) -> (u16, u16) {
    let width = lines
        .iter()
        .map(|line| {
            line.iter()
                .map(|seg| seg.text.chars().count())
                .sum::<usize>()
        })
        .max()
        .unwrap_or(0);
    (width as u16, lines.len() as u16)
}

fn append_digit(lines: &mut [Line], ch: char, cfg: &Config, font: &FontSpec, pos: usize) {
    let digit_idx = ch.to_digit(10).unwrap_or(0) as usize;
    let pattern = font.digits[digit_idx];
    for (row, line) in lines.iter_mut().enumerate() {
        let row_pattern = pattern[row];
        let mut buf = String::new();
        for &val in row_pattern {
            if val == 1 {
                buf.push_str(&cfg.glyph_on);
            } else if cfg.show_off_segments {
                buf.push_str(&cfg.glyph_off);
            } else {
                buf.push(' ');
            }
        }
        line.push(Segment {
            text: buf,
            accent: false,
            alt: pos % 2 == 1,
        });
    }
}

fn append_colon(lines: &mut [Line], cfg: &Config, font: &FontSpec, colon_on: bool) {
    for (row, line) in lines.iter_mut().enumerate() {
        let row_pattern = font.colon[row];
        let mut buf = String::new();
        for &val in row_pattern {
            if val == 1 && colon_on {
                buf.push_str(&cfg.glyph_on);
            } else if cfg.show_off_segments {
                buf.push_str(&cfg.glyph_off);
            } else {
                buf.push(' ');
            }
        }
        line.push(Segment {
            text: buf,
            accent: true,
            alt: false,
        });
    }
}

fn append_space(lines: &mut [Line], font: &FontSpec) {
    for line in lines.iter_mut() {
        line.push(Segment {
            text: " ".repeat(font_width(font)),
            accent: false,
            alt: false,
        });
    }
}

fn append_unknown(lines: &mut [Line], cfg: &Config, font: &FontSpec) {
    // simple "?" placeholder scaled to the font width (pad if needed)
    let pattern = [[1, 1, 1], [0, 0, 1], [0, 1, 0], [0, 0, 0], [0, 1, 0]];
    let height = lines.len().min(pattern.len());

    for row in 0..height {
        let mut buf = String::new();
        let row_pattern = &pattern[row];
        for &val in row_pattern {
            if val == 1 {
                buf.push_str(&cfg.glyph_on);
            } else if cfg.show_off_segments {
                buf.push_str(&cfg.glyph_off);
            } else {
                buf.push(' ');
            }
        }
        // pad to font width if pattern is narrower
        let needed = font_width(font).saturating_sub(buf.chars().count());
        if needed > 0 {
            buf.push_str(&" ".repeat(needed));
        }
        lines[row].push(Segment {
            text: buf,
            accent: false,
            alt: false,
        });
    }
}

fn font_width(font: &FontSpec) -> usize {
    font.digits[0][0].len()
}

pub fn font_spec(kind: FontKind) -> FontSpec {
    match kind {
        FontKind::Rounded => FontSpec {
            digits: &ROUNDED_DIGITS,
            colon: &ROUNDED_COLON,
            height: 7,
        },
        FontKind::Slim => FontSpec {
            digits: &SLIM_DIGITS,
            colon: &SLIM_COLON,
            height: 5,
        },
        FontKind::Block => FontSpec {
            digits: &BLOCK_DIGITS,
            colon: &SLIM_COLON,
            height: 5,
        },
        FontKind::Mini => FontSpec {
            digits: &MINI_DIGITS,
            colon: &MINI_COLON,
            height: 3,
        },
    }
}

// --- Font definitions ------------------------------------------------------

const SLIM_DIGITS: [&[&[u8]]; 10] = [
    &[&[1, 1, 1], &[1, 0, 1], &[1, 0, 1], &[1, 0, 1], &[1, 1, 1]],
    &[&[0, 1, 0], &[0, 1, 0], &[0, 1, 0], &[0, 1, 0], &[0, 1, 0]],
    &[&[1, 1, 1], &[0, 0, 1], &[1, 1, 1], &[1, 0, 0], &[1, 1, 1]],
    &[&[1, 1, 1], &[0, 0, 1], &[1, 1, 1], &[0, 0, 1], &[1, 1, 1]],
    &[&[1, 0, 1], &[1, 0, 1], &[1, 1, 1], &[0, 0, 1], &[0, 0, 1]],
    &[&[1, 1, 1], &[1, 0, 0], &[1, 1, 1], &[0, 0, 1], &[1, 1, 1]],
    &[&[1, 1, 1], &[1, 0, 0], &[1, 1, 1], &[1, 0, 1], &[1, 1, 1]],
    &[&[1, 1, 1], &[0, 0, 1], &[0, 0, 1], &[0, 0, 1], &[0, 0, 1]],
    &[&[1, 1, 1], &[1, 0, 1], &[1, 1, 1], &[1, 0, 1], &[1, 1, 1]],
    &[&[1, 1, 1], &[1, 0, 1], &[1, 1, 1], &[0, 0, 1], &[1, 1, 1]],
];

const BLOCK_DIGITS: [&[&[u8]]; 10] = [
    &[&[1, 1, 1], &[1, 0, 1], &[1, 0, 1], &[1, 0, 1], &[1, 1, 1]],
    &[&[0, 1, 0], &[1, 1, 0], &[0, 1, 0], &[0, 1, 0], &[1, 1, 1]],
    &[&[1, 1, 1], &[0, 0, 1], &[0, 1, 0], &[1, 0, 0], &[1, 1, 1]],
    &[&[1, 1, 0], &[0, 0, 1], &[0, 1, 1], &[0, 0, 1], &[1, 1, 0]],
    &[&[1, 0, 1], &[1, 0, 1], &[1, 1, 1], &[0, 0, 1], &[0, 0, 1]],
    &[&[1, 1, 1], &[1, 0, 0], &[1, 1, 1], &[0, 0, 1], &[1, 1, 1]],
    &[&[0, 1, 1], &[1, 0, 0], &[1, 1, 1], &[1, 0, 1], &[0, 1, 1]],
    &[&[1, 1, 1], &[0, 0, 1], &[0, 1, 0], &[1, 0, 0], &[1, 0, 0]],
    &[&[0, 1, 0], &[1, 0, 1], &[0, 1, 0], &[1, 0, 1], &[0, 1, 0]],
    &[&[0, 1, 1], &[1, 0, 1], &[0, 1, 1], &[0, 0, 1], &[1, 1, 0]],
];

const SLIM_COLON: [&[u8]; 5] = [&[0], &[1], &[0], &[1], &[0]];

const MINI_DIGITS: [&[&[u8]]; 10] = [
    &[&[1, 1, 1], &[1, 0, 1], &[1, 1, 1]],
    &[&[0, 1, 0], &[0, 1, 0], &[0, 1, 0]],
    &[&[1, 1, 1], &[0, 1, 1], &[1, 1, 0]],
    &[&[1, 1, 1], &[0, 1, 1], &[1, 1, 1]],
    &[&[1, 0, 1], &[1, 1, 1], &[0, 0, 1]],
    &[&[1, 1, 1], &[1, 1, 0], &[0, 1, 1]],
    &[&[1, 1, 1], &[1, 1, 0], &[1, 1, 1]],
    &[&[1, 1, 1], &[0, 0, 1], &[0, 0, 1]],
    &[&[1, 1, 1], &[1, 1, 1], &[1, 1, 1]],
    &[&[1, 1, 1], &[1, 1, 1], &[0, 1, 1]],
];

const MINI_COLON: [&[u8]; 3] = [&[0], &[1], &[1]];

const ROUNDED_DIGITS: [&[&[u8]]; 10] = [
    // 0
    &[
        &[0, 1, 1, 1, 0],
        &[1, 1, 0, 1, 1],
        &[1, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[1, 1, 0, 1, 1],
        &[0, 1, 1, 1, 0],
    ],
    // 1
    &[
        &[0, 0, 1, 0, 0],
        &[0, 1, 1, 0, 0],
        &[0, 0, 1, 0, 0],
        &[0, 0, 1, 0, 0],
        &[0, 0, 1, 0, 0],
        &[0, 0, 1, 0, 0],
        &[0, 1, 1, 1, 0],
    ],
    // 2
    &[
        &[0, 1, 1, 1, 0],
        &[1, 0, 0, 0, 1],
        &[0, 0, 0, 0, 1],
        &[0, 0, 0, 1, 0],
        &[0, 0, 1, 0, 0],
        &[0, 1, 0, 0, 0],
        &[1, 1, 1, 1, 1],
    ],
    // 3
    &[
        &[1, 1, 1, 1, 0],
        &[0, 0, 0, 0, 1],
        &[0, 0, 0, 1, 0],
        &[0, 0, 1, 1, 0],
        &[0, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[0, 1, 1, 1, 0],
    ],
    // 4
    &[
        &[0, 0, 0, 1, 0],
        &[0, 0, 1, 1, 0],
        &[0, 1, 0, 1, 0],
        &[1, 0, 0, 1, 0],
        &[1, 1, 1, 1, 1],
        &[0, 0, 0, 1, 0],
        &[0, 0, 0, 1, 0],
    ],
    // 5
    &[
        &[1, 1, 1, 1, 1],
        &[1, 0, 0, 0, 0],
        &[1, 1, 1, 1, 0],
        &[0, 0, 0, 0, 1],
        &[0, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[0, 1, 1, 1, 0],
    ],
    // 6
    &[
        &[0, 0, 1, 1, 0],
        &[0, 1, 0, 0, 0],
        &[1, 0, 0, 0, 0],
        &[1, 1, 1, 1, 0],
        &[1, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[0, 1, 1, 1, 0],
    ],
    // 7
    &[
        &[1, 1, 1, 1, 1],
        &[0, 0, 0, 0, 1],
        &[0, 0, 0, 1, 0],
        &[0, 0, 1, 0, 0],
        &[0, 1, 0, 0, 0],
        &[0, 1, 0, 0, 0],
        &[0, 1, 0, 0, 0],
    ],
    // 8
    &[
        &[0, 1, 1, 1, 0],
        &[1, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[0, 1, 1, 1, 0],
        &[1, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[0, 1, 1, 1, 0],
    ],
    // 9
    &[
        &[0, 1, 1, 1, 0],
        &[1, 0, 0, 0, 1],
        &[1, 0, 0, 0, 1],
        &[0, 1, 1, 1, 1],
        &[0, 0, 0, 0, 1],
        &[0, 0, 0, 1, 0],
        &[0, 1, 1, 0, 0],
    ],
];

const ROUNDED_COLON: [&[u8]; 7] = [&[0], &[0], &[1], &[0], &[1], &[0], &[0]];
