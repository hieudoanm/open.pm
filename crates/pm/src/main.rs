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
  pm factory board|metrics <project-id-or-key>
                        Read the factory board or operating metrics (remote mode)
  pm factory brief|events <task-id>
                        Read a task implementation brief or event trail (remote mode)
  pm factory claim <project-id-or-key>
                        Claim the next backlog item into dev (remote mode)
  pm factory heartbeat <task-id> --claim-token TOKEN [--phase TEXT] [--note TEXT]
                        Renew an active factory lease (remote mode)
  pm factory advance <task-id> [--claim-token TOKEN] [--unit-tests-passed]
                        [--e2e-tests-passed] [--evidence TEXT] [--commit-sha SHA]
                        Advance a dev/test task one factory column (remote mode)
  pm factory fail <task-id> --claim-token TOKEN --kind KIND --reason TEXT
                        Fail the current attempt and requeue or escalate (remote mode)
  pm factory requeue <task-id> [--reason TEXT]
                        Clear needs-human state and return work to backlog (remote mode)
  pm --help             Show this message
  pm --version          Show the version

Environment:
  PORT                  HTTP port (default 8080)
  HOST                  HTTP host (default 0.0.0.0)
  PM_DATA               Data directory (default ~/.open.pm)
  PM_SEED_DEMO=false    Disable first-run demo data
  PM_WEB_DIST           Static UI directory (default packages/apps/cross/tauri/out)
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
            let mut response = client
                .get(format!("{base}/api/factory/projects/{project}/board"))
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if response.status() == reqwest::StatusCode::NOT_FOUND {
                response = client
                    .get(format!("{base}/api/factory/projects/{project}"))
                    .bearer_auth(&token)
                    .send()
                    .await
                    .map_err(|error| error.to_string())?;
            }
            if !response.status().is_success() {
                return Err(response_error(response, "factory board").await);
            }
            let board: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!(
                "{} — {}",
                board["project"]["key"].as_str().unwrap_or_default(),
                board["project"]["name"].as_str().unwrap_or_default()
            );
            println!("Factory policy:");
            println!(
                "  lease: {}s, max attempts: {}",
                board["policy"]["lease_seconds"].as_i64().unwrap_or_default(),
                board["policy"]["max_attempts"].as_i64().unwrap_or_default()
            );
            println!(
                "  unit-test suite: {}",
                board["policy"]["unit_test_command"].as_str().unwrap_or("not configured")
            );
            println!(
                "  e2e-test suite: {}",
                board["policy"]["e2e_test_command"].as_str().unwrap_or("not configured")
            );
            for column in board["columns"].as_array().cloned().unwrap_or_default() {
                let wip = column["wip_limit"]
                    .as_i64()
                    .map(|limit| format!(" wip {}/{}", column["task_count"].as_i64().unwrap_or_default(), limit))
                    .unwrap_or_default();
                println!(
                    "\n{} ({}){}",
                    column["label"].as_str().unwrap_or_default(),
                    column["task_count"].as_i64().unwrap_or_default(),
                    wip
                );
                let states = column["task_states"].as_array().cloned().unwrap_or_default();
                for task in column["tasks"].as_array().cloned().unwrap_or_default() {
                    let task_id = task["id"].as_str().unwrap_or_default();
                    let state = states
                        .iter()
                        .find(|state| state["task_id"].as_str() == Some(task_id));
                    let mut markers = Vec::new();
                    if state.is_some_and(|state| state["blocked"].as_bool().unwrap_or(false)) {
                        markers.push("blocked");
                    }
                    if state.is_some_and(|state| state["needs_human"].as_bool().unwrap_or(false)) {
                        markers.push("needs-human");
                    }
                    if state.is_some_and(|state| !state["active_run"].is_null()) {
                        markers.push("leased");
                    }
                    println!(
                        "  {:<38} {:<8} {}{}",
                        task_id,
                        task["priority"].as_str().unwrap_or_default(),
                        task["title"].as_str().unwrap_or_default(),
                        if markers.is_empty() {
                            String::new()
                        } else {
                            format!(" [{}]", markers.join(","))
                        }
                    );
                }
            }
            println!("\nAgent instructions:");
            for instruction in board["agent_instructions"].as_array().cloned().unwrap_or_default() {
                println!("- {}", instruction.as_str().unwrap_or_default());
            }
            Ok(())
        }
        Some("metrics") => {
            let project = args
                .get(1)
                .ok_or_else(|| "project id or key is required".to_string())?;
            let response = client
                .get(format!("{base}/api/factory/projects/{project}/metrics"))
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory metrics").await);
            }
            let metrics: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!(
                "flow: backlog={} dev={} test={} release={}",
                metrics["backlog_count"].as_i64().unwrap_or_default(),
                metrics["dev_count"].as_i64().unwrap_or_default(),
                metrics["test_count"].as_i64().unwrap_or_default(),
                metrics["release_count"].as_i64().unwrap_or_default()
            );
            println!(
                "runs: active={} completed={} failed={} expired={} requeued={} attempts={}",
                metrics["active_runs"].as_i64().unwrap_or_default(),
                metrics["completed_runs"].as_i64().unwrap_or_default(),
                metrics["failed_runs"].as_i64().unwrap_or_default(),
                metrics["expired_runs"].as_i64().unwrap_or_default(),
                metrics["requeued_runs"].as_i64().unwrap_or_default(),
                metrics["total_attempts"].as_i64().unwrap_or_default()
            );
            println!(
                "quality: first-pass-yield={}% verification-pass-rate={}% needs-human={} blocked-backlog={}",
                metrics["first_pass_yield_percent"].as_f64().unwrap_or_default(),
                metrics["verification_pass_rate_percent"].as_f64().unwrap_or_default(),
                metrics["needs_human_count"].as_i64().unwrap_or_default(),
                metrics["blocked_backlog_count"].as_i64().unwrap_or_default()
            );
            if let Some(hours) = metrics["mean_time_to_release_hours"].as_f64() {
                println!("lead time: mean={hours:.2}h median={:.2}h", metrics["median_time_to_release_hours"].as_f64().unwrap_or_default());
            }
            Ok(())
        }
        Some("brief") => {
            let task_id = args.get(1).ok_or_else(|| "task id is required".to_string())?;
            let response = client
                .get(format!("{base}/api/factory/tasks/{task_id}/brief"))
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory brief").await);
            }
            let brief: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!("{} — {}", brief["task"]["id"].as_str().unwrap_or(task_id), brief["task"]["title"].as_str().unwrap_or_default());
            println!("status: {}", brief["task"]["status"].as_str().unwrap_or_default());
            if !brief["task"]["description"].as_str().unwrap_or_default().is_empty() {
                println!("description:\n{}", brief["task"]["description"].as_str().unwrap_or_default());
            }
            println!(
                "factory: claimable={} blocked={} needs-human={} attempts={} remaining={}",
                brief["state"]["claimable"].as_bool().unwrap_or(false),
                brief["state"]["blocked"].as_bool().unwrap_or(false),
                brief["state"]["needs_human"].as_bool().unwrap_or(false),
                brief["state"]["attempt_count"].as_i64().unwrap_or_default(),
                brief["state"]["attempts_remaining"].as_i64().unwrap_or_default()
            );
            if let Some(run) = brief["state"]["active_run"].as_object() {
                println!(
                    "active lease: run={} phase={} expires={}",
                    run["id"].as_str().unwrap_or_default(),
                    run["phase"].as_str().unwrap_or_default(),
                    run["lease_expires_at"].as_str().unwrap_or_default()
                );
            }
            println!("unit-test suite: {}", brief["policy"]["unit_test_command"].as_str().unwrap_or("not configured"));
            println!("e2e-test suite: {}", brief["policy"]["e2e_test_command"].as_str().unwrap_or("not configured"));
            let blockers = brief["blockers"].as_array().cloned().unwrap_or_default();
            if !blockers.is_empty() {
                println!("blockers:");
                for blocker in blockers {
                    println!("- {} [{}] {}", blocker["id"].as_str().unwrap_or_default(), blocker["status"].as_str().unwrap_or_default(), blocker["title"].as_str().unwrap_or_default());
                }
            }
            println!("agent instructions:");
            for instruction in brief["agent_instructions"].as_array().cloned().unwrap_or_default() {
                println!("- {}", instruction.as_str().unwrap_or_default());
            }
            Ok(())
        }
        Some("events") => {
            let task_id = args.get(1).ok_or_else(|| "task id is required".to_string())?;
            let response = client
                .get(format!("{base}/api/factory/tasks/{task_id}/events"))
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory events").await);
            }
            let events: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            for event in events.as_array().cloned().unwrap_or_default() {
                println!(
                    "{} {:<24} {}",
                    event["created_at"].as_str().unwrap_or_default(),
                    event["event_type"].as_str().unwrap_or_default(),
                    event["message"].as_str().unwrap_or_default()
                );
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
                println!("task: {id}");
            }
            if let Some(token) = claim["claim_token"].as_str() {
                println!("claim_token: {token}");
            }
            if let Some(run) = claim["run"].as_object() {
                println!(
                    "run: {} attempt={} lease_expires_at={}",
                    run["id"].as_str().unwrap_or_default(),
                    run["attempt"].as_i64().unwrap_or_default(),
                    run["lease_expires_at"].as_str().unwrap_or_default()
                );
            }
            Ok(())
        }
        Some("heartbeat") => {
            let task_id = args.get(1).ok_or_else(|| "task id is required".to_string())?;
            let payload = serde_json::json!({
                "claim_token": flag_value(args, "--claim-token").unwrap_or(""),
                "phase": flag_value(args, "--phase").unwrap_or(""),
                "note": flag_value(args, "--note").unwrap_or(""),
            });
            let response = client
                .post(format!("{base}/api/factory/tasks/{task_id}/heartbeat"))
                .bearer_auth(&token)
                .json(&payload)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory heartbeat").await);
            }
            let run: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!(
                "heartbeat accepted: run={} phase={} lease_expires_at={}",
                run["id"].as_str().unwrap_or_default(),
                run["phase"].as_str().unwrap_or_default(),
                run["lease_expires_at"].as_str().unwrap_or_default()
            );
            Ok(())
        }
        Some("advance") => {
            let task_id = args
                .get(1)
                .ok_or_else(|| "task id is required".to_string())?;
            let payload = serde_json::json!({
                "claim_token": flag_value(args, "--claim-token").unwrap_or(""),
                "unit_tests_passed": flag_present(args, "--unit-tests-passed"),
                "e2e_tests_passed": flag_present(args, "--e2e-tests-passed"),
                "evidence": flag_value(args, "--evidence").unwrap_or(""),
                "commit_sha": flag_value(args, "--commit-sha").unwrap_or(""),
                "unit_test_command": flag_value(args, "--unit-test-command").unwrap_or(""),
                "e2e_test_command": flag_value(args, "--e2e-test-command").unwrap_or(""),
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
            if let Some(verification) = advanced["verification"].as_object() {
                println!(
                    "verification: unit={} e2e={} commit={}",
                    verification["unit_tests_passed"].as_bool().unwrap_or(false),
                    verification["e2e_tests_passed"].as_bool().unwrap_or(false),
                    verification["commit_sha"].as_str().unwrap_or_default()
                );
            }
            Ok(())
        }
        Some("fail") => {
            let task_id = args.get(1).ok_or_else(|| "task id is required".to_string())?;
            let kind = flag_value(args, "--kind").ok_or_else(|| "--kind is required".to_string())?;
            let reason = flag_value(args, "--reason").ok_or_else(|| "--reason is required".to_string())?;
            let payload = serde_json::json!({
                "claim_token": flag_value(args, "--claim-token").unwrap_or(""),
                "failure_kind": kind,
                "reason": reason,
            });
            let response = client
                .post(format!("{base}/api/factory/tasks/{task_id}/fail"))
                .bearer_auth(&token)
                .json(&payload)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory fail").await);
            }
            let failed: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!("{}", failed["message"].as_str().unwrap_or_default());
            println!("task: {}", failed["task"]["id"].as_str().unwrap_or(task_id));
            Ok(())
        }
        Some("requeue") => {
            let task_id = args.get(1).ok_or_else(|| "task id is required".to_string())?;
            let payload = serde_json::json!({
                "reason": flag_value(args, "--reason").unwrap_or(""),
            });
            let response = client
                .post(format!("{base}/api/factory/tasks/{task_id}/requeue"))
                .bearer_auth(&token)
                .json(&payload)
                .send()
                .await
                .map_err(|error| error.to_string())?;
            if !response.status().is_success() {
                return Err(response_error(response, "factory requeue").await);
            }
            let requeued: serde_json::Value = response.json().await.map_err(|error| error.to_string())?;
            println!("{}", requeued["message"].as_str().unwrap_or_default());
            println!("task: {}", requeued["task"]["id"].as_str().unwrap_or(task_id));
            Ok(())
        }
        _ => Err(
            "usage: pm factory board|metrics <project> | brief|events <task-id> | claim <project> | heartbeat|advance|fail|requeue <task-id> [options]".into(),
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
