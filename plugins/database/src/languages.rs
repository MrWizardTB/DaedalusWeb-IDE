//! The languages questions are written in.

use std::ops::Range;

use daedalus_ui::platform::ext::{FileIcon, Language};
use daedalus_ui::platform::syntax::Token;

macro_rules! icon {
    ($name:literal) => {
        Some(FileIcon {
            key: $name,
            light: include_bytes!(concat!("../assets/icons/", $name, ".svg")),
            dark: include_bytes!(concat!("../assets/icons/", $name, "_dark.svg")),
        })
    };
}

/// What SQL is made of in all databases.
pub const WORDS: &[&str] = &[
    "select",
    "from",
    "where",
    "and",
    "or",
    "not",
    "in",
    "is",
    "null",
    "like",
    "between",
    "exists",
    "join",
    "left",
    "right",
    "inner",
    "outer",
    "full",
    "cross",
    "on",
    "using",
    "group",
    "by",
    "order",
    "having",
    "limit",
    "offset",
    "asc",
    "desc",
    "distinct",
    "as",
    "union",
    "all",
    "except",
    "intersect",
    "with",
    "recursive",
    "case",
    "when",
    "then",
    "else",
    "end",
    "insert",
    "into",
    "values",
    "update",
    "set",
    "delete",
    "returning",
    "create",
    "table",
    "view",
    "index",
    "unique",
    "primary",
    "key",
    "foreign",
    "references",
    "default",
    "check",
    "constraint",
    "alter",
    "add",
    "column",
    "drop",
    "rename",
    "to",
    "if",
    "begin",
    "commit",
    "rollback",
    "transaction",
    "grant",
    "revoke",
    "cast",
    "coalesce",
    "count",
    "sum",
    "avg",
    "min",
    "max",
    "over",
    "partition",
    "true",
    "false",
    "user",
    "explain",
];

fn comment_or(line: &str) -> Option<Vec<(Range<usize>, Token)>> {
    line.trim_start()
        .starts_with('#')
        .then(|| vec![(0..line.len(), Token::Comment)])
}

/// A command, its key, and what follows.
fn redis(line: &str) -> Vec<(Range<usize>, Token)> {
    if let Some(c) = comment_or(line) {
        return c;
    }
    let mut out = Vec::new();
    let mut quote = None;
    let mut start = None;
    let end_of = |s: usize, e: usize, out: &mut Vec<_>| {
        let word = &line[s..e];
        let t = match out.len() {
            0 => Token::Keyword,
            1 => Token::Variable,
            _ if word.parse::<f64>().is_ok() => Token::Number,
            _ => Token::String,
        };
        out.push((s..e, t));
    };
    for (i, c) in line.char_indices() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                start.get_or_insert(i);
            }
            (None, ' ' | '\t') => {
                if let Some(s) = start.take() {
                    end_of(s, i, &mut out);
                }
            }
            _ => {
                start.get_or_insert(i);
            }
        }
    }
    if let Some(s) = start {
        end_of(s, line.len(), &mut out);
    }
    out
}

pub fn all() -> Vec<Language> {
    vec![
        Language {
            id: "sql",
            name: "SQL",
            extensions: &["sql", "ddl", "psql"],
            grammar: Some(tree_sitter_sequel::LANGUAGE.into()),
            highlights: [
                tree_sitter_sequel::HIGHLIGHTS_QUERY,
                "\n(column_definition name: (identifier) @property)\n(field name: (identifier) @property)\n[(keyword_null) (keyword_unique) (keyword_default) (keyword_references) (keyword_true) (keyword_false)] @keyword",
            ]
            .concat(),
            outline: r"
(create_table (object_reference name: (identifier) @name)) @class
(create_view (object_reference name: (identifier) @name)) @class
(create_function (object_reference name: (identifier) @name)) @function
(column_definition name: (identifier) @name) @field"
                .into(),
            folds: &["create_table", "create_function", "comment", "marginalia"],
            line_comment: Some("--"),
            block_comment: Some(("/*", "*/")),
            indent: 2,
            keywords: WORDS,
            icon: icon!("sql"),
            ..Language::default()
        },
        Language {
            id: "mongodb",
            name: "MongoDB queries",
            extensions: &["mongodb"],
            grammar: Some(tree_sitter_javascript::LANGUAGE.into()),
            highlights: tree_sitter_javascript::HIGHLIGHT_QUERY.into(),
            line_comment: Some("//"),
            indent: 2,
            keywords: &[
                "db", "find", "findOne", "aggregate", "countDocuments", "distinct", "insertOne", "insertMany",
                "updateOne", "updateMany", "deleteOne", "deleteMany", "createIndex", "sort", "limit", "skip",
                "ObjectId", "ISODate", "getCollection", "getCollectionNames", "$match", "$group", "$project", "$sort",
                "$lookup", "$unwind", "$set", "$inc", "$push", "$in", "$exists", "$regex",
            ],
            icon: icon!("mongodb"),
            ..Language::default()
        },
        Language {
            id: "redis",
            name: "Redis commands",
            extensions: &["redis"],
            lexer: Some(redis),
            indent: 2,
            line_comment: Some("#"),
            keywords: &[
                "GET", "SET", "DEL", "EXISTS", "EXPIRE", "TTL", "TYPE", "KEYS", "SCAN", "INCR", "DECR", "MGET", "MSET",
                "HGET", "HSET", "HGETALL", "HDEL", "LPUSH", "RPUSH", "LPOP", "RPOP", "LRANGE", "LLEN", "SADD", "SREM",
                "SMEMBERS", "ZADD", "ZRANGE", "ZREM", "XADD", "XRANGE", "PUBLISH", "INFO", "DBSIZE", "PING",
            ],
            icon: icon!("redis"),
            ..Language::default()
        },
    ]
}

#[cfg(test)]
mod tests {
    use daedalus_ui::platform::ext::Registry;
    use daedalus_ui::platform::syntax::Syntaxes;
    use daedalus_ui::platform::text::Buffer;

    use super::*;

    fn token(id: &str, text: &str, word: &str) -> Token {
        let r = Registry {
            languages: all().into_iter().map(Into::into).collect(),
            ..Registry::default()
        };
        let s = Syntaxes::new(&r);
        let b = Buffer::new(text);
        let at = text.find(word).expect("is there");
        let l = r.languages.iter().find(|l| l.id == id).expect("is known");
        let tokens = match l.lexer {
            Some(f) => f(text),
            None => s.parse(id, &b).expect("has a grammar").tokens(b.rope(), 0..text.len()),
        };
        tokens
            .into_iter()
            .find(|t| t.0.contains(&at))
            .map_or(Token::Text, |t| t.1)
    }

    #[test]
    fn queries_have_colours() {
        let r = Registry {
            languages: all().into_iter().map(Into::into).collect(),
            ..Registry::default()
        };
        assert_eq!(Syntaxes::new(&r).problems, Vec::<String>::new());
        let sql = "-- a\nselect name, count(*) from users where age > 12 and city = 'Lund';";
        assert_eq!(token("sql", sql, "-- a"), Token::Comment);
        assert_eq!(token("sql", sql, "select"), Token::Keyword);
        assert_eq!(token("sql", sql, "name"), Token::Property);
        assert_eq!(token("sql", sql, "users"), Token::Type);
        assert_eq!(token("sql", sql, "12"), Token::Number);
        assert_eq!(token("sql", sql, "'Lund"), Token::String);
        assert_eq!(token("mongodb", "db.a.find({b: 'x'})", "'x"), Token::String);
        assert_eq!(token("redis", "SET \"a b\" 12", "SET"), Token::Keyword);
        assert_eq!(token("redis", "SET \"a b\" 12", "b\""), Token::Variable);
        assert_eq!(token("redis", "SET \"a b\" 12", "12"), Token::Number);
    }
}
