//! The Database window: connections with their tables and columns.

use std::collections::HashSet;

use daedalus_ui::dialogs::Confirm;
use daedalus_ui::egui::{Align2, ScrollArea, Ui, pos2, vec2};
use daedalus_ui::ext::{Side, ToolWindow};
use daedalus_ui::ide::Ide;
use daedalus_ui::widgets::{Look, button, empty, icon_button, menu_item, row, text};
use daedalus_ui::{icons, theme};

use crate::state::{self, Item, db};
use crate::{connect, kinds};

#[derive(Default)]
pub struct Databases {
    open: HashSet<String>,
    /// Connections that opened by themselves once they were there.
    shown: HashSet<String>,
}

/// What to do after the lists are let go.
enum Do {
    Connect(String),
    Disconnect(String),
    Query(String),
    Refresh(String),
    Edit(String),
    Remove(String),
    Show(String, String),
    Choose(String),
}

struct Line<'a> {
    depth: f32,
    icon: &'a str,
    /// Its icon has its own colours.
    colored: bool,
    name: &'a str,
    more: &'a str,
    /// `None` without an arrow.
    open: Option<bool>,
    selected: bool,
}

fn line(ui: &mut Ui, l: &Line) -> daedalus_ui::egui::Response {
    let p = theme::p();
    let (r, resp) = row(ui, 24.0, l.selected, l.name);
    if !ui.is_rect_visible(r) {
        return resp;
    }
    let x = r.left() + 14.0 + l.depth * 16.0;
    let y = r.center().y;
    if let Some(open) = l.open {
        let arrow = if open { "chevron-down" } else { "chevron-right" };
        icons::mono(ui.painter(), arrow, pos2(x, y), 14.0, p.dim);
    }
    if l.colored {
        icons::color(ui.painter(), l.icon, pos2(x + 18.0, y), 15.0, p.text);
    } else {
        icons::mono(ui.painter(), l.icon, pos2(x + 18.0, y), 14.0, p.dim);
    }
    let at = pos2(x + 32.0, y);
    let width = r.right() - at.x - 8.0;
    let used = text(
        ui.painter(),
        at,
        Align2::LEFT_CENTER,
        l.name,
        theme::ui(13.0),
        p.text,
        width,
    );
    let left = width - used.width() - 8.0;
    if !l.more.is_empty() && left > 20.0 {
        let at = pos2(used.right() + 8.0, y);
        text(
            ui.painter(),
            at,
            Align2::LEFT_CENTER,
            l.more,
            theme::ui(12.0),
            p.dim,
            left,
        );
    }
    resp
}

impl Databases {
    fn arrow(&mut self, key: &str) {
        if !self.open.remove(key) {
            self.open.insert(key.into());
        }
    }

    fn item(&mut self, ui: &mut Ui, (conn, kind): (&str, &str), group: &str, depth: f32, i: &Item) -> Option<Do> {
        let key = format!("{conn}\n{group}\n{}", i.name);
        let open = self.open.contains(&key);
        let l = Line {
            depth,
            icon: match i.kind.as_str() {
                "view" => "search",
                "key" => "keyword",
                _ => "list",
            },
            colored: false,
            name: &i.name,
            more: &i.holds,
            open: (!i.columns.is_empty()).then_some(open),
            selected: false,
        };
        let resp = line(ui, &l).on_hover_text("Double-click shows what is in it");
        let show = || Do::Show(conn.into(), kinds::show_rows(kind, group, &i.name, &i.holds));
        let mut act = None;
        resp.context_menu(|ui| {
            if menu_item(ui, "list", "Show Rows", "", true).clicked() {
                act = Some(show());
                ui.close();
            }
            if menu_item(ui, "copy", "Copy Name", "", true).clicked() {
                ui.copy_text(kinds::quoted(kind, &i.name));
                ui.close();
            }
        });
        if resp.double_clicked() {
            act = Some(show());
        } else if resp.clicked() && !i.columns.is_empty() {
            self.arrow(&key);
        }
        if open {
            for c in &i.columns {
                let l = Line {
                    depth: depth + 1.0,
                    icon: if c.key { "lock" } else { "field" },
                    colored: false,
                    name: &c.name,
                    more: &c.kind,
                    open: None,
                    selected: false,
                };
                let resp = line(ui, &l);
                resp.context_menu(|ui| {
                    if menu_item(ui, "copy", "Copy Name", "", true).clicked() {
                        ui.copy_text(kinds::quoted(kind, &c.name));
                        ui.close();
                    }
                });
            }
        }
        act
    }
}

impl ToolWindow for Databases {
    fn id(&self) -> &'static str {
        "database"
    }
    fn title(&self) -> &'static str {
        "Database"
    }
    fn icon(&self) -> &'static str {
        "database"
    }
    fn side(&self) -> Side {
        Side::Right
    }

    fn header(&mut self, ui: &mut Ui, ide: &mut Ide) {
        if icon_button(ui, "add", "Connect to a database", false).clicked() {
            connect::open(ide, None);
        }
        let active = db(&ide.env).active.clone();
        if let Some(a) = active {
            if icon_button(ui, "file", &format!("New query for {a}"), false).clicked() {
                state::open_query(ide, &a);
            }
            if icon_button(ui, "refresh", "Read the tables again", false).clicked() {
                state::refresh(ide, &a);
            }
        }
    }

    fn ui(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let d = db(&ide.env);
        if d.conns.is_empty() {
            drop(d);
            empty(
                ui,
                "No database yet",
                "PostgreSQL, MySQL, SQLite, MongoDB, Redis, Oracle and Azure SQL.",
            );
            let at = ui.max_rect().center() + vec2(-70.0, 46.0);
            let place = daedalus_ui::egui::Rect::from_min_size(at, vec2(160.0, 32.0));
            ui.scope_builder(daedalus_ui::egui::UiBuilder::new().max_rect(place), |ui| {
                if button(ui, "Connect to Database…", Look::Main).clicked() {
                    connect::open(ide, None);
                }
            });
            return;
        }
        let mut act = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for c in &d.conns {
                let live = d.live.get(&c.name);
                if live.is_some_and(|l| !l.groups.is_empty()) && self.shown.insert(c.name.clone()) {
                    self.open.insert(c.name.clone());
                } else if live.is_none() {
                    self.shown.remove(&c.name);
                }
                let k = kinds::of(&c.kind);
                let more = match live {
                    None => "not connected".into(),
                    Some(l) if !l.ready => "connecting…".into(),
                    Some(l) => format!(
                        "{} {}{}",
                        k.name,
                        l.version,
                        if c.read_only { ", only reads" } else { "" }
                    ),
                };
                let open = self.open.contains(&c.name) && live.is_some();
                let l = Line {
                    depth: 0.0,
                    icon: k.icon,
                    colored: true,
                    name: &c.name,
                    more: &more,
                    open: live.map(|_| open),
                    selected: d.active.as_ref() == Some(&c.name),
                };
                let resp = line(ui, &l);
                resp.context_menu(|ui| {
                    let mut item = |ui: &mut Ui, icon: &str, label: &str, then: Do| {
                        if menu_item(ui, icon, label, "", true).clicked() {
                            act = Some(then);
                            ui.close();
                        }
                    };
                    let n = || c.name.clone();
                    if live.is_some() {
                        item(ui, "file", "New Query", Do::Query(n()));
                        item(ui, "refresh", "Read the Tables Again", Do::Refresh(n()));
                        item(ui, "stop", "Disconnect", Do::Disconnect(n()));
                    } else {
                        item(ui, "play", "Connect", Do::Connect(n()));
                        item(ui, "file", "New Query", Do::Query(n()));
                    }
                    item(ui, "settings", "Edit…", Do::Edit(n()));
                    item(ui, "delete", "Remove…", Do::Remove(n()));
                });
                if resp.double_clicked() && live.is_none() {
                    act = Some(Do::Connect(c.name.clone()));
                } else if resp.clicked() {
                    if live.is_some() && d.active.as_ref() == Some(&c.name) {
                        self.arrow(&c.name);
                    }
                    act = Some(Do::Choose(c.name.clone()));
                }
                let Some(live) = live.filter(|_| open) else { continue };
                let one = live.groups.len() == 1;
                for g in &live.groups {
                    let key = format!("{}\n{}", c.name, g.name);
                    // The first schema is the one most people work in.
                    let first = live.groups.first().is_some_and(|f| f.name == g.name);
                    let open = one || (self.open.contains(&key) != first);
                    if !one {
                        let l = Line {
                            depth: 1.0,
                            icon: "folder",
                            colored: false,
                            name: &g.name,
                            more: "",
                            open: Some(open),
                            selected: false,
                        };
                        if line(ui, &l).clicked() {
                            self.arrow(&key);
                        }
                    }
                    if open {
                        let depth = if one { 1.0 } else { 2.0 };
                        for i in g.items.iter().take(2000) {
                            if let Some(a) = self.item(ui, (&c.name, &c.kind), &g.name, depth, i) {
                                act = Some(a);
                            }
                        }
                    }
                }
            }
        });
        drop(d);
        match act {
            Some(Do::Connect(n)) => state::connect(ide, &n),
            Some(Do::Disconnect(n)) => state::disconnect(ide, &n),
            Some(Do::Query(n)) => state::open_query(ide, &n),
            Some(Do::Refresh(n)) => state::refresh(ide, &n),
            Some(Do::Edit(n)) => connect::open(ide, Some(&n)),
            Some(Do::Show(n, s)) => state::run(ide, &n, vec![s]),
            Some(Do::Choose(n)) => db(&ide.env).active = Some(n),
            Some(Do::Remove(n)) => ide.dialogs.push(Box::new(Confirm {
                title: format!("Remove {n} from the list?"),
                text: "The database itself stays as it is.".into(),
                button: "Remove".into(),
                danger: true,
                then: Box::new(move |ide| state::remove(ide, &n)),
            })),
            None => {}
        }
    }
}
