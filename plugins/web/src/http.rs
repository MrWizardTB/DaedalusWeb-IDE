//! Requests in `.http` files: written like in every other tool, sent with
//! Ctrl+Enter, answered in the Response window.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use daedalus_ui::egui::{self, RichText, ScrollArea, Ui};
use daedalus_ui::ext::{Action, Extensions, Side, ToolWindow};
use daedalus_ui::ide::{Ide, Tone};
use daedalus_ui::platform::process;
use daedalus_ui::theme;
use daedalus_ui::widgets::{empty, icon_button};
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
}

type Shared = Arc<Mutex<State>>;

/// The values of the first environment in `http-client.env.json`, and in the
/// private file beside it.
fn environment(ide: &Ide) -> Vec<(String, String)> {
    let Some(p) = &ide.project else { return Vec::new() };
    let mut out = Vec::new();
    for f in ["http-client.env.json", "http-client.private.env.json"] {
        let v: Value = p
            .read(f)
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        for (k, v) in v
            .as_object()
            .and_then(|o| o.values().next()?.as_object())
            .into_iter()
            .flatten()
        {
            out.push((k.clone(), v.as_str().map_or_else(|| v.to_string(), str::to_string)));
        }
    }
    out
}

fn send(ide: &mut Ide, shared: &Shared) {
    let Some((text, line)) = ide.editor().map(|e| (e.buffer.rope().to_string(), e.line())) else {
        return;
    };
    let vars = environment(ide);
    let request = match request_at(&text, line, &vars) {
        Ok(r) => r,
        Err(e) => return ide.note(Tone::Warning, "The request was not sent", &e),
    };
    let launch = match servers::tool(&ide.env, "http.mjs", &[]) {
        Ok(l) => l,
        Err(e) => return ide.note(Tone::Error, "The request was not sent", &e),
    };
    if let Ok(mut s) = shared.lock() {
        *s = State {
            title: format!("{} {}", request.method, request.url),
            busy: true,
            headers: s.headers,
            ..State::default()
        };
    }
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
                Ok(v) => {
                    let body = v["body"].as_str().unwrap_or_default();
                    s.body = pretty(body);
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

    fn header(&mut self, ui: &mut Ui, _: &mut Ide) {
        let Ok(mut s) = self.0.lock() else { return };
        if s.answer.is_some() {
            if icon_button(ui, "copy", "Copy the answer", false).clicked() {
                ui.copy_text(s.body.clone());
            }
            if icon_button(ui, "list", "Headers", s.headers).clicked() {
                s.headers = !s.headers;
            }
        }
    }

    fn tabs(&mut self, ui: &mut Ui, _: &mut Ide) {
        if let Ok(s) = self.0.lock() {
            ui.label(RichText::new(&s.title).color(theme::p().dim));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut Ide) {
        let p = theme::p();
        ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, p.editor);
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
}
