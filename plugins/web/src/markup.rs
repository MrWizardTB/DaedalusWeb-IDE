//! Closing tags that write themselves.

/// Tags that never have a closing one.
pub const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr",
];

pub fn html(before: &str, typed: char) -> Option<String> {
    close(before, typed, |n| VOID.contains(&n.to_lowercase().as_str()), false)
}

pub fn xml(before: &str, typed: char) -> Option<String> {
    close(before, typed, |_| false, false)
}

pub fn jsx(before: &str, typed: char) -> Option<String> {
    close(before, typed, |_| false, true)
}

/// A new line after an open tag goes one level deeper.
pub fn opens(line: &str) -> bool {
    html(line, '>').is_some()
}

pub fn opens_jsx(line: &str) -> bool {
    jsx(line, '>').is_some()
}

fn close(before: &str, typed: char, void: fn(&str) -> bool, code: bool) -> Option<String> {
    match typed {
        '>' => {
            let start = tag_start(before)?;
            let tag = &before[start + 1..before.len() - 1];
            if tag.ends_with('/') || tag.starts_with(['/', '!', '?']) {
                return None;
            }
            // `a < b` and `f<T>` are not tags.
            if code
                && before[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
            {
                return None;
            }
            let name = name_of(tag);
            if name.is_empty() && !(code && tag.is_empty()) || void(name) {
                return None;
            }
            Some(format!("</{name}>"))
        }
        '/' if before.ends_with("</") => {
            let name = open_tag(&before[..before.len() - 2], void, code)?;
            Some(format!("{name}>|"))
        }
        _ => None,
    }
}

fn name_of(tag: &str) -> &str {
    let ok = |c: char| c.is_alphanumeric() || "-_:.".contains(c);
    let end = tag.find(|c| !ok(c)).unwrap_or(tag.len());
    if tag.starts_with(char::is_alphabetic) {
        &tag[..end]
    } else {
        ""
    }
}

/// The `<` that belongs to the `>` at the end.
fn tag_start(text: &str) -> Option<usize> {
    let body = text.strip_suffix('>')?;
    // `=>` is an arrow unless it stands in a value.
    let (mut quote, mut depth) = (None, 0usize);
    for (i, c) in body.char_indices().rev() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '}') => depth += 1,
            (None, '{') => depth = depth.checked_sub(1)?,
            (None, '>') if depth == 0 => return None,
            (None, ';') if depth == 0 => return None,
            (None, '<') if depth == 0 => return (!body.ends_with('=')).then_some(i),
            _ => {}
        }
        if body.len() - i > 4000 {
            return None;
        }
    }
    None
}

/// The innermost tag that is still open at the end of the text.
fn open_tag(text: &str, void: fn(&str) -> bool, code: bool) -> Option<String> {
    let mut open: Vec<&str> = Vec::new();
    let mut at = 0;
    while let Some(i) = text[at..].find('<').map(|i| at + i) {
        let rest = &text[i + 1..];
        if let Some(r) = rest.strip_prefix("!--") {
            at = i + 4 + r.find("-->").unwrap_or(r.len());
            continue;
        }
        at = i + 1;
        if code
            && text[..i]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let closing = rest.starts_with('/');
        let name = name_of(rest.trim_start_matches('/'));
        if name.is_empty() && !(code && rest.starts_with(['>', '/'])) {
            continue;
        }
        let Some(end) = end_of_tag(rest) else { break };
        at = i + 1 + end + 1;
        if closing {
            if let Some(n) = open.iter().rposition(|o| *o == name) {
                open.truncate(n);
            }
        } else if !rest[..end].ends_with('/') && !void(name) {
            open.push(name);
            // The text of a script is not markup.
            if !code
                && matches!(name, "script" | "style")
                && let Some(n) = text[at..].find(&format!("</{name}"))
            {
                at += n;
            }
        }
    }
    open.last().map(|n| (*n).to_string())
}

fn end_of_tag(text: &str) -> Option<usize> {
    let (mut quote, mut depth) = (None, 0usize);
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '{') => depth += 1,
            (None, '}') => depth = depth.saturating_sub(1),
            (None, '>') if depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_closes_itself() {
        assert_eq!(html("<div>", '>'), Some("</div>".into()));
        assert_eq!(html("<a href=\"x>y\">", '>'), Some("</a>".into()));
        for quiet in ["<br>", "<img/>", "</p>", "<!DOCTYPE html>", "a > b >"] {
            assert_eq!(html(quiet, '>'), None, "{quiet}");
        }
    }

    #[test]
    fn open_tags_indent_the_next_line() {
        assert!(opens("  <main class=\"a\">") && opens_jsx("return <>"));
        for quiet in ["<p>a</p>", "<br>", "text", "<img />", ""] {
            assert!(!opens(quiet), "{quiet}");
        }
        assert!(!opens_jsx("(a) =>"));
    }

    #[test]
    fn code_is_not_mistaken_for_tags() {
        assert_eq!(jsx("return <Card.Head a={() => 1}>", '>'), Some("</Card.Head>".into()));
        assert_eq!(jsx("return <>", '>'), Some("</>".into()));
        for quiet in ["useState<string>", "(a) =>", "if (a < b; c >"] {
            assert_eq!(jsx(quiet, '>'), None, "{quiet}");
        }
    }

    #[test]
    fn the_innermost_open_tag_is_closed() {
        assert_eq!(html("<main><p>a</p><br><ul></", '/'), Some("ul>|".into()));
        assert_eq!(html("<main><script>if (a<b) {}</script></", '/'), Some("main>|".into()));
        assert_eq!(html("<p></p></", '/'), None);
        assert_eq!(html("a/", '/'), None);
    }
}
