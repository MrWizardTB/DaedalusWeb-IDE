//! The databases there are, and how each is spoken to.

pub struct Kind {
    /// As the helper knows it.
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub light: &'static [u8],
    pub dark: &'static [u8],
    pub port: u16,
    pub user: &'static str,
    /// The ending of its query files.
    pub ending: &'static str,
    /// The words before "://" in an address.
    pub schemes: &'static [&'static str],
}

macro_rules! kind {
    ($id:literal, $name:literal, $port:literal, $user:literal, $ending:literal, $schemes:expr) => {
        Kind {
            id: $id,
            name: $name,
            icon: $id,
            light: include_bytes!(concat!("../assets/icons/", $id, ".svg")),
            dark: include_bytes!(concat!("../assets/icons/", $id, "_dark.svg")),
            port: $port,
            user: $user,
            ending: $ending,
            schemes: $schemes,
        }
    };
}

pub const ALL: &[Kind] = &[
    kind!(
        "postgresql",
        "PostgreSQL",
        5432,
        "postgres",
        "sql",
        &["postgres", "postgresql"]
    ),
    kind!("mysql", "MySQL", 3306, "root", "sql", &["mysql", "mariadb"]),
    kind!("sqlite", "SQLite", 0, "", "sql", &["sqlite", "file"]),
    kind!("mongodb", "MongoDB", 27017, "", "mongodb", &["mongodb", "mongodb+srv"]),
    kind!("redis", "Redis", 6379, "", "redis", &["redis", "rediss"]),
    kind!("oracle", "Oracle", 1521, "system", "sql", &["oracle"]),
    kind!("sqlserver", "Azure SQL", 1433, "", "sql", &["sqlserver", "mssql"]),
];

pub fn of(id: &str) -> &'static Kind {
    ALL.iter().find(|k| k.id == id).unwrap_or(&ALL[0])
}

/// A name as it has to be written in a statement.
pub fn quoted(kind: &str, name: &str) -> String {
    let plain = |upper: bool| {
        let ok = |c: char| {
            c == '_'
                || if upper {
                    c.is_ascii_uppercase()
                } else {
                    c.is_ascii_lowercase()
                }
        };
        name.starts_with(ok) && name.chars().all(|c| ok(c) || c.is_ascii_digit())
    };
    let word = crate::languages::WORDS.contains(&name.to_lowercase().as_str());
    match kind {
        "sqlserver" => format!("[{}]", name.replace(']', "]]")),
        "mysql" if plain(false) && !word => name.into(),
        "mysql" => format!("`{}`", name.replace('`', "``")),
        _ if plain(kind == "oracle") && !word => name.into(),
        _ => format!("\"{}\"", name.replace('"', "\"\"")),
    }
}

/// The statement that shows what is in a table, collection or key.
pub fn show_rows(kind: &str, group: &str, name: &str, sort: &str) -> String {
    match kind {
        "mongodb" => format!("db.getCollection({}).find()", serde_json::json!(name)),
        "redis" => {
            let key = serde_json::json!(name);
            match sort {
                "hash" => format!("HGETALL {key}"),
                "list" => format!("LRANGE {key} 0 499"),
                "set" => format!("SMEMBERS {key}"),
                "zset" => format!("ZRANGE {key} 0 499 WITHSCORES"),
                "stream" => format!("XRANGE {key} - + COUNT 500"),
                _ => format!("GET {key}"),
            }
        }
        "sqlite" => format!("select * from {}", quoted(kind, name)),
        _ => format!("select * from {}.{}", quoted(kind, group), quoted(kind, name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_quoted_when_they_must_be() {
        assert_eq!(quoted("postgresql", "users"), "users");
        assert_eq!(quoted("postgresql", "Users"), "\"Users\"");
        assert_eq!(quoted("postgresql", "order"), "\"order\"");
        assert_eq!(quoted("oracle", "USERS"), "USERS");
        assert_eq!(quoted("mysql", "a`b"), "`a``b`");
        assert_eq!(quoted("sqlserver", "a]b"), "[a]]b]");
        assert_eq!(show_rows("redis", "", "a b", "hash"), "HGETALL \"a b\"");
    }
}
