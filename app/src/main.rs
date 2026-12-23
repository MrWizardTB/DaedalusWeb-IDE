//! Daedalus Web: the Daedalus Platform with the web plugin.
#![cfg_attr(windows, windows_subsystem = "windows")]

use daedalus_ui::egui::Color32;
use daedalus_ui::ext::Product;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Daedalus AI's helper is this program too: before anything else, nothing opens.
    if daedalus_ai::helper::main(&args) {
        return;
    }
    // The run configuration "Web page" starts this program as its server.
    if args.first().is_some_and(|a| a == daedalus_plugin_web::SERVE) {
        if let Err(e) = daedalus_plugin_web::serve(&args[1..]) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let product = Product {
        name: "Daedalus Web",
        folder: "Web1.0",
        version: env!("CARGO_PKG_VERSION"),
        releases: "MrWizardTB/DaedalusWeb-IDE",
        about: "For web pages and web apps: HTML, CSS, JavaScript and TypeScript.",
        accent: Color32::from_rgb(0x5b, 0x7b, 0xff),
        tile: include_bytes!("../../brand/web.svg"),
        tile_small: include_bytes!("../../brand/web-small.svg"),
        plugins: vec![
            Box::new(daedalus_plugin_web::Web),
            Box::new(daedalus_plugin_database::Database),
            Box::new(daedalus_ai::DaedalusAi),
        ],
    };
    if let Err(e) = daedalus_ui::launch(product) {
        eprintln!("Daedalus Web did not start: {e}");
        std::process::exit(1);
    }
}
