//! The Result window: the rows of the last statement.

use daedalus_ui::egui::{Align2, CursorIcon, Label, Panel, Rect, RichText, ScrollArea, Sense, Ui, pos2, vec2};
use daedalus_ui::ext::{Side, ToolWindow};
use daedalus_ui::ide::Ide;
use daedalus_ui::widgets::{empty, icon_button, text};
use daedalus_ui::{icons, theme};
use serde_json::{Map, Value};

use crate::state::{self, Table, db};

const ROW: f32 = 25.0;

#[derive(Default)]
pub struct Results {
    turn: u64,
    /// The rows in the order they are shown.
    order: Vec<usize>,
    sort: Option<(usize, bool)>,
    widths: Vec<f32>,
    cell: Option<(usize, usize)>,
}

fn csv(t: &Table) -> String {
    let field = |s: &str| {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };
    let mut out = t.columns.iter().map(|c| field(c)).collect::<Vec<_>>().join(",");
    for r in &t.rows {
        out.push('\n');
        let cells = r.iter().map(|c| field(c.as_deref().unwrap_or_default()));
        out.push_str(&cells.collect::<Vec<_>>().join(","));
    }
    out.push('\n');
    out
}

fn json(t: &Table) -> String {
    let row = |r: &Vec<Option<String>>| {
        let cells = t.columns.iter().zip(r);
        let map: Map<String, Value> = cells.map(|(c, v)| (c.clone(), v.clone().into())).collect();
        Value::Object(map)
    };
    let all: Vec<Value> = t.rows.iter().map(row).collect();
    serde_json::to_string_pretty(&all).unwrap_or_default()
}

/// Numbers by their size, everything else as text, nothing last.
fn order(t: &Table, column: usize, down: bool) -> Vec<usize> {
    let mut all: Vec<usize> = (0..t.rows.len()).collect();
    let cell = |i: usize| t.rows[i].get(column).and_then(Option::as_deref);
    let numbers = all
        .iter()
        .filter_map(|i| cell(*i))
        .all(|c| c.parse::<f64>().is_ok_and(f64::is_finite));
    all.sort_by(|a, b| {
        let o = match (cell(*a), cell(*b)) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Greater,
            (_, None) => return std::cmp::Ordering::Less,
            (Some(a), Some(b)) if numbers => {
                let n = |s: &str| s.parse::<f64>().unwrap_or_default();
                n(a).total_cmp(&n(b))
            }
            (Some(a), Some(b)) => a.cmp(b),
        };
        if down { o.reverse() } else { o }
    });
    all
}

/// One line, so a cell does not grow.
fn short(s: &str) -> String {
    let s: String = s.chars().take(200).collect();
    s.replace(['\n', '\r', '\t'], " ")
}

impl Results {
    fn renew(&mut self, ui: &Ui, t: &Table) {
        if self.turn == t.turn && self.order.len() == t.rows.len() {
            return;
        }
        *self = Self {
            turn: t.turn,
            order: (0..t.rows.len()).collect(),
            ..Self::default()
        };
        let font = theme::mono(12.5);
        let w = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
        self.widths = t
            .columns
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let cells = t.rows.iter().take(200).filter_map(|r| r.get(i)?.as_deref());
                let n = cells.map(|s| s.chars().take(60).count()).max().unwrap_or(4);
                #[allow(clippy::cast_precision_loss)]
                let n = n.max(c.chars().count() + 3).clamp(5, 46) as f32;
                n * w + 20.0
            })
            .collect();
    }

    fn table(&mut self, ui: &mut Ui, t: &Table) {
        let p = theme::p();
        // Rows of whole pixels, so they scroll without shaking.
        let pitch = daedalus_ui::widgets::whole(ui, ROW);
        #[allow(clippy::cast_precision_loss)]
        let height = (self.order.len() + 1) as f32 * pitch;
        let numbers = 52.0;
        let width = numbers + self.widths.iter().sum::<f32>();
        let mut sort = None;
        ScrollArea::both().auto_shrink(false).show_viewport(ui, |ui, view| {
            let size = vec2(width.max(view.width()), height.max(view.height()));
            let (all, resp) = ui.allocate_exact_size(size, Sense::click());
            let clip = ui.clip_rect();
            let q = ui.painter();
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let first = (view.top() / pitch).max(0.0) as usize;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let last = (first + (view.height() / pitch) as usize + 2).min(self.order.len());
            let head = Rect::from_min_size(pos2(clip.left(), all.top() + view.top()), vec2(clip.width(), pitch));
            let mouse = resp.interact_pointer_pos();
            let on_head = mouse.is_some_and(|m| head.contains(m));
            for (i, row) in self.order.iter().enumerate().take(last).skip(first) {
                #[allow(clippy::cast_precision_loss)]
                let y = all.top() + (i + 1) as f32 * pitch;
                let line = Rect::from_min_size(pos2(clip.left(), y), vec2(clip.width(), pitch));
                if i % 2 == 1 {
                    q.rect_filled(line, 0.0, p.caret_line);
                }
                let number = pos2(all.left() + numbers - 12.0, y + pitch / 2.0);
                q.text(
                    number,
                    Align2::RIGHT_CENTER,
                    (i + 1).to_string(),
                    theme::mono(11.5),
                    p.line_number,
                );
                let mut x = all.left() + numbers;
                for (c, w) in self.widths.iter().enumerate() {
                    let r = Rect::from_min_size(pos2(x, y), vec2(*w, pitch));
                    x += w;
                    if r.right() < clip.left() || r.left() > clip.right() {
                        continue;
                    }
                    if !on_head && resp.clicked() && mouse.is_some_and(|m| r.contains(m)) {
                        self.cell = Some((*row, c));
                    }
                    if self.cell == Some((*row, c)) {
                        q.rect_filled(r, 0.0, p.selected);
                    }
                    let v = t.rows[*row].get(c).and_then(Option::as_deref);
                    let (s, color) = v.map_or(("null".to_string(), p.faint), |s| (short(s), p.text));
                    let at = pos2(r.left() + 10.0, r.center().y);
                    text(q, at, Align2::LEFT_CENTER, &s, theme::mono(12.5), color, w - 16.0);
                }
            }
            // The names stay when the rows move.
            q.rect_filled(head, 0.0, p.panel);
            q.hline(head.x_range(), head.bottom(), (1.0, p.line));
            let mut x = all.left() + numbers;
            for (c, w) in self.widths.iter().enumerate() {
                let r = Rect::from_min_size(pos2(x, head.top()), vec2(*w, pitch));
                x += w;
                q.vline(r.left(), (all.top() + view.top())..=clip.bottom(), (1.0, p.line));
                let sorted = self.sort.filter(|s| s.0 == c);
                let at = pos2(r.left() + 10.0, r.center().y);
                text(
                    q,
                    at,
                    Align2::LEFT_CENTER,
                    &t.columns[c],
                    theme::semibold(12.5),
                    p.text,
                    w - 32.0,
                );
                if let Some((_, down)) = sorted {
                    let arrow = if down { "chevron-down" } else { "chevron-up" };
                    icons::mono(q, arrow, pos2(r.right() - 12.0, r.center().y), 12.0, p.dim);
                }
                if on_head && resp.clicked() && mouse.is_some_and(|m| r.contains(m)) {
                    sort = Some((c, sorted.is_some_and(|s| !s.1)));
                }
            }
            if resp.hover_pos().is_some_and(|m| head.contains(m)) {
                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            }
        });
        if let Some(s) = sort {
            self.sort = Some(s);
            self.order = order(t, s.0, s.1);
        }
    }
}

impl ToolWindow for Results {
    fn id(&self) -> &'static str {
        "result"
    }
    fn title(&self) -> &'static str {
        "Result"
    }
    fn icon(&self) -> &'static str {
        "layout"
    }
    fn side(&self) -> Side {
        Side::Bottom
    }

    fn header(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let d = db(&ide.env);
        let from = d.table.from.clone();
        if d.table.busy {
            drop(d);
            if icon_button(ui, "stop", "Stop it, and end the connection", false).clicked() {
                state::disconnect(ide, &from);
            }
        } else if !d.table.columns.is_empty() {
            if icon_button(ui, "list", "Copy all as CSV", false).clicked() {
                ui.copy_text(csv(&d.table));
            }
            if icon_button(ui, "copy", "Copy all as JSON", false).clicked() {
                ui.copy_text(json(&d.table));
            }
        }
    }

    fn tabs(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let d = db(&ide.env);
        let t = &d.table;
        if t.from.is_empty() {
            return;
        }
        let p = theme::p();
        ui.spacing_mut().item_spacing.x = 8.0;
        let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        icons::color(ui.painter(), t.icon, r.center(), 14.0, p.text);
        ui.label(&t.from);
        let n = t.rows.len();
        let about = if t.busy || !t.error.is_empty() {
            String::new()
        } else if t.columns.is_empty() {
            format!("{} ms", t.ms)
        } else if t.more {
            format!("the first {n} rows, {} ms", t.ms)
        } else {
            format!("{n} row{}, {} ms", if n == 1 { "" } else { "s" }, t.ms)
        };
        ui.label(RichText::new(about).color(p.dim));
    }

    fn ui(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let p = theme::p();
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, p.editor);
        let d = db(&ide.env);
        let t = &d.table;
        self.renew(ui, t);
        if t.busy {
            return empty(ui, "Running…", "");
        }
        if !t.error.is_empty() {
            ui.add_space(12.0);
            ui.horizontal_top(|ui| {
                ui.add_space(14.0);
                let words = RichText::new(&t.error).font(theme::mono(12.5)).color(p.red);
                ui.add(Label::new(words).wrap().selectable(true));
            });
            return;
        }
        if t.from.is_empty() {
            return empty(
                ui,
                "No result yet",
                "Press Ctrl+Enter in a query, or double-click a table in the Database window.",
            );
        }
        if t.columns.is_empty() {
            return empty(ui, &t.note, &short(&t.statement));
        }
        // A long value is read here.
        let value = self
            .cell
            .and_then(|(r, c)| Some((t.columns.get(c)?, t.rows.get(r)?.get(c)?)));
        if let Some((name, v)) = value {
            let pretty = v.as_deref().map(|v| match serde_json::from_str::<Value>(v) {
                Ok(j) if j.is_object() || j.is_array() => serde_json::to_string_pretty(&j).unwrap_or_default(),
                _ => v.to_string(),
            });
            let full = pretty.unwrap_or_else(|| "null".into());
            if full.contains('\n') || full.chars().count() > 40 {
                Panel::right("result value").default_size(320.0).show(ui, |ui| {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(name).font(theme::semibold(12.5)));
                        if icon_button(ui, "copy", "Copy this value", false).clicked() {
                            ui.copy_text(full.clone());
                        }
                    });
                    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                        let shown: String = full.chars().take(50_000).collect();
                        ui.add(
                            Label::new(RichText::new(shown).font(theme::mono(12.5)))
                                .wrap()
                                .selectable(true),
                        );
                    });
                });
            }
        }
        self.table(ui, t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Table {
        let c = |s: &str| Some(s.to_string());
        Table {
            columns: vec!["n".into(), "a,b".into()],
            rows: vec![vec![c("10"), c("x\"y")], vec![None, c("å")], vec![c("9"), None]],
            ..Table::default()
        }
    }

    #[test]
    fn rows_are_sorted_and_copied() {
        let t = sample();
        assert_eq!(order(&t, 0, false), [2, 0, 1], "numbers by size, nothing last");
        assert_eq!(order(&t, 0, true), [0, 2, 1]);
        assert_eq!(csv(&t), "n,\"a,b\"\n10,\"x\"\"y\"\n,å\n9,\n");
        let v: Value = serde_json::from_str(&json(&t)).expect("is JSON");
        assert_eq!(v[1]["n"], Value::Null);
        assert_eq!(v[0]["a,b"], "x\"y");
    }
}
