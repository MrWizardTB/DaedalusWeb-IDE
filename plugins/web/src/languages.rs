//! The languages of the web, and the icons of their files.

use std::sync::Arc;

use daedalus_ui::icons;
use daedalus_ui::platform::ext::{FileIcon, FileType, Language, Registry};

use crate::{emmet, markup};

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
        html("vue", "Vue", &["vue"], icon!("vue")),
        html("svelte", "Svelte", &["svelte"], icon!("svelte")),
        html("astro", "Astro", &["astro"], icon!("astro")),
        Language {
            on_type: Some(markup::xml),
            expand: None,
            injections: String::new(),
            ..html("xml", "XML", &["xml", "svg", "xsl", "rss", "plist"], icon!("xml"))
        },
        css("css", "CSS", &["css"], icon!("css")),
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
            ],
            line_comment: Some("#"),
            icon: Some(icon!("env")),
            ..Language::default()
        },
    ]
}

pub fn register(r: &mut Registry) {
    r.languages.extend(all().into_iter().map(Arc::new));
    let named = |file_names: &'static [&'static str], icon: FileIcon| FileType {
        extensions: &[],
        file_names,
        icon,
    };
    r.file_types.extend([
        named(
            &["package.json", "package-lock.json", ".npmrc", ".nvmrc"],
            icon!("nodejs"),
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
        FileType {
            extensions: &["graphql", "gql"],
            file_names: &[],
            icon: icon!("graphql"),
        },
    ]);
    // For menus and lists, by name.
    for i in [
        icon!("nodejs"),
        icon!("html"),
        icon!("react"),
        icon!("typescript"),
        icon!("javascript"),
        icon!("vite"),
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
        let vue = "<script lang=\"ts\">let a: string;</script>";
        assert_eq!(token_of(&s, "vue", vue, "let"), Token::Keyword);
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
        assert_eq!(names("css", ".a .b { color: red }"), [(".a .b".into(), 0)]);
    }
}
