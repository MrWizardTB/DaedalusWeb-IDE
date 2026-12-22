//! Framework projects as the IDE writes them itself: the framework set up and ready,
//! then its packages installed in the Terminal. The versions and settings follow what
//! each framework's own generator writes today (create-vite 9.4 for Vite with
//! TypeScript); Express's generator is still on Express 4, so its starter is Express 5
//! as its documentation starts one.

use daedalus_ui::platform::ext::{ProjectInfo, Starter};
use serde_json::{Value, json};

use crate::page::escape;

pub fn vite() -> Starter {
    Starter {
        about: "Vite with TypeScript: a page, its styles and a counter",
        generator: "Asks: React, Vue, Svelte, Solid, Preact, Lit or TypeScript",
        files: vite_files,
        open: "src/main.ts",
    }
}

pub fn express() -> Starter {
    Starter {
        about: "Express 5: a server with a JSON route and a page in public",
        generator: "Express 4 with Pug pages; install its packages after it",
        files: express_files,
        open: "src/server.js",
    }
}

/// A string as JavaScript writes it.
fn js(s: &str) -> String {
    Value::from(s).to_string()
}

/// The commands of a package manager, to install and to start the project.
fn commands(manager: &str) -> (String, String) {
    match manager {
        "yarn" => ("yarn".into(), "yarn dev".into()),
        "pnpm" => ("pnpm install".into(), "pnpm dev".into()),
        "deno" => ("deno install".into(), "deno task dev".into()),
        m => (format!("{m} install"), format!("{m} run dev")),
    }
}

fn package_json(info: &ProjectInfo, rest: Value) -> String {
    let mut p = json!({
        "name": info.name,
        "version": "0.1.0",
        "private": true,
    });
    if !info.description.is_empty() {
        p["description"] = info.description.clone().into();
    }
    if !info.author.is_empty() {
        p["author"] = info.author.clone().into();
    }
    p["type"] = "module".into();
    if let (Some(to), Some(from)) = (p.as_object_mut(), rest.as_object()) {
        to.extend(from.clone());
    }
    serde_json::to_string_pretty(&p).unwrap_or_default() + "\n"
}

fn readme(info: &ProjectInfo, manager: &str, about: &str, at: &str) -> String {
    let (install, dev) = commands(manager);
    let description = if info.description.is_empty() {
        String::new()
    } else {
        format!("{}\n\n", info.description)
    };
    format!(
        "# {}\n\n{description}{about}\n\n## Run it\n\n```sh\n{install}\n{dev}\n```\n\nThen open {at}.\n",
        info.title
    )
}

fn vite_files(info: &ProjectInfo, manager: &str) -> Vec<(String, String)> {
    let package = package_json(
        info,
        json!({
            "scripts": {
                "dev": "vite",
                "build": "tsc && vite build",
                "preview": "vite preview"
            },
            "devDependencies": {
                "typescript": "~7.1.2",
                "vite": "^8.4.5"
            }
        }),
    );
    let title = escape(&info.title);
    let index = format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>{title}</title>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" src="/src/main.ts"></script>
  </body>
</html>
"#
    );
    let about = if info.description.is_empty() {
        "Edit src/main.ts and save: the page changes at once.".to_string()
    } else {
        info.description.clone()
    };
    let main = format!(
        r#"import './style.css'
import {{ setupCounter }} from './counter.ts'

const app = document.querySelector<HTMLDivElement>('#app')!
app.innerHTML = `
  <main>
    <h1></h1>
    <p class="about"></p>
    <button id="counter" type="button"></button>
    <p class="hint">Edit <code>src/main.ts</code> and save: the page changes at once.</p>
  </main>
`
app.querySelector('h1')!.textContent = {title}
app.querySelector('.about')!.textContent = {about}

setupCounter(app.querySelector<HTMLButtonElement>('#counter')!)
"#,
        title = js(&info.title),
        about = js(&about),
    );
    let counter = r#"export function setupCounter(button: HTMLButtonElement) {
  let count = 0
  const show = () => {
    button.textContent = `Clicked ${count} ${count === 1 ? 'time' : 'times'}`
  }
  button.addEventListener('click', () => {
    count += 1
    show()
  })
  show()
}
"#;
    let style = r#":root {
  font-family: system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif;
  line-height: 1.5;
  color-scheme: light dark;
  color: #1f2328;
  background: #ffffff;
}

@media (prefers-color-scheme: dark) {
  :root {
    color: #e6e6e6;
    background: #1e1f22;
  }
}

body {
  margin: 0;
}

main {
  max-width: 40rem;
  margin: 0 auto;
  padding: 4rem 1.5rem;
}

h1 {
  margin: 0 0 0.5rem;
  font-size: 2.25rem;
  line-height: 1.2;
}

.about {
  margin: 0 0 2rem;
  opacity: 0.8;
}

button {
  font: inherit;
  padding: 0.5rem 1rem;
  border: 1px solid currentColor;
  border-radius: 6px;
  background: transparent;
  color: inherit;
  cursor: pointer;
}

button:focus-visible {
  outline: 2px solid #3574f0;
  outline-offset: 2px;
}

.hint {
  margin-top: 2rem;
  font-size: 0.875rem;
  opacity: 0.7;
}
"#;
    // As create-vite writes it for TypeScript.
    let tsconfig = r#"{
  "compilerOptions": {
    "target": "es2023",
    "module": "esnext",
    "lib": ["ES2023", "DOM"],
    "types": ["vite/client"],
    "allowArbitraryExtensions": true,
    "skipLibCheck": true,

    /* Bundler mode */
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "verbatimModuleSyntax": true,
    "moduleDetection": "force",
    "noEmit": true,

    /* Linting */
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "erasableSyntaxOnly": true,
    "noFallthroughCasesInSwitch": true
  },
  "include": ["src"]
}
"#;
    let ignore = "node_modules\ndist\ndist-ssr\n*.local\n*.log\n.env\n.DS_Store\n";
    vec![
        ("package.json".into(), package),
        ("index.html".into(), index),
        ("src/main.ts".into(), main),
        ("src/counter.ts".into(), counter.into()),
        ("src/style.css".into(), style.into()),
        ("tsconfig.json".into(), tsconfig.into()),
        (".gitignore".into(), ignore.into()),
        (
            "README.md".into(),
            readme(
                info,
                manager,
                "Made with Vite and TypeScript.",
                "the address Vite prints",
            ),
        ),
    ]
}

fn express_files(info: &ProjectInfo, manager: &str) -> Vec<(String, String)> {
    let package = package_json(
        info,
        json!({
            "main": "src/server.js",
            "scripts": {
                "start": "node src/server.js",
                "dev": "node --watch src/server.js"
            },
            "dependencies": {
                "express": "^5.3.0"
            }
        }),
    );
    let server = format!(
        r#"import express from 'express'
import {{ fileURLToPath }} from 'node:url'

const app = express()
const port = Number(process.env.PORT) || 3000

app.use(express.json())
app.use(express.static(fileURLToPath(new URL('../public', import.meta.url))))

app.get('/api/hello', (req, res) => {{
  res.json({{ message: {message} }})
}})

app.use((req, res) => {{
  res.status(404).json({{ error: 'Not found' }})
}})

app.use((err, req, res, next) => {{
  console.error(err)
  res.status(500).json({{ error: 'Something went wrong' }})
}})

app.listen(port, () => {{
  console.log(`Listening on http://localhost:${{port}}`)
}})
"#,
        message = js(&format!("Hello from {}", info.title)),
    );
    let title = escape(&info.title);
    let about = if info.description.is_empty() {
        "This page comes from the public folder; the message below from the server.".to_string()
    } else {
        escape(&info.description)
    };
    let index = format!(
        r#"<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>{title}</title>
    <link rel="stylesheet" href="/style.css" />
  </head>
  <body>
    <main>
      <h1>{title}</h1>
      <p class="about">{about}</p>
      <p id="message">Asking the server…</p>
      <p class="hint">The server is <code>src/server.js</code>; this page is <code>public/index.html</code>.</p>
    </main>
    <script>
      fetch('/api/hello')
        .then((r) => r.json())
        .then((data) => {{ document.querySelector('#message').textContent = data.message }})
        .catch(() => {{ document.querySelector('#message').textContent = 'The server did not answer.' }})
    </script>
  </body>
</html>
"#
    );
    let style = r#":root {
  font-family: system-ui, -apple-system, 'Segoe UI', Roboto, sans-serif;
  line-height: 1.5;
  color-scheme: light dark;
  color: #1f2328;
  background: #ffffff;
}

@media (prefers-color-scheme: dark) {
  :root {
    color: #e6e6e6;
    background: #1e1f22;
  }
}

body {
  margin: 0;
}

main {
  max-width: 40rem;
  margin: 0 auto;
  padding: 4rem 1.5rem;
}

h1 {
  margin: 0 0 0.5rem;
  font-size: 2.25rem;
  line-height: 1.2;
}

.about {
  margin: 0 0 2rem;
  opacity: 0.8;
}

.hint {
  margin-top: 2rem;
  font-size: 0.875rem;
  opacity: 0.7;
}
"#;
    let ignore = "node_modules\n*.log\n.env\n.DS_Store\n";
    vec![
        ("package.json".into(), package),
        ("src/server.js".into(), server),
        ("public/index.html".into(), index),
        ("public/style.css".into(), style.into()),
        (".gitignore".into(), ignore.into()),
        (
            "README.md".into(),
            readme(info, manager, "A server made with Express.", "http://localhost:3000"),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> ProjectInfo {
        ProjectInfo::new("my-shop", "Shoes & \"socks\" </script>", "Mira `Sol`")
    }

    #[test]
    fn package_json_is_valid_and_keeps_the_project() {
        for files in [vite_files(&info(), "bun"), express_files(&info(), "npm")] {
            let (_, text) = files.iter().find(|(p, _)| p == "package.json").unwrap();
            let v: Value = serde_json::from_str(text).unwrap();
            assert_eq!(v["name"], "my-shop");
            assert_eq!(v["description"], "Shoes & \"socks\" </script>");
            assert_eq!(v["type"], "module");
            assert!(v["scripts"]["dev"].is_string());
        }
    }

    #[test]
    fn words_of_the_user_cannot_break_the_files() {
        let files = vite_files(&info(), "npm");
        let (_, main) = files.iter().find(|(p, _)| p == "src/main.ts").unwrap();
        assert!(main.contains(r#"textContent = "Shoes & \"socks\" </script>""#));
        let (_, html) = files.iter().find(|(p, _)| p == "index.html").unwrap();
        assert!(html.contains("<title>My Shop</title>"));
        let files = express_files(&info(), "npm");
        let (_, html) = files.iter().find(|(p, _)| p == "public/index.html").unwrap();
        assert!(html.contains("Shoes &amp; &quot;socks&quot; &lt;/script&gt;"));
        assert!(!html.contains("</script>\"") && html.matches("</script>").count() == 1);
        let (_, server) = files.iter().find(|(p, _)| p == "src/server.js").unwrap();
        assert!(server.contains(r#"message: "Hello from My Shop""#));
    }

    #[test]
    fn the_readme_uses_the_chosen_manager() {
        let readme = |m| {
            express_files(&info(), m)
                .into_iter()
                .find(|(p, _)| p == "README.md")
                .unwrap()
                .1
        };
        assert!(readme("bun").contains("bun install\nbun run dev"));
        assert!(readme("pnpm").contains("pnpm install\npnpm dev"));
        assert!(readme("deno").contains("deno task dev"));
    }
}
