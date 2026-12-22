//! The IDE's own template: a web page of HTML, CSS and JavaScript, written from what
//! New Project knows of the project, in the look of Daedalus. Nothing to install.

use daedalus_ui::platform::ext::{ProjectInfo, Template};

pub fn templates() -> Vec<Template> {
    vec![Template {
        id: "daedalus-page",
        name: "HTML Page",
        description: "A web page in HTML, CSS and JavaScript, written by Daedalus with the project's name, description and author. Dark and light, nothing to install: open index.html in a browser.",
        icon: "html",
        files,
        open: "index.html",
    }]
}

/// Text that is safe inside HTML, also in an attribute.
pub(crate) fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// One or two letters for the project's mark.
fn initials(title: &str) -> String {
    let letters: String = title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect();
    if letters.is_empty() {
        "P".into()
    } else {
        letters.to_uppercase()
    }
}

fn files(info: &ProjectInfo) -> Vec<(String, String)> {
    let title = if info.title.is_empty() {
        info.name.clone()
    } else {
        info.title.clone()
    };
    let about = if info.description.is_empty() {
        "Say here, in one sentence, what this project is and who it is for.".to_string()
    } else {
        info.description.clone()
    };
    let owner = if info.author.is_empty() {
        title.clone()
    } else {
        info.author.clone()
    };
    let (t, a, o) = (escape(&title), escape(&about), escape(&owner));
    let author_meta = if info.author.is_empty() {
        String::new()
    } else {
        format!("\n    <meta name=\"author\" content=\"{o}\">")
    };
    let mark = escape(&initials(&title));
    let year = info.year;
    let html = format!(
        r##"<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>{t}</title>
    <meta name="description" content="{a}">{author_meta}
    <link rel="stylesheet" href="styles.css">
    <script src="main.js" defer></script>
  </head>
  <body>
    <header class="top">
      <span class="mark" aria-hidden="true">{mark}</span>
      <span class="name">{t}</span>
      <button class="theme" type="button" aria-pressed="false">Light</button>
    </header>

    <main>
      <section class="hero">
        <h1>{t}</h1>
        <p class="about">{a}</p>
        <a class="button" href="#start">Start building</a>
      </section>

      <section id="start" class="start">
        <h2>Start here</h2>
        <ol class="steps">
          <li><code>index.html</code><span>The words of the page and its parts.</span></li>
          <li><code>styles.css</code><span>Colours, type and layout, for dark and light.</span></li>
          <li><code>main.js</code><span>What the page does: here, the theme button.</span></li>
        </ol>
      </section>
    </main>

    <footer class="foot">
      <span>&copy; <span data-year>{year}</span> {o}</span>
      <span>Made with Daedalus Web</span>
    </footer>
  </body>
</html>
"##
    );
    let css = r#"/* Dark first; light when the system or the theme button asks for it. */
:root {
  --ground: #151618;
  --card: #202124;
  --line: #3b3d43;
  --text: #ffffff;
  --soft: #c3c5ca;
  --focus: #e8b04b;
  --main: #ffffff;
  --on-main: #151618;
  --round: 18px;
  color-scheme: dark;
}

:root[data-theme="light"] {
  --ground: #f5f1e8;
  --card: #ebe5d8;
  --line: #d3cbbb;
  --text: #151618;
  --soft: #55575d;
  --focus: #9a6a10;
  --main: #151618;
  --on-main: #ffffff;
  color-scheme: light;
}

* { box-sizing: border-box; }

body {
  margin: 0;
  min-height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--ground);
  color: var(--text);
  font: 400 1rem/1.6 "Albert Sans", system-ui, -apple-system, "Segoe UI", sans-serif;
}

:focus-visible { outline: 2px solid var(--focus); outline-offset: 3px; }

.top, main, .foot {
  width: min(100% - 40px, 960px);
  margin-inline: auto;
}

.top {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 24px 0;
}

.mark {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  border-radius: 10px;
  background: var(--card);
  border: 1px solid var(--line);
  font-weight: 600;
  font-size: 0.85rem;
}

.name { font-weight: 500; }

.theme {
  margin-left: auto;
  padding: 6px 16px;
  border-radius: 999px;
  border: 1px solid var(--line);
  background: transparent;
  color: var(--text);
  font: inherit;
  font-size: 0.875rem;
  cursor: pointer;
}

.theme:hover { background: var(--card); }

main { flex: 1; }

.hero { padding: clamp(48px, 12vh, 140px) 0 64px; }

h1, h2 {
  margin: 0;
  font-weight: 300;
  line-height: 1.14;
  letter-spacing: 0.035em;
  text-transform: uppercase;
  text-wrap: balance;
}

h1 { font-size: clamp(2.5rem, 7vw, 5rem); }

h2 { font-size: clamp(1.5rem, 3vw, 2rem); }

.about {
  max-width: 34em;
  margin: 24px 0 36px;
  color: var(--soft);
  font-size: 1.125rem;
}

.button {
  display: inline-block;
  padding: 12px 26px;
  border-radius: 999px;
  background: var(--main);
  color: var(--on-main);
  font-weight: 500;
  text-decoration: none;
}

.start {
  padding: 40px;
  margin-bottom: 64px;
  border-radius: var(--round);
  background: var(--card);
}

.steps {
  display: grid;
  gap: 16px;
  margin: 28px 0 0;
  padding: 0;
  list-style: none;
  counter-reset: step;
}

.steps li {
  display: grid;
  grid-template-columns: 2.5rem 9rem 1fr;
  align-items: baseline;
  gap: 12px;
  padding-top: 16px;
  border-top: 1px solid var(--line);
  counter-increment: step;
}

.steps li::before { content: counter(step); color: var(--soft); }

.steps span { color: var(--soft); }

code { font: 0.95rem "JetBrains Mono", ui-monospace, monospace; }

.foot {
  display: flex;
  flex-wrap: wrap;
  justify-content: space-between;
  gap: 8px;
  padding: 24px 0 32px;
  border-top: 1px solid var(--line);
  color: var(--soft);
  font-size: 0.875rem;
}

@media (max-width: 640px) {
  .start { padding: 24px; }
  .steps li { grid-template-columns: 2rem 1fr; }
  .steps span { grid-column: 2; }
}
"#
    .to_string();
    let js = r#"// The theme button: dark or light, kept for the next visit. Without a choice of
// its own, the page follows the system.
const root = document.documentElement;
const button = document.querySelector(".theme");
const saved = localStorage.getItem("theme");
const systemLight = window.matchMedia("(prefers-color-scheme: light)");

function show(theme) {
  root.dataset.theme = theme;
  const light = theme === "light";
  button.textContent = light ? "Dark" : "Light";
  button.setAttribute("aria-pressed", String(light));
  button.setAttribute("aria-label", light ? "Switch to the dark theme" : "Switch to the light theme");
}

show(saved ?? (systemLight.matches ? "light" : "dark"));

systemLight.addEventListener("change", (e) => {
  if (!localStorage.getItem("theme")) show(e.matches ? "light" : "dark");
});

button.addEventListener("click", () => {
  const next = root.dataset.theme === "light" ? "dark" : "light";
  localStorage.setItem("theme", next);
  show(next);
});

// The year in the footer stays right in the years to come.
document.querySelector("[data-year]").textContent = new Date().getFullYear();
"#
    .to_string();
    let by = if info.author.is_empty() {
        String::new()
    } else {
        format!("\nBy {}.\n", info.author)
    };
    let readme = format!(
        "# {title}\n\n{about}\n{by}\n## Run it\n\nOpen `index.html` in a browser, or use the browser buttons in the corner of the editor in Daedalus Web. There is nothing to install.\n\n## Files\n\n- `index.html`: the words of the page and its parts\n- `styles.css`: colours, type and layout, for dark and light\n- `main.js`: what the page does\n"
    );
    vec![
        ("index.html".into(), html),
        ("styles.css".into(), css),
        ("main.js".into(), js),
        ("README.md".into(), readme),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_made_from_the_project_and_what_was_typed_is_safe() {
        let mut info = ProjectInfo::new("my-shop", "Shoes & <socks>", "Ada \"A\" L.");
        info.year = 2026;
        let all = files(&info);
        let names: Vec<&str> = all.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(names, ["index.html", "styles.css", "main.js", "README.md"]);
        let html = &all[0].1;
        assert!(html.contains("<title>My Shop</title>"));
        assert!(html.contains("Shoes &amp; &lt;socks&gt;"));
        assert!(html.contains(r#"content="Ada &quot;A&quot; L.""#));
        assert!(html.contains("&copy; <span data-year>2026</span> Ada &quot;A&quot; L."));
        assert!(html.contains(r#"<span class="mark" aria-hidden="true">MS</span>"#));
        assert!(all[3].1.starts_with("# My Shop\n\nShoes & <socks>\n"));
        // Without a description or an author, the page still reads well.
        let bare = files(&ProjectInfo::new("site", "", ""));
        assert!(bare[0].1.contains("Say here, in one sentence"));
        assert!(!bare[0].1.contains("name=\"author\""));
    }
}
