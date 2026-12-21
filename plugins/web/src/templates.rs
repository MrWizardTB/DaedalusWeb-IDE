//! Starters for new projects.

use daedalus_ui::platform::ext::Template;

const IGNORE: &str =
    "node_modules/\ndist/\n.next/\n.nuxt/\n.output/\n.astro/\n.angular/\n.expo/\n.env\n.env.local\n*.log\n";

const STYLE: &str = r":root {
  color-scheme: light dark;
  font-family: system-ui, sans-serif;
  line-height: 1.5;
}

body {
  max-width: 40rem;
  margin: 4rem auto;
  padding: 0 1rem;
}

button {
  padding: 0.5rem 1rem;
  font: inherit;
  cursor: pointer;
}
";

fn files(list: &[(&str, &str)], name: &str) -> Vec<(String, String)> {
    let id: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let id = id.trim_matches('-');
    let id = if id.is_empty() { "app" } else { id };
    let safe = name.replace('&', "&amp;").replace('<', "&lt;");
    list.iter()
        .map(|(p, t)| ((*p).into(), t.replace("%ID%", id).replace("%NAME%", &safe)))
        .collect()
}

const PAGE_JS: &str = r##"const button = document.querySelector("#count");
let count = 0;

button.addEventListener("click", () => {
  count += 1;
  button.textContent = `Clicked ${count} times`;
});
"##;

fn page(name: &str) -> Vec<(String, String)> {
    let html = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>%NAME%</title>
  <link rel="stylesheet" href="style.css">
</head>
<body>
  <h1>%NAME%</h1>
  <p>Change this page and save: the browser follows.</p>
  <button type="button" id="count">Click me</button>
  <script type="module" src="main.js"></script>
</body>
</html>
"#;
    files(
        &[
            ("index.html", html),
            ("style.css", STYLE),
            ("main.js", PAGE_JS),
            (".gitignore", IGNORE),
        ],
        name,
    )
}

const VITE_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>%NAME%</title>
</head>
<body>
  <div id="app"></div>
  <script type="module" src="/src/%MAIN%"></script>
</body>
</html>
"#;

const TSCONFIG: &str = r#"{
  "compilerOptions": {
    "target": "ES2023",
    "lib": ["ES2023", "DOM", "DOM.Iterable"],
    "module": "ESNext",
    "moduleResolution": "bundler",
    "types": ["vite/client"],
    "allowImportingTsExtensions": true,
    "moduleDetection": "force",
    "noEmit": true,
    "strict": true,
    "noUnusedLocals": true,
    "noUnusedParameters": true,
    "skipLibCheck": true
  },
  "include": ["src"]
}
"#;

fn typescript(name: &str) -> Vec<(String, String)> {
    let package = r#"{
  "name": "%ID%",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc && vite build",
    "preview": "vite preview"
  },
  "devDependencies": {
    "typescript": "^6.0.3",
    "vite": "^8.4.5"
  }
}
"#;
    let main = r##"import "./style.css";

const app = document.querySelector<HTMLDivElement>("#app");
if (!app) throw new Error("The page has no #app");

app.innerHTML = `
  <h1>Hello</h1>
  <button type="button" id="count">Click me</button>
`;

const button = app.querySelector<HTMLButtonElement>("#count");
let count = 0;

button?.addEventListener("click", () => {
  count += 1;
  button.textContent = `Clicked ${count} times`;
});
"##;
    let html = VITE_HTML.replace("%MAIN%", "main.ts");
    files(
        &[
            ("index.html", &html),
            ("package.json", package),
            ("tsconfig.json", TSCONFIG),
            ("src/main.ts", main),
            ("src/style.css", STYLE),
            (".gitignore", IGNORE),
        ],
        name,
    )
}

fn react(name: &str) -> Vec<(String, String)> {
    let package = r#"{
  "name": "%ID%",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc && vite build",
    "preview": "vite preview"
  },
  "dependencies": {
    "react": "^19.3.1",
    "react-dom": "^19.3.1"
  },
  "devDependencies": {
    "@types/react": "^19.3.4",
    "@types/react-dom": "^19.3.0",
    "@vitejs/plugin-react": "^6.3.1",
    "typescript": "^6.0.3",
    "vite": "^8.4.5"
  }
}
"#;
    let config = r#"import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
});
"#;
    let main = r##"import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import "./style.css";

const root = document.querySelector("#app");
if (!root) throw new Error("The page has no #app");

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
"##;
    let app = r#"import { useState } from "react";

export function App() {
  const [count, setCount] = useState(0);

  return (
    <main>
      <h1>Hello</h1>
      <button type="button" onClick={() => setCount(count + 1)}>
        Clicked {count} times
      </button>
    </main>
  );
}
"#;
    let html = VITE_HTML.replace("%MAIN%", "main.tsx");
    let tsconfig = TSCONFIG.replace("    \"noEmit\"", "    \"jsx\": \"react-jsx\",\n    \"noEmit\"");
    files(
        &[
            ("index.html", &html),
            ("package.json", package),
            ("tsconfig.json", &tsconfig),
            ("vite.config.ts", config),
            ("src/main.tsx", main),
            ("src/App.tsx", app),
            ("src/style.css", STYLE),
            (".gitignore", IGNORE),
        ],
        name,
    )
}

fn node(name: &str) -> Vec<(String, String)> {
    let package = r#"{
  "name": "%ID%",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "main": "server.js",
  "scripts": {
    "start": "node server.js",
    "dev": "node --watch server.js",
    "test": "node --test"
  }
}
"#;
    let server = r#"import { createServer } from "node:http";
import { greet } from "./greet.js";

const port = Number(process.env.PORT ?? 3000);

const server = createServer((request, response) => {
  const url = new URL(request.url ?? "/", `http://localhost:${port}`);
  const name = url.searchParams.get("name") ?? "world";
  response.setHeader("Content-Type", "application/json");
  response.end(JSON.stringify({ message: greet(name) }));
});

server.listen(port, () => {
  console.log(`Listening on http://localhost:${port}/?name=you`);
});
"#;
    // With it, usages and renames see every file, not only the open ones.
    let config = r#"{
  "compilerOptions": {
    "target": "ES2023",
    "module": "NodeNext",
    "checkJs": true
  },
  "exclude": ["node_modules"]
}
"#;
    let greet = r"/** @param {string} name */
export function greet(name) {
  return `Hello, ${name}!`;
}
";
    let test = r#"import assert from "node:assert/strict";
import { test } from "node:test";
import { greet } from "./greet.js";

test("greets by name", () => {
  assert.equal(greet("Ada"), "Hello, Ada!");
});
"#;
    files(
        &[
            ("package.json", package),
            ("jsconfig.json", config),
            ("server.js", server),
            ("greet.js", greet),
            ("greet.test.js", test),
            (".gitignore", IGNORE),
        ],
        name,
    )
}

/// The files of a folder in `starters/`, with what they all share.
macro_rules! starter {
    ($name:ident, $dir:literal, $style:literal, [$($file:literal),+ $(,)?]) => {
        fn $name(name: &str) -> Vec<(String, String)> {
            let mut list = vec![$(($file, include_str!(concat!("../starters/", $dir, "/", $file)))),+];
            if !$style.is_empty() {
                list.push(($style, STYLE));
            }
            list.push((".gitignore", IGNORE));
            files(&list, name)
        }
    };
}

starter!(
    vue,
    "vue",
    "src/style.css",
    [
        "index.html",
        "package.json",
        "tsconfig.json",
        "vite.config.ts",
        "src/main.ts",
        "src/App.vue"
    ]
);
starter!(
    nuxt,
    "nuxt",
    "app/assets/style.css",
    [
        "package.json",
        "nuxt.config.ts",
        "tsconfig.json",
        "app/app.vue",
        "server/api/hello.ts"
    ]
);
starter!(
    next,
    "next",
    "app/style.css",
    [
        "package.json",
        "tsconfig.json",
        "next-env.d.ts",
        "app/layout.tsx",
        "app/page.tsx",
        "app/counter.tsx"
    ]
);
starter!(
    svelte,
    "svelte",
    "src/style.css",
    [
        "index.html",
        "package.json",
        "tsconfig.json",
        "vite.config.ts",
        "src/main.ts",
        "src/App.svelte"
    ]
);
starter!(
    astro,
    "astro",
    "src/style.css",
    [
        "package.json",
        "astro.config.mjs",
        "tsconfig.json",
        "src/layouts/Layout.astro",
        "src/pages/index.astro"
    ]
);
starter!(
    angular,
    "angular",
    "src/style.css",
    [
        "package.json",
        "angular.json",
        "tsconfig.json",
        "src/index.html",
        "src/main.ts",
        "src/app/app.ts",
        "src/app/app.html"
    ]
);
starter!(
    react_native,
    "react-native",
    "",
    ["package.json", "app.json", "index.js", "tsconfig.json", "App.tsx"]
);
starter!(
    tailwind,
    "tailwind",
    "",
    [
        "index.html",
        "package.json",
        "tsconfig.json",
        "vite.config.ts",
        "src/main.ts",
        "src/style.css"
    ]
);
starter!(deno, "deno", "", ["deno.json", "main.ts", "greet.ts", "greet_test.ts"]);

pub fn all() -> Vec<Template> {
    vec![
        Template {
            id: "page",
            name: "Web Page",
            description: "One page with its style and script. Needs nothing else: run it and it opens in your browser.",
            icon: "html",
            files: page,
            open: "index.html",
        },
        Template {
            id: "typescript",
            name: "TypeScript App",
            description: "TypeScript with Vite. Install its packages from the Packages window, then run dev.",
            icon: "typescript",
            files: typescript,
            open: "src/main.ts",
        },
        Template {
            id: "react",
            name: "React App",
            description: "React and TypeScript with Vite. Install its packages from the Packages window, then run dev.",
            icon: "react",
            files: react,
            open: "src/App.tsx",
        },
        Template {
            id: "nextjs",
            name: "Next.js App",
            description: "React with pages made on the server. Install its packages from the Packages window, then run dev.",
            icon: "nextjs",
            files: next,
            open: "app/page.tsx",
        },
        Template {
            id: "vue",
            name: "Vue App",
            description: "Vue and TypeScript with Vite. Install its packages from the Packages window, then run dev.",
            icon: "vue",
            files: vue,
            open: "src/App.vue",
        },
        Template {
            id: "nuxt",
            name: "Nuxt App",
            description: "Vue with pages made on the server. Install its packages from the Packages window, then run dev.",
            icon: "nuxt",
            files: nuxt,
            open: "app/app.vue",
        },
        Template {
            id: "svelte",
            name: "Svelte App",
            description: "Svelte and TypeScript with Vite. Install its packages from the Packages window, then run dev.",
            icon: "svelte",
            files: svelte,
            open: "src/App.svelte",
        },
        Template {
            id: "astro",
            name: "Astro Site",
            description: "A site of mostly plain pages. Install its packages from the Packages window, then run dev.",
            icon: "astro",
            files: astro,
            open: "src/pages/index.astro",
        },
        Template {
            id: "angular",
            name: "Angular App",
            description: "Angular and TypeScript. Install its packages from the Packages window, then run dev.",
            icon: "angular",
            files: angular,
            open: "src/app/app.ts",
        },
        Template {
            id: "tailwind",
            name: "Tailwind CSS Page",
            description: "Tailwind CSS and TypeScript with Vite. Install its packages from the Packages window, then run dev.",
            icon: "tailwind",
            files: tailwind,
            open: "src/main.ts",
        },
        Template {
            id: "react-native",
            name: "React Native App",
            description: "For phones, with Expo. Install its packages from the Packages window, then run start.",
            icon: "expo",
            files: react_native,
            open: "App.tsx",
        },
        Template {
            id: "node",
            name: "Node.js Server",
            description: "A small web server and a test. Needs Node.js, and no packages.",
            icon: "nodejs",
            files: node,
            open: "server.js",
        },
        Template {
            id: "deno",
            name: "Deno Server",
            description: "A small web server and a test. Needs Deno, which you install yourself.",
            icon: "deno",
            files: deno,
            open: "main.ts",
        },
        Template {
            id: "empty",
            name: "Empty Project",
            description: "Only a folder.",
            icon: "folder",
            files: |_| Vec::new(),
            open: "",
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_starter_is_whole() {
        for t in all() {
            let list = (t.files)("My <App> & Co");
            assert!(t.open.is_empty() || list.iter().any(|f| f.0 == t.open), "{}", t.id);
            for (path, text) in &list {
                assert!(
                    !text.contains("%NAME%") && !text.contains("%ID%") && !text.contains("%MAIN%"),
                    "{path}"
                );
                if path.ends_with(".json") {
                    let v: serde_json::Value = serde_json::from_str(text).expect(path);
                    assert!(path != "package.json" || v["name"] == "my--app----co", "{}", v["name"]);
                }
                if path == "index.html" {
                    assert!(!text.contains("<App>"), "the name is written as text");
                }
            }
        }
    }
}
