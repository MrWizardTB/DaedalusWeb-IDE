//! Colours for small formats that have no grammar, one line at a time.

use std::ops::Range;

use daedalus_ui::platform::syntax::Token;

type Tokens = Vec<(Range<usize>, Token)>;

/// The words, strings and numbers of a value.
fn value(line: &str, from: usize, out: &mut Tokens) {
    let b = line.as_bytes();
    let mut i = from;
    while i < b.len() {
        let start = i;
        match b[i] {
            q @ (b'"' | b'\'') => {
                i += 1;
                while i < b.len() && b[i] != q {
                    i += 1 + usize::from(b[i] == b'\\');
                }
                i = (i + 1).min(b.len());
                out.push((start..i, Token::String));
            }
            b'{' if line[i..].starts_with("{{") => {
                i = line[i..].find("}}").map_or(b.len(), |e| i + e + 2);
                out.push((start..i, Token::Variable));
            }
            b'$' => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b"-_".contains(&b[i])) {
                    i += 1;
                }
                out.push((start..i, Token::Variable));
            }
            b'#' if i + 1 < b.len() && b[i + 1].is_ascii_hexdigit() => {
                i += 1;
                while i < b.len() && b[i].is_ascii_hexdigit() {
                    i += 1;
                }
                out.push((start..i, Token::String));
            }
            c if c.is_ascii_digit() => {
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                out.push((start..i, Token::Number));
            }
            c if c.is_ascii_alphabetic() => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b"-_".contains(&b[i])) {
                    i += 1;
                }
                let word = &line[start..i];
                if matches!(word, "true" | "false" | "null") {
                    out.push((start..i, Token::Keyword));
                } else if b.get(i) == Some(&b'(') {
                    out.push((start..i, Token::Function));
                }
            }
            _ => i += 1,
        }
    }
    // A string without its end may stop inside a letter of another alphabet.
    out.retain(|(r, _)| r.start < r.end && line.is_char_boundary(r.start) && line.is_char_boundary(r.end));
}

/// Sass with indentation instead of brackets.
pub fn sass(line: &str) -> Tokens {
    if let Some(at) = line.find(" //") {
        let mut out = sass(&line[..at]);
        out.push((at + 1..line.len(), Token::Comment));
        return out;
    }
    let mut out = Vec::new();
    let text = line.trim_start();
    let at = line.len() - text.len();
    if text.starts_with("//") || text.starts_with("/*") {
        return vec![(at..line.len(), Token::Comment)];
    }
    let word = |s: &str| {
        s.find(|c: char| !(c.is_alphanumeric() || "-_".contains(c)))
            .unwrap_or(s.len())
    };
    if let Some(name) = text.strip_prefix('@') {
        let n = 1 + word(name);
        out.push((at..at + n, Token::Keyword));
        value(line, at + n, &mut out);
        return out;
    }
    if let Some(name) = text.strip_prefix(['=', '+']) {
        let n = 1 + word(name);
        out.push((at..at + n, Token::Function));
        value(line, at + n, &mut out);
        return out;
    }
    let name = usize::from(text.starts_with('$')) + word(text.trim_start_matches('$'));
    // "a:hover" is a selector, "color: red" is not.
    let rest = &text[name..];
    if name > 0 && (rest == ":" || rest.starts_with(": ")) {
        let kind = if text.starts_with('$') {
            Token::Variable
        } else {
            Token::Property
        };
        out.push((at..at + name, kind));
        value(line, at + name, &mut out);
        return out;
    }
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let c = rest.chars().next().unwrap_or(' ');
        if ".#%".contains(c) {
            let n = 1 + word(&rest[1..]);
            out.push((at + i..at + i + n, Token::Type));
            i += n;
        } else if c.is_alphabetic() || c == '&' || c == '*' {
            let n = word(rest).max(c.len_utf8());
            out.push((at + i..at + i + n, Token::Tag));
            i += n;
        } else if c == ':' {
            let n = 1 + word(&rest[1..]);
            out.push((at + i..at + i + n, Token::Keyword));
            i += n;
        } else {
            i += c.len_utf8();
        }
    }
    out
}

/// `KEY=value`
pub fn env(line: &str) -> Tokens {
    let text = line.trim_start();
    let at = line.len() - text.len();
    if text.starts_with('#') {
        return vec![(at..line.len(), Token::Comment)];
    }
    let Some(eq) = line.find('=') else { return Vec::new() };
    let mut out = Vec::new();
    let name = if let Some(rest) = text.strip_prefix("export ") {
        out.push((at..at + 6, Token::Keyword));
        line.len() - rest.len()
    } else {
        at
    };
    if name < eq {
        out.push((name..eq, Token::Property));
    }
    if eq + 1 < line.len() {
        out.push((eq + 1..line.len(), Token::String));
    }
    out
}

pub const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

/// Requests as they are written in `.http` files.
pub fn http(line: &str) -> Tokens {
    let mut out = Vec::new();
    if line.starts_with("###") {
        return vec![(0..line.len(), Token::Heading)];
    }
    if line.starts_with('#') || line.starts_with("//") {
        return vec![(0..line.len(), Token::Comment)];
    }
    if line.starts_with('@')
        && let Some(eq) = line.find('=')
    {
        out.push((0..eq, Token::Variable));
        out.push((eq + 1..line.len(), Token::String));
        return out;
    }
    let first = line.split(' ').next().unwrap_or_default();
    if METHODS.contains(&first) {
        out.push((0..first.len(), Token::Keyword));
        if first.len() + 1 < line.len() {
            out.push((first.len() + 1..line.len(), Token::Link));
        }
        return out;
    }
    if let Some(colon) = line.find(':')
        && colon > 0
        && line[..colon].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        out.push((0..colon, Token::Property));
        value(line, colon + 1, &mut out);
        return out;
    }
    value(line, 0, &mut out);
    // A name of an object in a body.
    if let Some((r, t)) = out.first_mut()
        && *t == Token::String
        && line[r.end..].trim_start().starts_with(':')
    {
        *t = Token::Property;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(f: fn(&str) -> Tokens, line: &str, word: &str) -> Option<Token> {
        let at = line.find(word).expect("is there");
        f(line).into_iter().find(|t| t.0.contains(&at)).map(|t| t.1)
    }

    #[test]
    fn lines_get_their_colours() {
        assert_eq!(of(sass, "  color: $main", "color"), Some(Token::Property));
        assert_eq!(of(sass, "  color: $main", "$main"), Some(Token::Variable));
        assert_eq!(of(sass, "  color: red // b", "//"), Some(Token::Comment));
        assert_eq!(of(sass, "a:hover .b", "a"), Some(Token::Tag));
        assert_eq!(of(sass, "a:hover .b", ".b"), Some(Token::Type));
        assert_eq!(of(sass, "=round($r)", "round"), Some(Token::Function));
        assert_eq!(of(sass, "@use \"x\"", "\"x"), Some(Token::String));
        assert_eq!(of(env, "export A=b c", "A"), Some(Token::Property));
        assert_eq!(of(http, "GET http://x", "GET"), Some(Token::Keyword));
        assert_eq!(of(http, "Accept: 12", "Accept"), Some(Token::Property));
        assert_eq!(of(http, "  \"a\": {{b}}", "\"a"), Some(Token::Property));
        assert_eq!(of(http, "  \"a\": {{b}}", "{{b"), Some(Token::Variable));
    }

    #[test]
    fn odd_lines_do_not_break_it() {
        for f in [sass, env, http] {
            for l in [
                "",
                "\"å",
                "$",
                "@",
                "é: 'ö\\",
                "=",
                "+",
                ".",
                "#",
                "{{",
                "a:",
                "🙂 x: 1",
                "\\",
                "\"\\å",
            ] {
                for (r, _) in f(l) {
                    assert!(l.get(r.clone()).is_some(), "{l:?} {r:?}");
                }
            }
        }
    }
}
