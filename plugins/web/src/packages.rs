//! The packages of `package.json`, with what is installed.

use std::time::SystemTime;

use daedalus_ui::dialogs::Ask;
use daedalus_ui::egui::{Align2, RichText, ScrollArea, Ui, pos2, vec2};
use daedalus_ui::ext::{Action, Extensions, Side, ToolWindow};
use daedalus_ui::ide::{Ide, Tone};
use daedalus_ui::platform::ext::RunConfig;
use daedalus_ui::platform::project;
use daedalus_ui::widgets::{Look, button, empty, icon_button, menu_item, row, text};
use daedalus_ui::{icons, run, shell_label, theme};

use crate::runs;

struct Package {
    name: String,
    wanted: String,
    installed: Option<String>,
    dev: bool,
}

#[derive(Default)]
pub struct Packages {
    list: Vec<Package>,
    /// The state of the files the list was read from.
    read: Option<[Option<SystemTime>; 2]>,
    has_manifest: bool,
}

/// The commands of each package manager are nearly the same.
fn command(ide: &mut Ide, title: &str, args: &[&str]) {
    let Some(p) = ide.project.clone() else { return };
    if !ide.trusted {
        ide.dialogs.push(Box::new(daedalus_ui::dialogs::Trust));
        return;
    }
    let verb = match (runs::manager(&p), args[0]) {
        ("npm" | "bun", v) => v,
        (_, "uninstall") => "remove",
        (_, "install") if args.len() > 1 => "add",
        (_, v) => v,
    };
    let mut all = vec![verb];
    all.extend(&args[1..]);
    match runs::manager_launch(&p, &ide.env, &all) {
        Ok(l) => run::start_launch(
            ide,
            RunConfig {
                name: title.into(),
                kind: "npm".into(),
                ..RunConfig::default()
            },
            l,
        ),
        Err(e) => ide.note(Tone::Error, "The packages were not changed", &e),
    }
}

/// A name that is a package and never an option of the program.
fn is_name(s: &str) -> bool {
    !s.starts_with('-') && !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || "@/._-^~<>=*".contains(c))
}

fn add(ide: &mut Ide, dev: bool) {
    let title = if dev { "Add Development Package" } else { "Add Package" };
    ide.dialogs.push(Box::new(Ask::new(
        title,
        "Name, with @version if needed",
        "",
        "Add",
        move |ide, text| {
            let names: Vec<&str> = text.split_whitespace().collect();
            if !names.iter().all(|n| is_name(n)) {
                return ide.note(Tone::Warning, "This is not the name of a package", text);
            }
            let mut args = vec!["install"];
            if dev {
                args.push("-D");
            }
            args.extend(names);
            command(ide, "Add packages", &args);
        },
    )));
}

impl ToolWindow for Packages {
    fn id(&self) -> &'static str {
        "packages"
    }
    fn title(&self) -> &'static str {
        "Packages"
    }
    fn icon(&self) -> &'static str {
        "package"
    }
    fn side(&self) -> Side {
        Side::Right
    }

    fn header(&mut self, ui: &mut Ui, ide: &mut Ide) {
        if !self.has_manifest {
            return;
        }
        let busy = crate::npm::Outdated::of(ide).busy;
        let tip = if busy {
            "Looking for newer versions…"
        } else {
            "Check for newer versions"
        };
        if icon_button(ui, "search", tip, busy).clicked() && !busy {
            crate::npm::check(ide);
        }
        if icon_button(ui, "refresh", "Update within the wanted versions", false).clicked() {
            command(ide, "Update packages", &["update"]);
        }
        let r = icon_button(ui, "add", "Add a package", false);
        daedalus_ui::egui::Popup::menu(&r)
            .frame(daedalus_ui::widgets::popup_frame())
            .show(|ui| {
                for (name, dev) in [("Add Package…", false), ("Add Development Package…", true)] {
                    if menu_item(ui, "", name, "", true).clicked() {
                        add(ide, dev);
                        ui.close();
                    }
                }
            });
    }

    fn ui(&mut self, ui: &mut Ui, ide: &mut Ide) {
        let p = theme::p();
        let Some(proj) = ide.project.clone() else { return };
        let state = [proj.root.join("package.json"), proj.root.join("node_modules")].map(|f| project::modified(&f));
        if self.read != Some(state) {
            self.read = Some(state);
            self.list.clear();
            let m = runs::manifest(&proj);
            self.has_manifest = m.is_some();
            for (key, dev) in [("dependencies", false), ("devDependencies", true)] {
                for (name, wanted) in m.iter().filter_map(|m| m[key].as_object()).flatten() {
                    let own = proj.read(&format!("node_modules/{name}/package.json"));
                    let installed = own.and_then(|t| {
                        serde_json::from_str::<serde_json::Value>(&t).ok()?["version"]
                            .as_str()
                            .map(str::to_string)
                    });
                    self.list.push(Package {
                        name: name.clone(),
                        wanted: wanted.as_str().unwrap_or_default().into(),
                        installed,
                        dev,
                    });
                }
            }
        }
        if !self.has_manifest {
            // The button right under its words, wherever the window's height puts them.
            {
                if daedalus_ui::widgets::empty_action(
                    ui,
                    "This project has no package.json",
                    "It lists the packages a web app is made of.",
                    "Create package.json",
                ) {
                    let name: String = proj
                        .name
                        .to_lowercase()
                        .chars()
                        .map(|c| if c.is_alphanumeric() { c } else { '-' })
                        .collect();
                    let text = format!(
                        "{{\n  \"name\": \"{name}\",\n  \"version\": \"0.1.0\",\n  \"private\": true,\n  \"type\": \"module\",\n  \"scripts\": {{}}\n}}\n"
                    );
                    match project::write_file(&proj.root.join("package.json"), &text) {
                        Ok(()) => ide.files_changed(),
                        Err(e) => ide.note(Tone::Error, "It was not created", &e),
                    }
                }
            }
            return;
        }
        let missing = self.list.iter().filter(|l| l.installed.is_none()).count();
        if missing > 0 {
            ui.horizontal(|ui| {
                ui.add_space(13.0);
                let what = if missing == 1 {
                    "1 package is not installed".to_string()
                } else {
                    format!("{missing} packages are not installed")
                };
                ui.label(RichText::new(what).color(p.yellow));
            });
            ui.horizontal(|ui| {
                ui.add_space(13.0);
                if button(ui, "Install", Look::Main).clicked() {
                    command(ide, "Install packages", &["install"]);
                }
            });
            ui.add_space(6.0);
        }
        if self.list.is_empty() {
            empty(ui, "No packages yet", "Add one with +");
            return;
        }
        let outdated = crate::npm::Outdated::of(ide);
        let newest: Vec<Option<String>> = self
            .list
            .iter()
            .map(|l| outdated.newest(&l.name, &l.wanted).map(str::to_string))
            .collect();
        if !outdated.error.is_empty() {
            let e = outdated.error.clone();
            ui.horizontal(|ui| {
                ui.add_space(13.0);
                ui.label(RichText::new(format!("Newer versions were not found: {e}")).color(p.dim));
            });
        }
        let mut update = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for dev in [false, true] {
                if !self.list.iter().any(|l| l.dev == dev) {
                    continue;
                }
                shell_label(ui, if dev { "For development" } else { "In the app" });
                for (l, newest) in self.list.iter().zip(&newest).filter(|(l, _)| l.dev == dev) {
                    let (r, resp) = row(ui, 27.0, false, &l.name);
                    icons::mono(
                        ui.painter(),
                        "package",
                        pos2(r.left() + 22.0, r.center().y),
                        15.0,
                        p.dim,
                    );
                    let v = l.installed.clone().unwrap_or_else(|| l.wanted.clone());
                    // The newest version, when the range leaves it out, after the one there is.
                    let right = match newest {
                        Some(n) => {
                            text(
                                ui.painter(),
                                r.right_center() - vec2(14.0, 0.0),
                                Align2::RIGHT_CENTER,
                                &format!("→ {n}"),
                                theme::ui(12.0),
                                p.link,
                                90.0,
                            )
                            .left()
                                - 6.0
                        }
                        None => r.right() - 14.0,
                    };
                    let e = text(
                        ui.painter(),
                        pos2(right, r.center().y),
                        Align2::RIGHT_CENTER,
                        &v,
                        theme::ui(12.0),
                        if l.installed.is_some() { p.dim } else { p.yellow },
                        110.0,
                    );
                    text(
                        ui.painter(),
                        pos2(r.left() + 36.0, r.center().y),
                        Align2::LEFT_CENTER,
                        &l.name,
                        theme::ui(13.0),
                        p.text,
                        e.left() - r.left() - 46.0,
                    );
                    let tip = match newest {
                        Some(n) => format!("{} wants {}; {n} is out", l.name, l.wanted),
                        None => format!("{} wants {}", l.name, l.wanted),
                    };
                    let resp = resp.on_hover_text(tip);
                    resp.context_menu(|ui| {
                        if let Some(n) = newest
                            && menu_item(ui, "refresh", &format!("Update to {n}"), "", is_name(&l.name)).clicked()
                        {
                            // The range written as before (~ stays ~), where it was listed.
                            let range = crate::npm::updated(&l.wanted, n);
                            let exact = !range.starts_with(|c: char| !c.is_ascii_digit());
                            update = Some((format!("{}@{range}", l.name), l.dev, exact));
                            ui.close();
                        }
                        if menu_item(ui, "globe", "Show on npmjs.com", "", true).clicked() {
                            ide.open_url(&format!("https://www.npmjs.com/package/{}", l.name));
                            ui.close();
                        }
                        if menu_item(ui, "delete", "Remove", "", is_name(&l.name)).clicked() {
                            command(ide, "Remove packages", &["uninstall", &l.name]);
                            ui.close();
                        }
                    });
                }
                ui.add_space(6.0);
            }
        });
        if let Some((to, dev, exact)) = update {
            let mut args = vec!["install"];
            if dev {
                args.push("-D");
            }
            if exact {
                args.push("-E");
            }
            args.push(&to);
            command(ide, "Update packages", &args);
        }
    }
}

pub fn register(x: &mut Extensions) {
    x.windows.push(Box::<Packages>::default());
    let has = |i: &Ide| i.project.as_ref().is_some_and(|p| p.has("package.json"));
    x.actions.push(
        Action::new("install-packages", "Install Packages", "Tools", "", |i| {
            command(i, "Install packages", &["install"])
        })
        .icon("package")
        .when(has),
    );
}

#[cfg(test)]
mod tests {
    #[test]
    fn options_are_not_names() {
        for good in ["react", "@types/node", "vite@^8.1.0"] {
            assert!(super::is_name(good), "{good}");
        }
        for bad in ["--script-shell=x", "", "a;b", "$(x)"] {
            assert!(!super::is_name(bad), "{bad}");
        }
    }
}
