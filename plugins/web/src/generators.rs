//! New projects made by each framework's own generator, as its documentation says
//! to start one, run in the Terminal so it can ask its questions. The IDE writes
//! no project of its own besides the empty one.

use daedalus_ui::platform::ext::{Generator, PackageManager};

pub fn managers() -> Vec<PackageManager> {
    vec![
        PackageManager {
            id: "npm",
            name: "npm",
            get: "npm comes with Node.js: nodejs.org",
        },
        PackageManager {
            id: "pnpm",
            name: "pnpm",
            get: "Install it from pnpm.io, or run: npm install --global pnpm",
        },
        PackageManager {
            id: "yarn",
            name: "Yarn",
            get: "Install it from yarnpkg.com, or run: npm install --global yarn",
        },
        PackageManager {
            id: "bun",
            name: "Bun",
            get: "Install it from bun.sh",
        },
        PackageManager {
            id: "deno",
            name: "Deno",
            get: "Install it from deno.com",
        },
    ]
}

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_string()).collect()
}

/// A `create-<package>` generator, with what follows the folder.
fn create(manager: &str, package: &str, more: &[&str]) -> Option<Vec<String>> {
    let mut args = match manager {
        // npm keeps for itself what comes before "--".
        "npm" => strings(&["create", &format!("{package}@latest"), "--", "."]),
        "pnpm" => strings(&["create", &format!("{package}@latest"), "."]),
        // Yarn 1 takes no version here, and always runs the newest.
        "yarn" | "bun" => strings(&["create", package, "."]),
        "deno" => strings(&["run", "-A", &format!("npm:create-{package}@latest"), "."]),
        _ => return None,
    };
    args.extend(more.iter().map(|s| (*s).to_string()));
    Some(args)
}

/// A program from a package, run once without installing it.
fn exec(manager: &str, package: &str, args: &[&str]) -> Option<Vec<String>> {
    let latest = format!("{package}@latest");
    let mut out = match manager {
        "npm" => strings(&["exec", "--yes", "--", &latest]),
        "pnpm" => strings(&["dlx", &latest]),
        "bun" => strings(&["x", &latest]),
        "deno" => strings(&["run", "-A", &format!("npm:{latest}")]),
        // Yarn 1 cannot run a package's program without installing it.
        _ => return None,
    };
    out.extend(args.iter().map(|s| (*s).to_string()));
    Some(out)
}

pub fn all() -> Vec<Generator> {
    vec![
        Generator {
            id: "vite",
            name: "Vite",
            description: "A page or app with React, Vue, Svelte, Solid, Preact, Lit, or plain TypeScript: it asks which.",
            icon: "vite",
            site: "https://vite.dev/guide/",
            command: |m, _| create(m, "vite", &[]),
        },
        Generator {
            id: "nextjs",
            name: "Next.js",
            description: "React, with pages made on the server.",
            icon: "nextjs",
            site: "https://nextjs.org/docs/app/getting-started/installation",
            command: |m, _| create(m, "next-app", &[]),
        },
        Generator {
            id: "nuxt",
            name: "Nuxt",
            description: "Vue, with pages made on the server.",
            icon: "nuxt",
            site: "https://nuxt.com/docs/getting-started/installation",
            // The folder is new and empty, but it exists: Nuxt wants to be told it may use it.
            command: |m, _| create(m, "nuxt", &["--force"]),
        },
        Generator {
            id: "sveltekit",
            name: "SvelteKit",
            description: "Svelte, with pages made on the server.",
            icon: "svelte",
            site: "https://svelte.dev/docs/kit/creating-a-project",
            command: |m, _| exec(m, "sv", &["create", "."]),
        },
        Generator {
            id: "astro",
            name: "Astro",
            description: "Sites made mostly of content: pages, blogs, documentation.",
            icon: "astro",
            site: "https://docs.astro.build/en/install-and-setup/",
            command: |m, _| create(m, "astro", &[]),
        },
        Generator {
            id: "angular",
            name: "Angular",
            description: "Angular, with its own command line.",
            icon: "angular",
            site: "https://angular.dev/tools/cli/setup-local",
            command: |m, name| {
                let mut args = exec(m, "@angular/cli", &["new", name, "--directory", "."])?;
                if m != "npm" && m != "deno" {
                    args.push(format!("--package-manager={m}"));
                }
                Some(args)
            },
        },
        Generator {
            id: "vue",
            name: "Vue",
            description: "Vue with Vite, and what it asks for: TypeScript, a router, tests.",
            icon: "vue",
            site: "https://vuejs.org/guide/quick-start.html",
            command: |m, _| create(m, "vue", &[]),
        },
        Generator {
            id: "react-router",
            name: "React Router",
            description: "React, with React Router as its framework.",
            icon: "react",
            site: "https://reactrouter.com/start/framework/installation",
            command: |m, _| create(m, "react-router", &[]),
        },
        Generator {
            id: "expo",
            name: "Expo",
            description: "React Native apps for phones, that also build for the web.",
            icon: "expo",
            site: "https://docs.expo.dev/get-started/create-a-project/",
            command: |m, _| create(m, "expo-app", &[]),
        },
        Generator {
            id: "solid",
            name: "Solid",
            description: "Solid, or SolidStart for pages made on the server: it asks which.",
            icon: "javascript",
            site: "https://docs.solidjs.com/quick-start",
            command: |m, _| create(m, "solid", &[]),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(id: &str, m: &str) -> Option<String> {
        let g = all().into_iter().find(|g| g.id == id).unwrap();
        (g.command)(m, "shop").map(|a| a.join(" "))
    }

    #[test]
    fn commands_are_as_the_tools_take_them() {
        assert_eq!(line("vite", "npm").unwrap(), "create vite@latest -- .");
        assert_eq!(line("vite", "pnpm").unwrap(), "create vite@latest .");
        assert_eq!(line("vite", "yarn").unwrap(), "create vite .");
        assert_eq!(line("vite", "bun").unwrap(), "create vite .");
        assert_eq!(line("vite", "deno").unwrap(), "run -A npm:create-vite@latest .");
        assert_eq!(line("nuxt", "npm").unwrap(), "create nuxt@latest -- . --force");
        assert_eq!(line("sveltekit", "npm").unwrap(), "exec --yes -- sv@latest create .");
        assert_eq!(line("sveltekit", "bun").unwrap(), "x sv@latest create .");
        assert_eq!(line("sveltekit", "yarn"), None);
        assert_eq!(
            line("angular", "pnpm").unwrap(),
            "dlx @angular/cli@latest new shop --directory . --package-manager=pnpm"
        );
    }

    #[test]
    fn every_generator_runs_with_npm() {
        for g in all() {
            assert!((g.command)("npm", "shop").is_some(), "{}", g.id);
        }
    }
}
