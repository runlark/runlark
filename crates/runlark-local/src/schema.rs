use crate::connection::{to_sql_i64, verify_backup_integrity};
use crate::enum_codec::sha256_hex;
use crate::error::StorageError;
use rusqlite::{Connection, OptionalExtension};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Number of pre-migration `runlark-v*-to-v*-*.db` snapshots retained in `<data_dir>/backups/`
/// after a pending migration completes; older automatic snapshots are removed while manual files
/// in `backups/` are left untouched.
const MAX_PRE_MIGRATION_BACKUPS: usize = 3;

/// Embedded `SQLite` schema migrations in strict ascending version order.
pub const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../migrations/0001_initial.sql")),
    (2, include_str!("../migrations/0002_questions.sql")),
    (3, include_str!("../migrations/0003_dsh_cursors.sql")),
    (
        4,
        include_str!("../migrations/0004_a1_board_and_history.sql"),
    ),
    (
        5,
        include_str!("../migrations/0005_a2_collaboration_sync.sql"),
    ),
];

#[derive(Debug)]
struct AppliedRow {
    version: i64,
    checksum: Option<String>,
}

#[derive(Debug)]
struct AppliedState {
    table_exists: bool,
    has_checksum_column: bool,
    applied: Vec<AppliedRow>,
}

fn current_timestamp_ms() -> u64 {
    u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}

/// Reads `schema_migrations` metadata and rows using read-only queries so incompatible databases
/// remain bit-for-bit untouched.
fn read_applied_state(conn: &Connection) -> Result<AppliedState, StorageError> {
    let table_exists: bool = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_migrations'",
            [],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);

    if !table_exists {
        return Ok(AppliedState {
            table_exists: false,
            has_checksum_column: false,
            applied: Vec::new(),
        });
    }

    let mut col_stmt = conn.prepare("PRAGMA table_info(schema_migrations);")?;
    let col_names: Vec<String> = col_stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    let has_checksum_column = col_names.iter().any(|name| name == "checksum");

    let applied: Vec<AppliedRow> = if has_checksum_column {
        let mut stmt =
            conn.prepare("SELECT version, checksum FROM schema_migrations ORDER BY version ASC")?;
        stmt.query_map([], |row| {
            Ok(AppliedRow {
                version: row.get(0)?,
                checksum: row.get(1)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?
    } else {
        let mut stmt =
            conn.prepare("SELECT version FROM schema_migrations ORDER BY version ASC")?;
        stmt.query_map([], |row| {
            Ok(AppliedRow {
                version: row.get(0)?,
                checksum: None,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?
    };

    Ok(AppliedState {
        table_exists: true,
        has_checksum_column,
        applied,
    })
}

/// Validates that `applied` is a strict prefix of `migrations` with matching SHA-256 checksums.
fn validate_applied_rows(
    applied: &[AppliedRow],
    migrations: &[(i64, &str)],
) -> Result<(), StorageError> {
    for pair in migrations.windows(2) {
        if pair[0].0 >= pair[1].0 {
            return Err(StorageError::InvalidState(format!(
                "migration list versions must be strictly ascending, got {} before {}",
                pair[0].0, pair[1].0
            )));
        }
    }

    if applied.is_empty() {
        return Ok(());
    }

    let binary_max = migrations.last().map_or(0, |&(version, _)| version);
    let database_max = applied.last().map_or(0, |row| row.version);

    if database_max > binary_max {
        return Err(StorageError::SchemaFromNewerBuild {
            database_max,
            binary_max,
        });
    }

    for row in applied {
        if !migrations.iter().any(|&(v, _)| v == row.version) {
            return Err(StorageError::InvalidState(format!(
                "unknown schema migration version {} recorded in schema_migrations",
                row.version
            )));
        }
    }

    let mut missing = Vec::new();
    for &(version, _) in migrations {
        if version >= database_max {
            break;
        }
        if applied
            .binary_search_by_key(&version, |r| r.version)
            .is_err()
        {
            missing.push(version);
        }
    }
    if !missing.is_empty() {
        return Err(StorageError::SchemaMigrationsOutOfOrder {
            missing,
            applied_after: database_max,
        });
    }

    for (row, &(version, sql)) in applied.iter().zip(migrations.iter()) {
        if let Some(recorded) = &row.checksum {
            let expected = sha256_hex(sql.as_bytes());
            if recorded != &expected {
                return Err(StorageError::SchemaMigrationChanged { version });
            }
        }
    }

    Ok(())
}

fn inspect_and_validate(
    conn: &Connection,
    migrations: &[(i64, &str)],
) -> Result<AppliedState, StorageError> {
    let state = read_applied_state(conn)?;
    validate_applied_rows(&state.applied, migrations)?;
    Ok(state)
}

fn apply_validated_migrations(
    conn: &Connection,
    state: &AppliedState,
    migrations: &[(i64, &str)],
) -> Result<(), StorageError> {
    let needs_backfill = state.applied.iter().any(|row| row.checksum.is_none());
    let has_pending = state.applied.len() < migrations.len();

    if state.table_exists && state.has_checksum_column && !needs_backfill && !has_pending {
        return Ok(());
    }

    if !state.table_exists {
        conn.execute_batch(concat!(
            "CREATE TABLE IF NOT EXISTS schema_migrations (",
            "version INTEGER PRIMARY KEY NOT NULL, ",
            "applied_at INTEGER NOT NULL, ",
            "checksum TEXT);"
        ))?;
    } else if !state.has_checksum_column {
        conn.execute_batch("ALTER TABLE schema_migrations ADD COLUMN checksum TEXT;")?;
    }

    if needs_backfill {
        let tx = conn.unchecked_transaction()?;
        for (row, &(version, sql)) in state.applied.iter().zip(migrations.iter()) {
            if row.checksum.is_none() {
                let checksum = sha256_hex(sql.as_bytes());
                tx.execute(
                    "UPDATE schema_migrations SET checksum = ?1 WHERE version = ?2",
                    (&checksum, version),
                )?;
            }
        }
        tx.commit()?;
    }

    let now = to_sql_i64(current_timestamp_ms())?;
    for &(version, sql) in &migrations[state.applied.len()..] {
        let checksum = sha256_hex(sql.as_bytes());
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at, checksum) VALUES (?1, ?2, ?3)",
            (version, now, &checksum),
        )?;
        tx.commit()?;
    }

    Ok(())
}

fn parse_migration_backup_timestamp(file_name: &str) -> Option<u64> {
    let inner = file_name.strip_prefix("runlark-v")?.strip_suffix(".db")?;
    let (source_ver, rest) = inner.split_once("-to-v")?;
    let (target_ver, timestamp_ms) = rest.rsplit_once('-')?;
    if source_ver.is_empty()
        || !source_ver.bytes().all(|b| b.is_ascii_digit())
        || target_ver.is_empty()
        || !target_ver.bytes().all(|b| b.is_ascii_digit())
        || timestamp_ms.is_empty()
        || !timestamp_ms.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    timestamp_ms.parse::<u64>().ok()
}

fn write_pre_migration_backup(
    conn: &Connection,
    data_dir: &Path,
    from_version: i64,
    to_version: i64,
) -> Result<PathBuf, StorageError> {
    let backups_dir = data_dir.join("backups");
    let existed = backups_dir.exists();
    if !existed {
        fs::create_dir_all(&backups_dir).map_err(|err| StorageError::BackupFailed {
            path: backups_dir.clone(),
            reason: err.to_string(),
        })?;
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = fs::metadata(&backups_dir).map_err(|err| StorageError::BackupFailed {
            path: backups_dir.clone(),
            reason: err.to_string(),
        })?;
        let mode = meta.permissions().mode() & 0o777;
        if !existed || ((mode & 0o200) != 0 && mode != 0o700) {
            fs::set_permissions(&backups_dir, fs::Permissions::from_mode(0o700)).map_err(
                |err| StorageError::BackupFailed {
                    path: backups_dir.clone(),
                    reason: err.to_string(),
                },
            )?;
        }
    }

    let mut max_existing_ts: Option<u64> = None;
    let dir_iter = fs::read_dir(&backups_dir).map_err(|err| StorageError::BackupFailed {
        path: backups_dir.clone(),
        reason: err.to_string(),
    })?;
    for entry in dir_iter {
        let entry = entry.map_err(|err| StorageError::BackupFailed {
            path: backups_dir.clone(),
            reason: err.to_string(),
        })?;
        if let Some(name) = entry.file_name().to_str()
            && let Some(ts) = parse_migration_backup_timestamp(name)
        {
            max_existing_ts = Some(max_existing_ts.map_or(ts, |prev| prev.max(ts)));
        }
    }

    let mut ts = current_timestamp_ms();
    if let Some(prev) = max_existing_ts
        && ts <= prev
    {
        ts = prev
            .checked_add(1)
            .ok_or_else(|| StorageError::BackupFailed {
                path: backups_dir.clone(),
                reason: "backup timestamp overflowed u64::MAX".to_string(),
            })?;
    }

    let backup_path = loop {
        let candidate =
            backups_dir.join(format!("runlark-v{from_version}-to-v{to_version}-{ts}.db"));
        if !candidate.exists() {
            break candidate;
        }
        ts = ts
            .checked_add(1)
            .ok_or_else(|| StorageError::BackupFailed {
                path: backups_dir.clone(),
                reason: "backup timestamp overflowed u64::MAX".to_string(),
            })?;
    };

    let backup_str = backup_path
        .to_str()
        .ok_or_else(|| StorageError::BackupFailed {
            path: backup_path.clone(),
            reason: "backup path is not valid UTF-8".to_string(),
        })?;

    if let Err(err) = conn.execute("VACUUM INTO ?1", [backup_str]) {
        let _ = fs::remove_file(&backup_path);
        return Err(StorageError::BackupFailed {
            path: backup_path,
            reason: err.to_string(),
        });
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(err) = fs::set_permissions(&backup_path, fs::Permissions::from_mode(0o600)) {
            let _ = fs::remove_file(&backup_path);
            return Err(StorageError::BackupFailed {
                path: backup_path,
                reason: err.to_string(),
            });
        }
    }

    if let Err(err) = verify_backup_integrity(&backup_path, from_version) {
        let _ = fs::remove_file(&backup_path);
        return Err(err);
    }

    Ok(backup_path)
}

fn prune_old_migration_backups(backups_dir: &Path) -> Result<(), StorageError> {
    let mut backups: Vec<(u64, String, PathBuf)> = Vec::new();
    let dir_iter = fs::read_dir(backups_dir).map_err(|err| StorageError::BackupFailed {
        path: backups_dir.to_path_buf(),
        reason: err.to_string(),
    })?;
    for entry in dir_iter {
        let entry = entry.map_err(|err| StorageError::BackupFailed {
            path: backups_dir.to_path_buf(),
            reason: err.to_string(),
        })?;
        let path = entry.path();
        if path.is_file()
            && let Some(name) = entry.file_name().to_str()
            && let Some(ts) = parse_migration_backup_timestamp(name)
        {
            backups.push((ts, name.to_string(), path));
        }
    }

    backups.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let remove_count = backups.len().saturating_sub(MAX_PRE_MIGRATION_BACKUPS);
    for (_, _, stale_path) in backups.into_iter().take(remove_count) {
        fs::remove_file(&stale_path).map_err(|err| StorageError::BackupFailed {
            path: stale_path,
            reason: err.to_string(),
        })?;
    }
    Ok(())
}

/// Validates applied `schema_migrations` (prefix + SHA-256 checksums) and applies pending
/// embedded `SQLite` migrations in version order.
///
/// # Errors
/// Returns [`StorageError::SchemaFromNewerBuild`], [`StorageError::SchemaMigrationChanged`], or
/// [`StorageError::SchemaMigrationsOutOfOrder`] (changing nothing) if applied migrations are
/// incompatible, or [`StorageError`] on DDL/bookkeeping failure.
pub fn initialize_schema(conn: &Connection) -> Result<(), StorageError> {
    apply_migrations(conn, MIGRATIONS)
}

/// Validates applied `schema_migrations` against `migrations` and applies pending entries.
///
/// # Errors
/// Returns [`StorageError::SchemaFromNewerBuild`], [`StorageError::SchemaMigrationChanged`], or
/// [`StorageError::SchemaMigrationsOutOfOrder`] (changing nothing) if applied migrations are
/// incompatible, or [`StorageError`] on DDL/bookkeeping failure.
pub fn apply_migrations(conn: &Connection, migrations: &[(i64, &str)]) -> Result<(), StorageError> {
    let state = inspect_and_validate(conn, migrations)?;
    apply_validated_migrations(conn, &state, migrations)
}

/// Validates applied migrations, writes a verified `VACUUM INTO` backup under `<data_dir>/backups`
/// (`0700` dir, `0600` file, `PRAGMA integrity_check`) when upgrading an existing database,
/// applies pending embedded migrations, and retains the newest three pre-migration backups.
///
/// # Errors
/// Returns [`StorageError`] (leaving `schema_migrations` untouched) if validation or backup fails,
/// or if migration execution fails.
pub fn migrate_data_dir(
    conn: &Connection,
    data_dir: &Path,
) -> Result<Option<PathBuf>, StorageError> {
    migrate_data_dir_with_list(conn, data_dir, MIGRATIONS)
}

/// Validates applied migrations against `migrations`, writes a verified pre-migration backup when
/// upgrading an existing database, applies pending entries, and retains the newest three backups.
///
/// # Errors
/// Returns [`StorageError`] (leaving `schema_migrations` untouched) if validation or backup fails,
/// or if migration execution fails.
pub fn migrate_data_dir_with_list(
    conn: &Connection,
    data_dir: &Path,
    migrations: &[(i64, &str)],
) -> Result<Option<PathBuf>, StorageError> {
    let state = inspect_and_validate(conn, migrations)?;
    let backup_path = if !state.applied.is_empty() && state.applied.len() < migrations.len() {
        let from_version = state.applied.last().map_or(0, |r| r.version);
        let to_version = migrations.last().map_or(0, |&(v, _)| v);
        Some(write_pre_migration_backup(
            conn,
            data_dir,
            from_version,
            to_version,
        )?)
    } else {
        None
    };

    apply_validated_migrations(conn, &state, migrations)?;

    if backup_path.is_some() {
        prune_old_migration_backups(&data_dir.join("backups"))?;
    }

    Ok(backup_path)
}
