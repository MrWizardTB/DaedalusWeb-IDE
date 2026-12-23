//! Colours written in style sheets and markup: found for the swatch beside the line,
//! and written back as they were written when one is chosen in the picker.

use std::ops::Range;

use daedalus_ui::egui::Color32;
use daedalus_ui::ext::{ColorFinder, Extensions};

/// Where colours are written: style sheets, markup with styles, and code that styles.
const LANGUAGES: &[&str] = &[
    "css",
    "scss",
    "sass",
    "less",
    "html",
    "vue",
    "svelte",
    "astro",
    "javascript",
    "typescript",
    "javascriptreact",
    "typescriptreact",
];

pub fn register(x: &mut Extensions) {
    x.colors.push(ColorFinder { find, write });
}

fn find(language: &str, line: &str) -> Vec<(Range<usize>, Color32)> {
    if !LANGUAGES.contains(&language) {
        return Vec::new();
    }
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let before_ok = i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'&');
        if b[i] == b'#' && before_ok {
            let n = b[i + 1..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            let after = b.get(i + 1 + n);
            let ends = after.is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-'));
            if ends
                && !selector_or_link(line, i)
                && let Some(c) = hex(&line[i + 1..i + 1 + n])
            {
                out.push((i..i + 1 + n, c));
                i += 1 + n;
                continue;
            }
        }
        // Only where an r or h stands (one byte), so the slice starts on a letter.
        if before_ok
            && matches!(b[i], b'r' | b'R' | b'h' | b'H')
            && let Some((len, c)) = function(&line[i..])
        {
            out.push((i..i + len, c));
            i += len;
            continue;
        }
        i += 1;
    }
    out
}

/// `#fade {` is an id in a selector and `href="#add"` a link, not colours: a colour is a
/// value, after the property's colon.
fn selector_or_link(line: &str, at: usize) -> bool {
    let before = &line[..at];
    let link = ["href=", "to=", "xlink:href="]
        .iter()
        .any(|a| before.trim_end_matches(['"', '\'']).ends_with(a));
    let selector = !before.contains(':') && line[at..].contains('{');
    link || selector
}

fn hex(h: &str) -> Option<Color32> {
    let d = |s: &str| u8::from_str_radix(s, 16).ok();
    let twice = |c: char| d(&format!("{c}{c}"));
    let cs: Vec<char> = h.chars().collect();
    match cs.len() {
        3 => Some(Color32::from_rgb(twice(cs[0])?, twice(cs[1])?, twice(cs[2])?)),
        4 => Some(Color32::from_rgba_unmultiplied(
            twice(cs[0])?,
            twice(cs[1])?,
            twice(cs[2])?,
            twice(cs[3])?,
        )),
        6 => Some(Color32::from_rgb(d(&h[0..2])?, d(&h[2..4])?, d(&h[4..6])?)),
        8 => Some(Color32::from_rgba_unmultiplied(
            d(&h[0..2])?,
            d(&h[2..4])?,
            d(&h[4..6])?,
            d(&h[6..8])?,
        )),
        _ => None,
    }
}

/// `rgb(…)`, `rgba(…)`, `hsl(…)` or `hsla(…)` at the start of `s`: its length and colour.
fn function(s: &str) -> Option<(usize, Color32)> {
    let lower = s.get(..5)?.to_ascii_lowercase();
    let name = ["rgba(", "hsla(", "rgb(", "hsl("]
        .into_iter()
        .find(|n| lower.starts_with(n))?;
    let close = s.find(')')?;
    let inner = &s[name.len()..close];
    // Commas, spaces, or "r g b / a".
    let parts: Vec<&str> = inner
        .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() < 3 || parts.len() > 4 {
        return None;
    }
    let alpha = match parts.get(3) {
        Some(a) => number(a, 1.0)?,
        None => 1.0,
    };
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    let c = if name.starts_with("rgb") {
        let ch = |p: &str| number(p, 255.0).map(|v| v.clamp(0.0, 255.0).round() as u8);
        Color32::from_rgba_unmultiplied(ch(parts[0])?, ch(parts[1])?, ch(parts[2])?, a)
    } else {
        let h = parts[0].trim_end_matches("deg").parse::<f32>().ok()?;
        let (s, l) = (number(parts[1], 1.0)?, number(parts[2], 1.0)?);
        let [r, g, b] = from_hsl(h, s, l);
        Color32::from_rgba_unmultiplied(r, g, b, a)
    };
    Some((close + 1, c))
}

/// A number, or a percentage of `whole`.
fn number(p: &str, whole: f32) -> Option<f32> {
    match p.strip_suffix('%') {
        Some(n) => n.parse::<f32>().ok().map(|v| v / 100.0 * whole),
        None => p.parse::<f32>().ok(),
    }
}

fn from_hsl(h: f32, s: f32, l: f32) -> [u8; 3] {
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r, g, b].map(|v| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn to_hsl(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let [r, g, b] = [r, g, b].map(|v| v as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, s, l)
}

fn write(was: &str, c: Color32) -> String {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let lower = was.to_ascii_lowercase();
    let commas = was.contains(',');
    let alpha = (a as f32 / 255.0 * 100.0).round() / 100.0;
    if lower.starts_with("rgb") {
        return match (a < 255, commas) {
            (true, true) => format!("rgba({r}, {g}, {b}, {alpha})"),
            (true, false) => format!("rgb({r} {g} {b} / {alpha})"),
            (false, true) => format!("rgb({r}, {g}, {b})"),
            (false, false) => format!("rgb({r} {g} {b})"),
        };
    }
    if lower.starts_with("hsl") {
        let (h, s, l) = to_hsl(r, g, b);
        let (h, s, l) = (h.round(), (s * 100.0).round(), (l * 100.0).round());
        return match (a < 255, commas) {
            (true, true) => format!("hsla({h}, {s}%, {l}%, {alpha})"),
            (true, false) => format!("hsl({h} {s}% {l}% / {alpha})"),
            (false, true) => format!("hsl({h}, {s}%, {l}%)"),
            (false, false) => format!("hsl({h} {s}% {l}%)"),
        };
    }
    // Hex, in the case it was written in.
    let upper = was.chars().any(|c| c.is_ascii_uppercase());
    let text = if a < 255 {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}")
    };
    if upper { text.to_uppercase() } else { text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_found_where_they_are_written() {
        let f = |line: &str| find("css", line);
        assert_eq!(f("  color: #fff;"), vec![(9..13, Color32::WHITE)]);
        assert_eq!(f("a { color: #FF0000; }")[0].1, Color32::from_rgb(255, 0, 0));
        assert_eq!(
            f("background: rgb(0, 128, 255);")[0],
            (12..28, Color32::from_rgb(0, 128, 255))
        );
        assert_eq!(
            f("background: rgb(0 128 255 / 50%);")[0].1,
            Color32::from_rgba_unmultiplied(0, 128, 255, 128)
        );
        assert_eq!(f("color: hsl(120, 100%, 50%);")[0].1, Color32::from_rgb(0, 255, 0));
        // Not colours: an id, a word, an entity, too many digits.
        assert!(f("#fade { color: red; }").is_empty());
        assert!(f("#fade, .x {").is_empty());
        assert_eq!(f("#fade { color: #abc; }").len(), 1);
        assert!(find("html", r##"<a href="#add">"##).is_empty());
        assert!(f("a#fade").is_empty());
        assert!(f("&#123;").is_empty());
        assert!(f("#1234567").is_empty());
        assert!(find("markdown", "# #fff").is_empty());
    }

    #[test]
    fn lines_with_any_letters_are_read() {
        // Letters of more than one byte before, between and after colours.
        assert_eq!(find("css", "/* café — 🎨 */ color: #fff;")[0].1, Color32::WHITE);
        assert_eq!(
            find("css", "content: \"é\"; color: rgb(1, 2, 3); /* ✓ */")[0].1,
            Color32::from_rgb(1, 2, 3)
        );
        assert!(find("html", "<p>Привет — мир 🙂</p>").is_empty());
        for line in ["é", "—", "🙂r", "ér(", "h🙂sl(", "#é", "rgb(é, 1, 2)"] {
            find("css", line);
        }
    }

    #[test]
    fn colours_are_written_back_as_they_were_written() {
        let c = Color32::from_rgb(0x12, 0xab, 0xef);
        assert_eq!(write("#fff", c), "#12abef");
        assert_eq!(write("#FFF", c), "#12ABEF");
        assert_eq!(write("rgb(1, 2, 3)", c), "rgb(18, 171, 239)");
        assert_eq!(write("rgb(1 2 3)", c), "rgb(18 171 239)");
        assert_eq!(
            write("hsl(0, 0%, 0%)", Color32::from_rgb(0, 255, 0)),
            "hsl(120, 100%, 50%)"
        );
        let half = Color32::from_rgba_unmultiplied(255, 0, 0, 128);
        assert_eq!(write("rgba(0, 0, 0, 1)", half), "rgba(255, 0, 0, 0.5)");
        assert_eq!(write("#000", half), "#ff000080");
    }
}
