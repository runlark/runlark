use crate::error::StorageError;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use std::path::Path;

/// Converts an unsigned integer to `SQLite` `i64`, rejecting values above `i64::MAX`.
///
/// # Errors
/// Returns `StorageError::InvalidState` if `val` exceeds `i64::MAX`.
pub fn to_sql_i64(val: u64) -> Result<i64, StorageError> {
    i64::try_from(val).map_err(|_| {
        StorageError::InvalidState(format!("integer value {val} exceeds SQLite i64 range"))
    })
}

/// Converts a non-negative `SQLite` `i64` column value back to `u64`.
///
/// # Errors
/// Returns `rusqlite::Error::IntegralValueOutOfRange` if `val` is negative.
pub fn from_sql_i64(val: i64, column: usize) -> rusqlite::Result<u64> {
    u64::try_from(val).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(column, val))
}

/// Configures standard pragmas on a `SQLite` connection (`journal_mode = WAL` on file databases,
/// `synchronous = FULL`, `foreign_keys = ON`, `busy_timeout = 5000`) so committed intents are
/// durable on disk before external effects run.
///
/// # Errors
/// Returns `StorageError` if pragma execution fails.
pub fn configure_connection(conn: &Connection) -> Result<(), StorageError> {
    conn.execute_batch(concat!(
        "PRAGMA journal_mode = WAL;",
        "PRAGMA synchronous = FULL;",
        "PRAGMA foreign_keys = ON;",
        "PRAGMA busy_timeout = 5000;"
    ))?;
    Ok(())
}

/// Opens a `SQLite` database at the specified path with standard concurrency pragmas and
/// owner-only file permissions (`0600`) on Unix.
///
/// # Errors
/// Returns `StorageError` if connection opening or pragma setup fails.
pub fn open_sqlite<P: AsRef<Path>>(path: P) -> Result<Connection, StorageError> {
    let path_ref = path.as_ref();
    let conn = Connection::open(path_ref)?;
    #[cfg(unix)]
    restrict_sqlite_permissions(path_ref);
    configure_connection(&conn)?;
    #[cfg(unix)]
    restrict_sqlite_sidecars(path_ref);
    Ok(conn)
}

#[cfg(unix)]
fn restrict_sqlite_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if path.is_file() {
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
}

#[cfg(unix)]
fn restrict_sqlite_sidecars(path: &Path) {
    let base = path.as_os_str().to_os_string();
    for suffix in ["-wal", "-shm"] {
        let mut sidecar = base.clone();
        sidecar.push(suffix);
        restrict_sqlite_permissions(Path::new(&sidecar));
    }
}

/// Opens an in-memory `SQLite` database for ephemeral test suites.
///
/// # Errors
/// Returns `StorageError` if in-memory connection initialization fails.
pub fn open_in_memory() -> Result<Connection, StorageError> {
    let conn = Connection::open_in_memory()?;
    configure_connection(&conn)?;
    Ok(conn)
}

/// Runs `f` inside a single `TransactionBehavior::Immediate` `SQLite` transaction and commits it.
///
/// # Errors
/// Returns `E` (and rolls back the transaction on drop) if starting the transaction,
/// running `f`, or committing fails.
pub fn with_immediate_tx<T, E, F>(conn: &mut Connection, f: F) -> Result<T, E>
where
    E: From<StorageError>,
    F: FnOnce(&Connection) -> Result<T, E>,
{
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StorageError::from)?;
    let result = f(&tx)?;
    tx.commit().map_err(StorageError::from)?;
    Ok(result)
}

/// Opens a `VACUUM INTO` rollback-journal backup read-only (creating no WAL/SHM sidecars),
/// rejects zero-byte files, verifies `PRAGMA integrity_check == "ok"`, and confirms
/// `schema_migrations` ends at `expected_max_version`.
pub(crate) fn verify_backup_integrity(
    path: &Path,
    expected_max_version: i64,
) -> Result<(), StorageError> {
    let size = std::fs::metadata(path)
        .map_err(|err| StorageError::BackupFailed {
            path: path.to_path_buf(),
            reason: err.to_string(),
        })?
        .len();
    if size == 0 {
        return Err(StorageError::BackupFailed {
            path: path.to_path_buf(),
            reason: "backup file is empty (0 bytes)".to_string(),
        });
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|err| StorageError::BackupFailed {
        path: path.to_path_buf(),
        reason: err.to_string(),
    })?;
    let mut stmt =
        conn.prepare("PRAGMA integrity_check;")
            .map_err(|err| StorageError::BackupFailed {
                path: path.to_path_buf(),
                reason: err.to_string(),
            })?;
    let rows: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .and_then(Iterator::collect)
        .map_err(|err| StorageError::BackupFailed {
            path: path.to_path_buf(),
            reason: err.to_string(),
        })?;
    if rows.len() != 1 || rows[0] != "ok" {
        return Err(StorageError::BackupFailed {
            path: path.to_path_buf(),
            reason: format!("PRAGMA integrity_check failed: {}", rows.join("; ")),
        });
    }
    let recorded_max: Option<i64> = conn
        .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .map_err(|err| StorageError::BackupFailed {
            path: path.to_path_buf(),
            reason: err.to_string(),
        })?;
    if recorded_max != Some(expected_max_version) {
        return Err(StorageError::BackupFailed {
            path: path.to_path_buf(),
            reason: format!(
                "backup schema_migrations max version {recorded_max:?} != expected {expected_max_version}"
            ),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{open_sqlite, verify_backup_integrity};
    use crate::error::StorageError;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn verify_backup_integrity_rejects_empty_file_and_wrong_schema_version() {
        let tmp = TempDir::new().expect("tempdir");
        let empty_path = tmp.path().join("zero.db");
        fs::write(&empty_path, b"").expect("write 0-byte file");
        assert!(matches!(
            verify_backup_integrity(&empty_path, 5),
            Err(StorageError::BackupFailed { .. })
        ));

        let wrong_ver_path = tmp.path().join("wrong_ver.db");
        {
            let conn = open_sqlite(&wrong_ver_path).expect("open db");
            conn.execute_batch(concat!(
                "CREATE TABLE schema_migrations (",
                "version INTEGER PRIMARY KEY NOT NULL, applied_at INTEGER NOT NULL);",
                "INSERT INTO schema_migrations (version, applied_at) VALUES (4, 100);"
            ))
            .expect("seed v4");
        }
        assert!(matches!(
            verify_backup_integrity(&wrong_ver_path, 5),
            Err(StorageError::BackupFailed { .. })
        ));
        verify_backup_integrity(&wrong_ver_path, 4).expect("matching max version must pass");
    }
}
