//! The language servers of the web. They come with the IDE; without them the
//! ones on the PATH are used.

use std::path::Path;

use daedalus_ui::platform::env::Env;
use daedalus_ui::platform::ext::{Launch, ServerSpec};
use serde_json::{Value, json};

/// Node.js: the user's own first, then the one that comes with the IDE.
pub fn node(env: &Env) -> Option<std::path::PathBuf> {
    env.find("node")
        .or_else(|| env.bundled(if cfg!(windows) { "node/node.exe" } else { "node/node" }))
}

fn launch(env: &Env, script: &str, name: &str) -> Option<Launch> {
    // With the IDE's own Node, so its servers do not depend on the user's.
    let own = env.bundled(if cfg!(windows) { "node/node.exe" } else { "node/node" });
    if let (Some(js), Some(node)) = (
        env.bundled(&format!("node_modules/{script}")),
        own.or_else(|| env.find("node")),
    ) {
        return Some(Launch::new(node, &[&js.to_string_lossy(), "--stdio"]));
    }
    env.find(name).map(|p| Launch::new(p, &["--stdio"]))
}

const MISSING: &str = "It comes with the installed IDE. In a build from source, install it with npm: typescript, typescript-language-server and vscode-langservers-extracted.";

fn typescript_options(env: &Env, _: &Path) -> Value {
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

fn formatter(_: &Env, _: &Path) -> Value {
    json!({"provideFormatter": true, "embeddedLanguages": {"css": true, "javascript": true}})
}

fn settings(section: &str) -> Value {
    match section {
        "css" | "scss" | "less" => json!({"validate": true, "lint": {"unknownAtRules": "ignore"}}),
        "html" => json!({"format": {"wrapLineLength": 120}, "validate": {"scripts": true, "styles": true}}),
        "javascript" => json!({"validate": {"enable": true}}),
        "json" => json!({"validate": {"enable": true}, "format": {"enable": true}}),
        _ => Value::Null,
    }
}

pub fn all() -> Vec<ServerSpec> {
    let none = |_: &str| Value::Null;
    vec![
        ServerSpec {
            id: "typescript",
            name: "TypeScript",
            languages: &["javascript", "javascriptreact", "typescript", "typescriptreact"],
            launch: |e| {
                launch(
                    e,
                    "typescript-language-server/lib/cli.mjs",
                    "typescript-language-server",
                )
            },
            options: typescript_options,
            settings: none,
            missing: MISSING,
        },
        ServerSpec {
            id: "html",
            name: "HTML",
            languages: &["html"],
            launch: |e| {
                launch(
                    e,
                    "vscode-langservers-extracted/bin/vscode-html-language-server",
                    "vscode-html-language-server",
                )
            },
            options: formatter,
            settings,
            missing: MISSING,
        },
        ServerSpec {
            id: "css",
            name: "CSS",
            languages: &["css", "scss", "less"],
            launch: |e| {
                launch(
                    e,
                    "vscode-langservers-extracted/bin/vscode-css-language-server",
                    "vscode-css-language-server",
                )
            },
            options: formatter,
            settings,
            missing: MISSING,
        },
        ServerSpec {
            id: "json",
            name: "JSON",
            languages: &["json"],
            launch: |e| {
                launch(
                    e,
                    "vscode-langservers-extracted/bin/vscode-json-language-server",
                    "vscode-json-language-server",
                )
            },
            options: formatter,
            settings,
            missing: MISSING,
        },
    ]
}
