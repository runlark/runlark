use runlark_local::{MIGRATIONS, initialize_schema, open_sqlite, sha256_hex};
use std::fs;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;
use tempfile::TempDir;

fn file_sha256(path: &Path) -> String {
    sha256_hex(&fs::read(path).expect("read db file"))
}

async fn run_daemon_expecting_exit(data_dir: &Path) -> (std::process::ExitStatus, String) {
    let child = tokio::process::Command::new(env!("CARGO_BIN_EXE_runlark"))
        .args(["daemon", "--host", "127.0.0.1", "--port", "0", "--data-dir"])
        .arg(data_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn runlark daemon");

    let out = tokio::time::timeout(Duration::from_secs(5), child.wait_with_output())
        .await
        .expect("daemon kept running instead of exiting non-zero on startup refusal")
        .expect("wait runlark daemon");

    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status, combined)
}

#[tokio::test]
async fn daemon_exits_nonzero_on_newer_schema_naming_both_versions_and_keeps_sha256() {
    let temp = TempDir::new().expect("tempdir");
    let data_dir = temp.path().join("data-newer");
    fs::create_dir_all(&data_dir).expect("mkdir data_dir");
    let db_path = data_dir.join("runlark.db");

    let binary_max = MIGRATIONS.last().expect("migrations non-empty").0;
    let database_max = binary_max + 1;

    {
        let conn = open_sqlite(&db_path).expect("open db");
        initialize_schema(&conn).expect("init current schema");
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, 1700000099000)",
            [database_max],
        )
        .expect("insert newer migration row");
    }

    let before_sha = file_sha256(&db_path);

    let (status, combined) = run_daemon_expecting_exit(&data_dir).await;
    assert!(
        !status.success(),
        "daemon must exit non-zero on newer schema"
    );
    assert!(
        combined.contains(&database_max.to_string()) && combined.contains(&binary_max.to_string()),
        "daemon failure output must name both versions ({database_max} and {binary_max}), got: {combined}"
    );
    assert_eq!(
        before_sha,
        file_sha256(&db_path),
        "runlark.db SHA-256 must be identical before and after refused daemon start"
    );
}

#[cfg(unix)]
fn is_effective_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|out| out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "0")
}

#[cfg(unix)]
fn applied_versions(db_path: &Path) -> Vec<i64> {
    let conn = open_sqlite(db_path).expect("reopen db");
    let mut stmt = conn
        .prepare("SELECT version FROM schema_migrations ORDER BY version ASC")
        .expect("query schema_migrations");
    stmt.query_map([], |row| row.get(0))
        .expect("map versions")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect versions")
}

#[cfg(unix)]
#[tokio::test]
async fn daemon_exits_nonzero_when_backups_dir_unwritable_and_leaves_migrations_unchanged() {
    use std::os::unix::fs::PermissionsExt;

    let temp = TempDir::new().expect("tempdir");
    let data_dir = temp.path().join("data-unwritable-backup");
    let backups_dir = data_dir.join("backups");
    fs::create_dir_all(&backups_dir).expect("mkdir backups");
    let db_path = data_dir.join("runlark.db");

    // Seed versions 1..4 so version 5 is pending when the daemon starts.
    {
        let conn = open_sqlite(&db_path).expect("open db");
        conn.execute_batch(concat!(
            "CREATE TABLE IF NOT EXISTS schema_migrations (",
            "version INTEGER PRIMARY KEY NOT NULL, ",
            "applied_at INTEGER NOT NULL);"
        ))
        .expect("create schema_migrations");
        for &(ver, sql) in &MIGRATIONS[..4] {
            conn.execute_batch(sql).expect("apply v1..v4");
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, 1700000000000)",
                [ver],
            )
            .expect("record v1..v4");
        }
    }

    if !is_effective_root() {
        fs::set_permissions(&backups_dir, fs::Permissions::from_mode(0o500))
            .expect("make backups_dir 0500 unwritable");

        let run_result = tokio::time::timeout(Duration::from_secs(5), async {
            tokio::process::Command::new(env!("CARGO_BIN_EXE_runlark"))
                .args(["daemon", "--host", "127.0.0.1", "--port", "0", "--data-dir"])
                .arg(&data_dir)
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true)
                .spawn()
                .expect("spawn runlark daemon")
                .wait_with_output()
                .await
                .expect("wait runlark daemon")
        })
        .await;

        // Restore writable permissions before any assertion panic so TempDir cleanup succeeds.
        fs::set_permissions(&backups_dir, fs::Permissions::from_mode(0o700))
            .expect("restore backups_dir 0700");

        let out =
            run_result.expect("daemon kept running instead of exiting non-zero on backup error");
        assert!(
            !out.status.success(),
            "daemon must exit non-zero when pre-migration backup fails"
        );
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            combined.contains(&backups_dir.display().to_string()),
            "daemon error must name backup path ({}), got: {combined}",
            backups_dir.display()
        );
        assert_eq!(
            applied_versions(&db_path),
            vec![1, 2, 3, 4],
            "schema_migrations must remain unchanged when chmod 0500 blocks backup"
        );
    }

    // Verify non-directory obstruction (fails identically even when running as UID 0 root).
    fs::remove_dir_all(&backups_dir).expect("remove backups dir");
    fs::write(&backups_dir, "not a directory\n").expect("obstruct backups path with regular file");
    let (status_file, combined_file) = run_daemon_expecting_exit(&data_dir).await;
    assert!(!status_file.success());
    assert!(combined_file.contains(&backups_dir.display().to_string()));
    assert_eq!(
        applied_versions(&db_path),
        vec![1, 2, 3, 4],
        "schema_migrations must remain unchanged when backup path is obstructed"
    );
}

#[tokio::test]
async fn daemon_writes_no_backup_on_fresh_start_or_restart_at_max_version() {
    let temp = TempDir::new().expect("tempdir");
    let data_dir = temp.path().join("data-fresh");

    for attempt in 1..=2 {
        let port_probe = std::net::TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
        let port = port_probe.local_addr().expect("local addr").port();
        drop(port_probe);

        let mut child = tokio::process::Command::new(env!("CARGO_BIN_EXE_runlark"))
            .args([
                "daemon",
                "--host",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--data-dir",
            ])
            .arg(&data_dir)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .expect("spawn runlark daemon");

        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(500))
            .build()
            .expect("build http client");
        let health_url = format!("http://127.0.0.1:{port}/health");
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            if let Ok(resp) = client.get(&health_url).send().await
                && resp.status().is_success()
            {
                break;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "daemon failed to become healthy on attempt {attempt}"
            );
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        assert!(
            !data_dir.join("backups").exists(),
            "attempt {attempt}: backups/ directory must not exist on fresh start or restart at max version"
        );
        child.kill().await.expect("kill daemon");
        let _ = child.wait().await;
    }
}
