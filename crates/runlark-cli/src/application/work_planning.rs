use super::after_commit::AfterCommit;
use super::command_flow::{AppError, CommandOutcome, LedgerEntry, LedgerPayload, execute};
use runlark_domain::kernel::plan::{PlanCommand, PlanDecider, PlanEvent, PlanState};
use runlark_domain::{
    BoardCommand, CommandId, DomainEvent, Revision, RunId, TaskId, Timestamp, UpdateTaskPlanCommand,
};
use runlark_local::{Connection, StorageError, TaskPlanRepository, sha256_hex};

fn prior_plan_expected_revision(payload_json: &str) -> Option<Revision> {
    match serde_json::from_str::<BoardCommand>(payload_json).ok()? {
        BoardCommand::UpdateTaskPlan(prev) => Some(prev.expected_revision),
        _ => None,
    }
}

/// Updates a task's plan text and bumps `plan_version` via [`PlanDecider`] and [`TaskPlanRepository`].
///
/// Preserves the `BoardCommand::UpdateTaskPlan` ledger format and canonical hash so prior rows
/// replay idempotently.
///
/// # Errors
/// Returns [`AppError`] on payload conflict, missing task, blank plan text, revision mismatch,
/// or `SQLite` failure.
pub fn update_plan(
    conn: &mut Connection,
    after_commit: &AfterCommit,
    command_id: &CommandId,
    task_id: &TaskId,
    plan_text: String,
    expected: Option<Revision>,
    now: Timestamp,
) -> Result<CommandOutcome<PlanState>, AppError> {
    let command = PlanCommand::Update { text: plan_text };
    let PlanCommand::Update { ref text } = command;

    let encode = |expected_revision: Revision| -> Result<LedgerPayload, StorageError> {
        let board_cmd = BoardCommand::UpdateTaskPlan(UpdateTaskPlanCommand {
            command_id: command_id.clone(),
            task_id: task_id.clone(),
            plan_text: text.clone(),
            expected_revision,
            created_at: now,
        });
        let payload_json = serde_json::to_string(&board_cmd)?;
        let canonical_json = serde_json::to_string(&board_cmd.canonical_for_hash())?;
        let payload_hash = sha256_hex(canonical_json.as_bytes());
        Ok(LedgerPayload {
            payload_json,
            payload_hash,
        })
    };

    let ledger_entry = LedgerEntry {
        command_id,
        aggregate_type: "task",
        aggregate_id: task_id.as_ref(),
        command_type: "update_task_plan",
        not_found_code: "task_not_found",
        now,
        prior_revision: prior_plan_expected_revision,
        encode: &encode,
    };

    execute::<PlanDecider, TaskPlanRepository, _>(
        conn,
        after_commit,
        &ledger_entry,
        task_id,
        expected,
        &command,
        |idx, event: &PlanEvent| {
            let run_id = RunId::from(format!("board:{}:{idx}", task_id.as_ref()));
            let domain_event = DomainEvent::from((task_id.clone(), now, event));
            (run_id, domain_event)
        },
    )
}
