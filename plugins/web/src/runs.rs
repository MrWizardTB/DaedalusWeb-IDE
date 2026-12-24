//! What can be run in a web project.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::{
    DebugLaunch, FieldKind, Launch, RunConfig, RunField, RunType, TestMark, TestPick, TestReport,
};
use daedalus_ui::platform::project::Project;
use serde_json::Value;

use crate::inspector::Inspector;
use crate::{live, servers, testing};

pub fn all() -> [Arc<dyn RunType>; 5] {
    // Tests before files: a test file is run as a test.
    [
        Arc::new(Script),
        Arc::new(Tests),
        Arc::new(Deno),
        Arc::new(Node),
        Arc::new(Page),
    ]
}

pub(crate) const NO_NODE: &str = "Node.js was not found. Install it from nodejs.org, then start the IDE again.";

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
    named_manager_launch(manager(p), env, args)
}

const MANAGERS: [&str; 4] = ["npm", "pnpm", "yarn", "bun"];

/// The package manager a configuration chose, else the project's.
fn chosen_manager<'a>(c: &'a RunConfig, p: &Project) -> &'a str {
    match c.option("manager").trim() {
        "" => manager(p),
        m => m,
    }
}

fn named_manager_launch(name: &str, env: &Env, args: &[&str]) -> Result<Launch, String> {
    let program = env.find(name).ok_or_else(|| {
        if name == "npm" {
            NO_NODE.to_string()
        } else {
            format!("{name} is not installed.")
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
    fn targets(&self, p: &Project) -> Vec<String> {
        manifest(p)
            .and_then(|m| m["scripts"].as_object().map(|s| s.keys().cloned().collect()))
            .unwrap_or_default()
    }
    fn fields(&self, p: &Project) -> Vec<RunField> {
        vec![
            RunField {
                key: "manager",
                label: "Package manager",
                hint: format!("{}, as the project's lock file says", manager(p)),
                kind: FieldKind::Choice(MANAGERS.iter().map(|m| (*m).to_string()).collect()),
            },
            RunField {
                key: "node_options",
                label: "Node options",
                hint: "--max-old-space-size=4096".into(),
                kind: FieldKind::Text,
            },
        ]
    }
    fn debugs(&self) -> bool {
        true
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
        script_launch(c, p, env, script, None)
    }

    /// The script's own Node.js programs are debugged: the package manager passes the
    /// option to them, not to itself. The debugger takes the first that starts.
    fn debug(&self, c: &RunConfig, p: &Project, env: &Env) -> Option<Result<DebugLaunch, String>> {
        let script = c.target.trim().to_string();
        let launch = match chosen_manager(c, p) {
            "npm" | "pnpm" => self
                .launch(c, p, env)
                .and_then(|_| script_launch(c, p, env, &script, Some("--inspect=127.0.0.1:0"))),
            m => Err(format!(
                "Debugging a script works with npm and pnpm; this one runs with {m}."
            )),
        };
        Some(launch.map(|launch| DebugLaunch {
            launch,
            debugger: Arc::new(Inspector),
        }))
    }
}

/// `npm run script`, with the configuration's package manager, Node options and
/// arguments; `inspect` is added to the Node options of the script's programs.
fn script_launch(c: &RunConfig, p: &Project, env: &Env, script: &str, inspect: Option<&str>) -> Result<Launch, String> {
    let name = chosen_manager(c, p).to_string();
    let mut options = c.option("node_options").trim().to_string();
    if let Some(i) = inspect {
        options = format!("{options} {i}").trim().to_string();
    }
    let mut args: Vec<String> = vec!["run".into(), script.into()];
    if inspect.is_some() {
        // Only for the script: given to npm itself, NODE_OPTIONS would debug npm.
        args.insert(
            0,
            match name.as_str() {
                "pnpm" => format!("--config.node-options={options}"),
                _ => format!("--node-options={options}"),
            },
        );
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut l = named_manager_launch(&name, env, &refs)?;
    if inspect.is_none() && !options.is_empty() {
        l.env.push(("NODE_OPTIONS".into(), options));
    }
    let extra = words(&c.args);
    if !extra.is_empty() {
        if name == "npm" {
            l.args.push("--".into());
        }
        l.args.extend(extra);
    }
    Ok(l)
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
    let node = match c.option("node").trim() {
        "" => servers::node(env).ok_or(NO_NODE)?,
        own => {
            let path = p.root.join(own);
            if !path.is_file() {
                return Err(format!("The Node interpreter {own} does not exist."));
            }
            path
        }
    };
    let mut l = Launch::new(node, extra);
    let options = words(c.option("node_options"));
    l.args.extend(options.iter().cloned());
    let extra_len = extra.len() + options.len();
    l.args.push(c.target.trim().into());
    l.args.extend(words(&c.args));
    if !c.dir.is_empty() {
        // The file is named from the project, not from the folder it runs in.
        l.args[extra_len] = file.to_string_lossy().into_owned();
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
        "JavaScript file, from the project folder"
    }
    fn target_is_file(&self) -> bool {
        true
    }
    fn fields(&self, _p: &Project) -> Vec<RunField> {
        vec![
            RunField {
                key: "node",
                label: "Node interpreter",
                hint: "The node of the PATH, else the IDE's own".into(),
                kind: FieldKind::File,
            },
            RunField {
                key: "node_options",
                label: "Node options",
                hint: "--watch --env-file=.env".into(),
                kind: FieldKind::Text,
            },
        ]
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

/// One file of tests, with the test tool of the project.
struct Tests;

/// Vitest, Jest and Playwright if the project has them, else Node's own.
fn test_tool(p: &Project, file: &str) -> &'static str {
    let has = |n: &str| servers::uses(p, &[n]);
    if has("@playwright/test") && (file.contains("e2e") || !(has("vitest") || has("jest"))) {
        "playwright"
    } else if has("vitest") {
        "vitest"
    } else if has("jest") {
        "jest"
    } else {
        "node"
    }
}

impl RunType for Tests {
    fn id(&self) -> &'static str {
        "test"
    }
    fn name(&self) -> &'static str {
        "Tests of a file"
    }
    fn icon(&self) -> &'static str {
        "nodejs"
    }
    fn target_label(&self) -> &'static str {
        "Test file, from the project folder"
    }
    fn debugs(&self) -> bool {
        true
    }

    fn for_file(&self, p: &Project, file: &Path) -> Option<RunConfig> {
        let name = file.file_name()?.to_str()?;
        let ext = file.extension()?.to_str()?;
        let test = name.contains(".test.") || name.contains(".spec.");
        let known = SCRIPTS.contains(&ext) || matches!(ext, "jsx" | "tsx");
        (test && known && !servers::is_deno(p)).then(|| RunConfig {
            name: name.into(),
            kind: "test".into(),
            target: p.relative(file).to_string_lossy().into_owned(),
            ..RunConfig::default()
        })
    }

    fn launch(&self, c: &RunConfig, p: &Project, env: &Env) -> Result<Launch, String> {
        let file = c.target.trim();
        let args: &[&str] = match test_tool(p, file) {
            "vitest" => &["vitest", "run"],
            "jest" => &["jest"],
            "playwright" => &["playwright", "test"],
            _ => return node_launch(c, p, env, &["--test"]),
        };
        if !p.has("node_modules") {
            return Err("The packages are not installed yet. Open Packages at the right and choose Install.".into());
        }
        let tool = test_tool(p, file);
        let mut l = match manager(p) {
            // npm would take the options for itself.
            "npm" => manager_launch(p, env, &["exec", "--no", "--"])?,
            "bun" => manager_launch(p, env, &["x"])?,
            _ => manager_launch(p, env, &["exec"])?,
        };
        l.args.extend(args.iter().map(|a| (*a).to_string()));
        // The results as well as the usual output, into a file read when it ends; the
        // results of a run before are gone first, so they are never shown again.
        let report = testing::report_file(env, c);
        if let Some(dir) = report.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::remove_file(&report).ok();
        let (options, vars) = testing::report_options(tool, &report);
        l.args.extend(options);
        l.env.extend(vars);
        if !file.is_empty() {
            l.args.push(file.into());
        }
        l.args.extend(words(&c.args));
        Ok(l)
    }

    fn tests(&self, c: &RunConfig, p: &Project) -> bool {
        test_tool(p, &c.target) != "node"
    }

    fn report(&self, c: &RunConfig, p: &Project, env: &Env) -> Option<Result<TestReport, String>> {
        let tool = test_tool(p, &c.target);
        (tool != "node")
            .then(|| testing::read(tool, &testing::report_file(env, c), &p.root))
            .flatten()
    }

    fn tests_in(&self, p: &Project, file: &Path, text: &str) -> Vec<TestMark> {
        let rel = p.relative(file).to_string_lossy().into_owned();
        if self.for_file(p, file).is_none() || test_tool(p, &rel) == "node" {
            return Vec::new();
        }
        testing::marks(text)
    }

    fn only(&self, c: &RunConfig, p: &Project, tests: &[TestPick]) -> Option<RunConfig> {
        let first = tests.first()?;
        let rel = p.relative(&first.file).to_string_lossy().into_owned();
        let tool = test_tool(p, &rel);
        (tool != "node")
            .then(|| testing::only(c, &p.root, tool, tests))
            .flatten()
    }

    fn debug(&self, c: &RunConfig, p: &Project, env: &Env) -> Option<Result<DebugLaunch, String>> {
        if test_tool(p, &c.target) != "node" {
            let why = "Only tests of Node.js itself can be debugged from here. Run them without the debugger.";
            return Some(Err(why.into()));
        }
        // In the same process, or the debugger would not see the test.
        let extra = ["--inspect-brk=127.0.0.1:0"];
        Some(node_launch(c, p, env, &extra).map(|launch| DebugLaunch {
            launch,
            debugger: Arc::new(Inspector),
        }))
    }
}

/// Tasks and files of a Deno project, with the user's Deno.
struct Deno;

fn deno(env: &Env, args: &[&str]) -> Result<Launch, String> {
    let program = env
        .find("deno")
        .ok_or("Deno was not found. Install it from deno.com, then start the IDE again.")?;
    Ok(Launch::new(program, args))
}

impl RunType for Deno {
    fn id(&self) -> &'static str {
        "deno"
    }
    fn name(&self) -> &'static str {
        "Deno task or file"
    }
    fn icon(&self) -> &'static str {
        "deno"
    }
    fn target_label(&self) -> &'static str {
        "Task of deno.json, or a file"
    }

    fn detect(&self, p: &Project) -> Vec<RunConfig> {
        let text = p.read("deno.json").or_else(|| p.read("deno.jsonc")).unwrap_or_default();
        let v: Value = serde_json::from_str(&text).unwrap_or_default();
        let tasks = v["tasks"].as_object().into_iter().flatten();
        tasks
            .map(|(n, _)| RunConfig {
                name: n.clone(),
                kind: "deno".into(),
                target: n.clone(),
                ..RunConfig::default()
            })
            .collect()
    }

    fn for_file(&self, p: &Project, file: &Path) -> Option<RunConfig> {
        let ext = file.extension()?.to_str()?;
        let known = SCRIPTS.contains(&ext) || matches!(ext, "jsx" | "tsx");
        (servers::is_deno(p) && known).then(|| RunConfig {
            kind: "deno".into(),
            ..config(&p.relative(file).to_string_lossy())
        })
    }

    fn launch(&self, c: &RunConfig, p: &Project, env: &Env) -> Result<Launch, String> {
        let target = c.target.trim();
        // Deno asks in the Run window before a file may reach anything.
        let how = if !p.root.join(target).is_file() {
            "task"
        } else if target.contains("_test.") || target.contains(".test.") {
            "test"
        } else {
            "run"
        };
        let mut l = deno(env, &[how, target])?;
        l.args.extend(words(&c.args));
        Ok(l)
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
    fn tests_run_with_the_tool_of_the_project() {
        let p = project(&[
            ("package.json", r#"{"devDependencies":{"vitest":"3"}}"#),
            ("a.test.ts", ""),
            ("node_modules/x", ""),
        ]);
        let run = |p: &Project| all().iter().find_map(|t| t.for_file(p, &p.root.join("a.test.ts")));
        let c = run(&p).expect("is a test");
        assert_eq!((c.kind.as_str(), test_tool(&p, &c.target)), ("test", "vitest"));
        let p = project(&[("a.test.ts", ""), ("deno.json", r#"{"tasks":{"dev":"x"}}"#)]);
        assert_eq!(run(&p).map(|c| c.kind), Some("deno".into()));
        assert_eq!(Deno.detect(&p)[0].name, "dev");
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
