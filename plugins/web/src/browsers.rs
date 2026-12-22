//! The browsers on this computer: their buttons over a page's code, and the
//! menu that Alt+F2 opens.

use std::path::{Path, PathBuf};
use std::process::Stdio;

use daedalus_ui::egui::{Align2, Color32, Rect, Role, Sense, Ui, WidgetInfo, vec2};
use daedalus_ui::ext::{Action, Corner, Dialog, Extensions};
use daedalus_ui::icons;
use daedalus_ui::ide::{Ide, Tone};
use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::Launch;
use daedalus_ui::platform::process;
use daedalus_ui::theme;

use crate::live;

/// Plain letters in a colour of their own; the logos belong to others.
struct Browser {
    name: &'static str,
    letter: &'static str,
    color: u32,
    programs: &'static [&'static str],
    mac: &'static str,
    windows: &'static str,
}

const ALL: [Browser; 7] = [
    Browser {
        name: "Chrome",
        letter: "C",
        color: 0x1a73e8,
        programs: &["google-chrome", "google-chrome-stable", "com.google.Chrome"],
        mac: "Google Chrome",
        windows: "Google/Chrome/Application/chrome.exe",
    },
    Browser {
        name: "Firefox",
        letter: "F",
        color: 0xc2410c,
        programs: &["firefox", "firefox-esr", "org.mozilla.firefox"],
        mac: "Firefox",
        windows: "Mozilla Firefox/firefox.exe",
    },
    Browser {
        name: "Safari",
        letter: "S",
        color: 0x0274b3,
        programs: &[],
        mac: "Safari",
        windows: "",
    },
    Browser {
        name: "Edge",
        letter: "E",
        color: 0x0f766e,
        programs: &["microsoft-edge", "microsoft-edge-stable", "com.microsoft.Edge"],
        mac: "Microsoft Edge",
        windows: "Microsoft/Edge/Application/msedge.exe",
    },
    Browser {
        name: "Chromium",
        letter: "Cr",
        color: 0x475569,
        programs: &["chromium", "chromium-browser", "org.chromium.Chromium"],
        mac: "Chromium",
        windows: "Chromium/Application/chrome.exe",
    },
    Browser {
        name: "Brave",
        letter: "B",
        color: 0xb45309,
        programs: &["brave-browser", "brave", "com.brave.Browser"],
        mac: "Brave Browser",
        windows: "BraveSoftware/Brave-Browser/Application/brave.exe",
    },
    Browser {
        name: "Opera",
        letter: "O",
        color: 0xb91c1c,
        programs: &["opera"],
        mac: "Opera",
        windows: "Opera/opera.exe",
    },
];

fn program(b: &Browser, env: &Env) -> Option<Launch> {
    if cfg!(target_os = "macos") {
        let app = PathBuf::from(format!("/Applications/{}.app", b.mac));
        return app.exists().then(|| Launch::new("/usr/bin/open", &["-a", b.mac]));
    }
    if cfg!(windows) {
        let dirs = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"];
        let found = dirs
            .iter()
            .filter_map(std::env::var_os)
            .map(|d| PathBuf::from(d).join(b.windows));
        return found.filter(|p| p.is_file()).map(|p| Launch::new(p, &[])).next();
    }
    let flatpak = Path::new("/var/lib/flatpak/exports/bin");
    b.programs
        .iter()
        .find_map(|p| env.find(p).or_else(|| Some(flatpak.join(p)).filter(|p| p.is_file())))
        .map(|p| Launch::new(p, &[]))
}

/// Which are here, looked up once.
fn here(env: &Env) -> &'static [(usize, Launch)] {
    static HERE: std::sync::OnceLock<Vec<(usize, Launch)>> = std::sync::OnceLock::new();
    HERE.get_or_init(|| {
        ALL.iter()
            .enumerate()
            .filter_map(|(i, b)| Some((i, program(b, env)?)))
            .collect()
    })
}

fn is_page(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e, "html" | "htm" | "svg"))
}

/// Opens the page in a browser, or in the usual one.
fn open(ide: &mut Ide, path: &Path, browser: Option<&Launch>) {
    ide.save_all();
    let Some(root) = ide.project.as_ref().map(|p| p.root.clone()) else {
        return;
    };
    let url = match live::address(&root, path) {
        Ok(u) => u,
        Err(e) => return ide.note(Tone::Error, "The page was not opened", &e),
    };
    let Some(l) = browser else { return ide.open_url(&url) };
    let mut l = l.clone();
    l.args.push(url);
    let made = process::command(&ide.env, &l, &ide.env.home)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    match made {
        // Waits for it, so nothing dead is left behind.
        Ok(mut c) => {
            std::thread::spawn(move || c.wait());
        }
        Err(e) => ide.note(Tone::Error, "The browser did not start", &e.to_string()),
    }
}

/// The browser's own icon from the system's icon theme, where it has one.
fn system_icon(b: &Browser) -> Option<PathBuf> {
    static FOUND: std::sync::OnceLock<Vec<Option<PathBuf>>> = std::sync::OnceLock::new();
    let all = FOUND.get_or_init(|| {
        ALL.iter()
            .map(|b| {
                let roots = [
                    "/usr/share/icons/hicolor",
                    "/var/lib/flatpak/exports/share/icons/hicolor",
                ];
                let kinds = [
                    "scalable/apps/{}.svg",
                    "64x64/apps/{}.png",
                    "48x48/apps/{}.png",
                    "128x128/apps/{}.png",
                ];
                b.programs.iter().find_map(|p| {
                    roots
                        .iter()
                        .flat_map(|r| kinds.iter().map(move |k| Path::new(r).join(k.replace("{}", p))))
                        .chain([PathBuf::from(format!("/usr/share/pixmaps/{p}.png"))])
                        .find(|f| f.is_file())
                })
            })
            .collect()
    });
    let i = ALL.iter().position(|x| x.name == b.name)?;
    all.get(i)?.clone()
}

fn badge(ui: &Ui, r: Rect, b: &Browser) {
    if let Some(t) = system_icon(b).and_then(|f| icons::file_texture(ui.ctx(), &f, 64)) {
        let uv = Rect::from_min_max(daedalus_ui::egui::pos2(0.0, 0.0), daedalus_ui::egui::pos2(1.0, 1.0));
        ui.painter().image(t.id(), r, uv, Color32::WHITE);
        return;
    }
    let [_, red, g, blue] = b.color.to_be_bytes();
    ui.painter().rect_filled(r, 5.0, Color32::from_rgb(red, g, blue));
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        b.letter,
        theme::semibold(r.height() * 0.6),
        Color32::WHITE,
    );
}

fn button(ui: &mut Ui, tip: &str, draw: impl FnOnce(&Ui, Rect)) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, theme::R_ROW, theme::p().hover);
        // Over the editor's text the pointer would stay an I-beam.
        ui.ctx().set_cursor_icon(daedalus_ui::egui::CursorIcon::Default);
    }
    draw(ui, Rect::from_center_size(r.center(), vec2(16.0, 16.0)));
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, tip));
    resp.on_hover_text(tip).clicked()
}

fn buttons(ui: &mut Ui, ide: &mut Ide, path: &Path) -> bool {
    for (i, l) in here(&ide.env) {
        let b = &ALL[*i];
        if button(ui, &format!("Open in {}", b.name), |ui, r| badge(ui, r, b)) {
            open(ide, path, Some(l));
            return true;
        }
    }
    let usual = button(ui, "Open in the usual browser", |ui, r| {
        icons::mono(ui.painter(), "globe", r.center(), 16.0, theme::p().dim)
    });
    if usual {
        open(ide, path, None);
    }
    usual
}

/// The same buttons in the middle, for the keyboard shortcut.
struct Choose(PathBuf);

impl Dialog for Choose {
    fn show(&mut self, ui: &mut Ui, ide: &mut Ide) -> bool {
        let p = theme::p();
        let mut done = false;
        let r = daedalus_ui::egui::Modal::new(daedalus_ui::egui::Id::unique("browsers"))
            .frame(daedalus_ui::widgets::popup_frame())
            .backdrop_color(Color32::from_black_alpha(40))
            .show(ui.ctx(), |ui| {
                ui.set_width(230.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                let line = |ui: &mut Ui, n: usize, name: &str, draw: &dyn Fn(&Ui, Rect)| {
                    let (r, resp) = daedalus_ui::widgets::row(ui, 32.0, false, name);
                    draw(
                        ui,
                        Rect::from_center_size(r.left_center() + vec2(24.0, 0.0), vec2(20.0, 20.0)),
                    );
                    ui.painter().text(
                        r.left_center() + vec2(44.0, 0.0),
                        Align2::LEFT_CENTER,
                        name,
                        theme::ui(13.0),
                        p.text,
                    );
                    ui.painter().text(
                        r.right_center() - vec2(16.0, 0.0),
                        Align2::RIGHT_CENTER,
                        n.to_string(),
                        theme::ui(12.0),
                        p.dim,
                    );
                    let key = daedalus_ui::egui::Key::from_name(&n.to_string());
                    resp.clicked() || key.is_some_and(|k| ui.input(|i| i.key_pressed(k)))
                };
                let list = here(&ide.env);
                for (n, (i, l)) in list.iter().enumerate() {
                    let b = &ALL[*i];
                    if line(ui, n + 1, b.name, &|ui, r| badge(ui, r, b)) {
                        open(ide, &self.0, Some(l));
                        done = true;
                    }
                }
                let globe = |ui: &Ui, r: Rect| {
                    icons::mono(ui.painter(), "globe", r.center(), 18.0, p.dim);
                };
                if line(ui, list.len() + 1, "The usual browser", &globe) {
                    open(ide, &self.0, None);
                    done = true;
                }
            });
        !done && !r.should_close()
    }
}

pub fn register(x: &mut Extensions) {
    x.corners.push(Corner {
        shows: |ide, path| ide.trusted && path.extension().is_some_and(|e| e != "svg") && is_page(path),
        width: |ide| (here(&ide.env).len() + 1) as f32 * 24.0,
        ui: |ui, ide, path| {
            buttons(ui, ide, path);
        },
    });
    x.actions.push(
        Action::new("open-in-browser", "Open in Browser…", "View", "Alt+F2", |ide| {
            if let Some(p) = ide.active_path() {
                ide.dialogs.push(Box::new(Choose(p)));
            }
        })
        .icon("globe")
        .when(|ide| ide.trusted && ide.active_path().is_some_and(|p| is_page(&p))),
    );
}
