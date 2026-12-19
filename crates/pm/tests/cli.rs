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
    assert!(output_text(&version).contains("pm 0.1.0"));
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
