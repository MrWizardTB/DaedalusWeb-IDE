//! Requests in `.http` files: written like in every other tool, sent with
//! Ctrl+Enter, answered in the Response window.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use daedalus_ui::egui::{self, RichText, ScrollArea, Ui};
use daedalus_ui::ext::{Action, Extensions, Side, ToolWindow};
use daedalus_ui::ide::{Ide, Tone};
use daedalus_ui::platform::process;
use daedalus_ui::theme;
use daedalus_ui::widgets::{self, empty, icon_button};
use serde_json::{Value, json};

use crate::lexers::METHODS;
use crate::servers;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

/// `{{name}}` becomes its value; what nobody knows stays and is reported.
fn fill(text: &str, vars: &[(String, String)]) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(a) = rest.find("{{") {
        let Some(b) = rest[a..].find("}}") else { break };
        let name = rest[a + 2..a + b].trim();
        let value = vars.iter().rev().find(|v| v.0 == name);
        out.push_str(&rest[..a]);
        out.push_str(&value.ok_or_else(|| format!("{{{{{name}}}}} has no value"))?.1);
        rest = &rest[a + b + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// The request around a line, from 0.
pub fn request_at(text: &str, line: usize, known: &[(String, String)]) -> Result<Request, String> {
    let lines: Vec<&str> = text.lines().collect();
    let mut vars = known.to_vec();
    for l in &lines {
        if let Some((n, v)) = l.strip_prefix('@').and_then(|l| l.split_once('=')) {
            let v = fill(v.trim(), &vars)?;
            vars.push((n.trim().into(), v));
        }
    }
    let line = line.min(lines.len().saturating_sub(1));
    let from = (0..=line)
        .rev()
        .find(|i| lines.get(*i).is_some_and(|l| l.starts_with("###")))
        .map_or(0, |i| i + 1);
    let to = (from..lines.len())
        .find(|i| lines[*i].starts_with("###"))
        .unwrap_or(lines.len());
    let note = |l: &str| l.starts_with('#') || l.starts_with("//") || l.starts_with('@');
    let mut it = lines[from.min(to)..to]
        .iter()
        .skip_while(|l| l.trim().is_empty() || note(l));
    let first = it.next().ok_or("There is no request here")?.trim();
    let (method, url) = match first.split_once(' ') {
        Some((m, u)) if METHODS.contains(&m) => (m, u),
        _ => ("GET", first),
    };
    let mut url = url
        .trim_end_matches(" HTTP/1.1")
        .trim_end_matches(" HTTP/2")
        .to_string();
    let mut headers = Vec::new();
    let mut body = Vec::new();
    let mut in_body = false;
    for l in it {
        if in_body {
            body.push(*l);
        } else if l.trim().is_empty() {
            in_body = true;
        } else if l.starts_with([' ', '\t']) {
            // A long address goes on in the next line.
            url.push_str(l.trim());
        } else if !note(l) {
            let (n, v) = l.split_once(':').ok_or_else(|| format!("This is not a header: {l}"))?;
            headers.push((n.trim().to_string(), fill(v.trim(), &vars)?));
        }
    }
    let url = fill(url.trim(), &vars)?;
    let url = if url.contains("://") {
        url
    } else {
        format!("http://{url}")
    };
    Ok(Request {
        method: method.into(),
        url,
        headers,
        body: fill(body.join("\n").trim_end(), &vars)?,
    })
}

#[derive(Default)]
struct State {
    title: String,
    busy: bool,
    error: String,
    answer: Option<Value>,
    body: String,
    headers: bool,
    /// The requests sent, the last first, with their answers: read from the project once.
    history: Vec<Sent>,
    history_read: Option<std::path::PathBuf>,
    /// The History tab is shown, not the answer.
    on_history: bool,
}

/// A request that was sent, and what came back.
#[derive(Clone)]
struct Sent {
    /// Seconds since 1970.
    when: u64,
    request: Request,
    answer: Value,
}

/// The most requests the history keeps.
const KEPT: usize = 30;
/// The history of a project, in the user's own data folder and never in the project:
/// requests are kept with their {{names}} filled, private values too.
fn history_file(data: &std::path::Path, root: &std::path::Path) -> std::path::PathBuf {
    // FNV-1a: the same name for the same folder in every version of the IDE.
    let sum = root.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    data.join("http-history").join(format!("{sum:016x}.json"))
}
/// The chosen environment, by name.
const CHOSEN: &str = "web.http-environment";

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Sent {
    fn to_json(&self) -> Value {
        let r = &self.request;
        json!({"when": self.when, "method": r.method, "url": r.url, "headers": r.headers, "body": r.body, "answer": self.answer})
    }
    fn from_json(v: &Value) -> Option<Self> {
        let s = |k: &str| v[k].as_str().map(str::to_string);
        let headers = v["headers"]
            .as_array()?
            .iter()
            .filter_map(|h| Some((h[0].as_str()?.to_string(), h[1].as_str()?.to_string())))
            .collect();
        Some(Self {
            when: v["when"].as_u64()?,
            request: Request {
                method: s("method")?,
                url: s("url")?,
                headers,
                body: s("body").unwrap_or_default(),
            },
            answer: v["answer"].clone(),
        })
    }
}

/// The project's history, read the first time it is needed in a project.
fn read_history(ide: &Ide, s: &mut State) {
    let Some(p) = &ide.project else { return };
    if s.history_read.as_ref() == Some(&p.root) {
        return;
    }
    s.history_read = Some(p.root.clone());
    let v: Value = std::fs::read_to_string(history_file(&ide.env.data, &p.root))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    s.history = v.as_array().into_iter().flatten().filter_map(Sent::from_json).collect();
}

/// Readable by its owner only, as it may hold tokens.
fn write_history(file: &std::path::Path, history: &[Sent]) {
    let all: Vec<Value> = history.iter().map(Sent::to_json).collect();
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d).ok();
    }
    if std::fs::write(file, serde_json::to_string_pretty(&all).unwrap_or_default()).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o600)).ok();
        }
    }
}

/// How long ago, in words.
fn ago(when: u64) -> String {
    let s = now().saturating_sub(when);
    match s {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", s / 60),
        3600..86400 => format!("{} h ago", s / 3600),
        _ => format!("{} days ago", s / 86400),
    }
}

/// The names of the environments in the project's files, in their order.
fn environments(ide: &Ide) -> Vec<String> {
    let Some(p) = &ide.project else { return Vec::new() };
    let mut names: Vec<String> = Vec::new();
    for f in ["http-client.env.json", "http-client.private.env.json"] {
        let v: Value = p
            .read(f)
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        for k in v.as_object().into_iter().flatten().map(|(k, _)| k) {
            if !names.contains(k) {
                names.push(k.clone());
            }
        }
    }
    names
}

/// The environment requests are sent with: the one chosen, or the first.
fn chosen(ide: &Ide) -> Option<String> {
    let all = environments(ide);
    let pick = ide.settings.plugin.get(CHOSEN).filter(|c| all.contains(c)).cloned();
    pick.or_else(|| all.into_iter().next())
}

type Shared = Arc<Mutex<State>>;

/// The values of the chosen environment in `http-client.env.json`, and in the
/// private file beside it.
fn environment(ide: &Ide) -> Vec<(String, String)> {
    let Some(p) = &ide.project else { return Vec::new() };
    let Some(name) = chosen(ide) else { return Vec::new() };
    let mut out = Vec::new();
    for f in ["http-client.env.json", "http-client.private.env.json"] {
        let v: Value = p
            .read(f)
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        for (k, v) in v[name.as_str()].as_object().into_iter().flatten() {
            out.push((k.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_string)));
        }
    }
    out
}

/// The request at the caret, with the chosen environment's values.
fn here(ide: &Ide) -> Result<Request, String> {
    let (text, line) = ide
        .editor()
        .map(|e| (e.buffer.rope().to_string(), e.line()))
        .ok_or("No file is open")?;
    request_at(&text, line, &environment(ide))
}

fn send(ide: &mut Ide, shared: &Shared) {
    let request = match here(ide) {
        Ok(r) => r,
        Err(e) => return ide.note(Tone::Warning, "The request was not sent", &e),
    };
    send_request(ide, shared, request);
}

fn send_request(ide: &mut Ide, shared: &Shared, request: Request) {
    let launch = match servers::tool(&ide.env, "http.mjs", &[]) {
        Ok(l) => l,
        Err(e) => return ide.note(Tone::Error, "The request was not sent", &e),
    };
    if let Ok(mut s) = shared.lock() {
        read_history(ide, &mut s);
        s.title = format!("{} {}", request.method, request.url);
        s.busy = true;
        s.error.clear();
        s.answer = None;
        s.body.clear();
        s.on_history = false;
    }
    let file = ide.project.as_ref().map(|p| history_file(&ide.env.data, &p.root));
    let sent = request.clone();
    ide.show_window("response");
    ide.focus_editor = true;
    let (env, shared) = (ide.env.clone(), shared.clone());
    ide.jobs.run(
        move || {
            let input =
                json!({"method": request.method, "url": request.url, "headers": request.headers, "body": request.body});
            let home = env.home.clone();
            process::output_of(&env, &launch, &home, Some(input.to_string()), Duration::from_secs(70))
                .and_then(|o| serde_json::from_str::<Value>(&o).map_err(|e| e.to_string()))
        },
        move |_, r| {
            let Ok(mut s) = shared.lock() else { return };
            s.busy = false;
            match r {
                Ok(v) if v["error"].is_string() => s.error = v["error"].as_str().unwrap_or_default().into(),
                Ok(mut v) => {
                    let body = v["body"].as_str().unwrap_or_default();
                    s.body = pretty(body);
                    // The history keeps answers up to 64 KB.
                    let mut kept = v.clone();
                    if body.len() > 65536 {
                        kept["body"] = Value::String(body.chars().take(65536).collect());
                    }
                    s.history.insert(
                        0,
                        Sent {
                            when: now(),
                            request: sent,
                            answer: kept,
                        },
                    );
                    s.history.truncate(KEPT);
                    if let Some(file) = &file {
                        write_history(file, &s.history);
                    }
                    v["kept"] = Value::Bool(true);
                    s.answer = Some(v);
                }
                Err(e) => s.error = e,
            }
        },
    );
}

fn pretty(body: &str) -> String {
    match serde_json::from_str::<Value>(body) {
        Ok(v) if v.is_object() || v.is_array() => serde_json::to_string_pretty(&v).unwrap_or_else(|_| body.into()),
        _ => body.into(),
    }
}

/// The request as a command for a terminal.
pub fn as_curl(r: &Request) -> String {
    let q = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
    let mut out = format!("curl -X {} {}", r.method, q(&r.url));
    for (n, v) in &r.headers {
        out.push_str(&format!(" \\\n  -H {}", q(&format!("{n}: {v}"))));
    }
    if !r.body.is_empty() {
        out.push_str(&format!(" \\\n  --data-raw {}", q(&r.body)));
    }
    out
}

/// The request as JavaScript.
pub fn as_fetch(r: &Request) -> String {
    let mut init = serde_json::Map::new();
    init.insert("method".into(), Value::String(r.method.clone()));
    if !r.headers.is_empty() {
        let h: serde_json::Map<String, Value> = r
            .headers
            .iter()
            .map(|(n, v)| (n.clone(), Value::String(v.clone())))
            .collect();
        init.insert("headers".into(), Value::Object(h));
    }
    if !r.body.is_empty() {
        init.insert("body".into(), Value::String(r.body.clone()));
    }
    let init = serde_json::to_string_pretty(&Value::Object(init)).unwrap_or_default();
    format!("await fetch({}, {init});", Value::String(r.url.clone()))
}

fn copy_as(ide: &mut Ide, curl: bool) {
    match here(ide) {
        Ok(r) => {
            let text = if curl { as_curl(&r) } else { as_fetch(&r) };
            ide.ctx.copy_text(text);
            let what = if curl { "cURL command" } else { "fetch call" };
            ide.note(Tone::Info, &format!("Copied as a {what}"), "");
        }
        Err(e) => ide.note(Tone::Warning, "Nothing was copied", &e),
    }
}

struct Response(Shared);

impl ToolWindow for Response {
    fn id(&self) -> &'static str {
        "response"
    }
    fn title(&self) -> &'static str {
        "Response"
    }
    fn icon(&self) -> &'static str {
        "globe"
    }
    fn side(&self) -> Side {
        Side::Bottom
    }

    fn header(&mut self, ui: &mut Ui, ide: &mut Ide) {
        // The environment requests are sent with, when the project has some.
        let all = environments(ide);
        if !all.is_empty() {
            let now = chosen(ide).unwrap_or_default();
            let r = ui
                .add(egui::Button::new(RichText::new(format!("{now} ▾")).color(theme::p().dim)).frame(false))
                .on_hover_text("The environment of {{names}}");
            egui::Popup::menu(&r).frame(widgets::popup_frame()).show(|ui| {
                for name in &all {
                    let mark = if *name == now { "check" } else { "" };
                    if widgets::menu_item(ui, mark, name, "", true).clicked() {
                        ide.settings.plugin.insert(CHOSEN.into(), name.clone());
                        ide.save_settings();
                        ui.close();
                    }
                }
            });
        }
        let Ok(mut s) = self.0.lock() else { return };
        if s.answer.is_some() && !s.on_history {
            if icon_button(ui, "copy", "Copy the answer", false).clicked() {
                ui.copy_text(s.body.clone());
            }
            if icon_button(ui, "list", "Headers", s.headers).clicked() {
                s.headers = !s.headers;
            }
        }
    }

    fn tabs(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let Ok(mut s) = self.0.lock() else { return };
        read_history(ide, &mut s);
        let p = theme::p();
        ui.spacing_mut().item_spacing.x = 0.0;
        for (on_history, name) in [(false, "Answer"), (true, "History")] {
            if widgets::header_tab(ui, name, s.on_history == on_history).clicked() {
                s.on_history = on_history;
            }
        }
        if !s.on_history && !s.title.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new(&s.title).color(p.dim));
        }
    }

    fn ui(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let p = theme::p();
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, p.editor);
        if self.0.lock().is_ok_and(|s| s.on_history) {
            return self.history(ui, ide);
        }
        let Ok(s) = self.0.lock() else { return };
        if s.busy {
            return empty(ui, "Waiting for the answer…", "");
        }
        if !s.error.is_empty() {
            return empty(ui, "No answer", &s.error);
        }
        let Some(a) = &s.answer else {
            return empty(
                ui,
                "No request yet",
                "Write one in a .http file and press Ctrl+Enter in it.",
            );
        };
        let status = a["status"].as_u64().unwrap_or(0);
        let color = match status {
            200..300 => p.green,
            300..400 => p.blue,
            _ => p.red,
        };
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add_space(14.0);
            ui.spacing_mut().item_spacing.x = 16.0;
            let text = a["text"].as_str().unwrap_or_default();
            ui.label(
                RichText::new(format!("{status} {text}"))
                    .font(theme::semibold(13.0))
                    .color(color),
            );
            ui.label(RichText::new(format!("{} ms", a["ms"])).color(p.dim));
            let size = a["size"].as_u64().unwrap_or(0);
            let size = if size < 2048 {
                format!("{size} bytes")
            } else {
                format!("{} KB", size / 1024)
            };
            ui.label(RichText::new(size).color(p.dim));
            ui.label(RichText::new(a["note"].as_str().unwrap_or_default()).color(p.yellow));
        });
        ui.add_space(6.0);
        let mut lines: Vec<(bool, String)> = Vec::new();
        if s.headers {
            for h in a["headers"].as_array().into_iter().flatten() {
                let part = |i: usize| h[i].as_str().unwrap_or_default().to_string();
                lines.push((true, format!("{}: {}", part(0), part(1))));
            }
            lines.push((true, String::new()));
        }
        lines.extend(s.body.lines().map(|l| (false, l.chars().take(4000).collect())));
        let font = theme::mono(12.5);
        let row = ui.fonts_mut(|f| f.row_height(&font));
        ScrollArea::both()
            .auto_shrink(false)
            .show_rows(ui, row, lines.len(), |ui, range| {
                for (head, l) in &lines[range] {
                    ui.horizontal(|ui| {
                        ui.add_space(14.0);
                        let t = RichText::new(l)
                            .font(font.clone())
                            .color(if *head { p.dim } else { p.text });
                        ui.add(egui::Label::new(t).extend());
                    });
                }
            });
    }
}

impl Response {
    /// The requests sent, the last first: one shows its answer again, or is sent again.
    fn history(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let p = theme::p();
        let list = self.0.lock().map(|s| s.history.clone()).unwrap_or_default();
        if list.is_empty() {
            return empty(
                ui,
                "No requests sent yet",
                "Those sent with Ctrl+Enter are kept here, 30 at most.",
            );
        }
        let mut show = None;
        let mut again = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, h) in list.iter().enumerate() {
                let r = &h.request;
                let label = format!("{} {}", r.method, r.url);
                let (rect, resp) = widgets::row(ui, 28.0, false, &label);
                let status = h.answer["status"].as_u64().unwrap_or(0);
                let color = match status {
                    200..300 => p.green,
                    300..400 => p.blue,
                    _ => p.red,
                };
                let y = rect.center().y;
                ui.painter().text(
                    egui::pos2(rect.left() + 14.0, y),
                    egui::Align2::LEFT_CENTER,
                    status.to_string(),
                    theme::semibold(12.5),
                    color,
                );
                widgets::text(
                    ui.painter(),
                    egui::pos2(rect.left() + 56.0, y),
                    egui::Align2::LEFT_CENTER,
                    &label,
                    theme::mono(12.5),
                    p.text,
                    rect.width() - 260.0,
                );
                let at = egui::pos2(rect.right() - 44.0, y);
                ui.painter().text(
                    at - egui::vec2(8.0, 0.0),
                    egui::Align2::RIGHT_CENTER,
                    format!("{} ms, {}", h.answer["ms"], ago(h.when)),
                    theme::ui(12.0),
                    p.dim,
                );
                let b = egui::Rect::from_center_size(egui::pos2(rect.right() - 22.0, y), egui::vec2(22.0, 22.0));
                let send = ui
                    .interact(b, resp.id.with("again"), egui::Sense::click())
                    .on_hover_text("Send it again");
                daedalus_ui::icons::mono(
                    ui.painter(),
                    "send",
                    b.center(),
                    14.0,
                    if send.hovered() { p.text } else { p.dim },
                );
                if send.clicked() {
                    again = Some(r.clone());
                } else if resp.clicked() {
                    show = Some(i);
                }
            }
        });
        if let Some(i) = show
            && let Ok(mut s) = self.0.lock()
            && let Some(h) = s.history.get(i).cloned()
        {
            s.title = format!("{} {}", h.request.method, h.request.url);
            s.body = pretty(h.answer["body"].as_str().unwrap_or_default());
            s.error.clear();
            s.answer = Some(h.answer);
            s.on_history = false;
        }
        if let Some(r) = again {
            send_request(ide, &self.0, r);
        }
    }
}

pub fn register(x: &mut Extensions) {
    let shared = Shared::default();
    x.windows.push(Box::new(Response(shared.clone())));
    let mut a = Action::new("send-request", "Send This Request", "Run", "Ctrl+Enter", move |i| {
        send(i, &shared)
    })
    .icon("send")
    .editor();
    a = a.when(|i| {
        i.editor()
            .and_then(|e| e.language.as_ref())
            .is_some_and(|l| l.id == "http")
    });
    x.actions.push(a);
    let in_http = |i: &Ide| {
        i.editor()
            .and_then(|e| e.language.as_ref())
            .is_some_and(|l| l.id == "http")
    };
    x.actions.push(
        Action::new("copy-as-curl", "Copy Request as cURL", "Edit", "", |i| copy_as(i, true))
            .editor()
            .when(in_http),
    );
    x.actions.push(
        Action::new("copy-as-fetch", "Copy Request as fetch", "Edit", "", |i| {
            copy_as(i, false)
        })
        .editor()
        .when(in_http),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "@host = localhost:3000\n@base = http://{{host}}/api\n\n### List\nGET {{base}}/users\n  ?page=2\nAccept: application/json\n\n### New\n# a note\nPOST {{base}}/users HTTP/1.1\nContent-Type: application/json\nX-Key: {{key}}\n\n{\"a\": \"{{host}}\"}\n\n###\nexample.org\n";

    #[test]
    fn requests_are_read_from_a_file() {
        let key = [("key".to_string(), "s3".to_string())];
        let r = request_at(FILE, 5, &key).expect("reads");
        assert_eq!(
            (r.method.as_str(), r.url.as_str()),
            ("GET", "http://localhost:3000/api/users?page=2")
        );
        assert_eq!(r.headers, [("Accept".into(), "application/json".into())]);
        let r = request_at(FILE, 14, &key).expect("reads");
        assert_eq!(
            (r.method.as_str(), r.body.as_str()),
            ("POST", "{\"a\": \"localhost:3000\"}")
        );
        assert_eq!(r.headers[1].1, "s3");
        assert_eq!(request_at(FILE, 17, &key).expect("reads").url, "http://example.org");
        assert!(request_at(FILE, 14, &[]).is_err_and(|e| e.contains("key")));
        assert!(request_at("", 0, &[]).is_err());
    }

    #[test]
    fn requests_are_copied_as_commands() {
        let r = Request {
            method: "POST".into(),
            url: "http://x.org/a?b=1".into(),
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: "{\"n\": \"it's\"}".into(),
        };
        assert_eq!(
            as_curl(&r),
            "curl -X POST 'http://x.org/a?b=1' \\\n  -H 'Content-Type: application/json' \\\n  --data-raw '{\"n\": \"it'\\''s\"}'"
        );
        let f = as_fetch(&r);
        assert!(f.starts_with("await fetch(\"http://x.org/a?b=1\", {"));
        assert!(f.contains("\"method\": \"POST\""));
        assert!(f.contains("\"Content-Type\": \"application/json\""));
        let s = Sent {
            when: 5,
            request: r.clone(),
            answer: json!({"status": 200}),
        };
        let back = Sent::from_json(&s.to_json()).expect("reads back");
        assert_eq!((back.when, back.request), (5, r));
    }

    #[test]
    fn the_history_is_kept_out_of_the_project() {
        let data = std::path::Path::new("/home/u/.local/share/Daedalus/Web1.0");
        let a = history_file(data, std::path::Path::new("/work/shop"));
        assert!(a.starts_with(data.join("http-history")));
        assert_eq!(a, history_file(data, std::path::Path::new("/work/shop")));
        assert_ne!(a, history_file(data, std::path::Path::new("/work/shop2")));
        assert_eq!(a.file_name().and_then(|n| n.to_str()).map(str::len), Some(21));
    }
}
