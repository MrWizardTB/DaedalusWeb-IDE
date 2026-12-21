//! Connections, who is connected, and what is asked. A connection is a
//! program of its own that talks to the server, so the IDE never waits.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use daedalus_ui::dialogs::Confirm;
use daedalus_ui::ide::{Ide, Tone};
use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::Launch;
use daedalus_ui::platform::process::{Talk, TalkEvent};
use serde_json::{Value, json};

use crate::{connect, kinds, sql};

/// Rows that are fetched at most.
const LIMIT: usize = 500;

/// What is written down about a connection. Never its password.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Conn {
    pub name: String,
    pub kind: String,
    pub host: String,
    pub port: u16,
    pub database: String,
    pub user: String,
    pub file: String,
    pub tls: bool,
    pub any_certificate: bool,
    pub read_only: bool,
    /// A MongoDB address that is looked up by its name.
    pub srv: bool,
}

impl Conn {
    pub fn json(&self) -> Value {
        json!({
            "name": self.name, "kind": self.kind, "host": self.host, "port": self.port, "database": self.database,
            "user": self.user, "file": self.file, "tls": self.tls, "anyCertificate": self.any_certificate,
            "readOnly": self.read_only, "srv": self.srv,
        })
    }

    fn read(v: &Value) -> Option<Self> {
        let s = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let b = |k: &str| v[k].as_bool().unwrap_or(false);
        let c = Self {
            name: s("name"),
            kind: s("kind"),
            host: s("host"),
            port: v["port"].as_u64().and_then(|p| p.try_into().ok()).unwrap_or(0),
            database: s("database"),
            user: s("user"),
            file: s("file"),
            tls: b("tls"),
            any_certificate: b("anyCertificate"),
            read_only: b("readOnly"),
            srv: b("srv"),
        };
        (!c.name.is_empty() && kinds::ALL.iter().any(|k| k.id == c.kind)).then_some(c)
    }

    /// Where its queries are kept.
    fn query_file(&self, env: &Env) -> PathBuf {
        let name: String = self
            .name
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || " -_.".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let name = name.trim_start_matches('.');
        env.data
            .join("queries")
            .join(format!("{name}.{}", kinds::of(&self.kind).ending))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Column {
    pub name: String,
    pub kind: String,
    pub key: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Item {
    pub name: String,
    /// table, view, collection or key
    pub kind: String,
    /// What a key holds.
    pub holds: String,
    pub columns: Vec<Column>,
}

#[derive(Clone, Debug, Default)]
pub struct Group {
    pub name: String,
    pub items: Vec<Item>,
}

fn read_tree(v: &Value) -> Vec<Group> {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let column = |c: &Value| Column {
        name: s(&c["name"]),
        kind: s(&c["type"]),
        key: c["key"] == true,
    };
    let item = |i: &Value| Item {
        name: s(&i["name"]),
        kind: s(&i["kind"]),
        holds: s(&i["type"]),
        columns: list(&i["columns"]).iter().map(column).collect(),
    };
    let group = |g: &Value| Group {
        name: s(&g["name"]),
        items: list(&g["items"]).iter().map(item).collect(),
    };
    list(&v["groups"]).iter().map(group).collect()
}

#[derive(Default)]
pub struct Live {
    talk: Option<Talk>,
    /// Goes up with every start, so an old program is not mistaken for it.
    turn: u64,
    pub ready: bool,
    pub version: String,
    pub groups: Vec<Group>,
}

#[derive(Default)]
pub struct Table {
    pub from: String,
    pub icon: &'static str,
    pub statement: String,
    pub busy: bool,
    pub error: String,
    pub note: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub more: bool,
    pub ms: u64,
    /// Goes up with every answer.
    pub turn: u64,
}

enum What {
    Open,
    Tree,
    Run { changes: bool },
}

#[derive(Default)]
pub struct Db {
    loaded: bool,
    pub conns: Vec<Conn>,
    pub live: HashMap<String, Live>,
    /// Only here, never in a file.
    pub passwords: HashMap<String, String>,
    pub active: Option<String>,
    waiting: HashMap<u64, (String, What)>,
    /// What still has to run, on which connection, the next one first.
    queue: Vec<(String, String)>,
    next: u64,
    pub table: Table,
}

static DB: Mutex<Option<Db>> = Mutex::new(None);

pub struct Guard(MutexGuard<'static, Option<Db>>);

impl std::ops::Deref for Guard {
    type Target = Db;
    fn deref(&self) -> &Db {
        self.0.as_ref().expect("db() fills it")
    }
}

impl std::ops::DerefMut for Guard {
    fn deref_mut(&mut self) -> &mut Db {
        self.0.as_mut().expect("db() fills it")
    }
}

fn list_file(env: &Env) -> PathBuf {
    env.config.join("databases.json")
}

/// Everything there is. Let it go before a dialog or a note is opened.
pub fn db(env: &Env) -> Guard {
    let mut g = DB.lock().unwrap_or_else(PoisonError::into_inner);
    let d = g.get_or_insert_with(Db::default);
    if !d.loaded {
        d.loaded = true;
        let text = std::fs::read_to_string(list_file(env)).unwrap_or_default();
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        d.conns = v.as_array().into_iter().flatten().filter_map(Conn::read).collect();
        d.active = d.conns.first().map(|c| c.name.clone());
    }
    Guard(g)
}

fn write_list(ide: &mut Ide) {
    let all: Vec<Value> = db(&ide.env).conns.iter().map(Conn::json).collect();
    let text = serde_json::to_string_pretty(&all).unwrap_or_default();
    std::fs::create_dir_all(&ide.env.config).ok();
    if let Err(e) = std::fs::write(list_file(&ide.env), text) {
        ide.note(Tone::Error, "The connection was not saved", &e.to_string());
    }
}

/// Adds a connection, or puts it in the place of `old`.
pub fn keep(ide: &mut Ide, old: Option<&str>, c: Conn, password: Option<String>) {
    {
        let mut d = db(&ide.env);
        if let Some(o) = old {
            d.live.remove(o);
            d.passwords.remove(o);
        }
        if let Some(p) = password {
            d.passwords.insert(c.name.clone(), p);
        }
        d.active = Some(c.name.clone());
        let at = d
            .conns
            .iter()
            .position(|x| Some(x.name.as_str()) == old || x.name == c.name);
        match at {
            Some(i) => d.conns[i] = c,
            None => d.conns.push(c),
        }
    }
    write_list(ide);
}

pub fn remove(ide: &mut Ide, name: &str) {
    {
        let mut d = db(&ide.env);
        d.conns.retain(|c| c.name != name);
        d.live.remove(name);
        d.passwords.remove(name);
        if d.active.as_deref() == Some(name) {
            d.active = d.conns.first().map(|c| c.name.clone());
        }
    }
    write_list(ide);
}

impl Db {
    fn ask(&mut self, name: &str, what: What, mut message: Value) -> bool {
        self.next += 1;
        let id = self.next;
        message["id"] = json!(id);
        let sent = self
            .live
            .get_mut(name)
            .and_then(|l| l.talk.as_mut())
            .is_some_and(|t| t.send(&message.to_string()));
        if sent {
            self.waiting.insert(id, (name.into(), what));
        }
        sent
    }

    pub fn conn(&self, name: &str) -> Option<&Conn> {
        self.conns.iter().find(|c| c.name == name)
    }
}

/// The helper runs with the IDE's own Node.
fn launch(env: &Env) -> Result<Launch, String> {
    let node = if cfg!(windows) { "node/node.exe" } else { "node/node" };
    match (
        env.bundled("tools/db.mjs"),
        env.bundled(node).or_else(|| env.find("node")),
    ) {
        (Some(js), Some(node)) => Ok(Launch::new(node, &["--no-warnings", &js.to_string_lossy()])),
        _ => Err("Databases come with the installed IDE. In a build from source, run scripts/bundle first.".into()),
    }
}

/// Connects; asks for the password first if it is not known.
pub fn connect(ide: &mut Ide, name: &str) {
    let known = {
        let d = db(&ide.env);
        let Some(c) = d.conn(name) else { return };
        c.kind == "sqlite" || d.passwords.contains_key(name)
    };
    if !known {
        ide.dialogs.push(Box::new(connect::Password::new(name)));
        return;
    }
    start(ide, name);
}

pub fn start(ide: &mut Ide, name: &str) {
    let launch = match launch(&ide.env) {
        Ok(l) => l,
        Err(e) => return failed(ide, name, &e),
    };
    let mut d = db(&ide.env);
    let Some(c) = d.conn(name).cloned() else { return };
    d.next += 1;
    let turn = d.next;
    let (post, who) = (ide.jobs.post(), name.to_string());
    let on = move |e: TalkEvent| {
        let who = who.clone();
        post.send(move |ide: &mut Ide| match e {
            TalkEvent::Line(l) => answer(ide, &l),
            TalkEvent::Ended(words) => ended(ide, &who, turn, &words),
        });
    };
    let dir = ide.env.home.clone();
    let talk = match Talk::start(&ide.env, &launch, &dir, on) {
        Ok(t) => t,
        Err(e) => {
            drop(d);
            return failed(ide, name, &e);
        }
    };
    let live = Live {
        talk: Some(talk),
        turn,
        ..Live::default()
    };
    d.live.insert(name.into(), live);
    let mut m = c.json();
    m["op"] = json!("open");
    m["password"] = json!(d.passwords.get(name).cloned().unwrap_or_default());
    d.ask(name, What::Open, m);
}

/// Ends the connection, and with it whatever it is doing.
pub fn disconnect(ide: &Ide, name: &str) {
    let mut d = db(&ide.env);
    d.live.remove(name);
    d.waiting.retain(|_, w| w.0 != name);
    d.queue.retain(|q| q.0 != name);
    if d.table.busy && d.table.from == name {
        d.table.busy = false;
        d.table.error = "Stopped".into();
        d.table.turn += 1;
    }
}

fn failed(ide: &mut Ide, name: &str, why: &str) {
    disconnect(ide, name);
    {
        let mut d = db(&ide.env);
        d.queue.clear();
        if d.table.from == name {
            d.table.error = why.into();
        }
        // Another try asks again: it may have been mistyped.
        d.passwords.remove(name);
    }
    ide.note(Tone::Error, &format!("{name} is not connected"), why);
}

fn ended(ide: &mut Ide, name: &str, turn: u64, words: &str) {
    let mine = db(&ide.env).live.get(name).is_some_and(|l| l.turn == turn);
    if mine {
        let why = if words.is_empty() {
            "The connection ended."
        } else {
            words
        };
        disconnect(ide, name);
        ide.note(Tone::Warning, &format!("{name} is not connected any more"), why);
    }
}

fn answer(ide: &mut Ide, line: &str) {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return;
    };
    let mut d = db(&ide.env);
    let Some((name, what)) = v["id"].as_u64().and_then(|i| d.waiting.remove(&i)) else {
        return;
    };
    let error = v["error"].as_str().map(str::to_string);
    match what {
        What::Open => {
            if let Some(e) = error {
                drop(d);
                return failed(ide, &name, &e);
            }
            if let Some(l) = d.live.get_mut(&name) {
                l.ready = true;
                l.version = v["version"].as_str().unwrap_or_default().into();
            }
            d.ask(&name, What::Tree, json!({"op": "tree"}));
            next(&mut d, &name);
        }
        What::Tree => {
            if let Some(l) = d.live.get_mut(&name) {
                l.groups = read_tree(&v);
            }
            if let Some(e) = error {
                drop(d);
                ide.note(Tone::Warning, &format!("The tables of {name} were not read"), &e);
            }
        }
        What::Run { changes } => {
            let t = &mut d.table;
            t.busy = false;
            t.turn += 1;
            t.ms = v["ms"].as_u64().unwrap_or(0);
            t.error = error.unwrap_or_default();
            t.note = v["note"].as_str().unwrap_or_default().into();
            t.more = v["more"] == true;
            let text = |c: &Value| c.as_str().map(str::to_string);
            t.columns = v["columns"].as_array().into_iter().flatten().filter_map(text).collect();
            t.rows = v["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|r| r.as_array().into_iter().flatten().map(text).collect())
                .collect();
            let well = t.error.is_empty();
            if changes && well {
                d.ask(&name, What::Tree, json!({"op": "tree"}));
            }
            if well {
                next(&mut d, &name);
            } else if !d.queue.is_empty() {
                let left = d.queue.len();
                let s = if left == 1 { "" } else { "s" };
                let more = format!(
                    "\n\nIn:\n{}\n\n{left} statement{s} after it did not run.",
                    d.table.statement
                );
                d.table.error.push_str(&more);
                d.queue.clear();
            }
        }
    }
}

pub fn refresh(ide: &Ide, name: &str) {
    db(&ide.env).ask(name, What::Tree, json!({"op": "tree"}));
}

/// Starts what waits in the queue.
fn next(d: &mut Db, name: &str) {
    if d.queue.first().is_some_and(|q| q.0 == name) {
        let (_, statement) = d.queue.remove(0);
        d.table.busy = true;
        d.table.statement.clone_from(&statement);
        ask_run(d, name, &statement);
    }
}

fn ask_run(d: &mut Db, name: &str, statement: &str) {
    let first = sql::verb(statement);
    // What changes the list of tables or keys.
    let kind = d.conn(name).map(|c| c.kind.clone()).unwrap_or_default();
    let changes = match kind.as_str() {
        "redis" => matches!(
            first.as_str(),
            "set" | "del" | "hset" | "lpush" | "rpush" | "sadd" | "zadd" | "flushdb" | "flushall"
        ),
        "mongodb" => statement.contains("insert") || statement.contains("drop"),
        _ => matches!(first.as_str(), "create" | "drop" | "alter" | "rename"),
    };
    d.ask(
        name,
        What::Run { changes },
        json!({"op": "run", "text": statement, "limit": LIMIT}),
    );
}

/// Runs statements one after the other, after a question if one deletes much.
pub fn run(ide: &mut Ide, name: &str, statements: Vec<String>) {
    let kind = db(&ide.env).conn(name).map(|c| (c.kind.clone(), c.read_only));
    let Some((kind, read_only)) = kind else { return };
    let risky = statements.iter().find_map(|s| Some((s, sql::danger(&kind, s)?)));
    if let Some((statement, why)) = risky.filter(|_| !read_only) {
        let short: String = statement.chars().take(300).collect();
        let (n, s) = (name.to_string(), statements.clone());
        ide.dialogs.push(Box::new(Confirm {
            title: format!("Run this on {name}?"),
            text: format!("{why}\n\n{short}"),
            button: "Run".into(),
            danger: true,
            then: Box::new(move |ide| run_now(ide, &n, s.clone())),
        }));
        return;
    }
    run_now(ide, name, statements);
}

fn run_now(ide: &mut Ide, name: &str, statements: Vec<String>) {
    let ready = {
        let mut d = db(&ide.env);
        if d.table.busy {
            drop(d);
            return ide.note(
                Tone::Info,
                "One statement at a time",
                "The last one still runs. Stop it in the Result window.",
            );
        }
        let turn = d.table.turn;
        let icon = d.conn(name).map_or("database", |c| kinds::of(&c.kind).icon);
        d.table = Table {
            from: name.into(),
            icon,
            busy: true,
            turn,
            ..Table::default()
        };
        let ready = d.live.get(name).is_some_and(|l| l.ready);
        d.queue = statements.into_iter().map(|s| (name.to_string(), s)).collect();
        if ready {
            next(&mut d, name);
        }
        ready
    };
    if !ready {
        connect(ide, name);
    }
    ide.show_window("result");
    ide.focus_editor = true;
}

/// Nobody gave the password.
pub fn gave_up(ide: &Ide, name: &str) {
    db(&ide.env).queue.clear();
    disconnect(ide, name);
}

/// The connection a file is for: its own, or the chosen one of that kind.
fn conn_for(d: &Db, env: &Env, path: &Path) -> Option<String> {
    let ending = path.extension()?.to_str()?;
    if let Some(c) = d.conns.iter().find(|c| c.query_file(env) == path) {
        return Some(c.name.clone());
    }
    let ending = if matches!(ending, "ddl" | "psql") {
        "sql"
    } else {
        ending
    };
    let fits = |c: &&Conn| kinds::of(&c.kind).ending == ending;
    let active = d.active.as_deref().and_then(|a| d.conn(a)).filter(fits);
    active.or_else(|| d.conns.iter().find(fits)).map(|c| c.name.clone())
}

pub fn with_tree<R>(ide: &Ide, path: &Path, f: impl FnOnce(&str, &[Group]) -> R) -> Option<R> {
    let d = db(&ide.env);
    let name = conn_for(&d, &ide.env, path)?;
    let (c, l) = (d.conn(&name)?, d.live.get(&name)?);
    Some(f(&c.kind, &l.groups))
}

/// The selected statements, or the one around the caret.
pub fn run_here(ide: &mut Ide) {
    run_file(ide, false);
}

pub fn run_all(ide: &mut Ide) {
    run_file(ide, true);
}

fn run_file(ide: &mut Ide, all: bool) {
    let Some(e) = ide.editor() else { return };
    let language = e.language.as_ref().map_or("", |l| l.id);
    let c = e.carets.primary();
    let rope = e.buffer.rope();
    let list = if all {
        sql::statements(language, &rope.to_string())
    } else if c.has_selection() {
        sql::statements(language, &e.buffer.slice(c.range()))
    } else {
        let s = sql::statement_at(language, &rope.to_string(), rope.char_to_byte(c.head));
        if s.is_empty() { Vec::new() } else { vec![s] }
    };
    let path = e.path.clone();
    if list.is_empty() {
        return ide.note(
            Tone::Info,
            "There is no statement here",
            "Put the caret in one and try again.",
        );
    }
    let name = conn_for(&db(&ide.env), &ide.env, &path);
    match name {
        Some(n) => run(ide, &n, list),
        None => connect::open(ide, None),
    }
}

pub fn open_query(ide: &mut Ide, name: &str) {
    let file = {
        let mut d = db(&ide.env);
        d.active = Some(name.into());
        d.conn(name).map(|c| (c.query_file(&ide.env), c.kind.clone()))
    };
    let Some((path, kind)) = file else { return };
    if !path.exists() {
        let hello = match kind.as_str() {
            "mongodb" => "// Ctrl+Enter runs the statement at the caret.\n",
            "redis" => "# Ctrl+Enter runs the line of the caret.\n",
            _ => "-- Ctrl+Enter runs the statement at the caret.\n",
        };
        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
        if let Err(e) = made.and_then(|()| std::fs::write(&path, hello)) {
            return ide.note(Tone::Error, "The query was not made", &e.to_string());
        }
    }
    ide.open(&path);
}

pub fn new_query(ide: &mut Ide) {
    let name = db(&ide.env).active.clone();
    match name {
        Some(n) => open_query(ide, &n),
        None => connect::open(ide, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_is_written_and_read_without_its_password() {
        let c = Conn {
            name: "Shop: test/1".into(),
            kind: "mysql".into(),
            host: "localhost".into(),
            port: 3306,
            read_only: true,
            ..Conn::default()
        };
        assert_eq!(Conn::read(&c.json()), Some(c.clone()));
        assert!(!c.json().to_string().contains("password"));
        assert_eq!(Conn::read(&json!({"name": "a", "kind": "other"})), None);
        let env = Env::new("Test");
        let f = c.query_file(&env);
        assert_eq!(f.file_name().and_then(|n| n.to_str()), Some("Shop_ test_1.sql"));
    }

    #[test]
    fn the_tree_is_read() {
        let v = json!({"groups": [{"name": "a", "items": [{"name": "t", "kind": "table", "columns": [{"name": "c", "type": "int", "key": true}]}]}]});
        let t = read_tree(&v);
        assert!(t[0].items[0].columns[0].key);
        assert!(read_tree(&json!({})).is_empty());
    }
}
