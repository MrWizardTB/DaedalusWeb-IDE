//! Databases for the Daedalus Platform: connections, queries, results.

mod connect;
mod kinds;
mod languages;
mod result;
mod sql;
mod state;
mod window;

use daedalus_ui::ext::{Action, Extensions, Plugin};
use daedalus_ui::icons;
use daedalus_ui::ide::Ide;

pub struct Database;

fn is_query(ide: &Ide) -> bool {
    ide.editor()
        .and_then(|e| e.language.as_ref())
        .is_some_and(|l| matches!(l.id, "sql" | "mongodb" | "redis"))
}

impl Plugin for Database {
    fn id(&self) -> &'static str {
        "database"
    }
    fn name(&self) -> &'static str {
        "Database"
    }
    fn description(&self) -> &'static str {
        "PostgreSQL, MySQL, SQLite, MongoDB, Redis, Oracle and Azure SQL: tables, queries and results."
    }
    fn logo(&self) -> Option<&'static [u8]> {
        Some(include_bytes!("../logo.svg"))
    }
    fn category(&self) -> &'static str {
        "Database Tools"
    }

    fn register(&self, x: &mut Extensions) {
        for k in kinds::ALL {
            icons::add(k.icon, k.light, k.dark);
        }
        x.core.languages.extend(languages::all().into_iter().map(Into::into));
        x.completers.push(sql::complete);
        x.windows.push(Box::<window::Databases>::default());
        x.windows.push(Box::<result::Results>::default());
        x.actions.push(
            Action::new("run-query", "Run This Statement", "Run", "Ctrl+Enter", state::run_here)
                .icon("play")
                .editor()
                .when(is_query),
        );
        x.actions.push(
            Action::new(
                "run-queries",
                "Run All Statements of the File",
                "Run",
                "Ctrl+Alt+Enter",
                state::run_all,
            )
            .editor()
            .when(is_query),
        );
        x.actions.push(
            Action::new("new-connection", "Connect to Database…", "File", "", |i| {
                connect::open(i, None)
            })
            .icon("database"),
        );
        x.actions
            .push(Action::new("new-query", "New Query", "File", "", state::new_query).icon("file"));
    }
}
