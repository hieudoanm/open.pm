//! Thin `pm` executable. Product behavior lives in the library crates so it can
//! be embedded, tested and reused independently of command-line parsing.

mod figlet;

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
  pm import <file>      Restore a workspace export into an empty database
  pm import-tasks --format csv|github|jira --project KEY <file>
                        Import tasks from a foreign export format
  pm tasks list         List tasks from a running server (remote mode)
  pm tasks move <id> <status>
                        Move a task on a running server (remote mode)
  pm factory board <project-id-or-key>
                        Read the agent software-factory board (remote mode)
  pm factory claim <project-id-or-key>
                        Claim the next backlog item into dev (remote mode)
  pm factory advance <task-id> [--unit-tests-passed] [--e2e-tests-passed] [--evidence TEXT]
                        Advance a dev/test task one factory column (remote mode)
  pm --help             Show this message
  pm --version          Show the version

Environment:
  PORT                  HTTP port (default 8080)
  HOST                  HTTP host (default 0.0.0.0)
  PM_DATA               Data directory (default ~/.open.pm)
  PM_SEED_DEMO=false    Disable first-run demo data
  PM_WEB_DIST           Static UI directory (default packages/apps/web/out)
  PM_API_URL            Remote server for `pm tasks` (default http://localhost:8080)
  PM_API_TOKEN          API token for `pm tasks` and `pm factory` remote mode";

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
    eprintln!("{}", figlet::self_banner());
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
        Some("import") if args.len() == 2 => {
            let result = open_database().and_then(|conn| {
                let raw = std::fs::read_to_string(&args[1]).map_err(|error| error.to_string())?;
                let export: pm_core::WorkspaceExport =
                    serde_json::from_str(&raw).map_err(|error| format!("parse export: {error}"))?;
                pm_store::import::import_workspace(&conn, "ws-default", &export)
                    .map_err(|error| error.to_string())
                    .map(|()| export)
            });
            match result {
                Ok(export) => println!(
                    "imported {} projects and {} tasks",
                    export.projects.len(),
                    export.tasks.len()
                ),
                Err(error) => {
                    eprintln!("pm import: {error}");
                    std::process::exit(1);
                }
            }
        }
        Some("import-tasks") => {
            if let Err(error) = import_tasks(&args[1..]).await {
                eprintln!("pm import-tasks: {error}");
                std::process::exit(1);
            }
        }
        Some("tasks") => {
            if let Err(error) = remote_tasks(&args[1..]).await {
                eprintln!("pm tasks: {error}");
                std::process::exit(1);
            }
        }
        Some("factory") => {
            if let Err(error) = remote_factory(&args[1..]).await {
                eprintln!("pm factory: {error}");
                std::process::exit(1);
            }
        }
        Some("export") if args.len() <= 2 => {
            let result = open_database().and_then(|conn| {
                export_workspace(&conn, "ws-default")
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

fn flag_value<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
}

fn positional<'a>(args: &'a [String], value_flags: &[&str]) -> Vec<&'a str> {
    let mut positionals = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if value_flags.contains(&arg.as_str()) {
            index += 2;
        } else if arg.starts_with("--") {
            index += 1;
        } else {
            positionals.push(arg.as_str());
            index += 1;
        }
    }
    positionals
}

async fn import_tasks(args: &[String]) -> Result<(), String> {
    let format = flag_value(args, "--format").unwrap_or("csv");
    let project_key =
        flag_value(args, "--project").ok_or_else(|| "--project KEY is required".to_string())?;
    let files = positional(args, &["--format", "--project"]);
    let Some(path) = files.last() else {
        return Err("an import file path is required".into());
    };
    let input = std::fs::read_to_string(path).map_err(|error| format!("read {path}: {error}"))?;
    let conn = open_database()?;
    let project_id: String = conn
        .query_row(
            "SELECT id FROM projects WHERE key = ?1",
            rusqlite::params![project_key.to_uppercase()],
            |row| row.get(0),
        )
        .map_err(|_| format!("project {project_key} not found"))?;
    let requests = match format {
        "csv" => pm_store::importers::tasks_from_csv(&input, &project_id),
        "github" => pm_store::importers::tasks_from_github(&input, &project_id),
        "jira" => pm_store::importers::tasks_from_jira(&input, &project_id),
        other => return Err(format!("unknown format {other}; use csv, github or jira")),
    }
    .map_err(|error| error.to_string())?;
    let count = requests.len();
    for request in &requests {
        pm_store::tasks::create_task(&conn, request).map_err(|error| error.to_string())?;
    }
    println!("imported {count} tasks into project {project_key}");
    Ok(())
}

fn remote_client() -> Result<(reqwest::Client, String, String), String> {
    let base = std::env::var("PM_API_URL").unwrap_or_else(|_| "http://localhost:8080".into());
    let token = std::env::var("PM_API_TOKEN")
        .map_err(|_| "PM_API_TOKEN is required for remote task commands".to_string())?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?;
    Ok((client, base.trim_end_matches('/').to_string(), token))
}

fn flag_present(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

async fn response_error(response: reqwest::Response, action: &str) -> String {
    let status = response.status();
    let body = response.text().await.unwrap_or_default();
    format!("{action} failed with {status}: {body}")
}

async fn remote_factory(args: &[String]) -> Result<(), String> {
    let (client, base, token) = remote_client()?;
    match args.first().map(String::as_str) {
        Some("board") => {
            let project = args
                .get(1)
                .ok_or_else(|| "project id or key is required".to_string())?;
            let response = client
                .get(format!("{base}/api/factory/projects/{project}"))
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory board").await);
            }
            let board: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!(
                "{} — {}",
                board["project"]["key"].as_str().unwrap_or_default(),
                board["project"]["name"].as_str().unwrap_or_default()
            );
            for column in board["columns"].as_array().cloned().unwrap_or_default() {
                println!(
                    "\n{} ({})",
                    column["label"].as_str().unwrap_or_default(),
                    column["task_count"].as_i64().unwrap_or_default()
                );
                for task in column["tasks"].as_array().cloned().unwrap_or_default() {
                    println!(
                        "  {:<38} {:<8} {}",
                        task["id"].as_str().unwrap_or_default(),
                        task["priority"].as_str().unwrap_or_default(),
                        task["title"].as_str().unwrap_or_default()
                    );
                }
            }
            println!("\nAgent instructions:");
            for instruction in board["agent_instructions"].as_array().cloned().unwrap_or_default() {
                println!("- {}", instruction.as_str().unwrap_or_default());
            }
            Ok(())
        }
        Some("claim") => {
            let project = args
                .get(1)
                .ok_or_else(|| "project id or key is required".to_string())?;
            let response = client
                .post(format!("{base}/api/factory/projects/{project}/claim"))
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory claim").await);
            }
            let claim: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!("{}", claim["message"].as_str().unwrap_or_default());
            if let Some(id) = claim["task"]["id"].as_str() {
                println!("{id}");
            }
            Ok(())
        }
        Some("advance") => {
            let task_id = args
                .get(1)
                .ok_or_else(|| "task id is required".to_string())?;
            let payload = serde_json::json!({
                "unit_tests_passed": flag_present(args, "--unit-tests-passed"),
                "e2e_tests_passed": flag_present(args, "--e2e-tests-passed"),
                "evidence": flag_value(args, "--evidence").unwrap_or(""),
            });
            let response = client
                .post(format!("{base}/api/factory/tasks/{task_id}/advance"))
                .bearer_auth(&token)
                .json(&payload)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory advance").await);
            }
            let advanced: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!(
                "advanced {} from {} to {}",
                advanced["task"]["id"].as_str().unwrap_or(task_id),
                advanced["from"].as_str().unwrap_or_default(),
                advanced["to"].as_str().unwrap_or_default()
            );
            Ok(())
        }
        _ => Err(
            "usage: pm factory board|claim <project-id-or-key> | pm factory advance <task-id> [--unit-tests-passed] [--e2e-tests-passed] [--evidence TEXT]".into(),
        ),
    }
}

async fn remote_tasks(args: &[String]) -> Result<(), String> {
    let (client, base, token) = remote_client()?;
    match args.first().map(String::as_str) {
        Some("list") => {
            let mut url = format!("{base}/api/tasks");
            let mut separator = '?';
            for flag in ["--status", "--project", "--assignee"] {
                if let Some(value) = flag_value(args, flag) {
                    let key = match flag {
                        "--project" => "project_id",
                        "--assignee" => "assignee_id",
                        _ => "status",
                    };
                    url.push_str(&format!("{separator}{key}={value}"));
                    separator = '&';
                }
            }
            let response = client
                .get(&url)
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(format!("server returned {}", response.status()));
            }
            let tasks: Vec<serde_json::Value> =
                response.json().await.map_err(|error| error.to_string())?;
            if tasks.is_empty() {
                println!("no tasks");
            }
            for task in tasks {
                println!(
                    "{:<38} {:<12} {:<8} {}",
                    task["id"].as_str().unwrap_or_default(),
                    task["status"].as_str().unwrap_or_default(),
                    task["priority"].as_str().unwrap_or_default(),
                    task["title"].as_str().unwrap_or_default()
                );
            }
            Ok(())
        }
        Some("move") => {
            let operands = positional(&args[1..], &[]);
            let id = operands
                .first()
                .ok_or_else(|| "task id is required".to_string())?;
            let status = operands
                .get(1)
                .ok_or_else(|| "target status is required".to_string())?;
            let response = client
                .post(format!("{base}/api/tasks/{id}/move"))
                .bearer_auth(&token)
                .json(&serde_json::json!({ "status": status, "position": 0 }))
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                let body = response.text().await.unwrap_or_default();
                return Err(format!("move failed: {body}"));
            }
            println!("moved {id} to {status}");
            Ok(())
        }
        _ => Err(
            "usage: pm tasks list [--status S] [--project ID] | pm tasks move <id> <status>".into(),
        ),
    }
}
