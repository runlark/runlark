mod v5_fixture;

use runlark_local::{
    AttemptStore, DecisionStore, MIGRATIONS, ProjectStore, QuestionStore, StorageError, TaskStore,
    TeamAuthStore, apply_migrations, initialize_schema, migrate_data_dir,
    migrate_data_dir_with_list, open_in_memory, open_sqlite, sha256_hex,
};
use std::fs;
use tempfile::TempDir;
use v5_fixture::{
    CANARY_TEAM_TOKEN, build_v5_populated_db, count_rows_per_user_table, file_sha256,
};

#[test]
fn test_migrations_fresh_and_idempotent() {
    let conn = open_in_memory().expect("open memory db");

    initialize_schema(&conn).expect("apply schema first time");
    initialize_schema(&conn).expect("re-apply schema must be idempotent");

    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
        .expect("prepare table query");
    let tables: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .expect("query map")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect tables");

    for expected in [
        "sessions",
        "runs",
        "commands",
        "events",
        "questions",
        "dsh_cursors",
        "projects",
        "tasks",
        "attempts",
        "decisions",
        "artifacts",
        "run_artifacts",
        "board_commands",
        "project_sync_bindings",
        "task_comments",
        "offline_drafts",
        "sync_outbox",
        "run_ownership",
        "team_workspaces",
        "team_members",
        "team_runners",
        "team_auth_sessions",
        "runner_buffered_events",
        "synced_cas_blobs",
        "schema_migrations",
    ] {
        assert!(
            tables.contains(&expected.to_string()),
            "missing table {expected}"
        );
    }

    let mut mig_stmt = conn
        .prepare("SELECT version, checksum FROM schema_migrations ORDER BY version ASC")
        .expect("prepare migrations query");
    let rows: Vec<(i64, Option<String>)> = mig_stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("query versions")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect versions");

    let expected_rows: Vec<(i64, Option<String>)> = MIGRATIONS
        .iter()
        .map(|&(v, sql)| (v, Some(sha256_hex(sql.as_bytes()))))
        .collect();
    assert_eq!(rows, expected_rows);
}

#[test]
fn test_refuses_schema_from_newer_build_without_writing_any_bytes() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("newer.db");
    let binary_max = MIGRATIONS.last().expect("at least one migration").0;
    let newer_version = binary_max + 1;

    {
        let conn = open_sqlite(&db_path).expect("open db");
        initialize_schema(&conn).expect("init current schema");
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, 1700000099000)",
            rusqlite::params![newer_version],
        )
        .expect("insert newer version");
    }

    let before_sha = file_sha256(&db_path);

    {
        let conn = open_sqlite(&db_path).expect("reopen db");
        let err = initialize_schema(&conn).expect_err("must refuse newer schema");
        match err {
            StorageError::SchemaFromNewerBuild {
                database_max,
                binary_max: reported_binary_max,
            } => {
                assert_eq!(database_max, newer_version);
                assert_eq!(reported_binary_max, binary_max);
            }
            other => panic!("expected SchemaFromNewerBuild, got {other:?}"),
        }
    }

    let after_sha = file_sha256(&db_path);
    assert_eq!(
        before_sha, after_sha,
        "database SHA-256 must remain identical when refused"
    );
}

#[test]
fn test_refuses_changed_migration_checksum_without_writing() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("changed_checksum.db");

    {
        let conn = open_sqlite(&db_path).expect("open db");
        initialize_schema(&conn).expect("init current schema");
        conn.execute(
            "UPDATE schema_migrations SET checksum = '0000000000000000000000000000000000000000000000000000000000000000' WHERE version = 3",
            [],
        )
        .expect("tamper v3 checksum");
    }

    let before_sha = file_sha256(&db_path);

    let mut extended = MIGRATIONS.to_vec();
    extended.push((
        6,
        "CREATE TABLE should_never_be_created (id TEXT PRIMARY KEY);",
    ));

    {
        let conn = open_sqlite(&db_path).expect("reopen db");
        let err =
            migrate_data_dir_with_list(&conn, tmp.path(), &extended).expect_err("must refuse v3");
        match err {
            StorageError::SchemaMigrationChanged { version } => assert_eq!(version, 3),
            other => panic!("expected SchemaMigrationChanged {{ version: 3 }}, got {other:?}"),
        }
    }

    assert_eq!(before_sha, file_sha256(&db_path));
    assert!(
        !tmp.path().join("backups").exists(),
        "no backup should be written when validation refuses"
    );
}

#[test]
fn test_refuses_out_of_order_migrations_without_writing() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("out_of_order.db");

    let mut list_1_to_7 = MIGRATIONS.to_vec();
    list_1_to_7.push((6, "CREATE TABLE mig_six (id TEXT PRIMARY KEY);"));
    list_1_to_7.push((7, "CREATE TABLE mig_seven (id TEXT PRIMARY KEY);"));

    {
        let conn = open_sqlite(&db_path).expect("open db");
        initialize_schema(&conn).expect("apply 1..5");
        let v7_checksum = sha256_hex(list_1_to_7[6].1.as_bytes());
        conn.execute_batch(list_1_to_7[6].1).expect("exec v7 sql");
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at, checksum) VALUES (7, 1700000099000, ?1)",
            rusqlite::params![v7_checksum],
        )
        .expect("record v7 without v6");
    }

    let before_sha = file_sha256(&db_path);

    {
        let conn = open_sqlite(&db_path).expect("reopen db");
        let err =
            apply_migrations(&conn, &list_1_to_7).expect_err("must refuse missing v6 before v7");
        match err {
            StorageError::SchemaMigrationsOutOfOrder {
                missing,
                applied_after,
            } => {
                assert_eq!(missing, vec![6]);
                assert_eq!(applied_after, 7);
            }
            other => panic!("expected SchemaMigrationsOutOfOrder, got {other:?}"),
        }
    }

    assert_eq!(before_sha, file_sha256(&db_path));
}

#[test]
fn test_pre_migration_backup_from_v5_fixture_before_pending_migration() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("runlark.db");
    build_v5_populated_db(&db_path);

    let fixture_counts = {
        let conn = open_sqlite(&db_path).expect("open fixture");
        count_rows_per_user_table(&conn)
    };

    let mut list_with_v6 = MIGRATIONS.to_vec();
    list_with_v6.push((
        6,
        "CREATE TABLE strangler_probe (probe_id TEXT PRIMARY KEY NOT NULL);",
    ));

    let conn = open_sqlite(&db_path).expect("open live db");
    let backup_path = migrate_data_dir_with_list(&conn, tmp.path(), &list_with_v6)
        .expect("migrate v5 -> v6 with backup")
        .expect("must write pre-migration backup");

    let backups_dir = tmp.path().join("backups");
    assert_eq!(backup_path.parent(), Some(backups_dir.as_path()));
    let file_name = backup_path
        .file_name()
        .and_then(|n| n.to_str())
        .expect("utf8 filename");
    assert!(
        file_name
            .strip_prefix("runlark-v5-to-v6-")
            .and_then(|rest| rest.strip_suffix(".db"))
            .is_some_and(|ts| !ts.is_empty() && ts.bytes().all(|b| b.is_ascii_digit())),
        "unexpected backup filename: {file_name}"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir_mode = fs::metadata(&backups_dir)
            .expect("backups dir metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(dir_mode, 0o700, "backups/ directory must be 0700");
        let file_mode = fs::metadata(&backup_path)
            .expect("backup file metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600, "backup file must be 0600");
    }

    assert!(
        !backups_dir.join(format!("{file_name}-wal")).exists(),
        "read-only integrity check must not leave WAL sidecar on backup"
    );

    // Inspect the backup database: integrity_check == "ok", ends at v5, exact fixture row counts.
    let backup_conn = open_sqlite(&backup_path).expect("open backup db");
    let integrity: String = backup_conn
        .query_row("PRAGMA integrity_check;", [], |row| row.get(0))
        .expect("integrity_check on backup");
    assert_eq!(integrity, "ok");

    let mut b_stmt = backup_conn
        .prepare("SELECT version FROM schema_migrations ORDER BY version ASC")
        .expect("backup schema_migrations");
    let backup_versions: Vec<i64> = b_stmt
        .query_map([], |row| row.get(0))
        .expect("map backup versions")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect backup versions");
    assert_eq!(backup_versions, vec![1, 2, 3, 4, 5]);
    assert_eq!(count_rows_per_user_table(&backup_conn), fixture_counts);

    // Live database is now at v6 and every row in schema_migrations has SHA-256 checksum of its SQL.
    let mut live_stmt = conn
        .prepare("SELECT version, checksum FROM schema_migrations ORDER BY version ASC")
        .expect("live schema_migrations");
    let live_rows: Vec<(i64, Option<String>)> = live_stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("map live rows")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect live rows");
    let expected_live: Vec<(i64, Option<String>)> = list_with_v6
        .iter()
        .map(|&(v, sql)| (v, Some(sha256_hex(sql.as_bytes()))))
        .collect();
    assert_eq!(live_rows, expected_live);
}

#[test]
fn test_fresh_db_and_already_migrated_db_write_no_backup() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("runlark.db");

    {
        let conn = open_sqlite(&db_path).expect("open fresh db");
        let backup = migrate_data_dir(&conn, tmp.path()).expect("migrate fresh db");
        assert!(backup.is_none(), "fresh database must not create a backup");
        assert!(
            !tmp.path().join("backups").exists(),
            "fresh database must not create backups/"
        );
    }

    {
        let conn = open_sqlite(&db_path).expect("reopen up-to-date db");
        let backup = migrate_data_dir(&conn, tmp.path()).expect("restart at max version");
        assert!(
            backup.is_none(),
            "database already at max version must not create a backup"
        );
        assert!(!tmp.path().join("backups").exists());
    }
}

#[test]
fn test_backup_retention_keeps_newest_three_and_preserves_unrelated_files() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("runlark.db");
    let backups_dir = tmp.path().join("backups");
    fs::create_dir_all(&backups_dir).expect("mkdir backups");
    let unrelated = backups_dir.join("keep-manual-note.txt");
    fs::write(&unrelated, "do not delete\n").expect("write unrelated file");

    let test_migrations: &[(i64, &str)] = &[
        (1, "CREATE TABLE step_1 (id INTEGER PRIMARY KEY);"),
        (2, "CREATE TABLE step_2 (id INTEGER PRIMARY KEY);"),
        (3, "CREATE TABLE step_3 (id INTEGER PRIMARY KEY);"),
        (4, "CREATE TABLE step_4 (id INTEGER PRIMARY KEY);"),
        (5, "CREATE TABLE step_5 (id INTEGER PRIMARY KEY);"),
    ];

    let conn = open_sqlite(&db_path).expect("open test db");
    // Initial fresh creation to v1: no backup.
    assert!(
        migrate_data_dir_with_list(&conn, tmp.path(), &test_migrations[..1])
            .expect("init v1")
            .is_none()
    );

    // Four migrating starts: v1->v2, v2->v3, v3->v4, v4->v5.
    let mut created_backups = Vec::new();
    for end in 2..=5 {
        let path = migrate_data_dir_with_list(&conn, tmp.path(), &test_migrations[..end])
            .unwrap_or_else(|e| panic!("migrate to {end}: {e}"))
            .expect("must write backup on upgrade");
        created_backups.push(
            path.file_name()
                .and_then(|n| n.to_str())
                .expect("utf8 name")
                .to_string(),
        );
    }

    let mut remaining_backups: Vec<String> = fs::read_dir(&backups_dir)
        .expect("read backups dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .into_string()
                .expect("utf8 entry")
        })
        .filter(|name| {
            name.strip_prefix("runlark-v")
                .and_then(|rest| rest.strip_suffix(".db"))
                .is_some()
        })
        .collect();
    remaining_backups.sort();

    let mut expected_newest_three = created_backups[1..].to_vec();
    expected_newest_three.sort();

    assert_eq!(remaining_backups.len(), 3);
    assert_eq!(remaining_backups, expected_newest_three);
    assert!(
        unrelated.is_file(),
        "unrelated file in backups/ must remain untouched"
    );
    assert_eq!(
        fs::read_to_string(&unrelated).expect("read unrelated"),
        "do not delete\n"
    );
}

#[test]
fn test_upgrade_v5_populated_fixture_to_current_schema_preserves_rows_and_canary() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("runlark.db");
    build_v5_populated_db(&db_path);

    let baseline_counts = {
        let conn = open_sqlite(&db_path).expect("open seeded v5 db");
        let counts = count_rows_per_user_table(&conn);
        assert_eq!(counts.len(), 24, "v5 schema must have 24 user tables");
        for (table, &count) in &counts {
            assert!(count > 0, "v5 fixture table {table} must be populated");
        }
        counts
    };

    let conn = open_sqlite(&db_path).expect("reopen seeded v5 db");
    let _ = migrate_data_dir(&conn, tmp.path()).expect("upgrade v5 fixture to current schema");

    let upgraded_counts = count_rows_per_user_table(&conn);
    for (table, expected_count) in &baseline_counts {
        assert_eq!(
            upgraded_counts.get(table),
            Some(expected_count),
            "row count changed for table {table}"
        );
    }

    // Verify domain stores deserialize every seeded entity and preserve the canary token.
    assert_eq!(
        ProjectStore::list_projects(&conn)
            .expect("list projects")
            .len(),
        1
    );
    assert_eq!(
        TaskStore::list_tasks(&conn, None, None)
            .expect("list tasks")
            .len(),
        5
    );
    assert_eq!(
        ProjectStore::list_runs_for_project(
            &conn,
            &runlark_domain::ProjectId::from("prj_v5_seed"),
        )
        .expect("list runs")
        .len(),
        8
    );
    assert_eq!(
        QuestionStore::list_pending(&conn)
            .expect("list pending questions")
            .len(),
        1
    );
    let unknown_attempts = AttemptStore::list_attempts_for_run(
        &conn,
        &runlark_domain::RunId::from("run_v5_interrupted"),
    )
    .expect("list interrupted attempts");
    assert_eq!(unknown_attempts.len(), 1);
    assert_eq!(unknown_attempts[0].cost_micro_usd, None);

    assert_eq!(
        DecisionStore::list_decisions_for_task(
            &conn,
            &runlark_domain::TaskId::from("tsk_v5_done"),
        )
        .expect("list decisions")
        .len(),
        1
    );

    let auth = TeamAuthStore::get_by_server(&conn, "https://team.runlark.example")
        .expect("get team auth session")
        .expect("team auth session must exist");
    assert_eq!(auth.bearer_token, CANARY_TEAM_TOKEN);

    // Every applied migration row (including backfilled v1..v5) has its SHA-256 SQL checksum.
    let mut mig_stmt = conn
        .prepare("SELECT version, checksum FROM schema_migrations ORDER BY version ASC")
        .expect("query schema_migrations checksums");
    let mig_rows: Vec<(i64, Option<String>)> = mig_stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("map schema_migrations")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect schema_migrations");
    let expected_migs: Vec<(i64, Option<String>)> = MIGRATIONS
        .iter()
        .map(|&(v, sql)| (v, Some(sha256_hex(sql.as_bytes()))))
        .collect();
    assert_eq!(mig_rows, expected_migs);
}

#[test]
fn test_upgrade_populated_v4_solo_db_to_v5_preserves_data_and_permissions() {
    let tmp = TempDir::new().expect("temp dir");
    let db_path = tmp.path().join("solo_v4.db");
    let conn = open_sqlite(&db_path).expect("open sqlite");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&db_path)
            .expect("db metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "SQLite DB file must be owner-only (0600)");
    }

    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY NOT NULL,
            applied_at INTEGER NOT NULL
        );",
    )
    .expect("create schema_migrations");
    for &(ver, sql) in &MIGRATIONS[..4] {
        conn.execute_batch(sql).expect("apply v1..v4 migration");
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, 100)",
            rusqlite::params![ver],
        )
        .expect("record migration");
    }

    let proj = runlark_domain::Project::new(
        runlark_domain::ProjectId::from("prj_v4"),
        "Solo V4",
        "/tmp/v4",
        "main",
        runlark_domain::BudgetPolicy::default(),
        runlark_domain::PolicyDigest::from("pol_v4"),
        runlark_domain::Timestamp(100),
    );
    ProjectStore::create_project(&conn, &proj).expect("seed v4 project");
    let task = runlark_domain::Task {
        id: runlark_domain::TaskId::from("tsk_v4"),
        project_id: proj.id.clone(),
        title: "Existing task".to_string(),
        description: "Preserved across v5 upgrade".to_string(),
        kind: runlark_domain::TaskKind::QuickFix,
        stage: runlark_domain::TaskStage::Inbox,
        workflow_stage: runlark_domain::WorkflowStage::Implementation,
        plan_text: None,
        plan_version: 0,
        base_ref: None,
        head_ref: None,
        pr_url: None,
        active_session_id: None,
        active_run_id: None,
        latest_run_id: None,
        budget_override: None,
        revision: runlark_domain::Revision(1),
        created_at: runlark_domain::Timestamp(110),
        updated_at: runlark_domain::Timestamp(110),
    };
    TaskStore::create_task(&conn, &task).expect("seed v4 task");

    initialize_schema(&conn).expect("upgrade populated v4 DB to v5");

    let loaded_proj = ProjectStore::get_project(&conn, &proj.id)
        .expect("get project")
        .expect("project preserved");
    assert_eq!(loaded_proj.name, "Solo V4");
    assert_eq!(
        runlark_local::SyncStore::get_ownership_mode(&conn, &proj.id).expect("ownership mode"),
        runlark_domain::ProjectOwnershipMode::SoloLocal
    );
    let loaded_task = TaskStore::get_task(&conn, &task.id)
        .expect("get task")
        .expect("task preserved");
    assert_eq!(loaded_task.title, "Existing task");
}
