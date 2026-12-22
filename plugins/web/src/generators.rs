//! New projects made by each framework's own generator, as its documentation says
//! to start one, run in the Terminal so it can ask its questions. The IDE's own
//! templates are in `page.rs`.

use std::path::PathBuf;

use daedalus_ui::dialogs::{choice, name_label};
use daedalus_ui::egui::{self, RichText, Ui};
use daedalus_ui::ext::SettingsPage;
use daedalus_ui::ide::Ide;
use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::{Generator, PackageManager};
use daedalus_ui::theme;

use crate::servers;

pub fn managers() -> Vec<PackageManager> {
    vec![
        PackageManager {
            id: "npm",
            name: "npm",
            get: "npm comes with Node.js: nodejs.org",
        },
        PackageManager {
            id: "pnpm",
            name: "pnpm",
            get: "Install it from pnpm.io, or run: npm install --global pnpm",
        },
        PackageManager {
            id: "yarn",
            name: "Yarn",
            get: "Install it from yarnpkg.com, or run: npm install --global yarn",
        },
        PackageManager {
            id: "bun",
            name: "Bun",
            get: "Install it from bun.sh",
        },
        PackageManager {
            id: "deno",
            name: "Deno",
            get: "Install it from deno.com",
        },
    ]
}

/// Languages & Frameworks › Node.js: where Node.js and each package manager come
/// from, and the one New Project offers first.
pub fn settings_page() -> SettingsPage {
    SettingsPage {
        group: "Languages & Frameworks",
        name: "Node.js",
        words: "node nodejs npm npx pnpm yarn bun deno package manager new project",
        ui: node_page,
    }
}

/// Where a program comes from, in words.
fn found(env: &Env, at: Option<PathBuf>) -> Option<String> {
    let at = at?;
    let ours = env.bundled("").is_some_and(|b| at.starts_with(&b));
    Some(if ours {
        "Comes with the IDE".to_string()
    } else {
        format!("Found: {}", env.short(&at))
    })
}

fn node_page(ui: &mut Ui, ide: &mut Ide) {
    let p = theme::p();
    name_label(ui, "Node.js");
    let node = found(&ide.env, servers::node(&ide.env));
    ui.label(RichText::new(node.unwrap_or_else(|| "Not installed. Get it from nodejs.org".into())).color(p.dim));
    ui.add_space(8.0);
    name_label(ui, "Package manager for new projects");
    let managers = ide.registry.package_managers.clone();
    let installed: Vec<Option<String>> = managers
        .iter()
        .map(|m| {
            let at = ide.env.find(m.id);
            found(&ide.env, at)
        })
        .collect();
    // The chosen one if it is installed, else the first installed: as New Project takes it.
    let mut now: &'static str = managers
        .iter()
        .zip(&installed)
        .find(|(m, f)| m.id == ide.settings.package_manager && f.is_some())
        .map(|(m, _)| m)
        .or_else(|| {
            managers
                .iter()
                .zip(&installed)
                .find(|(_, f)| f.is_some())
                .map(|(m, _)| m)
        })
        .map_or("", |m| m.id);
    // Only one that is installed can make projects.
    let all: Vec<(&'static str, &str)> = managers
        .iter()
        .zip(&installed)
        .filter(|(_, f)| f.is_some())
        .map(|(m, _)| (m.id, m.name))
        .collect();
    let was = now;
    choice(ui, &mut now, &all);
    if now != was {
        ide.settings.package_manager = now.to_string();
    }
    ui.add_space(4.0);
    for (m, f) in managers.iter().zip(&installed) {
        ui.horizontal_top(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 18.0), egui::Sense::hover());
            ui.painter()
                .circle_filled(r.center(), 3.5, if f.is_some() { p.green } else { p.faint });
            ui.label(RichText::new(m.name).color(p.text));
            let state = f.clone().unwrap_or_else(|| format!("Not installed. {}", m.get));
            ui.add(egui::Label::new(RichText::new(state).color(p.dim).font(theme::ui(12.5))).wrap());
        });
    }
}

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_string()).collect()
}

/// A `create-<package>` generator, with what follows the folder.
fn create(manager: &str, package: &str, more: &[&str]) -> Option<Vec<String>> {
    let mut args = match manager {
        // npm keeps for itself what comes before "--".
        "npm" => strings(&["create", &format!("{package}@latest"), "--", "."]),
        "pnpm" => strings(&["create", &format!("{package}@latest"), "."]),
        // Yarn 1 takes no version here, and always runs the newest.
        "yarn" | "bun" => strings(&["create", package, "."]),
        "deno" => strings(&["run", "-A", &format!("npm:create-{package}@latest"), "."]),
        _ => return None,
    };
    args.extend(more.iter().map(|s| (*s).to_string()));
    Some(args)
}

/// A program from a package, run once without installing it.
fn exec(manager: &str, package: &str, args: &[&str]) -> Option<Vec<String>> {
    let latest = format!("{package}@latest");
    let mut out = match manager {
        "npm" => strings(&["exec", "--yes", "--", &latest]),
        "pnpm" => strings(&["dlx", &latest]),
        "bun" => strings(&["x", &latest]),
        "deno" => strings(&["run", "-A", &format!("npm:{latest}")]),
        // Yarn 1 cannot run a package's program without installing it.
        _ => return None,
    };
    out.extend(args.iter().map(|s| (*s).to_string()));
    Some(out)
}

pub fn all() -> Vec<Generator> {
    vec![
        Generator {
            id: "vite",
            name: "Vite",
            description: "A page or app made with Vite.",
            icon: "vite",
            site: "https://vite.dev/guide/",
            command: |m, _| create(m, "vite", &[]),
            starter: Some(crate::starters::vite()),
            made: "package.json",
        },
        Generator {
            id: "nextjs",
            name: "Next.js",
            description: "React, with pages made on the server.",
            icon: "nextjs",
            site: "https://nextjs.org/docs/app/getting-started/installation",
            command: |m, _| create(m, "next-app", &[]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "nuxt",
            name: "Nuxt",
            description: "Vue, with pages made on the server.",
            icon: "nuxt",
            site: "https://nuxt.com/docs/getting-started/installation",
            // The folder is new and empty, but it exists: Nuxt wants to be told it may use it.
            command: |m, _| create(m, "nuxt", &["--force"]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "sveltekit",
            name: "SvelteKit",
            description: "Svelte, with pages made on the server.",
            icon: "svelte",
            site: "https://svelte.dev/docs/kit/creating-a-project",
            command: |m, _| exec(m, "sv", &["create", "."]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "astro",
            name: "Astro",
            description: "Sites made mostly of content: pages, blogs, documentation.",
            icon: "astro",
            site: "https://docs.astro.build/en/install-and-setup/",
            command: |m, _| create(m, "astro", &[]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "angular",
            name: "Angular",
            description: "Angular, with its own command line.",
            icon: "angular",
            site: "https://angular.dev/tools/cli/setup-local",
            command: |m, name| {
                let mut args = exec(m, "@angular/cli", &["new", name, "--directory", "."])?;
                if m != "npm" && m != "deno" {
                    args.push(format!("--package-manager={m}"));
                }
                Some(args)
            },
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "vue",
            name: "Vue",
            description: "Vue with Vite, and what it asks for: TypeScript, a router, tests.",
            icon: "vue",
            site: "https://vuejs.org/guide/quick-start.html",
            command: |m, _| create(m, "vue", &[]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "react-router",
            name: "React Router",
            description: "React, with React Router as its framework.",
            icon: "react",
            site: "https://reactrouter.com/start/framework/installation",
            command: |m, _| create(m, "react-router", &[]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "expo",
            name: "Expo",
            description: "React Native apps for phones, that also build for the web.",
            icon: "expo",
            site: "https://docs.expo.dev/get-started/create-a-project/",
            command: |m, _| create(m, "expo-app", &[]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "solid",
            name: "Solid",
            description: "Solid, or SolidStart for pages made on the server: it asks which.",
            icon: "javascript",
            site: "https://docs.solidjs.com/quick-start",
            command: |m, _| create(m, "solid", &[]),
            starter: None,
            made: "package.json",
        },
        Generator {
            id: "express",
            name: "Express",
            description: "A Node.js server with Express.",
            icon: "nodejs",
            site: "https://expressjs.com/en/starter/generator.html",
            command: |m, _| exec(m, "express-generator", &["--view=pug", "."]),
            starter: Some(crate::starters::express()),
            made: "package.json",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, m: &str) -> Option<String> {
        let g = all().into_iter().find(|g| g.id == id).unwrap();
        (g.command)(m, "shop").map(|a| a.join(" "))
    }

    #[test]
    fn commands_are_as_the_tools_take_them() {
        assert_eq!(line("vite", "npm").unwrap(), "create vite@latest -- .");
        assert_eq!(line("vite", "pnpm").unwrap(), "create vite@latest .");
        assert_eq!(line("vite", "yarn").unwrap(), "create vite .");
        assert_eq!(line("vite", "bun").unwrap(), "create vite .");
        assert_eq!(line("vite", "deno").unwrap(), "run -A npm:create-vite@latest .");
        assert_eq!(line("nuxt", "npm").unwrap(), "create nuxt@latest -- . --force");
        assert_eq!(line("sveltekit", "npm").unwrap(), "exec --yes -- sv@latest create .");
        assert_eq!(line("sveltekit", "bun").unwrap(), "x sv@latest create .");
        assert_eq!(line("sveltekit", "yarn"), None);
        assert_eq!(
            line("angular", "pnpm").unwrap(),
            "dlx @angular/cli@latest new shop --directory . --package-manager=pnpm"
        );
    }

    #[test]
    fn express_is_made_by_its_own_generator() {
        assert_eq!(
            line("express", "npm").unwrap(),
            "exec --yes -- express-generator@latest --view=pug ."
        );
        assert_eq!(
            line("express", "pnpm").unwrap(),
            "dlx express-generator@latest --view=pug ."
        );
        assert_eq!(line("express", "yarn"), None);
    }

    #[test]
    fn every_generator_runs_with_npm() {
        for g in all() {
            assert!((g.command)("npm", "shop").is_some(), "{}", g.id);
        }
    }
}
