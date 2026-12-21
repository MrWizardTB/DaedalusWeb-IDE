//! Finding the statement at the caret, and names for code completion.

use std::ops::Range;

use daedalus_ui::editor::Editor;
use daedalus_ui::ide::Ide;
use daedalus_ui::platform::lsp::Completion;

use crate::kinds;
use crate::state::{self, Group};

/// A statement without its comments and without what is in its strings.
fn bare(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let end = |from: usize, sign: &str| rest[from..].find(sign).map_or(rest.len(), |n| from + n + sign.len());
        let n = match c {
            '\'' | '"' | '`' => end(1, &c.to_string()),
            _ if rest.starts_with("--") => end(2, "\n"),
            _ if rest.starts_with("/*") => end(2, "*/"),
            _ => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
                continue;
            }
        };
        out.push(' ');
        rest = &rest[n..];
    }
    out.to_lowercase()
}

/// The word a statement begins with.
pub fn verb(s: &str) -> String {
    bare(s)
        .split(|c: char| !c.is_alphanumeric())
        .find(|w| !w.is_empty())
        .unwrap_or_default()
        .into()
}

/// Every statement of a text.
pub fn statements(language: &str, text: &str) -> Vec<String> {
    let all: Vec<&str> = match language {
        "redis" => text.lines().filter(|l| !l.trim_start().starts_with('#')).collect(),
        l => parts(text, l == "mongodb").into_iter().map(|r| &text[r]).collect(),
    };
    let sql = language == "sql";
    let says = |s: &&&str| if sql { !verb(s).is_empty() } else { !s.trim().is_empty() };
    all.iter().filter(says).map(|s| s.trim().to_string()).collect()
}

/// The parts of a text that end with `;` (or a blank line, if `blank`),
/// leaving strings, comments and brackets whole. In bytes.
fn parts(text: &str, blank: bool) -> Vec<Range<usize>> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let (mut start, mut i, mut depth) = (0, 0, 0i32);
    // The place after `end`, looked for from `from`.
    let after = |from: usize, end: &str| {
        text.get(from..)
            .and_then(|t| t.find(end))
            .map_or(b.len(), |n| from + n + end.len())
    };
    while i < b.len() {
        match b[i] {
            b'\'' | b'"' | b'`' => {
                let q = b[i];
                i += 1;
                while i < b.len() && b[i] != q {
                    // Only JavaScript escapes with a backslash everywhere.
                    i += 1 + usize::from(blank && b[i] == b'\\');
                }
                i += 1;
            }
            b'-' if !blank && b.get(i + 1) == Some(&b'-') => i = after(i, "\n"),
            b'/' if blank && b.get(i + 1) == Some(&b'/') => i = after(i, "\n"),
            b'/' if b.get(i + 1) == Some(&b'*') => i = after(i + 2, "*/"),
            b'$' if !blank => {
                // $$ … $$ and $name$ … $name$ around the body of a function.
                let n = b[i + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphanumeric() || **c == b'_')
                    .count();
                if b.get(i + 1 + n) == Some(&b'$') && !b.get(i + 1).is_some_and(u8::is_ascii_digit) {
                    i = after(i + n + 2, &text[i..i + n + 2]);
                } else {
                    i += 1;
                }
            }
            c => {
                match c {
                    b'(' | b'{' | b'[' => depth += 1,
                    b')' | b'}' | b']' => depth -= 1,
                    _ => {}
                }
                let empty_line = blank && depth <= 0 && c == b'\n' && {
                    let rest = &b[i + 1..];
                    let next = rest.iter().position(|c| *c == b'\n');
                    next.is_some_and(|n| rest[..n].iter().all(u8::is_ascii_whitespace))
                };
                if (c == b';' && (depth <= 0 || !blank)) || empty_line {
                    out.push(start..i);
                    start = i + 1;
                    depth = 0;
                }
                i += 1;
            }
        }
    }
    out.push(start..b.len());
    out
}

/// The statement a caret is in, or the one before it when it stands behind
/// the last one.
pub fn statement_at(language: &str, text: &str, caret: usize) -> String {
    if language == "redis" {
        let from = text[..caret].rfind('\n').map_or(0, |i| i + 1);
        let line = text[from..].lines().next().unwrap_or_default().trim();
        return if line.starts_with('#') {
            String::new()
        } else {
            line.into()
        };
    }
    let all = parts(text, language == "mongodb");
    let i = all.iter().position(|r| caret <= r.end).unwrap_or(all.len() - 1);
    // Behind a semicolon on the same line, the one before it is meant.
    let here = &text[all[i].start..caret.max(all[i].start).min(all[i].end)];
    let back = here.trim().is_empty() && !here.contains('\n') && i > 0;
    let first = if back { i - 1 } else { i };
    (0..=first)
        .rev()
        .map(|i| text[all[i].clone()].trim())
        .find(|s| !s.is_empty())
        .unwrap_or_default()
        .to_string()
}

/// Statements that are asked about first, with the reason.
pub fn danger(kind: &str, statement: &str) -> Option<&'static str> {
    let s = if kind == "mongodb" {
        statement.to_lowercase()
    } else {
        bare(statement)
    };
    let words: Vec<&str> = s
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|w| !w.is_empty())
        .collect();
    let first = words.first().copied().unwrap_or_default();
    match kind {
        "redis" => matches!(first, "flushall" | "flushdb").then_some("This deletes every key."),
        "mongodb" => {
            let tight: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            let all = tight.contains(".drop(") || tight.contains("deletemany({})") || tight.contains("dropdatabase");
            all.then_some("This deletes everything in the collection.")
        }
        _ => match first {
            "drop" | "truncate" => Some("This deletes it with everything in it."),
            // Also after WITH …
            _ if first != "create"
                && !words.contains(&"where")
                && (matches!(first, "delete" | "update")
                    || (first == "with" && (words.contains(&"delete") || words.contains(&"update")))) =>
            {
                Some("Without WHERE it changes every row of the table.")
            }
            _ => None,
        },
    }
}

/// The tables a statement reads: name and the short name it got.
fn tables(statement: &str) -> Vec<(String, String)> {
    let words: Vec<String> = statement
        .split(|c: char| c.is_whitespace() || "(),;=".contains(c))
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().filter(|c| !"\"`[]".contains(*c)).collect())
        .collect();
    let mut out = Vec::new();
    for (i, w) in words.iter().enumerate() {
        if !["from", "join", "update", "into"].contains(&w.to_lowercase().as_str()) {
            continue;
        }
        let Some(t) = words.get(i + 1) else { continue };
        let name = t.rsplit('.').next().unwrap_or(t).to_string();
        let mut next = words.get(i + 2);
        if next.is_some_and(|n| n.eq_ignore_ascii_case("as")) {
            next = words.get(i + 3);
        }
        let short = next
            .filter(|n| !crate::languages::WORDS.contains(&n.to_lowercase().as_str()))
            .cloned()
            .unwrap_or_else(|| name.clone());
        out.push((name, short));
    }
    out
}

fn names(kind: &str, groups: &[Group], statement: &str, owner: Option<&str>) -> Vec<Completion> {
    let used = tables(statement);
    let item = |name: &str, detail: &str, kind_of: &'static str, sort: &str| Completion {
        label: name.into(),
        detail: detail.into(),
        kind: kind_of,
        insert: if kind == "mongodb" {
            name.into()
        } else {
            kinds::quoted(kind, name)
        },
        filter: name.into(),
        sort: format!("{sort}{name}"),
        ..Completion::default()
    };
    let mut out = Vec::new();
    for g in groups {
        for t in &g.items {
            let same = |n: &str| n.eq_ignore_ascii_case(&t.name);
            let wanted = match owner {
                Some(o) => same(o) || used.iter().any(|(n, short)| same(n) && short.eq_ignore_ascii_case(o)),
                None => used.iter().any(|(n, _)| same(n)),
            };
            if wanted {
                let columns = t.columns.iter();
                out.extend(columns.map(|c| item(&c.name, &format!("{}  {}", c.kind, t.name), "field", "0")));
            }
            let in_group = owner.is_some_and(|o| o.eq_ignore_ascii_case(&g.name) || (kind == "mongodb" && o == "db"));
            if owner.is_none() || in_group {
                out.push(item(&t.name, &t.kind, "database", "1"));
            }
        }
    }
    out
}

/// Tables and columns of the open database.
pub fn complete(ide: &Ide, ed: &Editor, start: usize) -> Vec<Completion> {
    let language = ed.language.as_ref().map_or("", |l| l.id);
    if !matches!(language, "sql" | "mongodb") {
        return Vec::new();
    }
    let rope = ed.buffer.rope();
    let text = rope.to_string();
    let at = rope.char_to_byte(start.min(rope.len_chars()));
    let owner = text[..at].strip_suffix('.').map(|t| {
        let from = t
            .rfind(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map_or(0, |i| i + t[i..].chars().next().map_or(1, char::len_utf8));
        t[from..].to_string()
    });
    let statement = statement_at(language, &text, at);
    state::with_tree(ide, &ed.path, |kind, groups| {
        names(kind, groups, &statement, owner.as_deref())
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{Column, Item};

    #[test]
    fn the_statement_at_the_caret_is_found() {
        let t = "select 1;\n\n-- it's; one\nselect ';' as a;\n\ncreate function f() returns int as $$ begin; end; $$ language sql;\n";
        let at = |s: &str| t.find(s).expect("is there");
        assert_eq!(statement_at("sql", t, 3), "select 1");
        assert_eq!(statement_at("sql", t, 9), "select 1", "right behind it");
        assert_eq!(statement_at("sql", t, at("as a")), "-- it's; one\nselect ';' as a");
        assert!(statement_at("sql", t, at("begin")).ends_with("language sql"));
        assert!(statement_at("sql", t, t.len()).ends_with("language sql"));
        assert_eq!(statement_at("sql", "", 0), "");
        assert_eq!(statement_at("sql", "select 'å", 10), "select 'å");
        let m = "db.a.find({\n\n  b: 'x;'\n})\n\ndb.b.find()";
        assert_eq!(statement_at("mongodb", m, 14), "db.a.find({\n\n  b: 'x;'\n})");
        assert_eq!(statement_at("mongodb", m, m.len()), "db.b.find()");
        assert_eq!(statement_at("redis", "GET a\nGET b\n", 7), "GET b");
    }

    #[test]
    fn odd_texts_do_not_break_it() {
        for t in [
            "$", "$$", "$a$ å", "'\\", "/*", "--", "()))", "å;ö", "\"", "`å", "$1 ; $2",
        ] {
            for (i, _) in t.char_indices().chain([(t.len(), ' ')]) {
                for l in ["sql", "mongodb", "redis"] {
                    statement_at(l, t, i);
                }
            }
        }
    }

    #[test]
    fn what_deletes_is_asked_about() {
        assert!(danger("mysql", "delete from a").is_some());
        assert!(danger("mysql", "delete from a where b = 1").is_none());
        assert!(danger("mysql", "Drop table a").is_some());
        assert!(danger("mysql", "-- The shop; it's\n/* a */ drop table a").is_some());
        assert!(danger("mysql", "delete from a -- where\n").is_some());
        assert!(danger("mysql", "delete from a /* where */").is_some());
        assert!(danger("mysql", "with b as (select 1) delete from a").is_some());
        assert!(danger("mysql", "select 'drop' from a").is_none());
        assert_eq!(statements("sql", "-- a\nselect 1;\n\nselect 2; -- end\n").len(), 2);
        assert_eq!(statements("redis", "GET a\n# b\n\nGET c"), ["GET a", "GET c"]);
        assert!(danger("redis", "FLUSHALL").is_some());
        assert!(danger("mongodb", "db.a.deleteMany( { } )").is_some());
        assert!(danger("mongodb", "db.a.find()").is_none());
    }

    #[test]
    fn columns_are_offered_for_a_short_name() {
        let groups = [Group {
            name: "public".into(),
            items: vec![Item {
                name: "users".into(),
                kind: "table".into(),
                columns: vec![Column {
                    name: "age".into(),
                    kind: "int".into(),
                    key: false,
                }],
                ..Item::default()
            }],
        }];
        let of = |s: &str, o: Option<&str>| -> Vec<String> {
            names("postgresql", &groups, s, o)
                .into_iter()
                .map(|c| c.label)
                .collect()
        };
        assert_eq!(of("select u. from users u", Some("u")), ["age"]);
        assert_eq!(of("select u. from public.users as u", Some("u")), ["age"]);
        assert_eq!(of("select  from users where", None), ["age", "users"]);
        assert_eq!(of("select * from public.", Some("public")), ["users"]);
        assert!(of("select * from users", Some("x")).is_empty());
    }
}
