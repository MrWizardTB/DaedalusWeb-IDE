//! The picture a place names (`src="logo.png"`, `url(bg.jpg)`, an import), shown when
//! the mouse rests on it.

use std::path::{Path, PathBuf};

use daedalus_ui::editor::Editor;
use daedalus_ui::ext::Extensions;
use daedalus_ui::ide::Ide;

/// The kinds the editor can draw.
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "gif", "svg", "webp"];

pub fn register(x: &mut Extensions) {
    x.pictures.push(picture_at);
}

fn picture_at(ide: &Ide, ed: &Editor, pos: usize) -> Option<PathBuf> {
    let (l, col) = ed.buffer.line_col(pos);
    let line = ed.buffer.line_text(l);
    let name = named_at(&line, col)?;
    let root = ide.project.as_ref().map(|p| p.root.as_path());
    resolve(&name, ed.path.parent()?, root)
}

/// The text between the quotes, or the brackets of `url(…)`, around `col` (in letters, as
/// the editor counts), if it names a picture.
fn named_at(line: &str, col: usize) -> Option<String> {
    let col = line.char_indices().nth(col).map_or(line.len(), |c| c.0);
    let open = line[..col].rfind(['"', '\'', '`', '('])?;
    let opener = line.as_bytes()[open];
    let close_char = if opener == b'(' { ')' } else { opener as char };
    let close = open + 1 + line[open + 1..].find(close_char)?;
    if close < col {
        return None;
    }
    let inner = line[open + 1..close].trim().trim_matches(['"', '\'']);
    let path = inner.split(['?', '#']).next()?;
    let ext = Path::new(path).extension()?.to_str()?.to_ascii_lowercase();
    (PICTURES.contains(&ext.as_str()) && !path.contains("://") && !path.starts_with("data:")).then(|| path.to_string())
}

/// Next to the file, from the project's root for "/…" (and its `public` folder, where
/// most tools serve those from), or through `@/` and `~/` to `src`.
fn resolve(name: &str, dir: &Path, root: Option<&Path>) -> Option<PathBuf> {
    let mut tries = Vec::new();
    if let Some(rest) = name.strip_prefix('/') {
        if let Some(r) = root {
            tries.push(r.join("public").join(rest));
            tries.push(r.join(rest));
        }
    } else if let Some(rest) = name.strip_prefix("@/").or_else(|| name.strip_prefix("~/")) {
        if let Some(r) = root {
            tries.push(r.join("src").join(rest));
        }
    } else {
        tries.push(dir.join(name));
    }
    tries.into_iter().find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_found_by_what_names_them() {
        let line = r#"<img src="img/logo.png" alt="logo">"#;
        assert_eq!(named_at(line, 14).as_deref(), Some("img/logo.png"));
        assert_eq!(named_at(line, 30), None);
        assert_eq!(named_at("background: url(bg.jpg?v=2);", 18).as_deref(), Some("bg.jpg"));
        assert_eq!(
            named_at("background: url('/hero.webp');", 20).as_deref(),
            Some("/hero.webp")
        );
        assert_eq!(
            named_at("import logo from './logo.svg';", 22).as_deref(),
            Some("./logo.svg")
        );
        assert_eq!(named_at(r#"<a href="page.html">"#, 12), None);
        assert_eq!(named_at(r#"<img src="https://x.org/a.png">"#, 14), None);
    }

    #[test]
    fn places_are_counted_in_letters() {
        // The editor gives the column in letters; letters of several bytes come before.
        let line = r#"— 🙂 é <img src="a.png">"#;
        let col = line.chars().position(|c| c == 'a').expect("a");
        assert_eq!(named_at(line, col).as_deref(), Some("a.png"));
        for col in 0..line.chars().count() + 2 {
            named_at(line, col);
        }
        assert_eq!(named_at("— Hello", 3), None);
    }

    #[test]
    fn root_paths_are_looked_for_in_public() {
        let root = std::env::temp_dir().join(format!("daedalus-pictures-{}", std::process::id()));
        std::fs::create_dir_all(root.join("public")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("public/logo.svg"), "<svg/>").unwrap();
        std::fs::write(root.join("src/a.png"), "x").unwrap();
        assert_eq!(
            resolve("/logo.svg", &root.join("src"), Some(&root)),
            Some(root.join("public/logo.svg"))
        );
        assert_eq!(
            resolve("./a.png", &root.join("src"), Some(&root)),
            Some(root.join("src/./a.png"))
        );
        assert_eq!(resolve("@/a.png", &root, Some(&root)), Some(root.join("src/a.png")));
        assert_eq!(resolve("none.png", &root, Some(&root)), None);
        std::fs::remove_dir_all(&root).ok();
    }
}
