use crate::connection::{from_sql_i64, to_sql_i64};
use crate::error::StorageError;
use crate::repository::{Loaded, Repository};
use runlark_domain::kernel::plan::{PlanDecider, PlanState};
use runlark_domain::{Revision, TaskId, Timestamp};
use rusqlite::{Connection, OptionalExtension, params};

/// `SQLite` repository persisting the [`PlanDecider`] slice of a task row.
pub struct TaskPlanRepository;

impl Repository<PlanDecider> for TaskPlanRepository {
    type Id = TaskId;

    fn load(conn: &Connection, id: &Self::Id) -> Result<Loaded<PlanState>, StorageError> {
        let row = conn
            .query_row(
                "SELECT plan_text, plan_version, revision FROM tasks WHERE task_id = ?1",
                params![id.as_ref()],
                |row| {
                    let plan_text: Option<String> = row.get(0)?;
                    let plan_ver_raw: i64 = row.get(1)?;
                    let rev = from_sql_i64(row.get::<_, i64>(2)?, 2)?;
                    let plan_version = u32::try_from(plan_ver_raw).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            1,
                            rusqlite::types::Type::Integer,
                            Box::new(e),
                        )
                    })?;
                    Ok((plan_text, plan_version, Revision(rev)))
                },
            )
            .optional()?;

        match row {
            None => Ok(Loaded {
                state: PlanState::Absent,
                revision: Revision(0),
            }),
            Some((text, version, revision)) => Ok(Loaded {
                state: PlanState::Present { version, text },
                revision,
            }),
        }
    }

    fn save(
        conn: &Connection,
        id: &Self::Id,
        expected: Revision,
        state: &PlanState,
        now: Timestamp,
    ) -> Result<Revision, StorageError> {
        let PlanState::Present { version, text } = state else {
            return Err(StorageError::TaskNotFound(id.clone()));
        };
        let next_revision = expected
            .0
            .checked_add(1)
            .map(Revision)
            .ok_or_else(|| StorageError::InvalidState("task revision overflow".to_string()))?;

        let affected = conn.execute(
            concat!(
                "UPDATE tasks ",
                "SET plan_text = ?2, plan_version = ?3, revision = ?4, updated_at = ?5 ",
                "WHERE task_id = ?1 AND revision = ?6"
            ),
            params![
                id.as_ref(),
                text,
                i64::from(*version),
                to_sql_i64(next_revision.0)?,
                to_sql_i64(now.0)?,
                to_sql_i64(expected.0)?,
            ],
        )?;

        if affected == 0 {
            let actual_opt = conn
                .query_row(
                    "SELECT revision FROM tasks WHERE task_id = ?1",
                    params![id.as_ref()],
                    |row| from_sql_i64(row.get::<_, i64>(0)?, 0),
                )
                .optional()?;
            return match actual_opt {
                Some(actual) => Err(StorageError::RevisionMismatch {
                    expected,
                    actual: Revision(actual),
                }),
                None => Err(StorageError::TaskNotFound(id.clone())),
            };
        }

        Ok(next_revision)
    }
}
