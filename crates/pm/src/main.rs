//! Thin `pm` executable. Product behavior lives in the library crates so it can
//! be embedded, tested and reused independently of command-line parsing.

use pm_store::{
    ConnectionManager, data_dir, export::export_workspace, migrate_db, seed::seed_if_empty,
};

const USAGE: &str = "\
OpenPM — self-hosted project and product management

Usage:
  pm                    Start the HTTP API server
  pm serve              Start the HTTP API server
  pm migrate            Create or upgrade the SQLite database
  pm seed               Insert the demo workspace when empty
  pm export [file]      Export the workspace as JSON (stdout by default)
  pm --help             Show this message
  pm --version          Show the version

Environment:
  PORT                  HTTP port (default 8080)
  HOST                  HTTP host (default 0.0.0.0)
  PM_DATA               Data directory (default ~/.open.pm)
  PM_SEED_DEMO=false    Disable first-run demo data
  PM_WEB_DIST           Static UI directory (default packages/app/out)";

fn database_path() -> std::path::PathBuf {
    data_dir().join("open-pm.db")
}

fn open_database() -> Result<rusqlite::Connection, String> {
    let directory = data_dir();
    std::fs::create_dir_all(&directory).map_err(|error| format!("create data dir: {error}"))?;
    let conn = rusqlite::Connection::open(database_path()).map_err(|error| error.to_string())?;
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| error.to_string())?;
    migrate_db(&conn).map_err(|error| error.to_string())?;
    Ok(conn)
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("{USAGE}");
        return;
    }
    if args.iter().any(|arg| arg == "--version" || arg == "-V") {
        println!("pm {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    match args.first().map(String::as_str) {
        None | Some("serve") => pm_server::app::serve_http().await,
        Some("migrate") if args.len() == 1 => {
            if let Err(error) = open_database() {
                eprintln!("pm migrate: {error}");
                std::process::exit(1);
            }
            println!("migrated {}", database_path().display());
        }
        Some("seed") if args.len() == 1 => match open_database().and_then(|conn| {
            seed_if_empty(&conn)
                .map(|seeded| (conn, seeded))
                .map_err(|error| error.to_string())
        }) {
            Ok((_, true)) => println!("seeded demo workspace"),
            Ok((_, false)) => println!("workspace already contains data; nothing seeded"),
            Err(error) => {
                eprintln!("pm seed: {error}");
                std::process::exit(1);
            }
        },
        Some("export") if args.len() <= 2 => {
            let result = open_database().and_then(|conn| {
                export_workspace(&conn)
                    .and_then(|workspace| {
                        serde_json::to_string_pretty(&workspace)
                            .map_err(|error| pm_core::AppError::Internal(error.to_string()))
                    })
                    .map_err(|error| error.to_string())
            });
            match result {
                Ok(json) => {
                    if let Some(path) = args.get(1) {
                        if let Err(error) = std::fs::write(path, json) {
                            eprintln!("pm export: {error}");
                            std::process::exit(1);
                        }
                        println!("exported {path}");
                    } else {
                        println!("{json}");
                    }
                }
                Err(error) => {
                    eprintln!("pm export: {error}");
                    std::process::exit(1);
                }
            }
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }

    // Keep the type referenced so downstream users can discover the pool type in
    // the public dependency graph without depending on deadpool themselves.
    let _ = std::mem::size_of::<ConnectionManager>();
}
