use super::after_commit::AfterCommit;
use runlark_domain::kernel::plan::PlanError;
use runlark_domain::kernel::{Decider, fold};
use runlark_domain::{CommandId, DomainEvent, Revision, RunId, Timestamp};
use runlark_local::{
    BoardStore, CommandRecordMeta, Connection, EventStore, Repository, StorageError,
    with_immediate_tx,
};
use thiserror::Error;

/// Transport-agnostic error returned by daemon application services.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{message}")]
    NotFound { code: &'static str, message: String },

    #[error("{message}")]
    Rejected { code: &'static str, message: String },

    #[error("Revision mismatch: expected {expected}, actual {actual}")]
    RevisionMismatch {
        expected: Revision,
        actual: Revision,
    },

    #[error("Command payload conflict: command {0} exists with differing payload")]
    CommandPayloadConflict(CommandId),

    #[error(transparent)]
    Storage(StorageError),
}

impl From<StorageError> for AppError {
    fn from(err: StorageError) -> Self {
        match err {
            StorageError::RevisionMismatch { expected, actual } => {
                Self::RevisionMismatch { expected, actual }
            }
            StorageError::CommandPayloadConflict(id) => Self::CommandPayloadConflict(id),
            StorageError::TaskNotFound(id) => Self::NotFound {
                code: "task_not_found",
                message: format!("Task not found: {id}"),
            },
            other => Self::Storage(other),
        }
    }
}

impl From<PlanError> for AppError {
    fn from(err: PlanError) -> Self {
        match err {
            PlanError::TaskNotFound => Self::NotFound {
                code: "task_not_found",
                message: "Task not found".to_string(),
            },
            PlanError::BlankText => Self::Rejected {
                code: "invalid_plan",
                message: "plan_text is required".to_string(),
            },
            PlanError::VersionExhausted => Self::Rejected {
                code: "plan_version_exhausted",
                message: "plan version overflow".to_string(),
            },
        }
    }
}

/// Result of executing or replaying an application command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutcome<S> {
    pub state: S,
    pub revision: Revision,
    pub replayed: bool,
}

/// Serialized command payload and canonical SHA-256 hash stored in `board_commands`.
pub struct LedgerPayload {
    pub payload_json: String,
    pub payload_hash: String,
}

/// Descriptor binding an application command to the `board_commands` idempotency ledger.
pub struct LedgerEntry<'a> {
    pub command_id: &'a CommandId,
    pub aggregate_type: &'static str,
    pub aggregate_id: &'a str,
    pub command_type: &'static str,
    pub not_found_code: &'static str,
    pub now: Timestamp,
    pub prior_revision: fn(&str) -> Option<Revision>,
    pub encode: &'a dyn Fn(Revision) -> Result<LedgerPayload, StorageError>,
}

/// Runs one command through the idempotency ledger, decider, repository, event journal, and
/// post-commit fan-out inside a single `SQLite` `IMMEDIATE` transaction.
///
/// # Errors
/// Returns [`AppError`] on payload conflict, missing aggregate, decider rejection, revision
/// conflict, or `SQLite` failure.
pub fn execute<D, R, J>(
    conn: &mut Connection,
    after_commit: &AfterCommit,
    ledger_entry: &LedgerEntry<'_>,
    id: &R::Id,
    expected: Option<Revision>,
    command: &D::Command,
    to_journal: J,
) -> Result<CommandOutcome<D::State>, AppError>
where
    D: Decider,
    D::Error: Into<AppError>,
    R: Repository<D>,
    J: Fn(usize, &D::Event) -> (RunId, DomainEvent),
{
    let (outcome, stored_events) = with_immediate_tx::<_, AppError, _>(conn, |tx| {
        if let Some(existing) = BoardStore::lookup_board_command(tx, ledger_entry.command_id)? {
            let hash_rev = expected
                .or_else(|| (ledger_entry.prior_revision)(&existing.payload))
                .unwrap_or(Revision(0));
            let candidate = (ledger_entry.encode)(hash_rev)?;
            if existing.payload_hash != candidate.payload_hash {
                return Err(AppError::CommandPayloadConflict(
                    ledger_entry.command_id.clone(),
                ));
            }
            let loaded = R::load(tx, id)?;
            if loaded.revision == Revision(0) {
                return Err(AppError::NotFound {
                    code: ledger_entry.not_found_code,
                    message: format!(
                        "{} not found: {}",
                        ledger_entry.aggregate_type, ledger_entry.aggregate_id
                    ),
                });
            }
            return Ok((
                CommandOutcome {
                    state: loaded.state,
                    revision: loaded.revision,
                    replayed: true,
                },
                Vec::new(),
            ));
        }

        let loaded = R::load(tx, id)?;
        let events = D::decide(command, &loaded.state).map_err(Into::into)?;
        let next_state = fold::<D>(loaded.state, &events);
        let expected_rev = expected.unwrap_or(loaded.revision);
        let next_revision = R::save(tx, id, expected_rev, &next_state, ledger_entry.now)?;

        let mut stored = Vec::with_capacity(events.len());
        for (idx, event) in events.iter().enumerate() {
            let (run_id, domain_event) = to_journal(idx, event);
            stored.push(EventStore::append_domain_event(
                tx,
                &run_id,
                &domain_event,
                ledger_entry.now,
            )?);
        }

        let encoded = (ledger_entry.encode)(expected_rev)?;
        BoardStore::insert_board_command(
            tx,
            &CommandRecordMeta {
                command_id: ledger_entry.command_id,
                aggregate_type: ledger_entry.aggregate_type,
                aggregate_id: ledger_entry.aggregate_id,
                command_type: ledger_entry.command_type,
                payload_json: &encoded.payload_json,
                payload_hash: &encoded.payload_hash,
                expected_revision: expected_rev,
                now: ledger_entry.now,
            },
        )?;

        Ok((
            CommandOutcome {
                state: next_state,
                revision: next_revision,
                replayed: false,
            },
            stored,
        ))
    })?;

    if !outcome.replayed {
        after_commit.committed(&stored_events);
    }
    Ok(outcome)
}
