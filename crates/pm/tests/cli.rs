use std::path::Path;
use std::process::{Command, Output};

fn pm(data_dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pm"));
    command.env("PM_DATA", data_dir);
    command
}

fn output_text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn help_and_version_do_not_require_a_workspace() {
    let directory = tempfile::tempdir().expect("tempdir");

    let help = pm(directory.path())
        .arg("--help")
        .output()
        .expect("help output");
    assert!(help.status.success());
    assert!(output_text(&help).contains("OpenPM — self-hosted project"));

    let version = pm(directory.path())
        .arg("--version")
        .output()
        .expect("version output");
    assert!(version.status.success());
    assert!(output_text(&version).contains(&format!("pm {}", env!("CARGO_PKG_VERSION"))));
}

#[test]
fn migrate_seed_and_export_use_the_configured_data_directory() {
    let directory = tempfile::tempdir().expect("tempdir");

    let migrate = pm(directory.path())
        .arg("migrate")
        .output()
        .expect("migrate output");
    assert!(migrate.status.success(), "{}", output_text(&migrate));
    assert!(output_text(&migrate).contains("migrated"));
    assert!(directory.path().join("open-pm.db").exists());

    let first_seed = pm(directory.path())
        .arg("seed")
        .output()
        .expect("first seed output");
    assert!(first_seed.status.success(), "{}", output_text(&first_seed));
    assert!(output_text(&first_seed).contains("seeded demo workspace"));

    let second_seed = pm(directory.path())
        .arg("seed")
        .output()
        .expect("second seed output");
    assert!(
        second_seed.status.success(),
        "{}",
        output_text(&second_seed)
    );
    assert!(output_text(&second_seed).contains("nothing seeded"));

    let export_stdout = pm(directory.path())
        .arg("export")
        .output()
        .expect("export stdout");
    assert!(
        export_stdout.status.success(),
        "{}",
        output_text(&export_stdout)
    );
    let export: serde_json::Value =
        serde_json::from_slice(&export_stdout.stdout).expect("export JSON");
    assert_eq!(export["projects"].as_array().expect("projects").len(), 3);
    assert!(!export["tasks"].as_array().expect("tasks").is_empty());

    let export_path = directory.path().join("backup.json");
    let export_file = pm(directory.path())
        .arg("export")
        .arg(&export_path)
        .output()
        .expect("export file output");
    assert!(
        export_file.status.success(),
        "{}",
        output_text(&export_file)
    );
    assert!(output_text(&export_file).contains("exported"));
    let written = std::fs::read_to_string(export_path).expect("written export");
    assert!(written.contains("exported_at"));
}

#[test]
fn invalid_commands_and_operational_failures_return_nonzero() {
    let directory = tempfile::tempdir().expect("tempdir");

    let invalid = pm(directory.path())
        .arg("not-a-command")
        .output()
        .expect("invalid output");
    assert_eq!(invalid.status.code(), Some(2));
    assert!(output_text(&invalid).contains("Usage:"));

    let extra_migrate_arg = pm(directory.path())
        .args(["migrate", "extra"])
        .output()
        .expect("invalid migrate output");
    assert_eq!(extra_migrate_arg.status.code(), Some(2));

    let blocker = directory.path().join("blocked");
    std::fs::write(&blocker, "not a directory").expect("blocker file");
    let failed_migrate = pm(&blocker)
        .arg("migrate")
        .output()
        .expect("failed migrate output");
    assert_eq!(failed_migrate.status.code(), Some(1));
    assert!(output_text(&failed_migrate).contains("pm migrate:"));

    let valid = tempfile::tempdir().expect("valid tempdir");
    let migrate = pm(valid.path())
        .arg("migrate")
        .output()
        .expect("migrate output");
    assert!(migrate.status.success());
    let unwritable_export = pm(valid.path())
        .arg("export")
        .arg(valid.path().join("missing").join("backup.json"))
        .output()
        .expect("failed export output");
    assert_eq!(unwritable_export.status.code(), Some(1));
    assert!(output_text(&unwritable_export).contains("pm export:"));
}

fn write(path: &Path, contents: &str) {
    std::fs::write(path, contents).expect("write fixture");
}

#[test]
fn import_workspace_restores_an_export_into_an_empty_database() {
    let source = tempfile::tempdir().expect("source tempdir");
    assert!(
        pm(source.path())
            .arg("seed")
            .output()
            .expect("seed")
            .status
            .success()
    );
    let export_path = source.path().join("backup.json");
    let exported = pm(source.path())
        .arg("export")
        .arg(&export_path)
        .output()
        .expect("export");
    assert!(exported.status.success(), "{}", output_text(&exported));

    let target = tempfile::tempdir().expect("target tempdir");
    // Import requires an existing-but-empty database; `migrate` creates it.
    assert!(
        pm(target.path())
            .arg("migrate")
            .output()
            .expect("migrate")
            .status
            .success()
    );
    let imported = pm(target.path())
        .arg("import")
        .arg(&export_path)
        .output()
        .expect("import");
    assert!(imported.status.success(), "{}", output_text(&imported));
    assert!(output_text(&imported).contains("imported 3 projects"));

    // A second import must fail because the workspace is no longer empty.
    let conflict = pm(target.path())
        .arg("import")
        .arg(&export_path)
        .output()
        .expect("reimport");
    assert_eq!(conflict.status.code(), Some(1));
    assert!(output_text(&conflict).contains("pm import:"));

    // Missing files and malformed JSON are reported as import failures.
    let missing = pm(target.path())
        .arg("import")
        .arg(target.path().join("nope.json"))
        .output()
        .expect("missing import");
    assert_eq!(missing.status.code(), Some(1));

    let broken_path = target.path().join("broken.json");
    write(&broken_path, "{not json");
    let broken = pm(target.path())
        .arg("import")
        .arg(&broken_path)
        .output()
        .expect("broken import");
    assert_eq!(broken.status.code(), Some(1));
    assert!(output_text(&broken).contains("parse export"));
}

#[test]
fn import_tasks_supports_csv_github_and_jira_formats() {
    let directory = tempfile::tempdir().expect("tempdir");
    assert!(
        pm(directory.path())
            .arg("seed")
            .output()
            .expect("seed")
            .status
            .success()
    );

    let csv_path = directory.path().join("tasks.csv");
    write(
        &csv_path,
        "title,description,status,priority,estimate,due_date\n\
         CSV task one,first,todo,high,3,2026-04-01\n\
         \"Quoted, title\",second,in progress,low,1.5,\n",
    );
    let csv = pm(directory.path())
        .args(["import-tasks", "--format", "csv", "--project", "plat"])
        .arg(&csv_path)
        .output()
        .expect("csv import");
    assert!(csv.status.success(), "{}", output_text(&csv));
    assert!(output_text(&csv).contains("imported 2 tasks into project plat"));

    let github_path = directory.path().join("issues.json");
    write(
        &github_path,
        r#"[{"title":"GitHub issue","body":"body","state":"closed","labels":[{"name":"bug"}]},
           {"title":"Open issue","state":"open","labels":[],"milestone":{"due_on":"2026-05-01T00:00:00Z"}},
           {"title":"PR","pull_request":{}}]"#,
    );
    let github = pm(directory.path())
        .args(["import-tasks", "--format", "github", "--project", "PLAT"])
        .arg(&github_path)
        .output()
        .expect("github import");
    assert!(github.status.success(), "{}", output_text(&github));
    assert!(output_text(&github).contains("imported 2 tasks"));

    let jira_path = directory.path().join("jira.json");
    write(
        &jira_path,
        r#"{"issues":[{"key":"PLAT-1","fields":{"summary":"Jira task","description":"desc",
           "status":{"name":"In Progress"},"priority":{"name":"High"},
           "issuetype":{"name":"Bug"},"duedate":"2026-06-01"}}]}"#,
    );
    let jira = pm(directory.path())
        .args(["import-tasks", "--format", "jira", "--project", "PLAT"])
        .arg(&jira_path)
        .output()
        .expect("jira import");
    assert!(jira.status.success(), "{}", output_text(&jira));
    assert!(output_text(&jira).contains("imported 1 tasks"));
}

#[test]
fn import_tasks_rejects_bad_input_with_nonzero_exit() {
    let directory = tempfile::tempdir().expect("tempdir");
    assert!(
        pm(directory.path())
            .arg("seed")
            .output()
            .expect("seed")
            .status
            .success()
    );
    let csv_path = directory.path().join("tasks.csv");
    write(&csv_path, "title\nsome task\n");

    // Missing --project flag.
    let no_project = pm(directory.path())
        .args(["import-tasks", "--format", "csv"])
        .arg(&csv_path)
        .output()
        .expect("no project");
    assert_eq!(no_project.status.code(), Some(1));
    assert!(output_text(&no_project).contains("--project KEY is required"));

    // Unknown format.
    let bad_format = pm(directory.path())
        .args(["import-tasks", "--format", "xml", "--project", "PLAT"])
        .arg(&csv_path)
        .output()
        .expect("bad format");
    assert_eq!(bad_format.status.code(), Some(1));
    assert!(output_text(&bad_format).contains("unknown format xml"));

    // Unknown project key.
    let bad_project = pm(directory.path())
        .args(["import-tasks", "--format", "csv", "--project", "NOPE"])
        .arg(&csv_path)
        .output()
        .expect("bad project");
    assert_eq!(bad_project.status.code(), Some(1));
    assert!(output_text(&bad_project).contains("project NOPE not found"));

    // Missing file argument.
    let no_file = pm(directory.path())
        .args(["import-tasks", "--format", "csv", "--project", "PLAT"])
        .output()
        .expect("no file");
    assert_eq!(no_file.status.code(), Some(1));
    assert!(output_text(&no_file).contains("file path is required"));

    // Unreadable file.
    let unreadable = pm(directory.path())
        .args(["import-tasks", "--format", "csv", "--project", "PLAT"])
        .arg(directory.path().join("missing.csv"))
        .output()
        .expect("unreadable");
    assert_eq!(unreadable.status.code(), Some(1));
    assert!(output_text(&unreadable).contains("pm import-tasks: read"));

    // Default format is csv when --format is omitted.
    let default_format = pm(directory.path())
        .args(["import-tasks", "--project", "PLAT"])
        .arg(&csv_path)
        .output()
        .expect("default format");
    assert!(
        default_format.status.success(),
        "{}",
        output_text(&default_format)
    );
}

#[test]
fn tasks_remote_requires_a_token_and_valid_subcommand() {
    let directory = tempfile::tempdir().expect("tempdir");

    let no_token = pm(directory.path())
        .args(["tasks", "list"])
        .output()
        .expect("no token");
    assert_eq!(no_token.status.code(), Some(1));
    assert!(output_text(&no_token).contains("PM_API_TOKEN is required"));

    let bad_subcommand = pm(directory.path())
        .args(["tasks", "frob"])
        .env("PM_API_TOKEN", "opm_test")
        .output()
        .expect("bad subcommand");
    assert_eq!(bad_subcommand.status.code(), Some(1));
    assert!(output_text(&bad_subcommand).contains("usage: pm tasks"));

    let missing_move_args = pm(directory.path())
        .args(["tasks", "move", "only-id"])
        .env("PM_API_TOKEN", "opm_test")
        .output()
        .expect("missing move args");
    assert_eq!(missing_move_args.status.code(), Some(1));
    assert!(output_text(&missing_move_args).contains("target status is required"));

    // An unreachable server surfaces the connection error.
    let unreachable = pm(directory.path())
        .args(["tasks", "list"])
        .env("PM_API_TOKEN", "opm_test")
        .env("PM_API_URL", "http://127.0.0.1:9")
        .output()
        .expect("unreachable");
    assert_eq!(unreachable.status.code(), Some(1));
    assert!(output_text(&unreachable).contains("pm tasks:"));
}

/// Spawns `pm serve` on a free port and exercises the remote task commands
/// against it, covering the full CLI → HTTP → SQLite loop.
#[tokio::test]
async fn tasks_remote_lists_and_moves_tasks_against_a_live_server() {
    let directory = tempfile::tempdir().expect("tempdir");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("local addr").port();
    drop(listener);
    let base = format!("http://127.0.0.1:{port}");

    let mut server = pm(directory.path())
        .arg("serve")
        .env("HOST", "127.0.0.1")
        .env("PORT", port.to_string())
        .spawn()
        .expect("spawn server");

    let client = reqwest::Client::new();
    let mut healthy = false;
    for _ in 0..100 {
        if let Ok(response) = client.get(format!("{base}/api/health")).send().await
            && response.status().is_success()
        {
            healthy = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(healthy, "server did not become healthy");

    // First-run setup creates the admin and returns a session token.
    let setup = client
        .post(format!("{base}/api/auth/setup"))
        .json(&serde_json::json!({
            "name": "Admin",
            "email": "admin@example.com",
            "password": "password-123"
        }))
        .send()
        .await
        .expect("setup response");
    assert!(setup.status().is_success(), "setup failed");
    let session: serde_json::Value = setup.json().await.expect("setup json");
    let session_token = session["token"].as_str().expect("session token");

    // Create an API token for the CLI to authenticate with.
    let created = client
        .post(format!("{base}/api/auth/tokens"))
        .bearer_auth(session_token)
        .json(&serde_json::json!({ "name": "cli" }))
        .send()
        .await
        .expect("token response");
    assert!(created.status().is_success(), "token creation failed");
    let token_json: serde_json::Value = created.json().await.expect("token json");
    let api_token = token_json["secret"].as_str().expect("api token secret");

    let list = pm(directory.path())
        .args(["tasks", "list"])
        .env("PM_API_TOKEN", api_token)
        .env("PM_API_URL", &base)
        .output()
        .expect("tasks list");
    assert!(list.status.success(), "{}", output_text(&list));
    let list_text = output_text(&list);
    assert!(list_text.contains("backlog") || list_text.contains("dev"));

    // Filters are forwarded as query parameters.
    let filtered = pm(directory.path())
        .args(["tasks", "list", "--status", "release"])
        .env("PM_API_TOKEN", api_token)
        .env("PM_API_URL", &base)
        .output()
        .expect("filtered list");
    assert!(filtered.status.success(), "{}", output_text(&filtered));

    // The factory board is exposed in a form agents can consume through the CLI.
    let factory_board = pm(directory.path())
        .args(["factory", "board", "PLAT"])
        .env("PM_API_TOKEN", api_token)
        .env("PM_API_URL", &base)
        .output()
        .expect("factory board");
    assert!(
        factory_board.status.success(),
        "{}",
        output_text(&factory_board)
    );
    let factory_text = output_text(&factory_board);
    for column in ["Backlog", "Dev", "Test", "Release"] {
        assert!(factory_text.contains(column), "missing {column}");
    }
    assert!(factory_text.contains("unit-test suite"));

    // Pick a real task id from the server and move it through the CLI.
    let tasks: Vec<serde_json::Value> = client
        .get(format!("{base}/api/tasks"))
        .bearer_auth(api_token)
        .send()
        .await
        .expect("tasks response")
        .json()
        .await
        .expect("tasks json");
    let task_id = tasks[0]["id"].as_str().expect("task id").to_string();

    for (arguments, expected) in [
        (vec!["factory", "metrics", "PLAT"], "flow: backlog="),
        (
            vec!["factory", "brief", task_id.as_str()],
            "unit-test suite:",
        ),
        (vec!["factory", "events", task_id.as_str()], ""),
    ] {
        let output = pm(directory.path())
            .args(arguments)
            .env("PM_API_TOKEN", api_token)
            .env("PM_API_URL", &base)
            .output()
            .expect("factory command");
        assert!(output.status.success(), "{}", output_text(&output));
        if !expected.is_empty() {
            assert!(output_text(&output).contains(expected));
        }
    }

    let moved = pm(directory.path())
        .args(["tasks", "move", &task_id, "release"])
        .env("PM_API_TOKEN", api_token)
        .env("PM_API_URL", &base)
        .output()
        .expect("tasks move");
    assert!(moved.status.success(), "{}", output_text(&moved));
    assert!(output_text(&moved).contains(&format!("moved {task_id} to release")));

    // Server-side failures surface as nonzero exits.
    let bad_move = pm(directory.path())
        .args(["tasks", "move", "nonexistent-id", "release"])
        .env("PM_API_TOKEN", api_token)
        .env("PM_API_URL", &base)
        .output()
        .expect("bad move");
    assert_eq!(bad_move.status.code(), Some(1));
    assert!(output_text(&bad_move).contains("move failed"));

    let bad_token = pm(directory.path())
        .args(["tasks", "list"])
        .env("PM_API_TOKEN", "opm_wrong")
        .env("PM_API_URL", &base)
        .output()
        .expect("bad token list");
    assert_eq!(bad_token.status.code(), Some(1));
    assert!(output_text(&bad_token).contains("server returned"));

    server.kill().expect("kill server");
    server.wait().expect("reap server");
}
