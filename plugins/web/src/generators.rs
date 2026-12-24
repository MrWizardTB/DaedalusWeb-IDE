//! New projects made by each framework's own generator, as its documentation says
//! to start one, run in the Terminal. The choices of New Project become the
//! generator's flags, so it asks as little as it can. The IDE's own
//! templates are in `page.rs`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use daedalus_ui::dialogs::{choice, name_label};
use daedalus_ui::egui::{self, RichText, Ui};
use daedalus_ui::ext::SettingsPage;
use daedalus_ui::ide::Ide;
use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::{
    Generator, GeneratorCommand, GeneratorMore, GeneratorOption, Launch, PackageManager, Runtimes,
};
use daedalus_ui::platform::process;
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

/// The versions of Node.js on this computer: the one on the PATH first, then those
/// of the usual version managers and the system's, and the one that came with the
/// IDE; each with the folder of its programs.
pub fn runtimes() -> Runtimes {
    Runtimes {
        name: "Node.js",
        find: node_versions,
    }
}

fn node_versions(env: &Env) -> Vec<(String, PathBuf)> {
    let exe = if cfg!(windows) { "node.exe" } else { "node" };
    let mut nodes: Vec<PathBuf> = env.find("node").into_iter().collect();
    let h = &env.home;
    for (base, inner) in [
        (h.join(".nvm/versions/node"), "bin"),
        (h.join(".n/n/versions/node"), "bin"),
        (h.join(".volta/tools/image/node"), "bin"),
        (h.join(".local/share/fnm/node-versions"), "installation/bin"),
        (h.join(".asdf/installs/nodejs"), "bin"),
    ] {
        let mut found: Vec<PathBuf> = std::fs::read_dir(&base)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join(inner).join(exe))
            .collect();
        // The newest first, by number: 24 before 9.
        found.sort_by_key(|p| version_of(p));
        nodes.extend(found.into_iter().rev());
    }
    nodes.extend(["/usr/local/bin/node", "/usr/bin/node"].map(PathBuf::from));
    nodes.extend(env.bundled(if cfg!(windows) { "node/node.exe" } else { "node/node" }));
    let mut seen = Vec::new();
    let mut out = Vec::new();
    for node in nodes {
        let Ok(real) = node.canonicalize() else { continue };
        if seen.contains(&real) {
            continue;
        }
        seen.push(real);
        let Some(dir) = node.parent() else { continue };
        let launch = Launch::new(node.clone(), &["--version"]);
        let Ok(v) = process::output(env, &launch, dir, Duration::from_secs(3)) else {
            continue;
        };
        let v = v.trim().trim_start_matches('v');
        let ours = env.bundled("").is_some_and(|b| node.starts_with(b));
        let name = if ours {
            format!("{v} (comes with the IDE)")
        } else {
            v.to_string()
        };
        out.push((name, dir.to_path_buf()));
    }
    out
}

/// The numbers of a version folder (`v20.11.1`, `24.0.0`) found in a path.
fn version_of(path: &std::path::Path) -> Vec<u32> {
    // From the end: the version folder is near the program, a name like 3dmax is not.
    path.components()
        .rev()
        .filter_map(|c| c.as_os_str().to_str())
        .find(|c| c.trim_start_matches('v').starts_with(|ch: char| ch.is_ascii_digit()))
        .map(|c| {
            c.trim_start_matches('v')
                .split('.')
                .map(|n| n.parse().unwrap_or(0))
                .collect()
        })
        .unwrap_or_default()
}

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_string()).collect()
}

/// The choices of New Project, by option id.
type Chosen = BTreeMap<String, String>;

/// A choice, or its default when none was made.
fn get<'a>(c: &'a Chosen, id: &str, default: &'a str) -> &'a str {
    c.get(id).map_or(default, String::as_str)
}

fn on(c: &Chosen, id: &str, default: bool) -> bool {
    c.get(id).map_or(default, |v| v == "true")
}

/// The package at a version: "latest" or a major version.
fn at(package: &str, c: &Chosen) -> String {
    format!("{package}@{}", get(c, "version", "latest"))
}

/// A `create-<package>` generator with its arguments, the folder among them.
fn create_args(manager: &str, package: &str, c: &Chosen, args: &[String]) -> Option<Vec<String>> {
    let pinned = get(c, "version", "latest") != "latest";
    let mut out = match manager {
        // npm keeps for itself what comes before "--".
        // "--yes": no question before it downloads the generator.
        "npm" => strings(&["create", "--yes", &at(package, c), "--"]),
        "pnpm" => strings(&["create", &at(package, c)]),
        "bun" => strings(&["create", &at(package, c)]),
        // Yarn 1 takes no version here, and always runs the newest.
        "yarn" if !pinned => strings(&["create", package]),
        "deno" => strings(&["run", "-A", &format!("npm:{}", at(&format!("create-{package}"), c))]),
        _ => return None,
    };
    out.extend(args.iter().cloned());
    Some(out)
}

/// A `create-<package>` generator, with what follows the folder.
fn create(manager: &str, package: &str, c: &Chosen, more: &[String]) -> Option<Vec<String>> {
    let mut args = vec![".".to_string()];
    args.extend(more.iter().cloned());
    create_args(manager, package, c, &args)
}

/// A program from a package, run once without installing it.
fn exec(manager: &str, package: &str, c: &Chosen, args: &[String]) -> Option<Vec<String>> {
    let package = at(package, c);
    let mut out = match manager {
        "npm" => strings(&["exec", "--yes", "--", &package]),
        "pnpm" => strings(&["dlx", &package]),
        "bun" => strings(&["x", &package]),
        "deno" => strings(&["run", "-A", &format!("npm:{package}")]),
        // Yarn 1 cannot run a package's program without installing it.
        _ => return None,
    };
    out.extend(args.iter().cloned());
    Some(out)
}

/// The packages installed after a generator that does not install them itself.
fn then_install(manager: &str, mut args: Vec<String>) -> Vec<String> {
    args.extend(strings(&["&&", manager, "install"]));
    args
}

fn flag(on: bool, yes: &str, no: &str) -> Option<String> {
    let f = if on { yes } else { no };
    (!f.is_empty()).then(|| f.to_string())
}

const LANGUAGE: GeneratorOption = GeneratorOption {
    id: "typescript",
    label: "TypeScript",
    values: &[],
    default: "true",
};

fn check(id: &'static str, label: &'static str, default: &'static str) -> GeneratorOption {
    GeneratorOption {
        id,
        label,
        values: &[],
        default,
    }
}

fn pick(id: &'static str, label: &'static str, values: &'static [(&'static str, &'static str)]) -> GeneratorOption {
    GeneratorOption {
        id,
        label,
        values,
        default: values[0].0,
    }
}

/// The templates of Vite's own generator, by the framework.
const VITE_UI: &[(&str, &str)] = &[
    ("react", "React"),
    ("vanilla", "No framework"),
    ("vue", "Vue"),
    ("svelte", "Svelte"),
    ("solid", "Solid"),
    ("preact", "Preact"),
    ("lit", "Lit"),
    ("qwik", "Qwik"),
];

fn vite_template(manager: &str, ui: &str, c: &Chosen) -> Option<Vec<String>> {
    let ts = if on(c, "typescript", true) { "-ts" } else { "" };
    // It would start the server too, and the commands after it would wait for it.
    let args = strings(&["--template", &format!("{ui}{ts}"), "--no-interactive", "--no-immediate"]);
    Some(then_install(manager, create(manager, "vite", c, &args)?))
}

fn vite(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    vite_template(m, get(c, "ui", "react"), c)
}

fn preact(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    vite_template(m, "preact", c)
}

fn lit(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    vite_template(m, "lit", c)
}

fn nextjs(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let mut more = vec![if on(c, "typescript", true) { "--ts" } else { "--js" }.to_string()];
    more.extend(flag(on(c, "tailwind", true), "--tailwind", "--no-tailwind"));
    more.push(
        match get(c, "lint", "eslint") {
            "biome" => "--biome",
            "none" => "--no-linter",
            _ => "--eslint",
        }
        .into(),
    );
    more.extend(flag(on(c, "app", true), "--app", "--no-app"));
    more.extend(flag(on(c, "src", false), "--src-dir", "--no-src-dir"));
    more.extend(strings(&["--disable-git", "--yes"]));
    // It has no flag for Deno.
    if m != "deno" {
        more.push(format!("--use-{m}"));
    }
    create(m, "next-app", c, &more)
}

fn nuxt(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    // The folder is new and empty, but it exists: Nuxt wants to be told it may use it.
    create(
        m,
        "nuxt",
        c,
        &strings(&[
            "--force",
            "--template",
            get(c, "template", "minimal"),
            "--packageManager",
            m,
            "--no-gitInit",
            "--no-modules",
        ]),
    )
}

fn sveltekit(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let mut args = strings(&["create", ".", "--template", get(c, "template", "minimal")]);
    match get(c, "types", "ts") {
        "none" => args.push("--no-types".into()),
        t => args.extend(strings(&["--types", t])),
    }
    // With the add-ons' own options, which it would ask for.
    let add: Vec<&str> = [
        ("prettier", "prettier"),
        ("eslint", "eslint"),
        ("vitest", "vitest=usages:unit,component"),
        ("playwright", "playwright=demo:no"),
        ("tailwindcss", "tailwindcss=plugins:none"),
    ]
    .into_iter()
    .filter(|(a, _)| on(c, a, *a == "prettier" || *a == "eslint"))
    .map(|(_, with)| with)
    .collect();
    if add.is_empty() {
        args.push("--no-add-ons".into());
    } else {
        args.push("--add".into());
        args.extend(add.iter().map(|a| (*a).to_string()));
    }
    args.extend(strings(&["--install", m]));
    exec(m, "sv", c, &args)
}

fn astro(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    create(
        m,
        "astro",
        c,
        &strings(&[
            "--template",
            get(c, "template", "basics"),
            "--install",
            "--no-git",
            "--skip-houston",
            "--yes",
        ]),
    )
}

fn angular(m: &str, name: &str, c: &Chosen) -> Option<Vec<String>> {
    let mut args = strings(&["new", name, "--directory", ".", "--skip-git", "--interactive=false"]);
    args.push(format!("--style={}", get(c, "style", "css")));
    args.push(format!("--routing={}", on(c, "routing", true)));
    args.push(format!("--ssr={}", on(c, "ssr", false)));
    args.push("--ai-config=none".into());
    if m != "npm" && m != "deno" {
        args.push(format!("--package-manager={m}"));
    }
    exec(m, "@angular/cli", c, &args)
}

fn vue(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let features: Vec<String> = [
        ("typescript", "--ts", true),
        ("router", "--router", true),
        ("pinia", "--pinia", false),
        ("vitest", "--vitest", false),
        ("playwright", "--playwright", false),
        ("eslint", "--eslint", true),
        ("prettier", "--prettier", true),
    ]
    .into_iter()
    .filter(|(id, _, d)| on(c, id, *d))
    .map(|(_, f, _)| f.to_string())
    .collect();
    // With no feature it would ask; this says "none".
    let features = if features.is_empty() {
        vec!["--default".to_string()]
    } else {
        features
    };
    Some(then_install(m, create(m, "vue", c, &features)?))
}

fn react_router(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    // It takes no Deno for its package manager.
    if m == "deno" {
        return None;
    }
    create(
        m,
        "react-router",
        c,
        &strings(&["--package-manager", m, "--install", "--no-git-init", "--yes"]),
    )
}

fn expo(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let more = strings(&["--template", get(c, "template", "default"), "--yes"]);
    let mut args = create(m, "expo-app", c, &more)?;
    // It always makes a Git repository: no flag says otherwise.
    if !on(c, "git", true) {
        args.extend(strings(&["&&", "rm", "-rf", ".git"]));
    }
    Some(args)
}

fn solid(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    // With the template it would ask for.
    let kind: &[&str] = match get(c, "kind", "start") {
        // The long form: Bun takes -t for itself.
        "vanilla" => &["--vanilla", "--template", "basic"],
        "library" => &["--library", "--template", "solid-lib-starter"],
        _ => &["--solidstart", "--v2", "--template", "basic"],
    };
    let mut args = strings(kind);
    args.push(if on(c, "typescript", true) { "--ts" } else { "--js" }.into());
    Some(then_install(m, create(m, "solid", c, &args)?))
}

fn qwik(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let args = strings(&[get(c, "template", "empty"), ".", "--force", "--installDeps"]);
    create_args(m, "qwik", c, &args)
}

fn express(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let view = match get(c, "view", "pug") {
        "none" => "--no-view".to_string(),
        v => format!("--view={v}"),
    };
    let args = exec(m, "express-generator", c, &[view, "--git".into(), ".".into()])?;
    Some(then_install(m, args))
}

fn nest(m: &str, name: &str, c: &Chosen) -> Option<Vec<String>> {
    // It takes no Deno for its package manager.
    if m == "deno" {
        return None;
    }
    let mut args = strings(&["new", name, "--directory", ".", "--skip-git", "--package-manager", m]);
    args.push(format!(
        "--language={}",
        if on(c, "typescript", true) {
            "TypeScript"
        } else {
            "JavaScript"
        }
    ));
    args.extend(flag(on(c, "tests", true), "", "--skip-tests"));
    args.extend(strings(&["--no-observe", "--skip-skills", "--no-interactive"]));
    exec(m, "@nestjs/cli", c, &args)
}

fn fastify(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let mut args = strings(&["generate", ".", "--integrate"]);
    args.extend(flag(on(c, "typescript", false), "--lang=ts", ""));
    args.extend(flag(on(c, "esm", true), "--esm", ""));
    Some(then_install(m, exec(m, "fastify-cli", c, &args)?))
}

fn hono(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    create(
        m,
        "hono",
        c,
        &strings(&["--template", get(c, "template", "nodejs"), "--pm", m, "--install"]),
    )
}

fn electron(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let mut args = vec![format!("--template={}", get(c, "bundler", "vite"))];
    args.extend(flag(on(c, "typescript", true), "--typescript", ""));
    args.push("--skip-git".into());
    create(m, "electron-app", c, &args)
}

fn tauri(m: &str, name: &str, c: &Chosen) -> Option<Vec<String>> {
    let ts = if on(c, "typescript", true) { "-ts" } else { "" };
    let ui = get(c, "ui", "vanilla");
    let template = format!("{ui}{ts}");
    let id = format!("com.example.{}", name.replace(['-', '_', '.'], ""));
    let args = strings(&[
        ".",
        "--template",
        &template,
        "--manager",
        m,
        "--identifier",
        &id,
        "--yes",
        "--force",
    ]);
    Some(then_install(m, create_args(m, "tauri-app", c, &args)?))
}

fn extension(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    // It takes no Deno for its package manager.
    if m == "deno" {
        return None;
    }
    let ui = get(c, "ui", "vanilla");
    let args = strings(&["init", ".", "--template", ui, "--pm", m, "--no-git"]);
    Some(then_install(m, exec(m, "wxt", c, &args)?))
}

fn library(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    let args = create(m, "tsdown", c, &strings(&["--template", get(c, "template", "default")]))?;
    Some(then_install(m, args))
}

fn monorepo(m: &str, _: &str, c: &Chosen) -> Option<Vec<String>> {
    // It takes no Deno for its package manager.
    if m == "deno" {
        return None;
    }
    create(
        m,
        "turbo",
        c,
        &strings(&[
            "--package-manager",
            m,
            "--example",
            get(c, "example", "basic"),
            "--no-git",
        ]),
    )
}

/// With what the user did not choose left as each generator takes it.
macro_rules! plain {
    ($f:ident) => {
        |m, name| $f(m, name, &Chosen::new())
    };
}

struct Entry {
    generator: Generator,
    section: &'static str,
    options: Vec<GeneratorOption>,
    versions: &'static [&'static str],
    command: GeneratorCommand,
    makes: &'static [&'static str],
    vars: &'static [(&'static str, &'static str)],
}

const FRAMEWORKS: &str = "Frameworks";
const BACK_END: &str = "Back end";
const APPS: &str = "Apps";
const TOOLS: &str = "Libraries and tools";

fn entries() -> Vec<Entry> {
    let node = |id, name, description, icon, site, command: fn(&str, &str) -> Option<Vec<String>>| Generator {
        id,
        name,
        description,
        icon,
        site,
        command,
        starter: None,
        made: "package.json",
    };
    vec![
        Entry {
            generator: Generator {
                starter: Some(crate::starters::vite()),
                ..node(
                    "vite",
                    "Vite",
                    "A page or app made with Vite.",
                    "vite",
                    "https://vite.dev/guide/",
                    plain!(vite),
                )
            },
            section: FRAMEWORKS,
            options: vec![pick("ui", "Framework", VITE_UI), LANGUAGE],
            versions: &["latest", "7", "6"],
            command: vite,
            makes: &["index.html", "package.json", "public/", "src/", "vite.config.ts"],
            vars: &[],
        },
        Entry {
            generator: node(
                "nextjs",
                "Next.js",
                "React, with pages made on the server.",
                "nextjs",
                "https://nextjs.org/docs/app/getting-started/installation",
                plain!(nextjs),
            ),
            section: FRAMEWORKS,
            options: vec![
                LANGUAGE,
                check("tailwind", "Tailwind CSS", "true"),
                pick(
                    "lint",
                    "Linter",
                    &[("eslint", "ESLint"), ("biome", "Biome"), ("none", "None")],
                ),
                check("app", "App Router", "true"),
                check("src", "Code in a src folder", "false"),
            ],
            // 14 asks about the import alias, and no flag answers it.
            versions: &["latest", "15"],
            command: nextjs,
            makes: &["app/", "next.config.ts", "package.json", "public/", "tsconfig.json"],
            vars: &[],
        },
        Entry {
            generator: node(
                "nuxt",
                "Nuxt",
                "Vue, with pages made on the server.",
                "nuxt",
                "https://nuxt.com/docs/getting-started/installation",
                plain!(nuxt),
            ),
            section: FRAMEWORKS,
            options: vec![pick(
                "template",
                "Start from",
                &[
                    ("minimal", "A minimal app"),
                    ("content", "Content (Nuxt Content)"),
                    ("module", "A Nuxt module"),
                ],
            )],
            versions: &[],
            command: nuxt,
            makes: &["app/", "nuxt.config.ts", "package.json", "public/"],
            vars: &[],
        },
        Entry {
            generator: node(
                "sveltekit",
                "SvelteKit",
                "Svelte, with pages made on the server.",
                "svelte",
                "https://svelte.dev/docs/kit/creating-a-project",
                plain!(sveltekit),
            ),
            section: FRAMEWORKS,
            options: vec![
                pick(
                    "template",
                    "Start from",
                    &[
                        ("minimal", "A minimal app"),
                        ("demo", "The demo app"),
                        ("library", "A library"),
                    ],
                ),
                pick(
                    "types",
                    "Type checking",
                    &[("ts", "TypeScript"), ("jsdoc", "JSDoc comments"), ("none", "None")],
                ),
                check("prettier", "Prettier", "true"),
                check("eslint", "ESLint", "true"),
                check("vitest", "Vitest", "false"),
                check("playwright", "Playwright", "false"),
                check("tailwindcss", "Tailwind CSS", "false"),
            ],
            versions: &[],
            command: sveltekit,
            makes: &["package.json", "src/", "static/", "svelte.config.js", "vite.config.ts"],
            vars: &[],
        },
        Entry {
            generator: node(
                "astro",
                "Astro",
                "Sites made mostly of content: pages, blogs, documentation.",
                "astro",
                "https://docs.astro.build/en/install-and-setup/",
                plain!(astro),
            ),
            section: FRAMEWORKS,
            options: vec![pick(
                "template",
                "Start from",
                &[
                    ("basics", "A few pages"),
                    ("blog", "A blog"),
                    ("minimal", "Nothing"),
                    ("starlight", "Documentation (Starlight)"),
                ],
            )],
            versions: &[],
            command: astro,
            makes: &["astro.config.mjs", "package.json", "public/", "src/"],
            vars: &[],
        },
        Entry {
            generator: node(
                "angular",
                "Angular",
                "Angular, with its own command line.",
                "angular",
                "https://angular.dev/tools/cli/setup-local",
                plain!(angular),
            ),
            section: FRAMEWORKS,
            options: vec![
                pick(
                    "style",
                    "Styles",
                    &[
                        ("css", "CSS"),
                        ("scss", "Sass (SCSS)"),
                        ("sass", "Sass (indented)"),
                        ("less", "Less"),
                    ],
                ),
                check("routing", "Routing", "true"),
                check("ssr", "Pages made on the server (SSR)", "false"),
            ],
            versions: &["latest", "21", "20"],
            command: angular,
            makes: &["angular.json", "package.json", "public/", "src/", "tsconfig.json"],
            // No flag answers whether to send usage data to Google.
            vars: &[("NG_CLI_ANALYTICS", "false")],
        },
        Entry {
            generator: node(
                "vue",
                "Vue",
                "Vue with Vite, and what it asks for: TypeScript, a router, tests.",
                "vue",
                "https://vuejs.org/guide/quick-start.html",
                plain!(vue),
            ),
            section: FRAMEWORKS,
            options: vec![
                LANGUAGE,
                check("router", "Vue Router", "true"),
                check("pinia", "Pinia", "false"),
                check("vitest", "Vitest", "false"),
                check("playwright", "Playwright", "false"),
                check("eslint", "ESLint", "true"),
                check("prettier", "Prettier", "true"),
            ],
            versions: &[],
            command: vue,
            makes: &["index.html", "package.json", "public/", "src/", "vite.config.ts"],
            vars: &[],
        },
        Entry {
            generator: node(
                "react-router",
                "React Router",
                "React, with React Router as its framework: what Remix became.",
                "react",
                "https://reactrouter.com/start/framework/installation",
                plain!(react_router),
            ),
            section: FRAMEWORKS,
            options: Vec::new(),
            versions: &["latest", "7"],
            command: react_router,
            makes: &[
                "app/",
                "package.json",
                "public/",
                "react-router.config.ts",
                "vite.config.ts",
            ],
            vars: &[],
        },
        Entry {
            generator: node(
                "solid",
                "Solid",
                "Solid with Vite, SolidStart for pages made on the server, or a library.",
                "javascript",
                "https://docs.solidjs.com/quick-start",
                plain!(solid),
            ),
            section: FRAMEWORKS,
            options: vec![
                pick(
                    "kind",
                    "Kind",
                    &[
                        ("start", "SolidStart"),
                        ("vanilla", "Solid with Vite"),
                        ("library", "A library"),
                    ],
                ),
                LANGUAGE,
            ],
            versions: &[],
            command: solid,
            makes: &["package.json", "src/"],
            vars: &[],
        },
        Entry {
            generator: node(
                "qwik",
                "Qwik",
                "Qwik City: pages that load almost no script until it is needed.",
                "qwik",
                "https://qwik.dev/docs/getting-started/",
                plain!(qwik),
            ),
            section: FRAMEWORKS,
            options: vec![pick(
                "template",
                "Start from",
                &[
                    ("empty", "An empty app"),
                    ("playground", "The playground app"),
                    ("library", "A library"),
                ],
            )],
            versions: &[],
            command: qwik,
            makes: &["package.json", "public/", "src/", "vite.config.ts"],
            vars: &[],
        },
        Entry {
            generator: node(
                "preact",
                "Preact",
                "Preact with Vite: React's way of writing, in 3 kB.",
                "preact",
                "https://preactjs.com/guide/v10/getting-started",
                plain!(preact),
            ),
            section: FRAMEWORKS,
            options: vec![LANGUAGE],
            versions: &[],
            command: preact,
            makes: &["index.html", "package.json", "public/", "src/", "vite.config.ts"],
            vars: &[],
        },
        Entry {
            generator: node(
                "lit",
                "Lit",
                "Web components with Lit, built with Vite.",
                "lit",
                "https://lit.dev/docs/getting-started/",
                plain!(lit),
            ),
            section: FRAMEWORKS,
            options: vec![LANGUAGE],
            versions: &[],
            command: lit,
            makes: &["index.html", "package.json", "public/", "src/"],
            vars: &[],
        },
        Entry {
            generator: Generator {
                starter: Some(crate::starters::express()),
                ..node(
                    "express",
                    "Express",
                    "A Node.js server with Express.",
                    "nodejs",
                    "https://expressjs.com/en/starter/generator.html",
                    plain!(express),
                )
            },
            section: BACK_END,
            options: vec![pick(
                "view",
                "Pages",
                &[
                    ("pug", "Pug"),
                    ("ejs", "EJS"),
                    ("hbs", "Handlebars"),
                    ("none", "None: an API"),
                ],
            )],
            versions: &[],
            command: express,
            makes: &["app.js", "bin/", "package.json", "public/", "routes/", "views/"],
            vars: &[],
        },
        Entry {
            generator: node(
                "nestjs",
                "NestJS",
                "A server in modules, with TypeScript and tests.",
                "nestjs",
                "https://docs.nestjs.com/first-steps",
                plain!(nest),
            ),
            section: BACK_END,
            options: vec![LANGUAGE, check("tests", "Tests", "true")],
            versions: &[],
            command: nest,
            makes: &["nest-cli.json", "package.json", "src/", "test/", "tsconfig.json"],
            vars: &[],
        },
        Entry {
            generator: node(
                "fastify",
                "Fastify",
                "A fast Node.js server, with plugins and routes in folders.",
                "fastify",
                "https://fastify.dev/docs/latest/Guides/Getting-Started/",
                plain!(fastify),
            ),
            section: BACK_END,
            options: vec![
                check("typescript", "TypeScript", "false"),
                check("esm", "ES modules", "true"),
            ],
            versions: &[],
            command: fastify,
            makes: &["app.js", "package.json", "plugins/", "routes/", "test/"],
            vars: &[],
        },
        Entry {
            generator: node(
                "hono",
                "Hono",
                "A small server for Node.js, Bun, Deno or the edge.",
                "hono",
                "https://hono.dev/docs/",
                plain!(hono),
            ),
            section: BACK_END,
            options: vec![pick(
                "template",
                "Runs on",
                &[
                    ("nodejs", "Node.js"),
                    ("bun", "Bun"),
                    ("deno", "Deno"),
                    ("cloudflare-workers", "Cloudflare Workers"),
                    ("vercel", "Vercel"),
                ],
            )],
            versions: &[],
            command: hono,
            makes: &["package.json", "src/", "tsconfig.json"],
            vars: &[],
        },
        Entry {
            generator: node(
                "expo",
                "Expo",
                "React Native apps for phones, that also build for the web.",
                "expo",
                "https://docs.expo.dev/get-started/create-a-project/",
                plain!(expo),
            ),
            section: APPS,
            options: vec![pick(
                "template",
                "Start from",
                &[
                    ("default", "Tabs and examples"),
                    ("blank-typescript", "Blank, TypeScript"),
                    ("blank", "Blank"),
                    ("tabs", "Tabs"),
                ],
            )],
            versions: &[],
            command: expo,
            makes: &["app/", "app.json", "assets/", "package.json"],
            vars: &[],
        },
        Entry {
            generator: node(
                "electron",
                "Electron",
                "A desktop app with web pages, made with Electron Forge.",
                "electron",
                "https://www.electronforge.io/",
                plain!(electron),
            ),
            section: APPS,
            options: vec![
                pick("bundler", "Built with", &[("vite", "Vite"), ("webpack", "webpack")]),
                LANGUAGE,
            ],
            versions: &[],
            command: electron,
            makes: &["forge.config.mts", "index.html", "package.json", "src/"],
            vars: &[],
        },
        Entry {
            generator: node(
                "tauri",
                "Tauri",
                "A small desktop app with web pages and a Rust core; it needs Rust to build.",
                "tauri",
                "https://tauri.app/start/create-project/",
                plain!(tauri),
            ),
            section: APPS,
            options: vec![
                pick(
                    "ui",
                    "Pages with",
                    &[
                        ("vanilla", "No framework"),
                        ("react", "React"),
                        ("vue", "Vue"),
                        ("svelte", "Svelte"),
                        ("solid", "Solid"),
                    ],
                ),
                LANGUAGE,
            ],
            versions: &[],
            command: tauri,
            makes: &["index.html", "package.json", "src/", "src-tauri/"],
            vars: &[],
        },
        Entry {
            generator: node(
                "extension",
                "Browser Extension",
                "An extension for Chrome, Edge and Firefox, made with WXT.",
                "wxt",
                "https://wxt.dev/guide/installation.html",
                plain!(extension),
            ),
            section: APPS,
            options: vec![pick(
                "ui",
                "Pages with",
                &[
                    ("vanilla", "No framework"),
                    ("react", "React"),
                    ("vue", "Vue"),
                    ("svelte", "Svelte"),
                    ("solid", "Solid"),
                ],
            )],
            versions: &[],
            command: extension,
            makes: &["entrypoints/", "package.json", "public/", "wxt.config.ts"],
            vars: &[],
        },
        Entry {
            generator: node(
                "library",
                "Library",
                "A package for others to install, built with tsdown.",
                "typescript",
                "https://tsdown.dev/guide/",
                plain!(library),
            ),
            section: TOOLS,
            options: vec![pick(
                "template",
                "For",
                &[
                    ("default", "Any code"),
                    ("minimal", "Any code, minimal"),
                    ("react", "React"),
                    ("vue", "Vue"),
                    ("solid", "Solid"),
                    ("svelte", "Svelte"),
                ],
            )],
            versions: &[],
            command: library,
            makes: &["package.json", "src/", "tests/", "tsdown.config.ts"],
            vars: &[],
        },
        Entry {
            generator: node(
                "turborepo",
                "Monorepo",
                "Many packages in one repository, built with Turborepo.",
                "turborepo",
                "https://turborepo.com/docs/getting-started/installation",
                plain!(monorepo),
            ),
            section: TOOLS,
            options: vec![pick(
                "example",
                "Start from",
                &[
                    ("basic", "Two Next.js apps and shared packages"),
                    ("with-tailwind", "The same, with Tailwind CSS"),
                ],
            )],
            versions: &[],
            command: monorepo,
            makes: &["apps/", "package.json", "packages/", "turbo.json"],
            vars: &[],
        },
    ]
}

pub fn all() -> Vec<Generator> {
    entries().into_iter().map(|e| e.generator).collect()
}

/// Sections, choices and versions for New Project.
pub fn more() -> Vec<GeneratorMore> {
    entries()
        .into_iter()
        .map(|e| GeneratorMore {
            id: e.generator.id,
            section: e.section,
            options: e.options,
            versions: e.versions,
            command: e.command,
            makes: e.makes,
            vars: e.vars,
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, m: &str) -> Option<String> {
        let g = all().into_iter().find(|g| g.id == id).unwrap();
        (g.command)(m, "shop").map(|a| a.join(" "))
    }

    /// Each generator's line with the defaults, and with every choice turned the
    /// other way, to run by hand in empty folders (`--ignored --nocapture`).
    #[test]
    #[ignore]
    fn print_lines() {
        let with = |pairs: &[(&str, &str)], base: &Chosen| {
            let mut c = base.clone();
            c.extend(pairs.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())));
            c
        };
        for m in more() {
            let mut other = Chosen::new();
            for o in &m.options {
                let v = if o.values.is_empty() {
                    if o.default == "true" { "false" } else { "true" }
                } else {
                    o.values.last().map_or("", |v| v.0)
                };
                other.insert(o.id.into(), v.into());
            }
            other.insert("git".into(), "false".into());
            let mut lines = vec![
                ("npm", "default".to_string(), Chosen::new()),
                ("npm", "other".to_string(), other.clone()),
                ("bun", "default".to_string(), Chosen::new()),
            ];
            for v in m.versions.iter().skip(1) {
                lines.push(("npm", format!("v{v}"), with(&[("version", v)], &Chosen::new())));
                lines.push(("npm", format!("v{v}-other"), with(&[("version", v)], &other)));
            }
            for (pm, what, c) in lines {
                if let Some(l) = (m.command)(pm, "shop", &c) {
                    let vars: String = m.vars.iter().map(|(k, v)| format!("export {k}={v}; ")).collect();
                    println!("LINE {} {what}-{pm} {vars}{pm} {}", m.id, l.join(" "));
                }
            }
        }
    }

    #[test]
    fn commands_are_as_the_tools_take_them() {
        assert_eq!(
            line("vite", "npm").unwrap(),
            "create --yes vite@latest -- . --template react-ts --no-interactive --no-immediate && npm install"
        );
        assert_eq!(
            line("vite", "pnpm").unwrap(),
            "create vite@latest . --template react-ts --no-interactive --no-immediate && pnpm install"
        );
        assert_eq!(
            line("vite", "yarn").unwrap(),
            "create vite . --template react-ts --no-interactive --no-immediate && yarn install"
        );
        assert_eq!(
            line("vite", "deno").unwrap(),
            "run -A npm:create-vite@latest . --template react-ts --no-interactive --no-immediate && deno install"
        );
        assert_eq!(
            line("sveltekit", "bun").unwrap(),
            "x sv@latest create . --template minimal --types ts --add prettier eslint --install bun"
        );
        assert_eq!(line("sveltekit", "yarn"), None);
        assert!(line("angular", "pnpm").unwrap().ends_with("--package-manager=pnpm"));
        assert!(!line("nextjs", "deno").unwrap().contains("--use-"));
        assert!(line("nextjs", "bun").unwrap().ends_with("--use-bun"));
    }

    #[test]
    fn express_is_made_by_its_own_generator() {
        assert_eq!(
            line("express", "npm").unwrap(),
            "exec --yes -- express-generator@latest --view=pug --git . && npm install"
        );
        assert_eq!(line("express", "yarn"), None);
    }

    #[test]
    fn every_generator_has_its_more_and_runs_with_npm_pnpm_and_bun() {
        let ids: Vec<_> = more().into_iter().map(|m| m.id).collect();
        for g in all() {
            assert!(ids.contains(&g.id), "{}", g.id);
            for m in ["npm", "pnpm", "bun"] {
                assert!((g.command)(m, "shop").is_some(), "{} {m}", g.id);
            }
        }
    }

    #[test]
    fn versions_sort_by_number() {
        let mut v = [
            PathBuf::from("/n/v9.1.0/bin/node"),
            PathBuf::from("/n/v24.0.0/bin/node"),
            PathBuf::from("/n/v20.11.1/bin/node"),
        ];
        v.sort_by_key(|p| version_of(p));
        assert_eq!(v[2], PathBuf::from("/n/v24.0.0/bin/node"));
        assert_eq!(v[0], PathBuf::from("/n/v9.1.0/bin/node"));
        assert_eq!(
            version_of(std::path::Path::new("/home/3dmax/.nvm/versions/node/v20.1.0/bin/node")),
            vec![20, 1, 0]
        );
    }

    #[test]
    fn deno_only_where_the_tool_takes_it() {
        for id in ["react-router", "nestjs", "extension", "turborepo"] {
            assert_eq!(line(id, "deno"), None, "{id}");
        }
        assert!(line("hono", "deno").is_some());
    }

    #[test]
    fn a_pinned_version_needs_a_manager_that_can_pin() {
        let c: Chosen = [("version".to_string(), "15".to_string())].into();
        assert!(nextjs("yarn", "shop", &c).is_none());
        assert_eq!(nextjs("pnpm", "shop", &c).unwrap()[1], "next-app@15");
        let c: Chosen = [("version".to_string(), "20".to_string())].into();
        assert_eq!(angular("npm", "shop", &c).unwrap()[3], "@angular/cli@20");
    }

    #[test]
    fn every_generator_runs_with_npm() {
        for g in all() {
            assert!((g.command)("npm", "shop").is_some(), "{}", g.id);
        }
    }
}
