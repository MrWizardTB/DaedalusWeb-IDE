//! The dialogs for a new connection and for its password.

use daedalus_ui::dialogs::{buttons, entered, error, focus_once, modal, name_label};
use daedalus_ui::egui::{Align2, Id, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use daedalus_ui::ext::Dialog;
use daedalus_ui::ide::Ide;
use daedalus_ui::widgets::{Look, button, check, field, secret};
use daedalus_ui::{icons, theme};

use crate::kinds::{self, ALL};
use crate::state::{self, Conn, db};

pub struct Connect {
    old: Option<String>,
    c: Conn,
    port: String,
    address: String,
    password: String,
    /// The name follows the other fields until it is changed.
    named: bool,
    /// Addresses found in the project's own files.
    found: Vec<(String, String)>,
    error: String,
    first: bool,
}

pub fn open(ide: &mut Ide, edit: Option<&str>) {
    let old = edit.and_then(|n| db(&ide.env).conn(n).cloned());
    let port = |c: &Conn| if c.port == 0 { String::new() } else { c.port.to_string() };
    let new = || Conn {
        kind: "postgresql".into(),
        host: "localhost".into(),
        user: ALL[0].user.into(),
        ..Conn::default()
    };
    let password = edit.and_then(|n| db(&ide.env).passwords.get(n).cloned());
    let c = old.clone().unwrap_or_else(new);
    let d = Connect {
        port: port(&c),
        named: old.is_some(),
        old: old.map(|c| c.name),
        c,
        address: String::new(),
        password: password.unwrap_or_default(),
        found: addresses(ide),
        error: String::new(),
        first: true,
    };
    ide.dialogs.push(Box::new(d));
}

/// Database addresses in `.env` files of a trusted project: name and address.
fn addresses(ide: &Ide) -> Vec<(String, String)> {
    let Some(p) = ide.project.as_ref().filter(|_| ide.trusted) else {
        return Vec::new();
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for f in [".env.local", ".env.development", ".env"] {
        for l in p.read(f).unwrap_or_default().lines() {
            let Some((name, v)) = l.split_once('=') else { continue };
            let v = v.trim().trim_matches(['"', '\'']);
            let name = name.trim().trim_start_matches("export ");
            if parse(v).is_some() && !out.iter().any(|o| o.0 == name) {
                out.push((name.into(), v.into()));
            }
        }
    }
    out.truncate(4);
    out
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let hex = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', Some(n)) => {
                out.push(n);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `postgres://user:password@host:port/database?sslmode=require`
fn parse(address: &str) -> Option<(Conn, Option<String>)> {
    let (scheme, rest) = address.trim().split_once(':')?;
    let scheme = scheme.to_lowercase();
    let kind = ALL.iter().find(|k| k.schemes.contains(&scheme.as_str()))?;
    let mut c = Conn {
        kind: kind.id.into(),
        ..Conn::default()
    };
    if kind.id == "sqlite" {
        let file = rest.trim_start_matches("//").split('?').next()?;
        c.file = decode(file);
        return (!file.is_empty()).then_some((c, None));
    }
    let rest = rest.strip_prefix("//")?;
    let (rest, options) = rest.split_once('?').unwrap_or((rest, ""));
    // "sqlserver://host:1433;database=a;user=b"
    let (rest, more) = rest.split_once(';').unwrap_or((rest, ""));
    let (place, database) = rest.split_once('/').unwrap_or((rest, ""));
    c.database = decode(database);
    let (who, host) = place.rsplit_once('@').unwrap_or(("", place));
    let (user, mut password) = match who.split_once(':') {
        Some((u, p)) => (decode(u), Some(decode(p))),
        None => (decode(who), None),
    };
    c.user = user;
    let (host, port) = match host.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) && !h.ends_with(':') => (h, p.parse().unwrap_or(0)),
        _ => (host, 0),
    };
    c.host = host.trim_matches(['[', ']']).into();
    c.port = port;
    c.srv = scheme == "mongodb+srv";
    c.tls = c.srv || scheme == "rediss" || kind.id == "sqlserver";
    for (k, v) in options
        .split('&')
        .chain(more.split(';'))
        .filter_map(|o| o.split_once('='))
    {
        match (k.to_lowercase().as_str(), v.to_lowercase().as_str()) {
            ("sslmode", "disable") | ("ssl" | "tls" | "encrypt", "false") => c.tls = false,
            (
                "sslmode" | "ssl-mode",
                "require" | "required" | "verify-ca" | "verify-full" | "verify_ca" | "verify_identity",
            )
            | ("ssl" | "tls" | "encrypt", "true") => c.tls = true,
            ("trustservercertificate", "true") => c.any_certificate = true,
            ("database" | "initial catalog", _) => c.database = decode(v),
            ("user" | "user id", _) => c.user = decode(v),
            ("password", _) => password = Some(decode(v)),
            _ => {}
        }
    }
    (!c.host.is_empty()).then_some((c, password))
}

impl Connect {
    fn take(&mut self, address: &str) {
        let Some((c, password)) = parse(address) else { return };
        self.port = if c.port == 0 { String::new() } else { c.port.to_string() };
        self.c = Conn {
            name: std::mem::take(&mut self.c.name),
            read_only: self.c.read_only,
            ..c
        };
        self.password = password.unwrap_or_default();
        self.address.clear();
    }

    fn choose(&mut self, id: &str) {
        let old = kinds::of(&self.c.kind);
        let new = kinds::of(id);
        self.c.kind = id.into();
        if self.c.user.is_empty() || self.c.user == old.user {
            self.c.user = new.user.into();
        }
        self.c.srv = false;
        self.port.clear();
        // The cloud takes nothing else.
        self.c.tls = id == "sqlserver";
        self.error.clear();
        self.first = true;
    }

    /// One that no other connection has.
    fn default_name(&self, ide: &Ide) -> String {
        let k = kinds::of(&self.c.kind);
        let d = db(&ide.env);
        let free = |n: &str| self.old.as_deref() == Some(n) || d.conn(n).is_none();
        let first = self.short_name();
        let with_kind = format!("{first} ({})", k.name);
        std::iter::once(first)
            .chain([with_kind.clone()])
            .chain((2..).map(|i| format!("{with_kind} {i}")))
            .find(|n| free(n))
            .unwrap_or_default()
    }

    fn short_name(&self) -> String {
        let k = kinds::of(&self.c.kind);
        if k.id == "sqlite" {
            let f = std::path::Path::new(&self.c.file).file_name();
            return f.map_or_else(|| "SQLite".into(), |f| f.to_string_lossy().into_owned());
        }
        let what = if self.c.database.is_empty() {
            k.name
        } else {
            &self.c.database
        };
        format!("{what} on {}", self.c.host)
    }

    fn check(&mut self, ide: &Ide) -> Result<Conn, String> {
        let mut c = self.c.clone();
        for s in [&mut c.name, &mut c.host, &mut c.database, &mut c.user, &mut c.file] {
            *s = s.trim().to_string();
        }
        if c.kind == "sqlite" {
            if let Some(rest) = c.file.strip_prefix("~/") {
                c.file = ide.env.home.join(rest).to_string_lossy().into_owned();
            } else if let Some(p) = ide.project.as_ref().filter(|_| !c.file.is_empty()) {
                c.file = p.root.join(&c.file).to_string_lossy().into_owned();
            }
            if !std::path::Path::new(&c.file).is_file() {
                return Err("There is no such file.".into());
            }
        } else if c.host.is_empty() {
            return Err("Where is the server?".into());
        }
        c.port = match self.port.trim() {
            "" => 0,
            p => p.parse().map_err(|_| "The port is a number up to 65535.")?,
        };
        if !self.named || c.name.is_empty() {
            c.name = self.default_name(ide);
        }
        let taken = db(&ide.env).conn(&c.name).is_some();
        if taken && self.old.as_deref() != Some(c.name.as_str()) {
            return Err(format!("There is already a connection named {}.", c.name));
        }
        Ok(c)
    }
}

fn labeled(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        name_label(ui, label);
        add(ui);
    });
}

impl Dialog for Connect {
    fn show(&mut self, ui: &mut Ui, ide: &mut Ide) -> bool {
        let mut done = false;
        let mut cancel = false;
        let title = if self.old.is_some() {
            "Edit Connection"
        } else {
            "Connect to Database"
        };
        let keep = modal(ui, "connect", 560.0, title, |ui| {
            let id = |n: &str| Id::unique(("connect", n));
            // A field is 16 narrower than it is told.
            let w = 540.0;
            self.kinds(ui, w - 16.0);
            ui.add_space(2.0);
            if self.c.kind == "sqlite" {
                labeled(ui, "File", |ui| {
                    focus_once(ui, id("file"), &mut self.first);
                    field(ui, id("file"), &mut self.c.file, "data/app.db", w);
                });
            } else {
                let mut take = None;
                labeled(ui, "Paste an address, or fill in the fields below", |ui| {
                    focus_once(ui, id("address"), &mut self.first);
                    let k = kinds::of(&self.c.kind);
                    let hint = format!("{}://user:password@host/database", k.schemes[0]);
                    field(ui, id("address"), &mut self.address, &hint, w);
                    if parse(&self.address).is_some() {
                        take = Some(self.address.clone());
                    }
                    if !self.found.is_empty() {
                        ui.horizontal(|ui| {
                            name_label(ui, "In this project:");
                            for (n, a) in &self.found {
                                if button(ui, n, Look::Plain).clicked() {
                                    take = Some(a.clone());
                                }
                            }
                        });
                    }
                });
                if let Some(a) = take {
                    self.take(&a);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    labeled(ui, "Server", |ui| {
                        field(ui, id("host"), &mut self.c.host, "localhost", 416.0);
                    });
                    let port = kinds::of(&self.c.kind).port.to_string();
                    labeled(ui, "Port", |ui| {
                        field(ui, id("port"), &mut self.port, &port, 128.0);
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    labeled(ui, "User", |ui| {
                        field(ui, id("user"), &mut self.c.user, "", 272.0);
                    });
                    labeled(ui, "Password", |ui| {
                        secret(ui, id("password"), &mut self.password, "", 272.0);
                    });
                });
                let (label, hint) = match self.c.kind.as_str() {
                    "oracle" => ("Service", "FREEPDB1"),
                    "redis" => ("Database number", "0"),
                    _ => ("Database", ""),
                };
                labeled(ui, label, |ui| {
                    field(ui, id("database"), &mut self.c.database, hint, w);
                });
            }
            labeled(ui, "Name in the list", |ui| {
                let mut name = if self.named {
                    self.c.name.clone()
                } else {
                    self.default_name(ide)
                };
                if field(ui, id("name"), &mut name, "", w).changed() {
                    self.named = true;
                    self.c.name = name;
                }
            });
            check(ui, &mut self.c.read_only, "Only read, never change anything");
            if self.c.kind != "sqlite" {
                check(ui, &mut self.c.tls, "Encrypt the connection");
                if self.c.tls {
                    check(
                        ui,
                        &mut self.c.any_certificate,
                        "Accept a certificate that cannot be checked",
                    );
                }
                name_label(
                    ui,
                    "The password stays in memory until you close the IDE. It is never saved.",
                );
            }
            error(ui, &self.error);
            done = entered(ui);
            buttons(ui, |ui| {
                done |= button(ui, "Connect", Look::Main).clicked();
                cancel = button(ui, "Cancel", Look::Plain).clicked();
            });
        });
        if done {
            match self.check(ide) {
                Ok(c) => {
                    let name = c.name.clone();
                    let password = (c.kind != "sqlite").then(|| self.password.clone());
                    state::keep(ide, self.old.as_deref(), c, password);
                    state::connect(ide, &name);
                    ide.show_window("database");
                    return false;
                }
                Err(e) => self.error = e,
            }
        }
        keep && !cancel
    }
}

impl Connect {
    fn kinds(&mut self, ui: &mut Ui, width: f32) {
        let p = theme::p();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            #[allow(clippy::cast_precision_loss)]
            let n = ALL.len() as f32;
            let size = vec2((width - 6.0 * (n - 1.0)) / n, 58.0);
            let mut chosen = None;
            for k in ALL {
                let on = self.c.kind == k.id;
                let (r, resp) = ui.allocate_exact_size(size, Sense::click());
                let edge = if on {
                    Stroke::new(1.5, p.accent)
                } else {
                    Stroke::new(1.0, p.edge)
                };
                let ground = if resp.hovered() { p.hover } else { p.field };
                ui.painter().rect(r, theme::R_FIELD, ground, edge, StrokeKind::Inside);
                if resp.has_focus() {
                    ui.painter().rect_stroke(
                        r.expand(3.0),
                        theme::R_FIELD + 3.0,
                        Stroke::new(1.5, p.focus),
                        StrokeKind::Inside,
                    );
                }
                icons::color(ui.painter(), k.icon, pos2(r.center().x, r.top() + 21.0), 20.0, p.text);
                ui.painter().text(
                    pos2(r.center().x, r.bottom() - 13.0),
                    Align2::CENTER_CENTER,
                    k.name,
                    theme::ui(11.5),
                    p.text,
                );
                if resp.clicked() {
                    chosen = Some(k.id);
                }
            }
            if let Some(id) = chosen {
                self.choose(id);
            }
        });
    }
}

/// Asked once in every session.
pub struct Password {
    name: String,
    value: String,
    first: bool,
}

impl Password {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            value: String::new(),
            first: true,
        }
    }
}

impl Dialog for Password {
    fn show(&mut self, ui: &mut Ui, ide: &mut Ide) -> bool {
        let mut done = false;
        let mut cancel = false;
        let keep = modal(ui, "password", 400.0, &format!("Password for {}", self.name), |ui| {
            let id = Id::unique("database password");
            focus_once(ui, id, &mut self.first);
            secret(ui, id, &mut self.value, "", 380.0);
            ui.label(
                RichText::new("It stays in memory until you close the IDE. Leave it empty if there is none.")
                    .color(theme::p().dim),
            );
            done = entered(ui);
            buttons(ui, |ui| {
                done |= button(ui, "Connect", Look::Main).clicked();
                cancel = button(ui, "Cancel", Look::Plain).clicked();
            });
        });
        if done {
            db(&ide.env)
                .passwords
                .insert(self.name.clone(), std::mem::take(&mut self.value));
            state::start(ide, &self.name);
            return false;
        }
        if !keep || cancel {
            state::gave_up(ide, &self.name);
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read() {
        let (c, p) = parse("postgres://me:p%40ss@db.example.com:6543/shop?sslmode=require").expect("reads");
        assert_eq!(
            (c.kind.as_str(), c.host.as_str(), c.port),
            ("postgresql", "db.example.com", 6543)
        );
        assert_eq!((c.user.as_str(), c.database.as_str(), c.tls), ("me", "shop", true));
        assert_eq!(p.as_deref(), Some("p@ss"));
        let (c, p) = parse("mongodb+srv://u:p@cluster.example.net/app").expect("reads");
        assert!(c.srv && c.tls && c.port == 0 && p.is_some());
        let (c, _) = parse("redis://localhost").expect("reads");
        assert_eq!((c.host.as_str(), c.port, c.tls), ("localhost", 0, false));
        let (c, _) = parse("sqlserver://a.example.net:1433;database=x;encrypt=true").expect("reads");
        assert_eq!(
            (c.host.as_str(), c.database.as_str(), c.tls),
            ("a.example.net", "x", true)
        );
        let (c, _) = parse("file:./dev.db").expect("reads");
        assert_eq!((c.kind.as_str(), c.file.as_str()), ("sqlite", "./dev.db"));
        for bad in ["", "https://a.b", "postgres://", "postgres:x", "sqlite:"] {
            assert!(parse(bad).is_none(), "{bad}");
        }
        assert_eq!(decode("%zå%2"), "%zå%2");
    }
}
