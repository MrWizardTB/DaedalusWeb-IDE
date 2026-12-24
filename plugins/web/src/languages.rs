//! The languages of the web, and the icons of their files.

use std::sync::Arc;

use daedalus_ui::icons;
use daedalus_ui::platform::ext::{FileIcon, FileType, Language, Registry};

use crate::{emmet, lexers, markup};

macro_rules! icon {
    ($name:literal) => {
        FileIcon {
            key: $name,
            light: include_bytes!(concat!("../assets/icons/", $name, ".svg")),
            dark: include_bytes!(concat!("../assets/icons/", $name, "_dark.svg")),
        }
    };
}

const JS_FOLDS: &[&str] = &[
    "statement_block",
    "class_body",
    "interface_body",
    "enum_body",
    "object",
    "object_type",
    "array",
    "switch_body",
    "named_imports",
    "arguments",
    "jsx_element",
    "template_string",
    "comment",
];

const JS_WORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "document",
    "else",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "from",
    "function",
    "import",
    "instanceof",
    "let",
    "new",
    "null",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "while",
    "window",
    "yield",
];

const JS_OUTLINE: &str = r#"
(function_declaration name: (_) @name) @function
(generator_function_declaration name: (_) @name) @function
(class_declaration name: (_) @name) @class
(method_definition name: (_) @name) @method
(variable_declarator name: (identifier) @name value: [(arrow_function) (function_expression)]) @function
(program (lexical_declaration (variable_declarator name: (identifier) @name)) @variable)
(program (export_statement (lexical_declaration (variable_declarator name: (identifier) @name)) @variable))
"#;

const TS_OUTLINE: &str = r"
(abstract_class_declaration name: (_) @name) @class
(interface_declaration name: (_) @name) @interface
(type_alias_declaration name: (_) @name) @type
(enum_declaration name: (_) @name) @enum
(function_signature name: (_) @name) @function
(method_signature name: (_) @name) @method
(public_field_definition name: (_) @name) @field
";

const HTML_INJECTIONS: &str = r#"
((script_element (start_tag) @_t (raw_text) @injection.content)
 (#not-match? @_t "json|lang=.ts")
 (#set! injection.language "javascript"))
((script_element (start_tag) @_t (raw_text) @injection.content)
 (#match? @_t "lang=.ts")
 (#set! injection.language "typescript"))
((script_element (start_tag) @_t (raw_text) @injection.content)
 (#match? @_t "json")
 (#set! injection.language "json"))
((style_element (raw_text) @injection.content)
 (#set! injection.language "css"))
"#;

/// Tags are the same in the files of all frameworks.
const TAGS: &str = r#"
(tag_name) @tag
(attribute_name) @attribute
(comment) @comment
(attribute (quoted_attribute_value) @string)
["<" ">" "</" "/>"] @punctuation
"#;

const VUE: &str = r"
[(directive_name) (directive_modifier)] @keyword
(directive_value) @function
(dynamic_directive_inner_value) @variable
(interpolation) @punctuation
";

const SVELTE: &str = r##"
["as" "key" "html" "snippet" "render" "const" "if" "else" "then" "each" "await" "catch" "debug"] @keyword
["{" "}" "#" ":" "/" "@"] @punctuation
(snippet_name) @function
"##;

const VUE_INJECTIONS: &str = r#"
((interpolation (raw_text) @injection.content) (#set! injection.language "typescript"))
((directive_attribute (quoted_attribute_value (attribute_value) @injection.content))
 (#set! injection.language "typescript"))
"#;

const SVELTE_INJECTIONS: &str = r#"
((svelte_raw_text) @injection.content (#set! injection.language "typescript"))
"#;

const ASTRO_INJECTIONS: &str = r#"
((frontmatter_js_block) @injection.content (#set! injection.language "typescript"))
((script_element (raw_text) @injection.content) (#set! injection.language "typescript"))
((attribute_js_expr) @injection.content (#set! injection.language "typescript"))
((permissible_text) @injection.content (#set! injection.language "typescript"))
((style_element (raw_text) @injection.content) (#set! injection.language "css"))
"#;

const STYLE_INJECTIONS: &str = r#"
((style_element (start_tag) @_t (raw_text) @injection.content)
 (#not-match? @_t "lang=") (#set! injection.language "css"))
((style_element (start_tag) @_t (raw_text) @injection.content)
 (#match? @_t "lang=.(scss|sass|less|postcss)") (#set! injection.language "scss"))
((script_element (start_tag) @_t (raw_text) @injection.content)
 (#not-match? @_t "lang=.ts") (#set! injection.language "javascript"))
((script_element (start_tag) @_t (raw_text) @injection.content)
 (#match? @_t "lang=.ts") (#set! injection.language "typescript"))
"#;

const XML: &str = r#"
(STag (Name) @tag)
(ETag (Name) @tag)
(EmptyElemTag (Name) @tag)
(Attribute (Name) @attribute)
(AttValue) @string
(Comment) @comment
[(EntityRef) (CharRef)] @string.escape
(CDSect) @string
(PITarget) @keyword
(PseudoAtt (Name) @attribute)
(PseudoAttValue) @string
(doctypedecl (Name) @type)
["xml" "DOCTYPE"] @keyword
["version" "encoding" "standalone"] @attribute
["<" ">" "</" "/>" "<?" "?>"] @punctuation
"#;

const GRAPHQL: &str = r#"
(comment) @comment
[(string_value) (description)] @string
[(int_value) (float_value)] @number
[(boolean_value) (null_value) (operation_type)] @keyword
(variable) @variable
(named_type (name) @type)
(directive) @attribute
(field (name) @property)
(field_definition (name) @property)
(argument (name) @parameter)
(input_value_definition (name) @parameter)
(enum_value) @constant
(fragment_name) @function
(operation_definition (name) @function)
(object_type_definition (name) @type)
(interface_type_definition (name) @type)
(input_object_type_definition (name) @type)
(enum_type_definition (name) @type)
(union_type_definition (name) @type)
(scalar_type_definition (name) @type)
["type" "interface" "input" "enum" "union" "scalar" "schema" "extend" "implements" "directive" "on" "fragment"] @keyword
"#;

const HCL: &str = r#"
(comment) @comment
(block (identifier) @keyword)
(block (string_lit) @type)
(attribute (identifier) @property)
(function_call (identifier) @function)
[(string_lit) (heredoc_template) (quoted_template)] @string
(numeric_lit) @number
[(bool_lit) (null_lit)] @keyword
(variable_expr (identifier) @variable)
(get_attr (identifier) @property)
["for" "in" "if" "else" "endif" "endfor"] @keyword
"#;

const HTML_OUTLINE: &str = r"
(element (start_tag (tag_name) @name)) @element
(element (self_closing_tag (tag_name) @name)) @element
(script_element (start_tag (tag_name) @name)) @element
(style_element (start_tag (tag_name) @name)) @element
";

const CSS_OUTLINE: &str = r"
(rule_set (selectors) @name) @rule
(keyframes_statement (keyframes_name) @name) @rule
";

/// The query that comes with the grammar leaves out properties and selectors.
const SCSS_HIGHLIGHTS: &str = r#"
[(comment) (js_comment)] @comment
[(tag_name) (nesting_selector) (universal_selector)] @tag
[(class_name) (id_name) (placeholder)] @type
(attribute_name) @attribute
[(property_name) (feature_name)] @property
[(variable) (argument)] @variable
[(function_name) (keyframes_name)] @function
(mixin_statement (identifier) @function)
(include_statement (identifier) @function)
(function_statement (identifier) @function)
[(string_value) (color_value)] @string
[(integer_value) (float_value)] @number
(unit) @type
[(at_keyword) (important) (keyword_query) (from) (to)] @keyword
["@media" "@import" "@charset" "@namespace" "@supports" "@keyframes" "@mixin" "@include" "@extend" "@use"
 "@forward" "@function" "@return" "@if" "@else" "@each" "@for" "@while"] @keyword
"#;

fn javascript(id: &'static str, name: &'static str, extensions: &'static [&'static str], icon: FileIcon) -> Language {
    Language {
        id,
        name,
        extensions,
        grammar: Some(tree_sitter_javascript::LANGUAGE.into()),
        highlights: [
            tree_sitter_javascript::HIGHLIGHT_QUERY,
            tree_sitter_javascript::JSX_HIGHLIGHT_QUERY,
        ]
        .join("\n"),
        outline: JS_OUTLINE.into(),
        folds: JS_FOLDS,
        line_comment: Some("//"),
        block_comment: Some(("/*", "*/")),
        pairs: &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\''), ('`', '`')],
        indent: 2,
        keywords: JS_WORDS,
        icon: Some(icon),
        on_type: Some(markup::jsx),
        opens: Some(markup::opens_jsx),
        ..Language::default()
    }
}

fn typescript(
    id: &'static str,
    name: &'static str,
    extensions: &'static [&'static str],
    icon: FileIcon,
    x: bool,
) -> Language {
    let grammar = if x {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    let mut highlights = vec![tree_sitter_javascript::HIGHLIGHT_QUERY];
    if x {
        highlights.push(tree_sitter_javascript::JSX_HIGHLIGHT_QUERY);
    }
    highlights.push(tree_sitter_typescript::HIGHLIGHTS_QUERY);
    Language {
        grammar: Some(grammar.into()),
        highlights: highlights.join("\n"),
        outline: [JS_OUTLINE, TS_OUTLINE].concat(),
        on_type: x.then_some(markup::jsx as fn(&str, char) -> Option<String>),
        ..javascript(id, name, extensions, icon)
    }
}

fn html(id: &'static str, name: &'static str, extensions: &'static [&'static str], icon: FileIcon) -> Language {
    Language {
        id,
        name,
        extensions,
        grammar: Some(tree_sitter_html::LANGUAGE.into()),
        highlights: tree_sitter_html::HIGHLIGHTS_QUERY.into(),
        injections: HTML_INJECTIONS.into(),
        outline: HTML_OUTLINE.into(),
        folds: &["element", "script_element", "style_element", "comment"],
        block_comment: Some(("<!--", "-->")),
        pairs: &[('(', ')'), ('[', ']'), ('{', '}'), ('"', '"')],
        indent: 2,
        icon: Some(icon),
        on_type: Some(markup::html),
        opens: Some(markup::opens),
        expand: Some(emmet::html),
        ..Language::default()
    }
}

fn css(id: &'static str, name: &'static str, extensions: &'static [&'static str], icon: FileIcon) -> Language {
    Language {
        id,
        name,
        extensions,
        grammar: Some(tree_sitter_css::LANGUAGE.into()),
        highlights: tree_sitter_css::HIGHLIGHTS_QUERY.into(),
        outline: CSS_OUTLINE.into(),
        folds: &["block", "keyframe_block_list", "comment"],
        block_comment: Some(("/*", "*/")),
        indent: 2,
        icon: Some(icon),
        expand: Some(emmet::css),
        ..Language::default()
    }
}

pub fn all() -> Vec<Language> {
    let mut jsx = javascript("javascriptreact", "JavaScript JSX", &["jsx"], icon!("react"));
    jsx.expand = Some(emmet::jsx);
    let mut tsx = typescript("typescriptreact", "TypeScript JSX", &["tsx"], icon!("react"), true);
    tsx.expand = Some(emmet::jsx);
    vec![
        html("html", "HTML", &["html", "htm", "xhtml"], icon!("html")),
        Language {
            grammar: Some(tree_sitter_vue_next::LANGUAGE.into()),
            highlights: [TAGS, VUE].concat(),
            injections: [STYLE_INJECTIONS, VUE_INJECTIONS].concat(),
            folds: &[
                "element",
                "script_element",
                "style_element",
                "template_element",
                "comment",
            ],
            outline: [HTML_OUTLINE, "(template_element (start_tag (tag_name) @name)) @element"].concat(),
            ..html("vue", "Vue", &["vue"], icon!("vue"))
        },
        Language {
            grammar: Some(tree_sitter_svelte_ng::LANGUAGE.into()),
            highlights: [TAGS, SVELTE].concat(),
            injections: [STYLE_INJECTIONS, SVELTE_INJECTIONS].concat(),
            folds: &[
                "element",
                "script_element",
                "style_element",
                "if_statement",
                "each_statement",
                "await_statement",
                "comment",
            ],
            ..html("svelte", "Svelte", &["svelte"], icon!("svelte"))
        },
        Language {
            grammar: Some(tree_sitter_astro_next::LANGUAGE.into()),
            highlights: TAGS.into(),
            injections: ASTRO_INJECTIONS.into(),
            folds: &["element", "script_element", "style_element", "frontmatter", "comment"],
            ..html("astro", "Astro", &["astro"], icon!("astro"))
        },
        Language {
            grammar: Some(tree_sitter_xml::LANGUAGE_XML.into()),
            highlights: XML.into(),
            outline: "(element (STag (Name) @name)) @element (element (EmptyElemTag (Name) @name)) @element".into(),
            folds: &["element", "Comment"],
            on_type: Some(markup::xml),
            expand: None,
            injections: String::new(),
            ..html(
                "xml",
                "XML",
                &["xml", "svg", "xsl", "xsd", "rss", "plist"],
                icon!("xml"),
            )
        },
        css("css", "CSS", &["css", "pcss", "postcss"], icon!("css")),
        Language {
            id: "sass",
            name: "Sass",
            extensions: &["sass"],
            lexer: Some(lexers::sass),
            line_comment: Some("//"),
            indent: 2,
            icon: Some(icon!("sass")),
            expand: Some(emmet::css),
            ..Language::default()
        },
        Language {
            line_comment: Some("//"),
            ..css("less", "Less", &["less"], icon!("less"))
        },
        Language {
            grammar: Some(tree_sitter_scss::language()),
            highlights: SCSS_HIGHLIGHTS.into(),
            line_comment: Some("//"),
            folds: &["block"],
            ..css("scss", "SCSS", &["scss"], icon!("sass"))
        },
        javascript("javascript", "JavaScript", &["js", "mjs", "cjs"], icon!("javascript")),
        jsx,
        typescript(
            "typescript",
            "TypeScript",
            &["ts", "mts", "cts"],
            icon!("typescript"),
            false,
        ),
        tsx,
        Language {
            id: "json",
            name: "JSON",
            extensions: &["json", "jsonc", "webmanifest", "map"],
            file_names: &[".babelrc", ".prettierrc", ".eslintrc"],
            grammar: Some(tree_sitter_json::LANGUAGE.into()),
            highlights: r"(string) @string (number) @number (escape_sequence) @string.escape (comment) @comment
[(true) (false) (null)] @keyword (pair key: (string) @property)"
                .into(),
            outline: "(pair key: (string (string_content) @name)) @field".into(),
            folds: &["object", "array"],
            line_comment: Some("//"),
            pairs: &[('[', ']'), ('{', '}'), ('"', '"')],
            indent: 2,
            icon: Some(icon!("json")),
            ..Language::default()
        },
        Language {
            id: "markdown",
            name: "Markdown",
            extensions: &["md", "markdown", "mdx"],
            grammar: Some(tree_sitter_md::LANGUAGE.into()),
            highlights: tree_sitter_md::HIGHLIGHT_QUERY_BLOCK.into(),
            injections: tree_sitter_md::INJECTION_QUERY_BLOCK.into(),
            outline: "(section (atx_heading (inline) @name)) @heading".into(),
            folds: &["section", "fenced_code_block"],
            block_comment: Some(("<!--", "-->")),
            pairs: &[('(', ')'), ('[', ']'), ('`', '`')],
            indent: 2,
            icon: Some(icon!("markdown")),
            ..Language::default()
        },
        Language {
            id: "markdown_inline",
            name: "Markdown text",
            grammar: Some(tree_sitter_md::INLINE_LANGUAGE.into()),
            highlights: tree_sitter_md::HIGHLIGHT_QUERY_INLINE.into(),
            embedded: true,
            ..Language::default()
        },
        Language {
            id: "yaml",
            name: "YAML",
            extensions: &["yml", "yaml"],
            grammar: Some(tree_sitter_yaml::LANGUAGE.into()),
            highlights: tree_sitter_yaml::HIGHLIGHTS_QUERY.into(),
            outline: "(block_mapping_pair key: (_) @name) @field".into(),
            folds: &["block_mapping_pair", "block_sequence_item"],
            line_comment: Some("#"),
            indent: 2,
            icon: Some(icon!("yaml")),
            ..Language::default()
        },
        Language {
            id: "toml",
            name: "TOML",
            extensions: &["toml"],
            grammar: Some(tree_sitter_toml_ng::LANGUAGE.into()),
            highlights: tree_sitter_toml_ng::HIGHLIGHTS_QUERY.into(),
            outline: "(table [(bare_key) (dotted_key)] @name) @class".into(),
            folds: &["table", "array", "table_array_element"],
            line_comment: Some("#"),
            indent: 2,
            icon: Some(icon!("toml")),
            ..Language::default()
        },
        Language {
            id: "shellscript",
            name: "Shell",
            extensions: &["sh", "bash", "zsh"],
            grammar: Some(tree_sitter_bash::LANGUAGE.into()),
            highlights: tree_sitter_bash::HIGHLIGHT_QUERY.into(),
            outline: "(function_definition name: (word) @name) @function".into(),
            folds: &["compound_statement", "do_group", "if_statement", "case_statement"],
            line_comment: Some("#"),
            indent: 2,
            icon: Some(icon!("shell")),
            ..Language::default()
        },
        Language {
            id: "dotenv",
            name: "Environment",
            extensions: &["env"],
            file_names: &[
                ".env",
                ".env.local",
                ".env.development",
                ".env.production",
                ".env.example",
                ".env.test",
                ".env.staging",
                ".env.development.local",
                ".env.production.local",
                ".env.test.local",
            ],
            lexer: Some(lexers::env),
            // KEY=value is a shell assignment: the keys make the outline (Structure,
            // breadcrumbs, Go to Symbol), while the lexer keeps the colours of a .env file.
            grammar: Some(tree_sitter_bash::LANGUAGE.into()),
            outline: "(program (variable_assignment name: (variable_name) @name) @variable) \
                      (program (declaration_command (variable_assignment name: (variable_name) @name) @variable))"
                .into(),
            line_comment: Some("#"),
            icon: Some(icon!("env")),
            ..Language::default()
        },
        Language {
            id: "graphql",
            name: "GraphQL",
            extensions: &["graphql", "gql"],
            grammar: Some(tree_sitter_graphql::LANGUAGE.into()),
            highlights: GRAPHQL.into(),
            outline: r"
(object_type_definition (name) @name) @class
(interface_type_definition (name) @name) @interface
(input_object_type_definition (name) @name) @class
(enum_type_definition (name) @name) @enum
(operation_definition (name) @name) @function
(field_definition (name) @name) @field"
                .into(),
            folds: &[
                "selection_set",
                "fields_definition",
                "input_fields_definition",
                "enum_values_definition",
            ],
            line_comment: Some("#"),
            indent: 2,
            icon: Some(icon!("graphql")),
            ..Language::default()
        },
        Language {
            id: "dockerfile",
            name: "Dockerfile",
            extensions: &["dockerfile", "containerfile"],
            file_names: &["Dockerfile", "Containerfile"],
            grammar: Some(tree_sitter_containerfile::LANGUAGE.into()),
            highlights: tree_sitter_containerfile::HIGHLIGHTS_QUERY.into(),
            outline: "(from_instruction (image_spec) @name) @class".into(),
            line_comment: Some("#"),
            indent: 4,
            icon: Some(icon!("docker")),
            ..Language::default()
        },
        Language {
            id: "terraform",
            name: "Terraform",
            extensions: &["tf", "tfvars", "hcl"],
            grammar: Some(tree_sitter_hcl::LANGUAGE.into()),
            highlights: HCL.into(),
            outline: "(block (identifier) (string_lit) @name) @class".into(),
            folds: &["block", "object", "tuple", "comment"],
            line_comment: Some("#"),
            indent: 2,
            icon: Some(icon!("config")),
            ..Language::default()
        },
        Language {
            id: "http",
            name: "HTTP requests",
            extensions: &["http", "rest"],
            lexer: Some(lexers::http),
            line_comment: Some("#"),
            indent: 2,
            keywords: &[
                "GET",
                "POST",
                "PUT",
                "PATCH",
                "DELETE",
                "HEAD",
                "OPTIONS",
                "Accept",
                "Authorization",
                "Bearer",
                "Content-Type",
                "application/json",
            ],
            icon: Some(icon!("http")),
            ..Language::default()
        },
    ]
}

pub fn register(r: &mut Registry) {
    r.languages.extend(all().into_iter().map(Arc::new));
    let named = |file_names: &'static [&'static str], icon: FileIcon| FileType {
        extensions: &[],
        file_names,
        patterns: &[],
        icon,
    };
    let kind = |extensions: &'static [&'static str],
                file_names: &'static [&'static str],
                patterns: &'static [&'static str],
                icon: FileIcon| FileType {
        extensions,
        file_names,
        patterns,
        icon,
    };
    r.file_types.extend([
        // Tests and locks first: cart.test.ts is a test before it is TypeScript.
        kind(
            &[],
            &[],
            &[
                "*.test.ts",
                "*.test.tsx",
                "*.test.js",
                "*.test.jsx",
                "*.test.mjs",
                "*.spec.ts",
                "*.spec.tsx",
                "*.spec.js",
                "*.spec.jsx",
                "*.e2e.ts",
            ],
            icon!("test"),
        ),
        kind(
            &["lock", "lockb"],
            &[
                "package-lock.json",
                "pnpm-lock.yaml",
                "yarn.lock",
                "bun.lock",
                "bun.lockb",
                "deno.lock",
                "npm-shrinkwrap.json",
            ],
            &[],
            icon!("lock"),
        ),
        named(
            &[
                "vitest.config.ts",
                "vitest.config.js",
                "vitest.config.mts",
                "jest.config.js",
                "jest.config.ts",
                "playwright.config.ts",
                "playwright.config.js",
                "cypress.config.ts",
                "cypress.config.js",
            ],
            icon!("test"),
        ),
        named(&["package.json", ".npmrc", ".nvmrc", ".node-version"], icon!("nodejs")),
        kind(&[], &[], &[".env.*"], icon!("env")),
        kind(
            &["png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "bmp", "svg"],
            &[],
            &[],
            icon!("image"),
        ),
        kind(&["ttf", "otf", "woff", "woff2", "eot"], &[], &[], icon!("font")),
        kind(&["csv", "tsv"], &[], &[], icon!("table")),
        kind(&["zip", "tgz", "gz", "tar", "rar", "7z"], &[], &[], icon!("archive")),
        kind(&["log"], &[], &["npm-debug.log*", "yarn-error.log*"], icon!("log")),
        named(
            &[
                "LICENSE",
                "LICENSE.md",
                "LICENSE.txt",
                "LICENCE",
                "COPYING",
                "UNLICENSE",
            ],
            icon!("license"),
        ),
        named(&["vite.config.ts", "vite.config.js", "vite.config.mjs"], icon!("vite")),
        named(
            &["next.config.js", "next.config.mjs", "next.config.ts"],
            icon!("nextjs"),
        ),
        named(
            &[
                "eslint.config.js",
                "eslint.config.mjs",
                "eslint.config.ts",
                ".eslintrc",
                ".eslintrc.json",
                ".eslintrc.cjs",
            ],
            icon!("eslint"),
        ),
        named(
            &[
                ".prettierrc",
                ".prettierrc.json",
                "prettier.config.js",
                ".prettierignore",
            ],
            icon!("prettier"),
        ),
        named(&[".gitignore", ".gitattributes", ".gitmodules"], icon!("git")),
        named(
            &["Dockerfile", ".dockerignore", "docker-compose.yml", "compose.yaml"],
            icon!("docker"),
        ),
        named(&[".editorconfig"], icon!("editorconfig")),
        named(&["angular.json"], icon!("angular")),
        named(
            &["tailwind.config.js", "tailwind.config.ts", "tailwind.config.mjs"],
            icon!("tailwind"),
        ),
        named(&["deno.json", "deno.jsonc"], icon!("deno")),
    ]);
    // For menus and lists, by name.
    for i in [
        icon!("nodejs"),
        icon!("html"),
        icon!("react"),
        icon!("typescript"),
        icon!("javascript"),
        icon!("vite"),
        icon!("vue"),
        icon!("svelte"),
        icon!("astro"),
        icon!("nextjs"),
        icon!("angular"),
        icon!("tailwind"),
        icon!("deno"),
        icon!("http"),
        icon!("nuxt"),
        icon!("expo"),
        icon!("qwik"),
        icon!("electron"),
        icon!("nestjs"),
        icon!("fastify"),
        icon!("hono"),
        icon!("lit"),
        icon!("preact"),
        icon!("tauri"),
        icon!("turborepo"),
        icon!("wxt"),
    ] {
        icons::add(i.key, i.light, i.dark);
    }
}

#[cfg(test)]
mod tests {
    use daedalus_ui::platform::syntax::{Syntaxes, Token};
    use daedalus_ui::platform::text::Buffer;

    use super::*;

    fn syntaxes() -> Syntaxes {
        let mut r = Registry::default();
        register(&mut r);
        Syntaxes::new(&r)
    }

    fn token_of(s: &Syntaxes, lang: &str, text: &str, word: &str) -> Token {
        let b = Buffer::new(text);
        let y = s.parse(lang, &b).expect("has a grammar");
        let at = text.find(word).expect("is there");
        let t = y.tokens(b.rope(), 0..text.len());
        t.iter().find(|t| t.0.contains(&at)).map(|t| t.1).expect("has a colour")
    }

    #[test]
    fn every_query_fits_its_grammar() {
        assert_eq!(syntaxes().problems, Vec::<String>::new());
    }

    #[test]
    fn code_gets_its_colours() {
        let s = syntaxes();
        let ts = "interface A { n: number }\nexport const f = (a: A) => `x${a.n}`; // note";
        assert_eq!(token_of(&s, "typescript", ts, "interface"), Token::Keyword);
        assert_eq!(token_of(&s, "typescript", ts, "// note"), Token::Comment);
        assert_eq!(token_of(&s, "typescript", ts, "`x"), Token::String);
        assert_eq!(
            token_of(&s, "typescriptreact", "const a = <div id=\"q\">x</div>;", "div"),
            Token::Tag
        );
        assert_eq!(token_of(&s, "css", "a { color: red; }", "color"), Token::Property);
        assert_eq!(
            token_of(&s, "scss", "$a: 1px;\n.b { color: red; }", "color"),
            Token::Property
        );
        assert_eq!(
            token_of(&s, "markdown", "# Title\n\nsome `code`", "Title"),
            Token::Heading
        );
        assert_eq!(token_of(&s, "json", "{\"a\": 12}", "12"), Token::Number);
        assert_eq!(token_of(&s, "json", "{\"key\": 12}", "key"), Token::Property);
        assert_eq!(token_of(&s, "yaml", "a: true", "a"), Token::Property);
    }

    #[test]
    fn scripts_and_styles_in_a_page_are_read_too() {
        let s = syntaxes();
        let page = "<html><style>p { color: red }</style><script>const a = 1;</script></html>";
        assert_eq!(token_of(&s, "html", page, "const"), Token::Keyword);
        assert_eq!(token_of(&s, "html", page, "color"), Token::Property);
        let vue = "<script lang=\"ts\">let a: string;</script>\n<template><p :id=\"typeof b\" v-if=\"c\">{{ d ?? 12 }}</p></template>\n<style>q { color: red }</style>";
        for (word, token) in [
            ("let", Token::Keyword),
            ("string", Token::Type),
            ("typeof", Token::Keyword),
            ("v-if", Token::Keyword),
            ("12", Token::Number),
            ("color", Token::Property),
        ] {
            assert_eq!(token_of(&s, "vue", vue, word), token, "vue {word}");
        }
        let svelte = "<script>const a = 1;</script>\n{#if a > 12}<b class=\"x\">{typeof a}</b>{/if}\n<style>q { color: red }</style>";
        for (word, token) in [
            ("const", Token::Keyword),
            ("if", Token::Keyword),
            ("12", Token::Number),
            ("typeof", Token::Keyword),
            ("color", Token::Property),
        ] {
            assert_eq!(token_of(&s, "svelte", svelte, word), token, "svelte {word}");
        }
        let astro = "---\nconst a = 1;\n---\n<p title={typeof a}>{a ?? 12}</p>\n<style>q { color: red }</style>";
        for (word, token) in [
            ("const", Token::Keyword),
            ("typeof", Token::Keyword),
            ("12", Token::Number),
            ("color", Token::Property),
        ] {
            assert_eq!(token_of(&s, "astro", astro, word), token, "astro {word}");
        }
    }

    #[test]
    fn other_files_of_a_web_project_have_colours() {
        let s = syntaxes();
        let gql = "type A { n: Int! }\nquery Q($i: ID) { user(id: $i) { name } }";
        assert_eq!(token_of(&s, "graphql", gql, "type"), Token::Keyword);
        assert_eq!(token_of(&s, "graphql", gql, "Int"), Token::Type);
        assert_eq!(token_of(&s, "graphql", gql, "name"), Token::Property);
        let docker = "FROM node:24 AS base\nRUN echo \"x\"\n";
        assert_eq!(token_of(&s, "dockerfile", docker, "FROM"), Token::Keyword);
        let tf = "resource \"aws_vpc\" \"main\" {\n  cidr = \"10.0\"\n  on = true\n}\n";
        assert_eq!(token_of(&s, "terraform", tf, "resource"), Token::Keyword);
        assert_eq!(token_of(&s, "terraform", tf, "cidr"), Token::Property);
        assert_eq!(token_of(&s, "terraform", tf, "true"), Token::Keyword);
        let xml = "<?xml version=\"1.0\"?>\n<a id=\"q\"><!-- n --><b/></a>";
        assert_eq!(token_of(&s, "xml", xml, "id"), Token::Attribute);
        assert_eq!(token_of(&s, "xml", xml, "\"q"), Token::String);
    }

    #[test]
    fn the_structure_is_listed() {
        let s = syntaxes();
        let names = |lang: &str, text: &str| {
            let b = Buffer::new(text);
            let y = s.parse(lang, &b).expect("has a grammar");
            y.outline(b.rope())
                .into_iter()
                .map(|i| (i.name, i.depth))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            names(
                "typescript",
                "class A { m() {} }\nexport const f = () => 1;\nconst n = 2;"
            ),
            [("A".into(), 0), ("m".into(), 1), ("f".into(), 0), ("n".into(), 0)]
        );
        assert_eq!(
            names("html", "<main><p>x</p></main>"),
            [("main".into(), 0), ("p".into(), 1)]
        );
        // The keys of a .env file, with or without export, and not those in comments.
        assert_eq!(
            names(
                "dotenv",
                "# DB=old\nDB_URL=postgres://x\nexport PORT=3000\nNAME=\"my shop\"\n"
            ),
            [("DB_URL".into(), 0), ("PORT".into(), 0), ("NAME".into(), 0)]
        );
        assert_eq!(names("css", ".a .b { color: red }"), [(".a .b".into(), 0)]);
    }
}
