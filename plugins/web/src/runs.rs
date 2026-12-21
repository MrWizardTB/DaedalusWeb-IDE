//! What can be run in a web project.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::{DebugLaunch, Launch, RunConfig, RunType};
use daedalus_ui::platform::project::Project;
use serde_json::Value;

use crate::inspector::Inspector;
use crate::{live, servers};

pub fn all() -> [Arc<dyn RunType>; 3] {
    [Arc::new(Script), Arc::new(Node), Arc::new(Page)]
}

const NO_NODE: &str = "Node.js was not found. Install it from nodejs.org, then start the IDE again.";

pub fn manifest(p: &Project) -> Option<Value> {
    serde_json::from_str(&p.read("package.json")?).ok()
}

/// The package manager the project uses, by its lock file.
pub fn manager(p: &Project) -> &'static str {
    let locks = [
        ("pnpm-lock.yaml", "pnpm"),
        ("yarn.lock", "yarn"),
        ("bun.lock", "bun"),
        ("bun.lockb", "bun"),
    ];
    locks.into_iter().find(|l| p.has(l.0)).map_or("npm", |l| l.1)
}

/// The package manager, or npm if it is not installed.
pub fn manager_launch(p: &Project, env: &Env, args: &[&str]) -> Result<Launch, String> {
    let name = manager(p);
    let program = env.find(name).ok_or_else(|| {
        if name == "npm" {
            NO_NODE.to_string()
        } else {
            format!("This project uses {name}, which is not installed.")
        }
    })?;
    Ok(Launch::new(program, args))
}

fn words(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut quote = None;
    let mut open = false;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                if !open {
                    out.push(String::new());
                    open = true;
                }
            }
            (None, c) if c.is_whitespace() => open = false,
            (_, c) => {
                if !open {
                    out.push(String::new());
                    open = true;
                }
                if let Some(w) = out.last_mut() {
                    w.push(c);
                }
            }
        }
    }
    out
}

/// A script of `package.json`.
struct Script;

impl RunType for Script {
    fn id(&self) -> &'static str {
        "npm"
    }
    fn name(&self) -> &'static str {
        "Package script"
    }
    fn icon(&self) -> &'static str {
        "nodejs"
    }
    fn target_label(&self) -> &'static str {
        "Script of package.json"
    }

    fn detect(&self, p: &Project) -> Vec<RunConfig> {
        let Some(m) = manifest(p) else { return Vec::new() };
        let mut names: Vec<String> = m["scripts"]
            .as_object()
            .map(|s| s.keys().cloned().collect())
            .unwrap_or_default();
        // What one starts most comes first.
        let order = ["dev", "start", "serve", "build", "test"];
        names.sort_by_key(|n| (order.iter().position(|o| o == n).unwrap_or(order.len()), n.clone()));
        names
            .into_iter()
            .map(|n| RunConfig {
                name: n.clone(),
                kind: "npm".into(),
                target: n,
                ..RunConfig::default()
            })
            .collect()
    }

    fn launch(&self, c: &RunConfig, p: &Project, env: &Env) -> Result<Launch, String> {
        let script = c.target.trim();
        if script.is_empty() {
            return Err("Say which script of package.json to run.".into());
        }
        let m = manifest(p).ok_or("This project has no readable package.json.")?;
        if c.dir.is_empty() && m["scripts"][script].is_null() {
            return Err(format!("package.json has no script \"{script}\"."));
        }
        let needs = ["dependencies", "devDependencies"]
            .iter()
            .any(|k| m[k].as_object().is_some_and(|o| !o.is_empty()));
        if needs && c.dir.is_empty() && !p.has("node_modules") && !p.has(".pnp.cjs") {
            return Err("The packages are not installed yet. Open Packages at the right and choose Install.".into());
        }
        let mut l = manager_launch(p, env, &["run", script])?;
        let args = words(&c.args);
        if !args.is_empty() {
            if manager(p) == "npm" {
                l.args.push("--".into());
            }
            l.args.extend(args);
        }
        Ok(l)
    }
}

/// A file for Node.js.
struct Node;

const SCRIPTS: [&str; 6] = ["js", "mjs", "cjs", "ts", "mts", "cts"];

/// Files that are clearly for a browser are not for Node.
fn for_browser(p: &Project, file: &Path) -> bool {
    let Some(name) = file.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    let dir = file.parent().unwrap_or(&p.root);
    [dir, &p.root]
        .iter()
        .any(|d| std::fs::read_to_string(d.join("index.html")).is_ok_and(|h| h.contains(name)))
}

fn node_launch(c: &RunConfig, p: &Project, env: &Env, extra: &[&str]) -> Result<Launch, String> {
    if c.target.trim().is_empty() {
        return Err("Say which file to run.".into());
    }
    let file = p.root.join(c.target.trim());
    if !file.is_file() {
        return Err(format!("{} does not exist.", c.target));
    }
    let node = servers::node(env).ok_or(NO_NODE)?;
    let mut l = Launch::new(node, extra);
    l.args.push(c.target.trim().into());
    l.args.extend(words(&c.args));
    if !c.dir.is_empty() {
        // The file is named from the project, not from the folder it runs in.
        l.args[extra.len()] = file.to_string_lossy().into_owned();
    }
    Ok(l)
}

impl RunType for Node {
    fn id(&self) -> &'static str {
        "node"
    }
    fn name(&self) -> &'static str {
        "Node.js file"
    }
    fn icon(&self) -> &'static str {
        "nodejs"
    }
    fn target_label(&self) -> &'static str {
        "File, from the project folder"
    }
    fn debugs(&self) -> bool {
        true
    }

    fn detect(&self, p: &Project) -> Vec<RunConfig> {
        let main = manifest(p)
            .and_then(|m| m["main"].as_str().map(str::to_string))
            .filter(|m| p.has(m));
        let found = main.or_else(|| {
            ["server.js", "server.ts", "src/server.ts", "src/server.js"]
                .iter()
                .find(|f| p.has(f))
                .map(|f| (*f).into())
        });
        found.map(|target| config(&target)).into_iter().collect()
    }

    fn for_file(&self, p: &Project, file: &Path) -> Option<RunConfig> {
        let ext = file.extension()?.to_str()?;
        let name = file.file_name()?.to_str()?;
        let ok = SCRIPTS.contains(&ext) && !name.ends_with(".d.ts") && !for_browser(p, file);
        ok.then(|| config(&p.relative(file).to_string_lossy()))
    }

    fn launch(&self, c: &RunConfig, p: &Project, env: &Env) -> Result<Launch, String> {
        node_launch(c, p, env, &[])
    }

    fn debug(&self, c: &RunConfig, p: &Project, env: &Env) -> Option<Result<DebugLaunch, String>> {
        Some(
            node_launch(c, p, env, &["--inspect-brk=127.0.0.1:0"]).map(|launch| DebugLaunch {
                launch,
                debugger: Arc::new(Inspector),
            }),
        )
    }
}

fn config(target: &str) -> RunConfig {
    let name = Path::new(target)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    RunConfig {
        name,
        kind: "node".into(),
        target: target.into(),
        ..RunConfig::default()
    }
}

/// A page in the browser, from a small server of the IDE.
struct Page;

impl RunType for Page {
    fn id(&self) -> &'static str {
        "page"
    }
    fn name(&self) -> &'static str {
        "Web page"
    }
    fn icon(&self) -> &'static str {
        "html"
    }
    fn target_label(&self) -> &'static str {
        "Page, from the project folder"
    }

    fn detect(&self, p: &Project) -> Vec<RunConfig> {
        // With a dev server the bare file would not work.
        let served = manifest(p).is_some_and(|m| !m["scripts"]["dev"].is_null());
        if served || !p.has("index.html") {
            return Vec::new();
        }
        vec![page("index.html")]
    }

    fn for_file(&self, p: &Project, file: &Path) -> Option<RunConfig> {
        let ext = file.extension()?.to_str()?;
        matches!(ext, "html" | "htm").then(|| page(&p.relative(file).to_string_lossy()))
    }

    fn launch(&self, c: &RunConfig, p: &Project, _: &Env) -> Result<Launch, String> {
        let target = c.target.trim();
        if !p.root.join(target).is_file() {
            return Err(format!("{target} does not exist."));
        }
        let own: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?;
        let root = p.root.join(&c.dir);
        Ok(Launch::new(own, &[live::SERVE, &root.to_string_lossy(), target]))
    }
}

fn page(target: &str) -> RunConfig {
    RunConfig {
        name: target.into(),
        kind: "page".into(),
        target: target.into(),
        ..RunConfig::default()
    }
}

#[cfg(test)]
mod tests {
    use daedalus_ui::platform::project::test_dir;

    use super::*;

    fn project(files: &[(&str, &str)]) -> Project {
        let d = test_dir("web-runs");
        for (n, t) in files {
            let f = d.join(n);
            std::fs::create_dir_all(f.parent().expect("has one")).expect("makes the folder");
            std::fs::write(f, t).expect("writes");
        }
        Project::open(&d).expect("opens")
    }

    #[test]
    fn what_can_run_is_found() {
        let p = project(&[
            (
                "package.json",
                r#"{"main":"app.js","scripts":{"build":"x","dev":"y","zip":"z"}}"#,
            ),
            ("app.js", ""),
            ("index.html", "<script src=\"web.js\"></script>"),
            ("web.js", ""),
        ]);
        let names: Vec<_> = all().iter().flat_map(|t| t.detect(&p)).map(|c| c.name).collect();
        assert_eq!(names, ["dev", "build", "zip", "app.js"]);
        assert!(
            Node.for_file(&p, &p.root.join("web.js")).is_none(),
            "is for the browser"
        );
        assert!(Node.for_file(&p, &p.root.join("app.js")).is_some());
        assert_eq!(
            Page.for_file(&p, &p.root.join("index.html")).map(|c| c.target),
            Some("index.html".into())
        );
    }

    #[test]
    fn arguments_keep_their_quotes_together() {
        assert_eq!(words("--a 'b c' d\"e\" \"\""), ["--a", "b c", "de", ""]);
    }

    #[test]
    fn missing_packages_are_said_before_the_run() {
        let p = project(&[(
            "package.json",
            r#"{"scripts":{"dev":"vite"},"devDependencies":{"vite":"1"}}"#,
        )]);
        let c = Script.detect(&p).remove(0);
        let e = Script.launch(&c, &p, &Env::new("web-test")).expect_err("not installed");
        assert!(e.contains("not installed"), "{e}");
    }
}
