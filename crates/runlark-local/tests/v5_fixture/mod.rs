use runlark_local::{Connection, MIGRATIONS, open_sqlite, sha256_hex};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const V5_SEED_SQL: &str = include_str!("../fixtures/v5_populated.sql");
pub const CANARY_TEAM_TOKEN: &str = "canary-test-token-v5-seed";

pub fn file_sha256(path: &Path) -> String {
    sha256_hex(&fs::read(path).expect("read db file for sha256"))
}

/// Builds a schema-5 `SQLite` database at `db_path` by applying migrations 1..=5 with the
/// pre-checksum `schema_migrations` layout and seeding `v5_populated.sql`.
pub fn build_v5_populated_db(db_path: &Path) {
    let conn = open_sqlite(db_path).expect("open v5 fixture db");
    conn.execute_batch(concat!(
        "CREATE TABLE IF NOT EXISTS schema_migrations (",
        "version INTEGER PRIMARY KEY NOT NULL, ",
        "applied_at INTEGER NOT NULL);"
    ))
    .expect("create legacy schema_migrations");

    for &(version, sql) in &MIGRATIONS[..5] {
        conn.execute_batch(sql)
            .unwrap_or_else(|e| panic!("apply v{version} SQL: {e}"));
        conn.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![version, 1_700_000_000_000_i64 + version],
        )
        .expect("record legacy v1..v5 migration");
    }

    conn.execute_batch(V5_SEED_SQL)
        .expect("seed v5_populated.sql");

    let fk_violations: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .expect("check foreign keys on v5 fixture");
    assert_eq!(fk_violations, 0, "v5 fixture must have zero FK violations");
}

/// Returns a sorted map of `(table_name, row_count)` for every user table except `schema_migrations`.
pub fn count_rows_per_user_table(conn: &Connection) -> BTreeMap<String, i64> {
    let mut stmt = conn
        .prepare(concat!(
            "SELECT name FROM sqlite_master ",
            "WHERE type = 'table' AND name NOT LIKE 'sqlite_%' AND name != 'schema_migrations' ",
            "ORDER BY name ASC"
        ))
        .expect("list user tables");
    let tables: Vec<String> = stmt
        .query_map([], |row| row.get(0))
        .expect("query table names")
        .collect::<Result<Vec<_>, _>>()
        .expect("collect table names");

    let mut counts = BTreeMap::new();
    for table in tables {
        let query = format!("SELECT COUNT(*) FROM \"{table}\"");
        let count: i64 = conn
            .query_row(&query, [], |row| row.get(0))
            .unwrap_or_else(|e| panic!("count rows in {table}: {e}"));
        counts.insert(table, count);
    }
    counts
}
