//! Abbreviations: `ul>li.item*3` and Tab.

use crate::markup::VOID;

const TAGS: &[&str] = &[
    "a",
    "article",
    "aside",
    "audio",
    "b",
    "blockquote",
    "body",
    "br",
    "button",
    "canvas",
    "caption",
    "code",
    "col",
    "dd",
    "details",
    "dialog",
    "div",
    "dl",
    "dt",
    "em",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "meta",
    "nav",
    "ol",
    "optgroup",
    "option",
    "p",
    "picture",
    "pre",
    "progress",
    "script",
    "section",
    "select",
    "small",
    "source",
    "span",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "svg",
    "table",
    "tbody",
    "td",
    "template",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "time",
    "title",
    "tr",
    "ul",
    "video",
];

const PAGE: &str = "<!doctype html>\n<html lang=\"en\">\n<head>\n\t<meta charset=\"utf-8\">\n\t<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\t<title>|</title>\n</head>\n<body>\n\n</body>\n</html>";

pub fn html(line: &str) -> Option<(usize, String)> {
    if line.trim() == "!" {
        return Some((1, PAGE.into()));
    }
    expand(line, false)
}

/// In code only where it stands alone, so `a>b` stays what it is.
pub fn jsx(line: &str) -> Option<(usize, String)> {
    let word = abbreviation(line)?;
    let alone = line.trim_start().len() == word.len();
    if alone { expand(line, true) } else { None }
}

fn abbreviation(line: &str) -> Option<&str> {
    let mut depth = 0usize;
    let mut start = line.len();
    for (i, c) in line.char_indices().rev() {
        match c {
            '}' | ']' => depth += 1,
            '{' | '[' => depth = depth.checked_sub(1)?,
            _ if depth > 0 => {}
            // The end of a tag before it.
            '>' if line[..i].rfind('<').is_some_and(|l| !line[l..i].contains('>')) => break,
            c if c.is_alphanumeric() || "-_.#>+*$:!()".contains(c) => {}
            _ => break,
        }
        start = i;
    }
    Some(&line[start..]).filter(|w| !w.is_empty() && depth == 0)
}

fn expand(line: &str, jsx: bool) -> Option<(usize, String)> {
    let word = abbreviation(line)?;
    let mut p = Parser { text: word, at: 0 };
    let nodes = p.siblings()?;
    if p.at != word.len() {
        return None;
    }
    // A plain word is only taken if it is a tag.
    let plain = word.chars().all(char::is_alphanumeric);
    if plain && !TAGS.contains(&word) {
        return None;
    }
    let mut out = String::new();
    let mut stop = false;
    write(&nodes, 0, 1, jsx, &mut out, &mut stop);
    Some((word.chars().count(), out))
}

#[derive(Default)]
struct Node {
    name: String,
    id: String,
    classes: Vec<String>,
    attributes: Vec<(String, String)>,
    text: String,
    times: usize,
    children: Vec<Node>,
    /// Round brackets: only its children count.
    group: bool,
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn eat(&mut self, c: char) -> bool {
        let hit = self.peek() == Some(c);
        if hit {
            self.at += c.len_utf8();
        }
        hit
    }

    fn word(&mut self) -> String {
        let rest = &self.text[self.at..];
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || "-_$:".contains(c)))
            .unwrap_or(rest.len());
        self.at += end;
        rest[..end].into()
    }

    fn until(&mut self, c: char) -> Option<String> {
        let end = self.text[self.at..].find(c)?;
        let s = self.text[self.at..self.at + end].to_string();
        self.at += end + c.len_utf8();
        Some(s)
    }

    fn siblings(&mut self) -> Option<Vec<Node>> {
        let mut out = vec![self.node()?];
        while self.eat('+') {
            out.push(self.node()?);
        }
        Some(out)
    }

    fn node(&mut self) -> Option<Node> {
        let mut n = Node {
            times: 1,
            ..Node::default()
        };
        if self.eat('(') {
            n.group = true;
            n.children = self.siblings()?;
            if !self.eat(')') {
                return None;
            }
        } else {
            n.name = self.word();
            loop {
                match self.peek() {
                    Some('.') => {
                        self.at += 1;
                        n.classes.push(self.word());
                    }
                    Some('#') => {
                        self.at += 1;
                        n.id = self.word();
                    }
                    Some('[') => {
                        self.at += 1;
                        for a in self.until(']')?.split_whitespace() {
                            let (k, v) = a.split_once('=').unwrap_or((a, ""));
                            n.attributes.push((k.into(), v.trim_matches(['"', '\'']).into()));
                        }
                    }
                    Some('{') => {
                        self.at += 1;
                        n.text = self.until('}')?;
                    }
                    _ => break,
                }
            }
            let empty = n.name.is_empty() && n.id.is_empty() && n.classes.is_empty() && n.text.is_empty();
            if empty || n.classes.iter().any(String::is_empty) || n.name.starts_with(|c: char| c.is_ascii_digit()) {
                return None;
            }
        }
        if self.eat('*') {
            n.times = self.word().parse().ok().filter(|t| (1..=200).contains(t))?;
        }
        if self.eat('>') {
            n.children.append(&mut self.siblings()?);
        }
        Some(n)
    }
}

fn numbered(s: &str, i: usize) -> String {
    let n = s.chars().filter(|c| *c == '$').count();
    if n == 0 {
        s.into()
    } else {
        s.replacen(&"$".repeat(n), &format!("{i:0n$}"), 1)
    }
}

fn write(nodes: &[Node], depth: usize, i: usize, jsx: bool, out: &mut String, stop: &mut bool) {
    let mut mark = |out: &mut String| {
        if !std::mem::replace(stop, true) {
            out.push('|');
        }
    };
    let total: Vec<(&Node, usize)> = nodes
        .iter()
        .flat_map(|n| (1..=n.times).map(move |t| (n, if n.times > 1 { t } else { i })))
        .collect();
    for (k, (n, i)) in total.into_iter().enumerate() {
        if k > 0 {
            out.push('\n');
        }
        if n.group {
            let mut s = !out.is_empty() && out.contains('|');
            write(&n.children, depth, i, jsx, out, &mut s);
            continue;
        }
        out.push_str(&"\t".repeat(depth));
        let name = if n.name.is_empty() { "div" } else { &n.name };
        out.push('<');
        out.push_str(name);
        if !n.id.is_empty() {
            out.push_str(&format!(" id=\"{}\"", numbered(&n.id, i)));
        }
        if !n.classes.is_empty() {
            let c: Vec<String> = n.classes.iter().map(|c| numbered(c, i)).collect();
            out.push_str(&format!(
                " {}=\"{}\"",
                if jsx { "className" } else { "class" },
                c.join(" ")
            ));
        }
        let mut wanted: Vec<(&str, &str)> = match name {
            "a" => vec![("href", "")],
            "img" => vec![("src", ""), ("alt", "")],
            "input" => vec![("type", "text")],
            "link" => vec![("rel", "stylesheet"), ("href", "")],
            "script" if n.children.is_empty() && !n.attributes.is_empty() => vec![],
            "label" => vec![(if jsx { "htmlFor" } else { "for" }, "")],
            "button" => vec![("type", "button")],
            _ => vec![],
        };
        wanted.retain(|w| !n.attributes.iter().any(|a| a.0 == w.0));
        let own = n.attributes.iter().map(|(k, v)| (k.as_str(), v.as_str()));
        for (k, v) in wanted.into_iter().chain(own) {
            out.push_str(&format!(" {k}=\""));
            if v.is_empty() {
                mark(out);
            }
            out.push_str(&numbered(v, i));
            out.push('"');
        }
        if VOID.contains(&name) {
            out.push_str(if jsx { " />" } else { ">" });
            continue;
        }
        out.push('>');
        out.push_str(&numbered(&n.text, i));
        if n.children.is_empty() {
            if n.text.is_empty() {
                mark(out);
            }
        } else {
            let mut s = out.contains('|');
            out.push('\n');
            write(&n.children, depth + 1, i, jsx, out, &mut s);
            out.push('\n');
            out.push_str(&"\t".repeat(depth));
        }
        out.push_str(&format!("</{name}>"));
    }
}

/// `m10` becomes `margin: 10px;`.
pub fn css(line: &str) -> Option<(usize, String)> {
    const NUMBERS: &[(&str, &str)] = &[
        ("m", "margin"),
        ("mt", "margin-top"),
        ("mr", "margin-right"),
        ("mb", "margin-bottom"),
        ("ml", "margin-left"),
        ("p", "padding"),
        ("pt", "padding-top"),
        ("pr", "padding-right"),
        ("pb", "padding-bottom"),
        ("pl", "padding-left"),
        ("w", "width"),
        ("h", "height"),
        ("maw", "max-width"),
        ("mah", "max-height"),
        ("miw", "min-width"),
        ("mih", "min-height"),
        ("fz", "font-size"),
        ("bdrs", "border-radius"),
        ("gap", "gap"),
        ("t", "top"),
        ("r", "right"),
        ("b", "bottom"),
        ("l", "left"),
        ("z", "z-index"),
        ("op", "opacity"),
        ("fw", "font-weight"),
        ("lh", "line-height"),
    ];
    const WORDS: &[(&str, &str)] = &[
        ("df", "display: flex;"),
        ("dg", "display: grid;"),
        ("db", "display: block;"),
        ("dib", "display: inline-block;"),
        ("dn", "display: none;"),
        ("pos", "position: relative;"),
        ("poa", "position: absolute;"),
        ("pof", "position: fixed;"),
        ("jcc", "justify-content: center;"),
        ("jcsb", "justify-content: space-between;"),
        ("aic", "align-items: center;"),
        ("fdc", "flex-direction: column;"),
        ("fwb", "font-weight: bold;"),
        ("tac", "text-align: center;"),
        ("cup", "cursor: pointer;"),
        ("ovh", "overflow: hidden;"),
        ("bgc", "background-color: |;"),
        ("c", "color: |;"),
        ("bd", "border: 1px solid |;"),
        ("trs", "transition: |;"),
        ("bxz", "box-sizing: border-box;"),
    ];
    // Only at the beginning of a declaration.
    let word = line.rsplit(['{', ';']).next()?.trim_start();
    if word.is_empty() || word.contains(char::is_whitespace) {
        return None;
    }
    if let Some((_, v)) = WORDS.iter().find(|w| w.0 == word) {
        return Some((word.len(), (*v).into()));
    }
    let digits = word.find(|c: char| c.is_ascii_digit() || c == '-' || c == '.')?;
    let (key, value) = word.split_at(digits);
    let name = NUMBERS.iter().find(|n| n.0 == key)?.1;
    let end = value
        .trim_start_matches('-')
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|e| e + value.len() - value.trim_start_matches('-').len());
    let (number, unit) = value.split_at(end.unwrap_or(value.len()));
    number.parse::<f32>().ok()?;
    let unit = match unit {
        "" if matches!(name, "z-index" | "opacity" | "font-weight" | "line-height") || number == "0" => "",
        "" => "px",
        "p" => "%",
        "r" => "rem",
        "e" => "em",
        u @ ("px" | "%" | "rem" | "em" | "vh" | "vw") => u,
        _ => return None,
    };
    Some((word.len(), format!("{name}: {number}{unit};")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(s: &str) -> String {
        html(s).map(|e| e.1).unwrap_or_default()
    }

    #[test]
    fn abbreviations_become_markup() {
        assert_eq!(go("  div"), "<div>|</div>");
        assert_eq!(go(".card"), "<div class=\"card\">|</div>");
        assert_eq!(
            go("ul>li.i$*2"),
            "<ul>\n\t<li class=\"i1\">|</li>\n\t<li class=\"i2\"></li>\n</ul>"
        );
        assert_eq!(go("h1{Hi}+img"), "<h1>Hi</h1>\n<img src=\"|\" alt=\"\">");
        assert_eq!(go("<p>a"), "<a href=\"|\"></a>");
        assert!(go("!").starts_with("<!doctype html>"));
    }

    #[test]
    fn plain_words_stay_words() {
        for w in ["hello", "div>", "", "a b.", "x*"] {
            assert_eq!(html(w), None, "{w}");
        }
        assert_eq!(jsx("const a = i"), None);
        assert_eq!(jsx("  p.x").map(|e| e.1), Some("<p className=\"x\">|</p>".into()));
    }

    #[test]
    fn css_is_short_too() {
        let c = |s: &str| css(s).map(|e| e.1).unwrap_or_default();
        assert_eq!(c("  m10"), "margin: 10px;");
        assert_eq!(c("a { w50p"), "width: 50%;");
        assert_eq!(c("mt-4"), "margin-top: -4px;");
        assert_eq!(c("df"), "display: flex;");
        assert_eq!(c("color: m10"), "");
        assert_eq!(c("solid"), "");
    }
}
