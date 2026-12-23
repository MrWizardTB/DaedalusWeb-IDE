//! Tests of Vitest, Jest and Playwright in the Tests window: each run writes its
//! results as JSON into a file of the IDE's cache beside its usual output, and the
//! file is read when the run ends. Marks beside `it`, `test` and `describe` run one
//! test or one group.

use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::{Outcome, RunConfig, TestCase, TestMark, TestPick, TestReport};
use serde_json::Value;

/// Where a run of `config` writes its results: in the cache, one file for each
/// configuration of this IDE process, so two windows never read each other's.
pub fn report_file(env: &Env, config: &RunConfig) -> PathBuf {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&config.name, &config.target, &config.args).hash(&mut h);
    env.cache
        .join("tests")
        .join(format!("{}-{:016x}.json", std::process::id(), h.finish()))
}

/// The options that make `tool` write its results into `file` as well as its
/// usual output, and the variables it reads them from.
pub fn report_options(tool: &str, file: &Path) -> (Vec<String>, Vec<(String, String)>) {
    let f = file.to_string_lossy();
    match tool {
        "vitest" => (
            vec![
                "--reporter=default".into(),
                "--reporter=json".into(),
                format!("--outputFile.json={f}"),
                "--includeTaskLocation".into(),
            ],
            Vec::new(),
        ),
        "jest" => (
            vec![
                "--json".into(),
                format!("--outputFile={f}"),
                "--testLocationInResults".into(),
            ],
            Vec::new(),
        ),
        "playwright" => (
            vec!["--reporter=list,json".into()],
            vec![("PLAYWRIGHT_JSON_OUTPUT_NAME".into(), f.into_owned())],
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// The results in `file`, written by `tool`, with paths under `root`.
pub fn read(tool: &str, file: &Path, root: &Path) -> Option<Result<TestReport, String>> {
    let text = std::fs::read_to_string(file).ok()?;
    let v: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return Some(Err("The test results could not be read.".into())),
    };
    Some(Ok(if tool == "playwright" {
        playwright(&v, root)
    } else {
        jest(&v, root)
    }))
}

/// Jest's results; Vitest writes the same.
fn jest(v: &Value, root: &Path) -> TestReport {
    let mut report = TestReport::default();
    for file in v["testResults"].as_array().into_iter().flatten() {
        let path = PathBuf::from(file["name"].as_str().unwrap_or_default());
        let cases = file["assertionResults"].as_array().map_or(&[][..], |a| a.as_slice());
        let message = tidy(&plain(file["message"].as_str().unwrap_or_default()), root);
        // A file that did not load has no tests, and says why.
        if cases.is_empty() && file["status"] == "failed" && !message.trim().is_empty() {
            report.errors.push((Some(path.clone()), message));
            continue;
        }
        for c in cases {
            let message = plain(
                &c["failureMessages"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("\n\n"),
            );
            let outcome = match c["status"].as_str() {
                Some("passed") => Outcome::Passed,
                Some("failed") => Outcome::Failed,
                _ => Outcome::Skipped,
            };
            report.cases.push(TestCase {
                failed_at: (outcome == Outcome::Failed)
                    .then(|| failed_at_in(&message, root))
                    .flatten(),
                message: tidy(&message, root),
                file: path.clone(),
                groups: strings(&c["ancestorTitles"]),
                name: c["title"].as_str().unwrap_or_default().to_string(),
                project: String::new(),
                line: from_one(&c["location"]["line"]),
                outcome,
                millis: c["duration"].as_f64(),
            });
        }
    }
    report
}

/// Playwright's results: groups in groups, each with its specs.
fn playwright(v: &Value, root: &Path) -> TestReport {
    let dir = v["config"]["rootDir"]
        .as_str()
        .map_or(root.to_path_buf(), PathBuf::from);
    let mut report = TestReport::default();
    for e in v["errors"].as_array().into_iter().flatten() {
        let text = plain(e["message"].as_str().unwrap_or_default());
        let file = e["location"]["file"].as_str().map(PathBuf::from);
        report.errors.push((file, text));
    }
    fn walk(s: &Value, groups: &[String], dir: &Path, root: &Path, report: &mut TestReport) {
        for spec in s["specs"].as_array().into_iter().flatten() {
            let file = dir.join(spec["file"].as_str().unwrap_or_default());
            for t in spec["tests"].as_array().into_iter().flatten() {
                let last = t["results"]
                    .as_array()
                    .and_then(|r| r.last())
                    .cloned()
                    .unwrap_or_default();
                let outcome = match (t["status"].as_str(), last["status"].as_str()) {
                    (Some("skipped"), _) | (_, Some("skipped")) => Outcome::Skipped,
                    (Some("expected" | "flaky"), _) => Outcome::Passed,
                    _ => Outcome::Failed,
                };
                let message = plain(last["error"]["message"].as_str().unwrap_or_default());
                let at = &last["error"]["location"];
                let failed_at = at["file"]
                    .as_str()
                    .zip(from_one(&at["line"]))
                    .map(|(f, l)| (PathBuf::from(f), l))
                    .filter(|(f, _)| f.starts_with(root));
                report.cases.push(TestCase {
                    file: file.clone(),
                    groups: groups.to_vec(),
                    name: spec["title"].as_str().unwrap_or_default().to_string(),
                    project: t["projectName"].as_str().unwrap_or_default().to_string(),
                    line: from_one(&spec["line"]),
                    outcome,
                    millis: last["duration"].as_f64(),
                    failed_at: if outcome == Outcome::Failed {
                        failed_at.or_else(|| failed_at_in(&message, root))
                    } else {
                        None
                    },
                    message: tidy(&message, root),
                });
            }
        }
        for inner in s["suites"].as_array().into_iter().flatten() {
            let mut g = groups.to_vec();
            // The outer suite of a file is the file itself, not a group.
            if inner["specs"].is_array() && !inner["title"].as_str().unwrap_or_default().is_empty() {
                g.push(inner["title"].as_str().unwrap_or_default().to_string());
            }
            walk(inner, &g, dir, root, report);
        }
    }
    for file in v["suites"].as_array().into_iter().flatten() {
        walk(file, &[], &dir, root, &mut report);
    }
    report
}

/// The first place in the project, outside its packages, that a stack names.
fn failed_at_in(message: &str, root: &Path) -> Option<(PathBuf, usize)> {
    let root = root.to_string_lossy();
    let mut rest = message;
    while let Some(i) = rest.find(root.as_ref()) {
        let from = &rest[i..];
        // path:line:column, up to a blank or a closing bracket.
        let end = from.find([' ', ')', '\n', '\'', '"']).unwrap_or(from.len());
        let place = &from[..end];
        rest = &from[end..];
        let mut parts = place.rsplitn(3, ':');
        let (Some(_col), Some(line), Some(file)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        if file.contains("/node_modules/") {
            continue;
        }
        if let Ok(l) = line.parse::<usize>() {
            return Some((PathBuf::from(file.trim_start_matches("file://")), l.saturating_sub(1)));
        }
    }
    None
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(str::to_string))
        .collect()
}

fn from_one(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|l| (l as usize).checked_sub(1))
}

/// A message to read: paths in the project from its folder, and the lines of a stack
/// that are in the packages or in Node.js itself left out.
fn tidy(message: &str, root: &Path) -> String {
    let root = format!("{}/", root.to_string_lossy());
    message
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            !(t.starts_with("at ") && (t.contains("/node_modules/") || t.contains("node:internal")))
        })
        .map(|l| l.replace(&format!("file://{root}"), "").replace(&root, ""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Without the colours of a terminal.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The tests and groups a file holds: `it`, `test` and `describe` calls (with
/// `.only`, `.skip`, `.each` and Playwright's `test.describe`), each in the groups
/// written around it. Groups are told by how far they are indented. A test or group
/// whose name is filled in at run time, or is in such a group, runs as the nearest
/// group with a plain name, or as the whole file.
pub fn marks(text: &str) -> Vec<TestMark> {
    let mut out = Vec::new();
    // (indent, name, filled) of the groups open above.
    let mut open: Vec<(usize, String, bool)> = Vec::new();
    for (line, l) in text.lines().enumerate() {
        let indent = l.len() - l.trim_start().len();
        let t = l.trim_start();
        let Some((group, name, filled)) = call(t) else { continue };
        while open.last().is_some_and(|(i, _, _)| *i >= indent) {
            open.pop();
        }
        // The groups above it up to the first one filled in at run time.
        let plain = open.iter().take_while(|(_, _, f)| !f).count();
        let inside_filled = plain < open.len();
        let mut groups: Vec<String> = open[..plain].iter().map(|(_, n, _)| n.clone()).collect();
        if group {
            open.push((indent, name.clone(), filled));
        }
        let mark = if filled || inside_filled {
            let name = groups.pop().unwrap_or_default();
            TestMark {
                line,
                groups,
                name,
                group: true,
                filled: true,
            }
        } else {
            TestMark {
                line,
                groups,
                name,
                group,
                filled: false,
            }
        };
        out.push(mark);
    }
    out
}

/// A test call at the start of `t`: whether it is a group, its name, and whether the
/// name is filled in at run time (`each`, a template, or not written as a string).
fn call(t: &str) -> Option<(bool, String, bool)> {
    let head: String = t
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_')
        .collect();
    let mut parts = head.split('.');
    let first = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let group = match first {
        "describe" | "suite" => true,
        "it" | "test" => rest.first() == Some(&"describe"),
        _ => return None,
    };
    // A group whose name cannot be read here still holds the tests below it: they
    // run as the nearest group that has a plain name.
    let unread = || if group { Some((true, String::new(), true)) } else { None };
    // Playwright's settings for the groups of a file: not a group.
    if rest.contains(&"configure") {
        return None;
    }
    let plain = [
        "only",
        "skip",
        "todo",
        "concurrent",
        "describe",
        "serial",
        "parallel",
        "fixme",
        "sequential",
        "shuffle",
        "fails",
    ];
    // These take their own arguments first; the name is in the call after them.
    let curried = ["each", "skipIf", "runIf", "for"];
    if rest.iter().any(|p| !plain.contains(p) && !curried.contains(p)) {
        return unread();
    }
    let mut after = t[head.len()..].trim_start();
    let each = rest.iter().any(|p| curried.contains(p));
    if each {
        match after.find(")(") {
            Some(at) => after = &after[at + 1..],
            // The table goes on over the next lines: a test of a name filled in.
            None => return Some((group, String::new(), true)),
        }
    }
    let Some(after) = after.strip_prefix('(').map(str::trim_start) else {
        // `describe.each`table`` and the like.
        return if each {
            Some((group, String::new(), true))
        } else {
            unread()
        };
    };
    let Some(q) = after.chars().next().filter(|c| matches!(c, '"' | '\'' | '`')) else {
        // A name in a variable or worked out: still a test, of no name to ask for.
        return Some((group, String::new(), true));
    };
    let mut name = String::new();
    let mut chars = after[1..].chars();
    loop {
        match chars.next() {
            Some('\\') => name.extend(chars.next()),
            Some(c) if c == q => break,
            Some(c) => name.push(c),
            // The name goes on over the next line.
            None => return Some((group, String::new(), true)),
        }
    }
    let filled = rest.contains(&"each") || rest.contains(&"for") || (q == '`' && name.contains("${"));
    Some((group, name, filled))
}

/// A configuration that runs only `picks` of `config`'s tool.
pub fn only(config: &RunConfig, root: &Path, tool: &str, picks: &[TestPick]) -> Option<RunConfig> {
    let first = picks.first()?;
    let rel = |f: &Path| f.strip_prefix(root).unwrap_or(f).to_string_lossy().into_owned();
    let mut files: Vec<String> = picks.iter().map(|p| rel(&p.file)).collect();
    files.dedup();
    let name = if picks.len() == 1 {
        let mut n = first.groups.clone();
        n.push(first.name.clone());
        n.join(" › ")
    } else {
        format!("{} failed tests", picks.len())
    };
    // The first file (or file:line) is the target, so the tool is still told by it.
    let (mut items, pattern) = if tool == "playwright" {
        // file:line runs the test or group written there.
        let items = picks
            .iter()
            .map(|p| match p.line {
                Some(l) => format!("{}:{}", rel(&p.file), l + 1),
                None => rel(&p.file),
            })
            .collect::<Vec<_>>();
        (items, None)
    } else {
        let alts: Vec<String> = picks.iter().filter_map(pattern).collect();
        (
            files,
            (!alts.is_empty()).then(|| format!("-t \"^({})\"", alts.join("|"))),
        )
    };
    items.dedup();
    let target = items.remove(0);
    let args = items.into_iter().chain(pattern).collect::<Vec<_>>().join(" ");
    Some(RunConfig {
        name,
        kind: config.kind.clone(),
        target,
        args,
        ..RunConfig::default()
    })
}

/// The full name of a test as a pattern of Vitest's and Jest's `-t`: its groups
/// and name joined as the tool joins them; a group ends with that join (anything in
/// it), a test with the end. No name at all: the whole file.
fn pattern(p: &TestPick) -> Option<String> {
    let mut words = p.groups.clone();
    words.push(p.name.clone());
    words.retain(|w| !w.is_empty());
    if words.is_empty() {
        return None;
    }
    // Jest and Vitest 3 join the names with a blank, Vitest 5 with " > ".
    const JOIN: &str = "( | > )";
    let full = words.iter().map(|w| escape(w)).collect::<Vec<_>>().join(JOIN);
    Some(if p.group {
        format!("{full}{JOIN}")
    } else {
        format!("{full}$")
    })
}

/// `s` as a regular expression that matches it alone. Quote marks become "any
/// letter", as the options are read with quotes and have no escapes of their own.
fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' | '\'' => out.push('.'),
            '\\' | '^' | '$' | '.' | '|' | '?' | '*' | '+' | '(' | ')' | '[' | ']' | '{' | '}' => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_fixture(tool: &str, name: &str) -> TestReport {
        let dir = std::env::temp_dir().join(format!("daedalus-testing-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("r.json");
        let text = match name {
            "vitest" => include_str!("testdata/vitest.json"),
            "jest" => include_str!("testdata/jest.json"),
            "projects" => include_str!("testdata/playwright-projects.json"),
            _ => include_str!("testdata/playwright.json"),
        };
        std::fs::write(&f, text).unwrap();
        let r = read(tool, &f, Path::new("/project")).unwrap().unwrap();
        std::fs::remove_dir_all(&dir).ok();
        r
    }

    #[test]
    fn vitest_and_jest_results_are_read_alike() {
        for (tool, name) in [("vitest", "vitest"), ("jest", "jest")] {
            let r = read_fixture(tool, name);
            assert_eq!(r.cases.len(), 6, "{name}");
            let failed: Vec<_> = r.cases.iter().filter(|c| c.outcome == Outcome::Failed).collect();
            assert_eq!(failed.len(), 1);
            let f = failed[0];
            assert_eq!(f.groups, vec!["math", "adding"]);
            assert_eq!(f.name, "fails on purpose");
            assert_eq!(f.line, Some(7));
            assert_eq!(f.failed_at, Some((PathBuf::from("/project/math.test.js"), 8)));
            assert!(
                f.message.contains("at math.test.js:9:21") || f.message.contains("(math.test.js:9:21)"),
                "{}",
                f.message
            );
            assert!(!f.message.contains("node_modules"), "{}", f.message);
            assert!(
                r.cases
                    .iter()
                    .any(|c| c.name == "is skipped" && c.outcome == Outcome::Skipped)
            );
            assert_eq!(r.errors.len(), 1, "{name}: the file that does not load");
            assert!(r.errors[0].0.as_ref().unwrap().ends_with("broken.test.js"));
        }
    }

    #[test]
    fn playwright_results_are_read() {
        let r = read_fixture("playwright", "playwright");
        assert_eq!(r.cases.len(), 3);
        let f = r.cases.iter().find(|c| c.outcome == Outcome::Failed).unwrap();
        assert_eq!(f.groups, vec!["math"]);
        assert_eq!(f.file, PathBuf::from("/project/math.spec.js"));
        assert_eq!(f.line, Some(6));
        assert_eq!(f.failed_at, Some((PathBuf::from("/project/math.spec.js"), 7)));
        assert!(!f.message.contains('\x1b'));
        assert!(r.cases.iter().any(|c| c.outcome == Outcome::Skipped));
    }

    #[test]
    fn each_browser_of_playwright_is_its_own_case() {
        let r = read_fixture("playwright", "projects");
        let mut failed: Vec<_> = r
            .cases
            .iter()
            .filter(|c| c.outcome == Outcome::Failed)
            .map(|c| c.project.as_str())
            .collect();
        failed.sort_unstable();
        assert_eq!(failed, vec!["chromium", "firefox", "webkit"]);
        assert_eq!(r.cases.len(), 9);
    }

    #[test]
    fn tests_are_found_in_their_groups() {
        let text = include_str!("testdata/math.test.js");
        let m = marks(text);
        let names: Vec<_> = m
            .iter()
            .map(|m| (m.line, m.groups.join("/"), m.name.as_str(), m.group))
            .collect();
        assert_eq!(
            names,
            vec![
                (2, String::new(), "math", true),
                (3, "math".into(), "adding", true),
                (4, "math/adding".into(), "adds two numbers", false),
                (7, "math/adding".into(), "fails on purpose", false),
                (11, "math".into(), "is skipped", false),
                (12, String::new(), "math", true),
                (15, "math".into(), "has 'quotes' \"too\" (and $money)", false),
            ]
        );
        assert!(
            marks("test.describe(\"page\", () => {")
                .first()
                .is_some_and(|m| m.group)
        );
        assert!(marks("items.each(x)").is_empty());
        // Inside a group filled in at run time, or named by a variable: the nearest
        // plain group runs, or the whole file.
        let inner = marks(
            "describe(\"outer\", () => {\n  describe.each([1])(\"with %i\", () => {\n    it(\"works\", () => {});\n  });\n  describe(Cart.name, () => {\n    it(\"adds\", () => {});\n  });\n});\nit(title, () => {});",
        );
        let got: Vec<_> = inner
            .iter()
            .map(|m| (m.line, m.groups.join("/"), m.name.as_str(), m.group, m.filled))
            .collect();
        assert_eq!(
            got,
            vec![
                (0, String::new(), "outer", true, false),
                (1, String::new(), "outer", true, true),
                (2, String::new(), "outer", true, true),
                (4, String::new(), "outer", true, true),
                (5, String::new(), "outer", true, true),
                (8, String::new(), "", true, true),
            ]
        );
        // A table over several lines and a template table: their tests run as the group
        // around them. A group run only if has a name of its own.
        let odd = marks(
            "describe(\"outer\", () => {\n  describe.each([\n    [1, 2],\n  ])(\"with %i\", (n) => {\n    it(\"works\", () => {});\n  });\n  describe.each`\n    a\n    ${1}\n  `(\"t $a\", () => {\n    it(\"too\", () => {});\n  });\n  describe.skipIf(ci)(\"local\", () => {\n    it(\"also\", () => {});\n  });\n  it.each([\n    1,\n  ])(\"many %i\", () => {});\n  test.describe.configure({ mode: \"serial\" });\n  test.beforeEach(() => {});\n});",
        );
        let got: Vec<_> = odd
            .iter()
            .map(|m| (m.line, m.name.as_str(), m.group, m.filled))
            .collect();
        assert_eq!(
            got,
            vec![
                (0, "outer", true, false),
                (1, "outer", true, true),
                (4, "outer", true, true),
                (6, "outer", true, true),
                (10, "outer", true, true),
                (12, "local", true, false),
                (13, "also", false, false),
                (15, "outer", true, true),
            ]
        );
    }

    #[test]
    fn one_test_is_asked_for_by_its_whole_name() {
        let c = RunConfig {
            kind: "test".into(),
            ..RunConfig::default()
        };
        let pick = |groups: &[&str], name: &str, group| TestPick {
            file: "/p/src/a.test.ts".into(),
            groups: groups.iter().map(|s| s.to_string()).collect(),
            name: name.into(),
            line: Some(4),
            group,
        };
        let one = only(
            &c,
            Path::new("/p"),
            "vitest",
            &[pick(&["math"], "adds (two) $1", false)],
        )
        .unwrap();
        assert_eq!(one.target, "src/a.test.ts");
        assert_eq!(one.args, "-t \"^(math( | > )adds \\(two\\) \\$1$)\"");
        assert_eq!(one.name, "math › adds (two) $1");
        let quotes = only(&c, Path::new("/p"), "jest", &[pick(&[], "it's \"x\"", false)]).unwrap();
        assert_eq!(quotes.args, "-t \"^(it.s .x.$)\"");
        let group = only(&c, Path::new("/p"), "vitest", &[pick(&[], "math", true)]).unwrap();
        assert!(group.args.ends_with("-t \"^(math( | > ))\""));
        // No name: the file alone.
        let file = only(&c, Path::new("/p"), "vitest", &[pick(&[], "", true)]).unwrap();
        assert_eq!((file.target.as_str(), file.args.as_str()), ("src/a.test.ts", ""));
        let pw = only(&c, Path::new("/p"), "playwright", &[pick(&["m"], "x", false)]).unwrap();
        assert_eq!((pw.target.as_str(), pw.args.as_str()), ("src/a.test.ts:5", ""));
    }
}
