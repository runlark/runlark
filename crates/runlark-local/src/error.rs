use runlark_domain::{
    ArtifactDigest, CommandId, CursorSeq, DecisionId, DomainError, DraftId, ProjectId, QuestionId,
    Revision, RunId, SessionId, TaskId, TransitionError,
};
use std::path::PathBuf;
use thiserror::Error;

/// Storage and persistence errors for local `SQLite` and CAS operations.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Filesystem I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Domain transition error: {0}")]
    Transition(#[from] TransitionError),

    #[error("Domain validation error: {0}")]
    Domain(#[from] DomainError),

    #[error("Command payload conflict: command {0} exists with differing payload")]
    CommandPayloadConflict(CommandId),

    #[error("Revision mismatch: expected {expected}, actual {actual}")]
    RevisionMismatch {
        expected: Revision,
        actual: Revision,
    },

    #[error("Command `{0}` has migrated to an application service")]
    MigratedCommand(&'static str),

    #[error("Session not found: {0}")]
    SessionNotFound(SessionId),

    #[error("Run not found: {0}")]
    RunNotFound(RunId),

    #[error("Question not found: {0}")]
    QuestionNotFound(QuestionId),

    #[error("Project not found: {0}")]
    ProjectNotFound(ProjectId),

    #[error("Task not found: {0}")]
    TaskNotFound(TaskId),

    #[error("Decision not found: {0}")]
    DecisionNotFound(DecisionId),

    #[error("Offline draft not found: {0}")]
    DraftNotFound(DraftId),

    #[error("Sync outbox entry not found: {0}")]
    SyncOutboxNotFound(CommandId),

    #[error("Workspace cursor gap: expected {expected}, got {actual}")]
    CursorGap {
        expected: CursorSeq,
        actual: CursorSeq,
    },

    #[error("Artifact blob not found in CAS: {0}")]
    ArtifactNotFound(ArtifactDigest),

    #[error("Corrupt CAS artifact {digest}: expected {expected}, got {actual}")]
    CorruptArtifact {
        digest: ArtifactDigest,
        expected: String,
        actual: String,
    },

    #[error(
        "database schema version {database_max} is newer than binary maximum {binary_max}; run a matching build or restore a backup"
    )]
    SchemaFromNewerBuild { database_max: i64, binary_max: i64 },

    #[error(
        "schema migration {version} checksum differs from this binary's SQL; run the matching build or restore a backup"
    )]
    SchemaMigrationChanged { version: i64 },

    #[error(
        "schema migrations out of order: missing {missing:?} before applied version {applied_after}; run a matching build or restore a backup"
    )]
    SchemaMigrationsOutOfOrder {
        missing: Vec<i64>,
        applied_after: i64,
    },

    #[error("pre-migration backup failed at {}: {reason}", path.display())]
    BackupFailed { path: PathBuf, reason: String },

    #[error("Invalid storage state: {0}")]
    InvalidState(String),
}
