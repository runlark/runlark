use runlark_domain::kernel::plan::{PlanDecider, PlanState};
use runlark_domain::{
    BoardCommand, BudgetPolicy, CommandId, CreateProjectCommand, CreateTaskCommand, PolicyDigest,
    ProjectId, Revision, TaskId, TaskKind, Timestamp, UpdateTaskPlanCommand,
};
use runlark_local::{
    BoardStore, Loaded, Repository, StorageError, TaskPlanRepository, TaskStore, initialize_schema,
    open_in_memory,
};

fn seed_task() -> (rusqlite::Connection, TaskId) {
    let mut conn = open_in_memory().expect("open in-memory db");
    initialize_schema(&conn).expect("init schema");

    let create_proj = BoardCommand::CreateProject(CreateProjectCommand {
        command_id: CommandId::from("cmd_proj_1"),
        project_id: ProjectId::from("proj_1"),
        name: "Repo".to_string(),
        repo_root: "/tmp/repo".to_string(),
        default_branch: "main".to_string(),
        budget_policy: BudgetPolicy::default(),
        policy_digest: PolicyDigest::from("pol_1"),
        created_at: Timestamp(100),
    });
    BoardStore::apply_board_command(&mut conn, &create_proj, Timestamp(100)).expect("create proj");

    let task_id = TaskId::from("task_1");
    let create_task = BoardCommand::CreateTask(CreateTaskCommand {
        command_id: CommandId::from("cmd_task_1"),
        task_id: task_id.clone(),
        project_id: ProjectId::from("proj_1"),
        title: "Plan repository test".to_string(),
        description: String::new(),
        kind: TaskKind::Standard,
        base_ref: None,
        budget_override: None,
        created_at: Timestamp(200),
    });
    BoardStore::apply_board_command(&mut conn, &create_task, Timestamp(200)).expect("create task");
    (conn, task_id)
}

#[test]
fn load_absent_and_present_task_plan_states() {
    let (conn, task_id) = seed_task();

    let missing =
        <TaskPlanRepository as Repository<PlanDecider>>::load(&conn, &TaskId::from("missing"))
            .expect("load missing");
    assert_eq!(
        missing,
        Loaded {
            state: PlanState::Absent,
            revision: Revision(0),
        }
    );

    let present =
        <TaskPlanRepository as Repository<PlanDecider>>::load(&conn, &task_id).expect("load task");
    assert_eq!(
        present,
        Loaded {
            state: PlanState::Present {
                version: 1,
                text: None,
            },
            revision: Revision(1),
        }
    );
}

#[test]
fn save_with_stale_expected_revision_returns_typed_conflict_and_leaves_row_untouched() {
    let (conn, task_id) = seed_task();

    let first_state = PlanState::Present {
        version: 2,
        text: Some("1. Migrate schema\n2. Add CAS".to_string()),
    };
    let rev = <TaskPlanRepository as Repository<PlanDecider>>::save(
        &conn,
        &task_id,
        Revision(1),
        &first_state,
        Timestamp(300),
    )
    .expect("save initial plan");
    assert_eq!(rev, Revision(2));

    let stale_state = PlanState::Present {
        version: 3,
        text: Some("Stale concurrent write".to_string()),
    };
    let err = <TaskPlanRepository as Repository<PlanDecider>>::save(
        &conn,
        &task_id,
        Revision(1),
        &stale_state,
        Timestamp(400),
    )
    .expect_err("stale revision must fail");
    assert!(
        matches!(
            err,
            StorageError::RevisionMismatch {
                expected: Revision(1),
                actual: Revision(2),
            }
        ),
        "unexpected error: {err:?}"
    );

    let stored = TaskStore::get_task(&conn, &task_id)
        .expect("read task")
        .expect("task exists");
    assert_eq!(stored.revision, Revision(2));
    assert_eq!(stored.plan_version, 2);
    assert_eq!(
        stored.plan_text.as_deref(),
        Some("1. Migrate schema\n2. Add CAS")
    );
    assert_eq!(stored.updated_at, Timestamp(300));
}

#[test]
fn board_store_rejects_migrated_update_task_plan_with_typed_error() {
    let (mut conn, task_id) = seed_task();
    let cmd = BoardCommand::UpdateTaskPlan(UpdateTaskPlanCommand {
        command_id: CommandId::from("cmd_plan_migrated"),
        task_id,
        plan_text: "Should not run through BoardStore".to_string(),
        expected_revision: Revision(1),
        created_at: Timestamp(500),
    });
    let err = BoardStore::apply_board_command(&mut conn, &cmd, Timestamp(500))
        .expect_err("migrated command must fail");
    assert!(
        matches!(err, StorageError::MigratedCommand("update_task_plan")),
        "unexpected error: {err:?}"
    );
}
