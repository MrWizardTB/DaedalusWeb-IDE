//! Abbreviations: `ul>li.item*3` and Tab; and Surround with Emmet.

use std::path::Path;

use daedalus_ui::dialogs::Ask;
use daedalus_ui::ext::{Action, Extensions};
use daedalus_ui::ide::{Ide, Tone};
use daedalus_ui::platform::text::{Caret, Carets, Edit, EditKind};

use crate::markup::VOID;

/// The languages elements are written in.
const MARKUP: &[&str] = &["html", "vue", "svelte", "astro", "javascriptreact", "typescriptreact"];

pub fn register(x: &mut Extensions) {
    x.actions.push(
        Action::new("emmet-wrap", "Surround with Emmet…", "Code", "Ctrl+Alt+J", surround)
            .editor()
            .when(|i| {
                i.editor()
                    .and_then(|e| e.language_at(e.carets.primary().head))
                    .is_some_and(|l| MARKUP.contains(&l.id))
            }),
    );
}

/// Asks for an abbreviation and puts the lines of the selection (or the caret's line)
/// inside it.
fn surround(ide: &mut Ide) {
    let Some(e) = ide.editor() else { return };
    let (path, version) = (e.path.clone(), e.buffer.version());
    let r = e.carets.primary().range();
    let (first, _) = e.buffer.line_col(r.start);
    // A selection that ends where a line starts leaves that line out.
    let (mut last, col) = e.buffer.line_col(r.end);
    if col == 0 && last > first {
        last -= 1;
    }
    let jsx = e.language_at(r.start).is_some_and(|l| l.id.ends_with("react"));
    ide.dialogs.push(Box::new(Ask::new(
        "Surround with Emmet",
        "Abbreviation, such as ul>li* or div.card",
        "",
        "Surround",
        move |ide, abbr| {
            if let Err(e) = surround_with(ide, &path, version, (first, last), abbr, jsx) {
                ide.note(Tone::Warning, "Nothing was surrounded", &e);
            }
        },
    )));
}

fn surround_with(
    ide: &mut Ide,
    path: &Path,
    version: u64,
    (first, last): (usize, usize),
    abbr: &str,
    jsx: bool,
) -> Result<(), String> {
    let syntaxes = ide.syntaxes.clone();
    let e = ide.editor_of(path).ok_or("The file is not open any more.")?;
    if e.buffer.version() != version {
        return Err("The file changed in the meantime.".into());
    }
    let lines: Vec<String> = (first..=last)
        .map(|l| e.buffer.line_text(l).trim_end_matches(['\n', '\r']).to_string())
        .collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let text = wrap(abbr, &refs, jsx)
        .ok_or_else(|| format!("{abbr} is not an abbreviation, or there is nothing to surround."))?;
    // Where the lines stood, the whole stands.
    let lead: String = lines
        .iter()
        .find(|l| !l.trim().is_empty())
        .map(|l| l.chars().take_while(|c| c.is_whitespace()).collect())
        .unwrap_or_default();
    let text = text.replace('\t', &e.rules.indent);
    let text: Vec<String> = text
        .lines()
        .map(|l| {
            if l.is_empty() {
                String::new()
            } else {
                format!("{lead}{l}")
            }
        })
        .collect();
    let text = text.join("\n");
    let at = text.find(CARET).map(|i| text[..i].chars().count());
    let text = text.replacen(CARET, "", 1);
    let start = e.buffer.pos(first, 0);
    let end = e.buffer.pos(last, e.buffer.line_len(last));
    let caret = start + at.unwrap_or(text.chars().count());
    e.edit(&syntaxes, |b, c, _| {
        b.apply(vec![Edit::new(start..end, text)], c, EditKind::Other);
        *c = Carets::one(Caret::at(caret));
    });
    ide.focus_editor = true;
    Ok(())
}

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

/// Where the caret goes in what [`wrap`] returns: a letter no text has, so a `|` of the
/// wrapped lines stays what it is.
pub const CARET: char = '\u{E000}';
/// A `|` of the wrapped lines while the element is written.
const PIPE: char = '\u{E001}';

/// Puts lines inside an abbreviation (Surround with Emmet). An element with a bare `*`
/// (`ul>li*`) is made once for each line, with the line in it; otherwise the lines go
/// into the innermost element, keeping their own indentation. [`CARET`] marks where the
/// caret goes. The lines are put in as they are: `$` in them is not a number.
pub fn wrap(abbr: &str, lines: &[&str], jsx: bool) -> Option<String> {
    let abbr = abbr.trim();
    let mut p = Parser {
        text: abbr,
        at: 0,
        wrapping: true,
    };
    let mut nodes = p.siblings()?;
    if p.at != abbr.len() {
        return None;
    }
    // Only the lines with something on them; the indentation they share is left out.
    let first = lines.iter().position(|l| !l.trim().is_empty())?;
    let last = lines.iter().rposition(|l| !l.trim().is_empty())?;
    let lines = &lines[first..=last];
    let shared = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let own: Vec<String> = lines
        .iter()
        .map(|l| l.get(shared..).unwrap_or("").trim_end().replace('|', &PIPE.to_string()))
        .collect();
    // Down the last elements to the innermost; a bare `*` on the way repeats for each line.
    let mut per_line = false;
    let mut n = nodes.last_mut()?;
    loop {
        if n.times == 0 {
            n.times = own.iter().filter(|l| !l.trim().is_empty()).count();
            per_line = true;
        }
        if n.children.is_empty() {
            break;
        }
        n = n.children.last_mut()?;
    }
    // An element that holds nothing (img, br…) cannot hold the lines.
    if VOID.contains(&if n.name.is_empty() { "div" } else { n.name.as_str() }) || n.group {
        return None;
    }
    if per_line {
        n.lines = own
            .iter()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
    } else if own.len() == 1 {
        // Inline, and not numbered as an abbreviation's own {text} is.
        n.lines = own;
    } else {
        n.block = Some(own);
    }
    let mut out = String::new();
    let mut stop = false;
    write(&nodes, 0, 1, jsx, &mut out, &mut stop);
    Some(out.replacen('|', &CARET.to_string(), 1).replace(PIPE, "|"))
}

fn expand(line: &str, jsx: bool) -> Option<(usize, String)> {
    let word = abbreviation(line)?;
    let mut p = Parser {
        text: word,
        at: 0,
        wrapping: false,
    };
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
    /// Wrapped lines: one in each copy of the element (`li*`).
    lines: Vec<String>,
    /// Wrapped lines all inside the element, each on its own line.
    block: Option<Vec<String>>,
}

struct Parser<'a> {
    text: &'a str,
    at: usize,
    /// For Surround with Emmet: a bare `*` means "once for each line" (times 0).
    wrapping: bool,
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
            let w = self.word();
            n.times = match w.parse() {
                Ok(t) if (1..=200).contains(&t) => t,
                Err(_) if w.is_empty() && self.wrapping => 0,
                _ => return None,
            };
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
        .flat_map(|n| (1..=n.times.max(1)).map(move |t| (n, if n.times > 1 { t } else { i })))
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
        if let Some(block) = &n.block {
            out.push('\n');
            for l in block {
                if !l.is_empty() {
                    out.push_str(&"\t".repeat(depth + 1));
                    out.push_str(l);
                }
                out.push('\n');
            }
            out.push_str(&"\t".repeat(depth));
            out.push_str(&format!("</{name}>"));
            continue;
        }
        if n.lines.is_empty() {
            out.push_str(&numbered(&n.text, i));
        } else {
            out.push_str(&n.lines[(i - 1) % n.lines.len()]);
        }
        if n.children.is_empty() {
            if n.text.is_empty() && n.lines.is_empty() {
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

    #[test]
    fn lines_are_surrounded() {
        // One item for each line, empty lines left out.
        assert_eq!(
            wrap("ul.nav>li*", &["  Home", "", "  About"], false).as_deref(),
            Some("<ul class=\"nav\">\n\t<li>Home</li>\n\t<li>About</li>\n</ul>")
        );
        // Deeper than the repeated one: the line goes into the innermost.
        assert_eq!(
            wrap("ul>li*>a", &["One", "Two"], false).as_deref(),
            Some(
                "<ul>\n\t<li>\n\t\t<a href=\"\u{E000}\">One</a>\n\t</li>\n\t<li>\n\t\t<a href=\"\">Two</a>\n\t</li>\n</ul>"
            )
        );
        // Several lines in one element keep their indentation inside it.
        assert_eq!(
            wrap(
                "div.card",
                &["    <h2>Hi</h2>", "    <p>", "      Text", "    </p>"],
                false
            )
            .as_deref(),
            Some("<div class=\"card\">\n\t<h2>Hi</h2>\n\t<p>\n\t  Text\n\t</p>\n</div>")
        );
        assert_eq!(
            wrap("strong", &["word"], false).as_deref(),
            Some("<strong>word</strong>")
        );
        assert_eq!(wrap("p.x", &["a"], true).as_deref(), Some("<p className=\"x\">a</p>"));
        // Not abbreviations, or nothing to wrap.
        assert_eq!(wrap("ul>", &["a"], false), None);
        assert_eq!(wrap("p", &["", "  "], false), None);
        // A bare * is only for wrapping.
        assert_eq!(expand("li*", false), None);
        // The wrapped text stays as it was: its | and $ too.
        assert_eq!(
            wrap("div", &["{a || b}"], false).as_deref(),
            Some("<div>{a || b}</div>")
        );
        assert_eq!(
            wrap("span", &["$5 or ${x}"], false).as_deref(),
            Some("<span>$5 or ${x}</span>")
        );
        assert_eq!(
            wrap("ul>li*", &["a | b", "$1"], false).as_deref(),
            Some("<ul>\n\t<li>a | b</li>\n\t<li>$1</li>\n</ul>")
        );
        // Elements that hold nothing cannot surround.
        assert_eq!(wrap("img", &["x"], false), None);
        assert_eq!(wrap("p>br", &["x"], false), None);
    }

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
