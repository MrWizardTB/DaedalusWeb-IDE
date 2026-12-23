//! npm: the scripts of package.json in a window of their own, and packages with a newer
//! version out, marked in package.json with a fix that updates them.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use daedalus_ui::egui::{Align2, ScrollArea, Ui, pos2, vec2};
use daedalus_ui::ext::{Action, Extensions, Side, ToolWindow};
use daedalus_ui::ide::{Ide, Tone};
use daedalus_ui::platform::ext::{Launch, RunConfig};
use daedalus_ui::platform::lsp::{self, Diagnostic, Pos, Severity};
use daedalus_ui::platform::{process, project};
use daedalus_ui::widgets::{empty, menu_item, row, text};
use daedalus_ui::{icons, run, theme};
use serde_json::{Value, json};

use crate::runs;

/// Where the problems found here are kept in an editor.
const SOURCE: &str = "npm";

pub fn register(x: &mut Extensions) {
    x.windows.push(Box::<Scripts>::default());
    x.ticks.push(mark);
    let has = |i: &Ide| i.project.as_ref().is_some_and(|p| p.has("package.json"));
    x.actions.push(
        Action::new("check-newer-packages", "Check for Newer Packages", "Tools", "", check)
            .icon("refresh")
            .when(has),
    );
}

// The newer versions.

/// What `npm outdated` said for a project.
#[derive(Default)]
pub struct Outdated {
    root: Option<PathBuf>,
    /// Checked once by itself for each project; then when asked.
    asked: bool,
    pub busy: bool,
    /// Name: the version the range allows, and the newest.
    pub newer: HashMap<String, (String, String)>,
    pub error: String,
    /// Told apart by number, so package.json is marked again after each check.
    round: u64,
    /// The check and the text of package.json it was marked for.
    marked: Option<(u64, u64)>,
}

impl Outdated {
    /// This project's, and nothing of another one.
    pub fn of(ide: &mut Ide) -> &mut Self {
        let root = ide.project.as_ref().map(|p| p.root.clone());
        let o = ide.part::<Outdated>();
        if o.root != root {
            *o = Outdated {
                root,
                ..Outdated::default()
            };
        }
        o
    }

    /// The newest version of a package, when its range in package.json leaves it out.
    pub fn newest(&self, name: &str, range: &str) -> Option<&str> {
        let (_, latest) = self.newer.get(name)?;
        leaves_out(range, latest).then_some(latest.as_str())
    }
}

/// Asks npm which packages have a newer version. npm reads only what the project
/// says; nothing is installed or run.
pub fn check(ide: &mut Ide) {
    let Some(p) = ide.project.clone() else { return };
    if !p.has("package.json") {
        return;
    }
    if !ide.trusted {
        ide.dialogs.push(Box::new(daedalus_ui::dialogs::Trust));
        return;
    }
    let Some(npm) = ide.env.find("npm") else {
        return ide.note(Tone::Warning, "Newer packages were not looked for", runs::NO_NODE);
    };
    let o = Outdated::of(ide);
    if o.busy {
        return;
    }
    o.busy = true;
    o.asked = true;
    let (env, root) = (ide.env.clone(), p.root.clone());
    ide.jobs.run(
        move || {
            let l = Launch::new(npm, &["outdated", "--json"]);
            // It ends with 1 when something is outdated; the list is on its output, and
            // notices (a newer npm is out) may be on its errors at the same time.
            let ran = process::outputs(&env, &l, &root, None, Duration::from_secs(120))?;
            if ran.out.trim().is_empty() && !ran.ok {
                let first = ran
                    .err
                    .lines()
                    .map(str::trim)
                    .find(|l| !l.is_empty() && !l.starts_with("npm notice"));
                return Err(first.unwrap_or("npm outdated did not answer").to_string());
            }
            parse(&ran.out)
        },
        move |ide, r| {
            let o = Outdated::of(ide);
            o.busy = false;
            o.round += 1;
            match r {
                Ok(m) => {
                    o.newer = m;
                    o.error.clear();
                }
                Err(e) => o.error = e,
            }
        },
    );
}

/// `npm outdated --json`: each package with the version its range allows and the newest.
fn parse(said: &str) -> Result<HashMap<String, (String, String)>, String> {
    // npm may write notices ("npm notice New major version…") around the list.
    let lines: Vec<&str> = said.lines().collect();
    let start = lines.iter().position(|l| l.trim_start().starts_with('{'));
    let end = lines.iter().rposition(|l| l.trim_end().ends_with('}'));
    let json = match (start, end) {
        (Some(a), Some(b)) if a <= b => lines[a..=b].join("\n"),
        _ => said.to_string(),
    };
    let said = json.trim();
    if said.is_empty() {
        return Ok(HashMap::new());
    }
    let v: Value = serde_json::from_str(said)
        .map_err(|_| said.lines().find(|l| !l.trim().is_empty()).unwrap_or(said).to_string())?;
    if let Some(e) = v["error"]["summary"].as_str() {
        return Err(e.to_string());
    }
    let mut out = HashMap::new();
    for (name, about) in v.as_object().into_iter().flatten() {
        // In a workspace a package can stand in several places; the first says enough.
        let about = if about.is_array() { &about[0] } else { about };
        let s = |k: &str| about[k].as_str().unwrap_or_default().to_string();
        if !s("latest").is_empty() {
            out.insert(name.clone(), (s("wanted"), s("latest")));
        }
    }
    Ok(out)
}

/// The numbers of a version: "5.4.19" is (5, 4, 19). What comes after "-" is left out.
fn numbers(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut it = v.split('.').map(|n| n.parse::<u64>().ok());
    Some((
        it.next()??,
        it.next().flatten().unwrap_or(0),
        it.next().flatten().unwrap_or(0),
    ))
}

/// Whether a range of package.json takes `version`; `None` for ranges not read here
/// (several parts, tags, links, workspaces), which are left alone.
fn allows(range: &str, version: &str) -> Option<bool> {
    let range = range.trim();
    let v = numbers(version)?;
    if range.contains(' ') || range.contains("||") || range.contains(':') || range.contains('/') {
        return None;
    }
    let (sign, base) = range.split_at(range.find(|c: char| c.is_ascii_digit())?);
    if base.contains(['x', 'X', '*']) {
        return None;
    }
    // "18" and "1.2" alone are x-ranges (18.x, 1.2.x), not exact versions.
    let parts = base.split(['-', '+']).next()?.split('.').count();
    if parts < 3 && matches!(sign, "" | "=" | "v") {
        return None;
    }
    let b = numbers(base)?;
    Some(match sign {
        "^" if b.0 > 0 => v.0 == b.0 && v >= b,
        "^" if b.1 > 0 => v.0 == 0 && v.1 == b.1 && v >= b,
        "^" => v == b,
        "~" => v.0 == b.0 && v.1 == b.1 && v >= b,
        "" | "=" | "v" => v == b,
        ">=" => v >= b,
        ">" => v > b,
        _ => return None,
    })
}

/// Whether a newer version is out that the range leaves out. Only newer: a range
/// that starts above the newest (a beta of the next one) is never offered a step back.
pub fn leaves_out(range: &str, latest: &str) -> bool {
    let base = range.trim().trim_start_matches(|c: char| !c.is_ascii_digit());
    let newer = numbers(latest).zip(numbers(base)).is_some_and(|(l, b)| l > b);
    newer && allows(range, latest) == Some(false)
}

/// The range for `latest`, written as the old one was: "^5.4.0" becomes "^7.1.2".
pub fn updated(range: &str, latest: &str) -> String {
    let sign: String = range.chars().take_while(|c| !c.is_ascii_digit()).collect();
    format!("{sign}{latest}")
}

/// The dependencies of package.json, by line: the line, where its range stands (in
/// bytes), its name and its range.
fn dependencies(text: &str) -> Vec<(usize, std::ops::Range<usize>, String, String)> {
    const KINDS: [&str; 4] = [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ];
    let mut out = Vec::new();
    let mut inside = false;
    for (l, line) in text.lines().enumerate() {
        let t = line.trim();
        if let Some(key) = t.strip_prefix('"').and_then(|t| t.split_once('"')).map(|p| p.0) {
            let opens = t.ends_with('{');
            if opens {
                inside = KINDS.contains(&key);
                continue;
            }
            if inside
                && let Some((_, value)) = line.split_once(':')
                && let Some(a) = value.find('"')
                && let Some(b) = value[a + 1..].find('"')
            {
                let start = line.len() - value.len() + a + 1;
                out.push((
                    l,
                    start..start + b,
                    key.to_string(),
                    value[a + 1..a + 1 + b].to_string(),
                ));
            }
        } else if t.starts_with('}') {
            inside = false;
        }
    }
    out
}

/// Marks the dependencies of an open package.json that have a newer version out,
/// each with a fix that writes the newer range; and looks for them once by itself.
fn mark(ide: &mut Ide) {
    let Some(root) = ide.project.as_ref().map(|p| p.root.clone()) else {
        return;
    };
    let file = root.join("package.json");
    let Some(version) = ide.editor_of(&file).map(|e| e.buffer.version()) else {
        return;
    };
    let trusted = ide.trusted;
    let o = Outdated::of(ide);
    if !o.asked && trusted {
        check(ide);
    }
    let o = Outdated::of(ide);
    if o.marked == Some((o.round, version)) {
        return;
    }
    o.marked = Some((o.round, version));
    let newer = o.newer.clone();
    let uri = lsp::to_uri(&file);
    let Some(e) = ide.editor_of(&file) else { return };
    let text = e.buffer.rope().to_string();
    let lines: Vec<&str> = text.lines().collect();
    let mut found = Vec::new();
    for (l, at, name, range) in dependencies(&text) {
        let Some((_, latest)) = newer.get(&name) else { continue };
        if !leaves_out(&range, latest) {
            continue;
        }
        let line = lines.get(l).copied().unwrap_or_default();
        let col = |b: usize| line[..b.min(line.len())].chars().count();
        let pos = |b: usize| Pos::of(&e.buffer, e.buffer.pos(l, col(b)));
        let span = pos(at.start)..pos(at.end);
        let new = updated(&range, latest);
        let edit = json!({"changes": {uri.clone(): [{"range": lsp::range_json(&span), "newText": new}]}});
        let fix = json!({"title": format!("Update {name} to {new}"), "edit": edit});
        found.push(Diagnostic {
            range: span,
            severity: Severity::Warning,
            message: format!("{name} {latest} is out; {range} leaves it out."),
            source: SOURCE.into(),
            code: String::new(),
            unused: false,
            raw: json!({"daedalusFixes": [fix]}),
        });
    }
    if found.is_empty() {
        e.problems.remove(SOURCE);
    } else {
        e.problems.insert(SOURCE, found);
    }
}

// The scripts.

#[derive(Default)]
struct Scripts {
    list: Vec<(String, String)>,
    /// The project and the state of its package.json when the list was read.
    read: Option<(PathBuf, Option<SystemTime>)>,
    has_manifest: bool,
}

fn start(ide: &mut Ide, name: &str, debug: bool) {
    let c = RunConfig {
        name: name.into(),
        kind: "npm".into(),
        target: name.into(),
        ..RunConfig::default()
    };
    run::start(ide, c, debug);
}

/// Opens package.json at a script.
fn show(ide: &mut Ide, name: &str) {
    let Some(p) = ide.project.clone() else { return };
    let file = p.root.join("package.json");
    let text = p.read("package.json").unwrap_or_default();
    let mut inside = false;
    let mut at = (0, 0);
    for (l, line) in text.lines().enumerate() {
        let t = line.trim_start();
        if t.starts_with("\"scripts\"") {
            inside = true;
        } else if inside && t.starts_with(&format!("\"{name}\"")) {
            at = (l, line.len() - t.len());
            break;
        }
    }
    ide.open_at(&file, at.0, at.1);
}

impl ToolWindow for Scripts {
    fn id(&self) -> &'static str {
        "npm"
    }
    fn title(&self) -> &'static str {
        "npm"
    }
    fn icon(&self) -> &'static str {
        "nodejs"
    }
    fn side(&self) -> Side {
        Side::Left
    }

    fn ui(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let p = theme::p();
        let Some(proj) = ide.project.clone() else { return };
        let state = (proj.root.clone(), project::modified(&proj.root.join("package.json")));
        if self.read.as_ref() != Some(&state) {
            self.read = Some(state);
            let m = runs::manifest(&proj);
            self.has_manifest = m.is_some();
            self.list = m
                .iter()
                .filter_map(|m| m["scripts"].as_object())
                .flatten()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                .collect();
            // In the order package.json has them, not by name.
            let text = proj.read("package.json").unwrap_or_default();
            let from = text.find("\"scripts\"").unwrap_or(0);
            let at = |k: &str| text[from..].find(&format!("\"{k}\"")).unwrap_or(usize::MAX);
            self.list.sort_by_key(|(k, _)| at(k));
        }
        if !self.has_manifest {
            return empty(ui, "No package.json", "The scripts of package.json are listed here.");
        }
        if self.list.is_empty() {
            return empty(ui, "No scripts", "Add them to \"scripts\" in package.json.");
        }
        let can_debug = ide.registry.run_types.iter().any(|t| t.debugs());
        let mut go = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.add_space(4.0);
            for (name, command) in &self.list {
                let (r, resp) = row(ui, 27.0, false, name);
                let play =
                    daedalus_ui::egui::Rect::from_center_size(pos2(r.left() + 20.0, r.center().y), vec2(22.0, 22.0));
                let hit = ui.interact(play, resp.id.with("run"), daedalus_ui::egui::Sense::click());
                let on = hit.hovered() || resp.hovered();
                icons::color(
                    ui.painter(),
                    "run",
                    play.center(),
                    14.0,
                    if on { p.green } else { p.dim },
                );
                let hit = hit.on_hover_text(format!("Run {name}"));
                let e = text(
                    ui.painter(),
                    pos2(r.left() + 38.0, r.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    theme::ui(13.0),
                    p.text,
                    (r.width() - 52.0) * 0.45,
                );
                text(
                    ui.painter(),
                    pos2(e.right() + 10.0, r.center().y),
                    Align2::LEFT_CENTER,
                    command,
                    theme::mono(12.0),
                    p.dim,
                    r.right() - e.right() - 24.0,
                );
                if hit.clicked() || resp.double_clicked() {
                    go = Some((name.clone(), false));
                }
                resp.on_hover_text(command.as_str()).context_menu(|ui| {
                    if menu_item(ui, "run", &format!("Run '{name}'"), "", true).clicked() {
                        go = Some((name.clone(), false));
                        ui.close();
                    }
                    if can_debug && menu_item(ui, "debug", &format!("Debug '{name}'"), "", true).clicked() {
                        go = Some((name.clone(), true));
                        ui.close();
                    }
                    if menu_item(ui, "", "Show in package.json", "", true).clicked() {
                        show(ide, name);
                        ui.close();
                    }
                });
            }
        });
        if let Some((name, debug)) = go {
            start(ide, &name, debug);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_read_as_npm_reads_them() {
        assert_eq!(allows("^5.4.0", "5.9.1"), Some(true));
        assert_eq!(allows("^5.4.0", "7.1.2"), Some(false));
        assert_eq!(allows("^0.3.1", "0.3.9"), Some(true));
        assert_eq!(allows("^0.3.1", "0.4.0"), Some(false));
        assert_eq!(allows("~1.2.3", "1.2.9"), Some(true));
        assert_eq!(allows("~1.2.3", "1.3.0"), Some(false));
        assert_eq!(allows("1.2.3", "1.2.4"), Some(false));
        assert_eq!(allows(">=4", "9.0.0"), Some(true));
        for unread in [
            "latest",
            "*",
            "1.x",
            "workspace:*",
            "file:../a",
            "github:a/b",
            ">=1 <2",
            "1 || 2",
        ] {
            assert_eq!(allows(unread, "9.0.0"), None, "{unread}");
        }
        // Partial versions alone are x-ranges.
        assert_eq!(allows("18", "20.1.0"), None);
        assert_eq!(allows("1.2", "1.3.0"), None);
        assert_eq!(allows("^1.2", "1.9.0"), Some(true));
        // Never a step back, nor to the same.
        assert!(leaves_out("^5.4.0", "7.1.2"));
        assert!(!leaves_out("^8.0.0-beta.1", "7.9.0"));
        assert!(!leaves_out("2.0.0", "1.9.9"));
        assert!(!leaves_out("^5.4.0", "5.9.0"));
        assert!(!leaves_out("latest", "9.0.0"));
        assert_eq!(updated("^5.4.0", "7.1.2"), "^7.1.2");
        assert_eq!(updated("1.2.3", "2.0.0"), "2.0.0");
    }

    #[test]
    fn dependencies_are_found_by_line() {
        let text = "{\n  \"name\": \"x\",\n  \"scripts\": {\n    \"dev\": \"vite\"\n  },\n  \"dependencies\": {\n    \"vue\": \"^3.4.0\"\n  },\n  \"devDependencies\": {\n    \"vite\": \"^5.4.0\",\n    \"@types/node\": \"~20.1.0\"\n  }\n}\n";
        let d = dependencies(text);
        let names: Vec<_> = d.iter().map(|d| (d.0, d.2.as_str(), d.3.as_str())).collect();
        assert_eq!(
            names,
            [
                (6, "vue", "^3.4.0"),
                (9, "vite", "^5.4.0"),
                (10, "@types/node", "~20.1.0")
            ]
        );
        let line = text.lines().nth(9).expect("line");
        assert_eq!(&line[d[1].1.clone()], "^5.4.0");
    }

    #[test]
    fn what_npm_says_is_read() {
        // Notices before and after the list are not the list.
        let noted = "npm notice\nnpm notice New major version of npm available! 10.9.2 -> 11.6.0\n{\n  \"ms\": {\"current\": \"1.0.0\", \"wanted\": \"1.0.0\", \"latest\": \"2.1.3\"}\n}\nnpm notice\n";
        assert_eq!(parse(noted).map(|m| m["ms"].1.clone()), Ok("2.1.3".to_string()));

        let said = r#"{"vite": {"current": "5.4.19", "wanted": "5.4.19", "latest": "7.1.2", "dependent": "x"},
                      "a": [{"wanted": "1.0.1", "latest": "2.0.0"}, {"wanted": "1.0.0", "latest": "2.0.0"}]}"#;
        let m = parse(said).expect("reads");
        assert_eq!(m["vite"], ("5.4.19".into(), "7.1.2".into()));
        assert_eq!(m["a"].0, "1.0.1");
        assert!(parse("").expect("nothing is outdated").is_empty());
        assert_eq!(
            parse(r#"{"error": {"code": "E404", "summary": "Not found"}}"#),
            Err("Not found".into())
        );
        assert!(parse("npm ERR! no network\nmore").is_err_and(|e| e == "npm ERR! no network"));
    }
}
