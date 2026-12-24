//! Everything about the web: languages, language servers, Node.js, npm,
//! browsers and starters for new projects.

mod browsers;
mod colors;
mod emmet;
mod generators;
mod http;
mod inspector;
mod languages;
mod lexers;
mod live;
mod markup;
mod npm;
mod packages;
mod page;
mod pictures;
mod runs;
pub mod servers;
mod snippets;
mod starters;
mod testing;

use daedalus_ui::ext::{Extensions, Plugin, Preview};

pub use live::{SERVE, serve};

pub struct Web;

impl Plugin for Web {
    fn id(&self) -> &'static str {
        "web"
    }
    fn name(&self) -> &'static str {
        "Web"
    }
    fn description(&self) -> &'static str {
        "HTML, CSS, JavaScript and TypeScript with their frameworks; npm, Node.js and tests; pages in the browser; HTTP requests."
    }
    fn logo(&self) -> Option<&'static [u8]> {
        Some(include_bytes!("../logo.svg"))
    }
    fn category(&self) -> &'static str {
        "Languages & Frameworks"
    }
    fn register(&self, x: &mut Extensions) {
        languages::register(&mut x.core);
        x.core.servers.extend(servers::all());
        x.core.formatters.extend(servers::formatters());
        x.core.run_types.extend(runs::all());
        x.core.generators.extend(generators::all());
        x.core.generator_more.extend(generators::more());
        x.core.runtimes.push(generators::runtimes());
        x.core.templates.extend(page::templates());
        x.core.package_managers.extend(generators::managers());
        x.core.live_templates.extend(snippets::templates());
        x.settings.push(generators::settings_page());
        // The Node.js that comes with Daedalus Web, for computers without one.
        x.core.bundled_path.push("node");
        x.core.generated_dirs.extend([
            "node_modules",
            "dist",
            "build",
            "out",
            ".next",
            ".nuxt",
            ".svelte-kit",
            ".astro",
            ".vite",
            ".turbo",
            ".cache",
            "coverage",
        ]);
        browsers::register(x);
        packages::register(x);
        npm::register(x);
        emmet::register(x);
        http::register(x);
        colors::register(x);
        pictures::register(x);
        x.previews.push(Preview {
            languages: &["markdown"],
            ui: |ui, _, text| daedalus_ui::markdown::page(ui, text),
        });
    }
}
