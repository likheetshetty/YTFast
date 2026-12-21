//! Import visual values only. Never run CSS, load URLs or keep source text.
use egui::Color32;
use serde::{Deserialize, Serialize};
use std::cell::Cell;

pub const LIMIT: usize = 512 * 1024;
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub accent: Option<[u8; 3]>,
    pub background: Option<[u8; 3]>,
    pub inactive_percent: Option<u8>,
    pub lyric: Option<[u8; 3]>,
    pub size: Option<u8>,
    pub corners: Option<u8>,
    pub art: Option<u8>,
    pub face: Option<Typeface>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Typeface {
    Inter,
    Roboto,
    SanFrancisco,
}

impl Style {
    pub fn summary(self) -> String {
        [
            (self.accent.is_some(), "accent"),
            (self.background.is_some(), "background"),
            (self.lyric.is_some(), "lyric colour"),
            (self.inactive_percent.is_some(), "inactive opacity"),
            (self.size.is_some(), "lyric size"),
            (self.corners.is_some(), "controls"),
            (self.art.is_some(), "artwork"),
            (self.face.is_some(), "font"),
        ]
        .into_iter()
        .filter_map(|(yes, name)| yes.then_some(name))
        .collect::<Vec<_>>()
        .join(", ")
    }

    pub fn font(self, fallback: crate::theme::Face) -> crate::theme::Face {
        use crate::theme::Face;
        match self.face {
            Some(Typeface::Inter) => Face::Inter,
            Some(Typeface::Roboto) => Face::Roboto,
            Some(Typeface::SanFrancisco) => Face::SfPro,
            None => fallback,
        }
    }
}

thread_local! { static ACTIVE: Cell<Style> = Cell::new(Style::default()); }
pub fn set(style: Option<Style>) {
    ACTIVE.set(style.unwrap_or_default());
}
pub fn active() -> Style {
    ACTIVE.get()
}
pub fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}
pub fn lyric_size(default: f32) -> f32 {
    active()
        .size
        .map_or(default, |v| f32::from(v.clamp(18, 64)))
}
pub fn inactive(default: f32) -> f32 {
    active()
        .inactive_percent
        .map_or(default, |p| f32::from(p.min(100)) / 100.)
}
pub fn lyric_color() -> Color32 {
    active().lyric.map_or(Color32::WHITE, color)
}

fn pixels(value: &str) -> Option<u8> {
    let n = if let Some(rem) = value.strip_suffix("rem") {
        rem.trim().parse::<f32>().ok()? * 10.
    } else {
        value
            .strip_suffix("px")
            .unwrap_or(value)
            .trim()
            .parse()
            .ok()?
    };
    (n.is_finite() && (0.0..=128.0).contains(&n)).then_some(n.round() as u8)
}

fn rgb(value: &str) -> Option<[u8; 3]> {
    if value == "white" {
        return Some([255; 3]);
    }
    if value == "black" {
        return Some([0; 3]);
    }
    if let Some(hex) = value.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |i: usize| match hex.len() {
            3 => u8::from_str_radix(&hex[i..i + 1], 16).ok().map(|v| v * 17),
            6 => u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok(),
            _ => None,
        };
        return Some([channel(0)?, channel(1)?, channel(2)?]);
    }
    let body = value.strip_suffix(')')?;
    let (body, factor) = if let Some(p3) = body.strip_prefix("color(display-p3 ") {
        (p3, 255.)
    } else {
        (
            body.strip_prefix("rgb(")
                .or_else(|| body.strip_prefix("rgba("))?,
            1.,
        )
    };
    let mut parts = body
        .split([',', ' ', '/', '\t', '\n'])
        .filter(|p| !p.is_empty());
    let mut channel = || {
        let n = parts.next()?.parse::<f32>().ok()? * factor;
        (0.0..=255.0).contains(&n).then_some(n.round() as u8)
    };
    let result = [channel()?, channel()?, channel()?];
    if let Some(alpha) = parts.next()
        && (alpha.parse::<f32>().ok()? != 1. || parts.next().is_some())
    {
        return None;
    }
    Some(result)
}

pub fn parse(source: &str) -> Result<Style, &'static str> {
    if source.len() > LIMIT {
        return Err("Theme exceeds 512 KB.");
    }
    let mut clean = String::new();
    let mut rest = source;
    while let Some((before, comment)) = rest.split_once("/*") {
        clean.push_str(before);
        rest = comment.split_once("*/").ok_or("Unclosed theme comment.")?.1;
    }
    clean.push_str(rest);
    let clean = clean
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_ascii_lowercase();
    let mut vars = std::collections::BTreeMap::new();
    for part in clean.split([';', '{', '}']) {
        let Some((left, right)) = part
            .rsplit_once('\n')
            .filter(|(_, v)| v.trim_start().starts_with(['-', '$']) && v.contains(':'))
            .map_or(part, |(_, v)| v)
            .split_once(':')
        else {
            continue;
        };
        let key = left.trim();
        if key.starts_with("--") || key.starts_with('$') {
            vars.insert(key, right.trim().trim_end_matches("!important").trim());
        }
    }
    let get = |key: &str| {
        let mut value = *vars.get(key)?;
        for _ in 0..8 {
            if let Some(alias) = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
                value = *vars.get(alias.trim())?;
            } else if value.starts_with('$') {
                value = *vars.get(value)?;
            } else {
                return Some(value);
            }
        }
        None
    };
    let first_color = |names: &[&str]| names.iter().find_map(|key| get(key).and_then(rgb));
    let first_size = |names: &[&str]| names.iter().find_map(|key| get(key).and_then(pixels));
    let face = [
        "--blyrics-font-family",
        "$font-family",
        "--whole-website-font-family",
    ]
    .into_iter()
    .filter_map(get)
    .find_map(|f| {
        if f.contains("sanfrancisco") || f.contains("sf pro") {
            Some(Typeface::SanFrancisco)
        } else if f.contains("inter") {
            Some(Typeface::Inter)
        } else if f.contains("roboto") {
            Some(Typeface::Roboto)
        } else {
            None
        }
    });
    let style = Style {
        accent: first_color(&[
            "$accent",
            "--accent",
            "--accent-color",
            "--paper-progress-active-color",
            "--ytmusic-color-red1",
        ])
        .filter(|rgb| rgb.iter().copied().max().unwrap_or(0) >= 128),
        background: first_color(&[
            "--ytmusic-background",
            "--background-color",
            "$background",
            "--background",
        ])
        .filter(|rgb| rgb.iter().all(|v| *v <= 70)),
        inactive_percent: get("--blyrics-inactive-opacity")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|v| (0.0..=1.0).contains(v))
            .map(|v| (v * 100.).round() as u8),
        lyric: first_color(&["--blyrics-lyric-active-color", "--blyrics-ui-text-color"])
            .filter(|[r, g, b]| u32::from(*r) * 3 + u32::from(*g) * 6 + u32::from(*b) >= 1500),
        size: first_size(&["$lyrics-font-size", "--blyrics-font-size"])
            .filter(|n| *n > 0)
            .map(|n| n.clamp(18, 64)),
        corners: first_size(&["$radius-btn", "--button-radius"]).map(|n| n.min(16)),
        art: first_size(&["$radius-art-md", "$radius-art", "--yt-img-border-radius"])
            .map(|n| n.min(24)),
        face,
    };
    if style == Style::default() {
        Err("No supported theme colours, fonts or sizes found.")
    } else {
        Ok(style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_store_variables_and_bounds_geometry() {
        let s=parse("/* $accent: red; */ $a: #abcdef; $accent: $a; // note\n$radius-btn: 36px; :root { --blyrics-font-size:5.8rem; --blyrics-lyric-active-color:color(display-p3 1 1 1 / 1); --blyrics-font-family:'MySanFrancisco'; }").unwrap();
        assert_eq!(s.size, Some(58));
        assert_eq!(s.corners, Some(16));
        assert_eq!(s.accent, Some([171, 205, 239]));
        assert_eq!(s.lyric, Some([255; 3]));
        assert_eq!(s.face, Some(Typeface::SanFrancisco));
    }
    #[test]
    fn inactive_opacity_accepts_only_a_unit_share() {
        let style = parse(":root {--blyrics-inactive-opacity: 0.2;}").unwrap();
        assert_eq!(style.inactive_percent, Some(20));
        assert!(parse(":root {--blyrics-inactive-opacity: 2;}").is_err());
    }
    #[test]
    fn invalid_and_unsafe_inputs_leave_no_style() {
        for source in [
            "--accent:var(--accent);",
            "--background:#fff;",
            "$accent:url(http://example.org);",
            "--accent:#ééé;",
            "--blyrics-font-size:NaN;",
            "/* --accent:#fff;",
        ] {
            assert!(parse(source).is_err());
        }
        assert!(parse(&"a".repeat(LIMIT + 1)).is_err());
    }
    #[test]
    fn native_style_round_trips_without_source() {
        let s = parse(":root {--base:rgb(204,180,80);--accent:var(--base);--background:#123;}")
            .unwrap();
        assert_eq!(s.accent, Some([204, 180, 80]));
        assert_eq!(s.background, Some([17, 34, 51]));
        assert_eq!(
            s,
            serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap()
        );
    }
}
