//! The language servers of the web. They come with the IDE; without them the
//! ones on the PATH are used.

use std::path::Path;
use std::time::Duration;

use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::{Formatter, Launch, Relay, ServerSpec};
use daedalus_ui::platform::process;
use daedalus_ui::platform::project::Project;
use serde_json::{Value, json};

/// Node.js: the user's own first, then the one that comes with the IDE.
pub fn node(env: &Env) -> Option<std::path::PathBuf> {
    env.find("node")
        .or_else(|| env.bundled(if cfg!(windows) { "node/node.exe" } else { "node/node" }))
}

/// The IDE's own Node, so its servers do not depend on the user's.
fn own_node(env: &Env) -> Option<std::path::PathBuf> {
    env.bundled(if cfg!(windows) { "node/node.exe" } else { "node/node" })
        .or_else(|| env.find("node"))
}

/// A server that came with the IDE, or the program of that name.
fn launch(env: &Env, script: &str, name: &str, args: &[&str]) -> Option<Launch> {
    if let (Some(js), Some(node)) = (env.bundled(&format!("node_modules/{script}")), own_node(env)) {
        let mut l = Launch::new(node, &[&js.to_string_lossy()]);
        l.args.extend(args.iter().map(|a| (*a).to_string()));
        return Some(l);
    }
    env.find(name).map(|p| Launch::new(p, args))
}

/// A helper script of the IDE.
pub fn tool(env: &Env, name: &str, args: &[&str]) -> Result<Launch, String> {
    let js = env.bundled(&format!("tools/{name}"));
    let (Some(js), Some(node)) = (js, own_node(env)) else {
        return Err("This part comes with the installed IDE. In a build from source, run scripts/bundle first.".into());
    };
    let mut l = Launch::new(node, &["--no-warnings", &js.to_string_lossy()]);
    l.args.extend(args.iter().map(|a| (*a).to_string()));
    Ok(l)
}

/// Does `package.json` name one of these packages?
pub fn uses(p: &Project, names: &[&str]) -> bool {
    let m = crate::runs::manifest(p).unwrap_or_default();
    names.iter().any(|n| {
        ["dependencies", "devDependencies", "peerDependencies"]
            .iter()
            .any(|k| !m[*k][*n].is_null())
    })
}

pub fn is_deno(p: &Project) -> bool {
    p.has("deno.json") || p.has("deno.jsonc")
}

const MISSING: &str = "It comes with the installed IDE. In a build from source, run scripts/bundle first.";

fn typescript_options(env: &Env, root: &Path) -> Value {
    let hints = json!({
        "includeInlayParameterNameHints": "literals",
        "includeInlayFunctionParameterTypeHints": true,
        "includeInlayVariableTypeHints": true,
        "includeInlayVariableTypeHintsWhenTypeMatchesName": false,
        "includeInlayPropertyDeclarationTypeHints": true,
        "includeInlayFunctionLikeReturnTypeHints": true,
        "includeInlayEnumMemberValueHints": true,
        "includeCompletionsForModuleExports": true,
        "includeCompletionsWithInsertText": true,
    });
    let mut o = json!({"preferences": hints, "disableAutomaticTypingAcquisition": true});
    // So that TypeScript knows what comes out of the files of a framework.
    if let (Some(lib), Ok(p)) = (
        env.bundled("node_modules")
            .and_then(|m| Some(m.parent()?.to_path_buf())),
        Project::open(root),
    ) {
        let mut plugins = vec![json!({"name": "@vue/typescript-plugin", "location": lib, "languages": ["vue"]})];
        if uses(&p, &["svelte"]) {
            plugins.push(json!({"name": "typescript-svelte-plugin", "location": lib}));
        }
        if uses(&p, &["astro"]) {
            plugins.push(json!({"name": "@astrojs/ts-plugin", "location": lib}));
        }
        o["plugins"] = json!(plugins);
    }
    // The compiler of the IDE, not one that lies in the opened project.
    let own = env
        .bundled("node_modules/typescript/lib/tsserver.js")
        .or_else(|| {
            env.find("tsserver")?
                .canonicalize()
                .ok()?
                .parent()?
                .parent()
                .map(|p| p.join("lib/tsserver.js"))
        })
        .filter(|p| p.is_file());
    if let Some(p) = own {
        o["tsserver"] = json!({"path": p});
    }
    o
}

/// The folder of the compiler, for servers that load it themselves.
fn compiler(env: &Env, _: &Path) -> Value {
    match env.bundled("node_modules/typescript/lib") {
        Some(p) => json!({"typescript": {"tsdk": p}}),
        None => json!({}),
    }
}

fn formatter(_: &Env, _: &Path) -> Value {
    json!({"provideFormatter": true, "embeddedLanguages": {"css": true, "javascript": true}})
}

fn settings(section: &str) -> Value {
    match section {
        "css" | "scss" | "less" => json!({"validate": true, "lint": {"unknownAtRules": "ignore"}}),
        "html" => json!({"format": {"wrapLineLength": 120}, "validate": {"scripts": true, "styles": true}}),
        "javascript" => json!({"validate": {"enable": true}}),
        "json" => json!({"validate": {"enable": true}, "format": {"enable": true}, "schemas": &*SCHEMAS}),
        _ => Value::Null,
    }
}

/// The schemas that come with the IDE (assets/schemas, from SchemaStore): the keys of
/// package.json and tsconfig.json are known, checked and explained without the web.
static SCHEMAS: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
    let schema = |text: &str| serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
    json!([
        {"fileMatch": ["package.json"], "schema": schema(include_str!("../assets/schemas/package.json"))},
        {"fileMatch": ["tsconfig.json", "tsconfig.*.json", "tsconfig-*.json"],
         "schema": schema(include_str!("../assets/schemas/tsconfig.json"))},
        {"fileMatch": ["jsconfig.json", "jsconfig.*.json"], "schema": schema(include_str!("../assets/schemas/jsconfig.json"))},
    ])
});

fn tailwind(section: &str) -> Value {
    match section {
        "tailwindCSS" => json!({
            "validate": true, "emmetCompletions": false, "colorDecorators": true, "suggestions": true,
            "classAttributes": ["class", "className", "ngClass", "class:list"],
            "files": {"exclude": ["**/.git/**", "**/node_modules/**"]},
            "lint": {"cssConflict": "warning", "invalidApply": "error", "invalidScreen": "error", "invalidVariant": "error",
                     "invalidConfigPath": "error", "invalidTailwindDirective": "error", "recommendedVariantOrder": "warning"},
        }),
        "editor" => json!({"tabSize": 2}),
        _ => Value::Null,
    }
}

/// Nothing is fetched from the web: only the schemas of the project count.
fn yaml(section: &str) -> Value {
    match section {
        "yaml" => json!({"validate": true, "hover": true, "completion": true,
                         "format": {"enable": true}, "schemaStore": {"enable": false, "url": ""}}),
        _ => Value::Null,
    }
}

/// ESLint wants one object for each file, whatever section it names.
fn eslint(_: &str) -> Value {
    json!({
        "validate": "on", "run": "onType", "quiet": false, "onIgnoredFiles": "off", "options": {},
        "rulesCustomizations": [], "problems": {"shortenToSingleLine": false}, "nodePath": null,
        "packageManager": "npm", "useESLintClass": true, "experimental": {}, "format": false,
        "workingDirectory": {"mode": "auto"}, "codeActionOnSave": {"enable": false, "mode": "all"},
        "codeAction": {"disableRuleComment": {"enable": true, "location": "separateLine", "commentStyle": "line"},
                       "showDocumentation": {"enable": false}},
    })
}

const ESLINT_FILES: [&str; 9] = [
    "eslint.config.js",
    "eslint.config.mjs",
    "eslint.config.cjs",
    "eslint.config.ts",
    ".eslintrc",
    ".eslintrc.js",
    ".eslintrc.cjs",
    ".eslintrc.json",
    ".eslintrc.yml",
];

const PRETTIER_FILES: [&str; 12] = [
    ".prettierrc",
    ".prettierrc.json",
    ".prettierrc.yml",
    ".prettierrc.yaml",
    ".prettierrc.toml",
    ".prettierrc.js",
    ".prettierrc.cjs",
    ".prettierrc.mjs",
    ".prettierrc.ts",
    "prettier.config.js",
    "prettier.config.mjs",
    "prettier.config.cjs",
];

pub fn formatters() -> Vec<Formatter> {
    vec![Formatter {
        name: "Prettier",
        languages: &[
            "javascript",
            "javascriptreact",
            "typescript",
            "typescriptreact",
            "vue",
            "svelte",
            "astro",
            "html",
            "css",
            "scss",
            "less",
            "json",
            "markdown",
            "yaml",
            "graphql",
        ],
        // A project that uses it wants it everywhere, and one whose .editorconfig
        // chooses quotes (Settings › Code Style), which only Prettier follows;
        // others only where nothing else can format.
        wanted: |p, server| {
            !server
                || uses(p, &["prettier"])
                || PRETTIER_FILES.iter().any(|f| p.has(f))
                || std::fs::read_to_string(p.root.join(".editorconfig")).is_ok_and(|t| t.contains("quote_type"))
        },
        run: |env, project, path, text| {
            let root = project.root.to_string_lossy();
            let l = tool(env, "format.mjs", &[&path.to_string_lossy(), &root])?;
            process::output_of(env, &l, &project.root, Some(text.into()), Duration::from_secs(30))
                .map_err(|e| e.trim().to_string())
        },
    }]
}

const SCRIPTS: &[&str] = &["javascript", "javascriptreact", "typescript", "typescriptreact"];

pub fn all() -> Vec<ServerSpec> {
    let base = || ServerSpec {
        missing: MISSING,
        ..ServerSpec::default()
    };
    let extracted = |id, name, languages, launch| ServerSpec {
        id,
        name,
        languages,
        launch,
        options: formatter,
        settings,
        ..base()
    };
    vec![
        // The frameworks first: for their own files they know more.
        ServerSpec {
            id: "vue",
            name: "Vue",
            languages: &["vue"],
            launch: |e| {
                let name = "vue-language-server";
                launch(e, "@vue/language-server/bin/vue-language-server.js", name, &["--stdio"])
            },
            options: compiler,
            relay: Some(Relay {
                ask: "tsserver/request",
                server: "typescript",
                command: "typescript.tsserverRequest",
                reply: "tsserver/response",
            }),
            ..base()
        },
        ServerSpec {
            id: "svelte",
            name: "Svelte",
            languages: &["svelte"],
            launch: |e| launch(e, "svelte-language-server/bin/server.js", "svelteserver", &["--stdio"]),
            ..base()
        },
        ServerSpec {
            id: "astro",
            name: "Astro",
            languages: &["astro"],
            launch: |e| {
                launch(
                    e,
                    "@astrojs/language-server/bin/nodeServer.js",
                    "astro-ls",
                    &["--stdio"],
                )
            },
            options: compiler,
            ..base()
        },
        ServerSpec {
            id: "angular",
            name: "Angular",
            languages: &["html", "typescript"],
            launch: |e| {
                let lib = e.bundled("node_modules")?;
                let lib = lib.to_string_lossy();
                let args = ["--stdio", "--tsProbeLocations", &lib, "--ngProbeLocations", &lib];
                launch(e, "@angular/language-server/bin/ngserver", "ngserver", &args)
            },
            wanted: |p| uses(p, &["@angular/core"]) && p.has("node_modules/@angular/core"),
            ..base()
        },
        ServerSpec {
            id: "typescript",
            name: "TypeScript",
            languages: &["javascript", "javascriptreact", "typescript", "typescriptreact", "vue"],
            launch: |e| {
                let name = "typescript-language-server";
                launch(e, "typescript-language-server/lib/cli.mjs", name, &["--stdio"])
            },
            options: typescript_options,
            wanted: |p| !is_deno(p),
            ..base()
        },
        ServerSpec {
            id: "deno",
            name: "Deno",
            languages: SCRIPTS,
            launch: |e| e.find("deno").map(|p| Launch::new(p, &["lsp"])),
            options: |_, _| json!({"enable": true, "lint": true}),
            settings: |s| {
                if s == "deno" {
                    json!({"enable": true, "lint": true})
                } else {
                    Value::Null
                }
            },
            wanted: is_deno,
            missing: "Install Deno from deno.com, then start the IDE again.",
            ..base()
        },
        extracted("html", "HTML", &["html"], |e| {
            let name = "vscode-html-language-server";
            launch(
                e,
                "vscode-langservers-extracted/bin/vscode-html-language-server",
                name,
                &["--stdio"],
            )
        }),
        extracted("css", "CSS", &["css", "scss", "less"], |e| {
            let name = "vscode-css-language-server";
            launch(
                e,
                "vscode-langservers-extracted/bin/vscode-css-language-server",
                name,
                &["--stdio"],
            )
        }),
        // It does not ask for its settings (the schemas among them): it is told.
        ServerSpec {
            push: &["json"],
            ..extracted("json", "JSON", &["json"], |e| {
                let name = "vscode-json-language-server";
                launch(
                    e,
                    "vscode-langservers-extracted/bin/vscode-json-language-server",
                    name,
                    &["--stdio"],
                )
            })
        },
        ServerSpec {
            id: "tailwind",
            name: "Tailwind CSS",
            languages: &[
                "html",
                "css",
                "scss",
                "less",
                "vue",
                "svelte",
                "astro",
                "javascriptreact",
                "typescriptreact",
                "javascript",
                "typescript",
            ],
            launch: |e| {
                let name = "tailwindcss-language-server";
                launch(
                    e,
                    "@tailwindcss/language-server/bin/tailwindcss-language-server",
                    name,
                    &["--stdio"],
                )
            },
            settings: tailwind,
            wanted: |p| uses(p, &["tailwindcss"]),
            ..base()
        },
        ServerSpec {
            id: "eslint",
            name: "ESLint",
            languages: &[
                "javascript",
                "javascriptreact",
                "typescript",
                "typescriptreact",
                "vue",
                "svelte",
                "astro",
            ],
            launch: |e| {
                let name = "vscode-eslint-language-server";
                launch(
                    e,
                    "vscode-langservers-extracted/bin/vscode-eslint-language-server",
                    name,
                    &["--stdio"],
                )
            },
            settings: eslint,
            // It loads the ESLint of the project; the IDE has none.
            wanted: |p| p.has("node_modules/eslint") && ESLINT_FILES.iter().any(|f| p.has(f)),
            // The project was trusted before any server started.
            answer: |method, _| (method == "eslint/confirmESLintExecution").then(|| json!(4)),
            ..base()
        },
        ServerSpec {
            id: "yaml",
            name: "YAML",
            languages: &["yaml"],
            launch: |e| {
                let name = "yaml-language-server";
                launch(e, "yaml-language-server/bin/yaml-language-server", name, &["--stdio"])
            },
            settings: yaml,
            ..base()
        },
        // The indented Sass syntax; SCSS stays with the CSS server.
        ServerSpec {
            id: "sass",
            name: "Sass",
            languages: &["sass"],
            launch: |e| {
                let name = "some-sass-language-server";
                launch(
                    e,
                    "some-sass-language-server/bin/some-sass-language-server",
                    name,
                    &["--stdio"],
                )
            },
            ..base()
        },
        // Taplo, through a small script: its own command line for Node has no server.
        ServerSpec {
            id: "toml",
            name: "TOML",
            languages: &["toml"],
            launch: |e| tool(e, "toml.mjs", &[]).ok(),
            ..base()
        },
        // VS Code's Markdown server, through a small script that answers what it asks of
        // its editor (parse the text, read files): links, headings, paths and outline.
        ServerSpec {
            id: "markdown",
            name: "Markdown",
            languages: &["markdown"],
            launch: |e| tool(e, "markdown.mjs", &[]).ok(),
            ..base()
        },
        ServerSpec {
            id: "shell",
            name: "Shell",
            languages: &["shellscript"],
            launch: |e| launch(e, "bash-language-server/out/cli.js", "bash-language-server", &["start"]),
            ..base()
        },
        ServerSpec {
            id: "docker",
            name: "Dockerfile",
            languages: &["dockerfile"],
            launch: |e| {
                let name = "docker-langserver";
                launch(
                    e,
                    "dockerfile-language-server-nodejs/bin/docker-langserver",
                    name,
                    &["--stdio"],
                )
            },
            ..base()
        },
        ServerSpec {
            id: "graphql",
            name: "GraphQL",
            languages: &["graphql"],
            launch: |e| {
                let args = ["server", "-m", "stream"];
                launch(e, "graphql-language-service-cli/bin/graphql.js", "graphql-lsp", &args)
            },
            // Without a schema it has nothing to say.
            wanted: |p| {
                let names = [
                    ".graphqlrc",
                    ".graphqlrc.yml",
                    ".graphqlrc.yaml",
                    ".graphqlrc.json",
                    ".graphqlrc.js",
                    ".graphqlrc.ts",
                ];
                let more = [
                    "graphql.config.js",
                    "graphql.config.ts",
                    "graphql.config.json",
                    "graphql.config.yml",
                ];
                names.iter().chain(&more).any(|f| p.has(f))
            },
            ..base()
        },
        ServerSpec {
            id: "terraform",
            name: "Terraform",
            languages: &["terraform"],
            launch: |e| e.find("terraform-ls").map(|p| Launch::new(p, &["serve"])),
            // Only for those who installed it: it is no part of the web.
            wanted: |_| {
                std::env::var_os("PATH")
                    .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("terraform-ls").is_file()))
            },
            missing: "Install terraform-ls from HashiCorp for code help in Terraform files.",
            ..base()
        },
        // XML, XSD and SVG files: LemMinX, which comes with the IDE as a program of its own.
        ServerSpec {
            id: "xml",
            name: "XML",
            languages: &["xml"],
            launch: |e| {
                e.bundled("xml/lemminx")
                    .or_else(|| e.find("lemminx"))
                    .map(|p| Launch::new(p, &[]))
            },
            missing: "LemMinX comes with the installed IDE. In a build from source, run scripts/bundle first.",
            ..base()
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::SCHEMAS;

    #[test]
    fn the_bundled_schemas_are_read_and_fetch_nothing() {
        let all = SCHEMAS.as_array().expect("a list");
        assert_eq!(all.len(), 3);
        for s in all {
            let schema = &s["schema"];
            assert!(schema.is_object(), "{}", s["fileMatch"]);
            assert!(!schema.to_string().contains("\"$ref\":\"http"));
        }
        assert!(all[0]["schema"]["properties"]["scripts"].is_object());
    }
}
