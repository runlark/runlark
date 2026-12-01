use runlark_domain::kernel::plan::{PlanCommand, PlanDecider, PlanError, PlanEvent, PlanState};
use runlark_domain::{
    CommandId, Decider, DomainEvent, ProjectId, Revision, Task, TaskId, TaskKind, TaskStage,
    Timestamp, UpdateTaskPlanCommand, WorkflowStage, fold,
};

#[test]
fn decide_on_absent_returns_task_not_found() {
    let err = PlanDecider::decide(
        &PlanCommand::Update {
            text: "1. Extract decider".to_string(),
        },
        &PlanDecider::initial_state(),
    )
    .expect_err("absent state must reject update");
    assert_eq!(err, PlanError::TaskNotFound);
}

#[test]
fn decide_on_blank_text_returns_blank_text() {
    let state = PlanState::Present {
        version: 1,
        text: None,
    };
    for blank in ["", "   ", "\n\t  "] {
        let err = PlanDecider::decide(
            &PlanCommand::Update {
                text: blank.to_string(),
            },
            &state,
        )
        .expect_err("blank text must be rejected");
        assert_eq!(err, PlanError::BlankText);
    }
}

#[test]
fn decide_on_max_version_returns_version_exhausted() {
    let state = PlanState::Present {
        version: u32::MAX,
        text: Some("existing".to_string()),
    };
    let err = PlanDecider::decide(
        &PlanCommand::Update {
            text: "overflow".to_string(),
        },
        &state,
    )
    .expect_err("u32::MAX version must reject");
    assert_eq!(err, PlanError::VersionExhausted);
}

#[test]
fn decide_and_fold_increment_version_and_preserve_plan_text() {
    let initial = PlanState::Present {
        version: 1,
        text: None,
    };
    let events = PlanDecider::decide(
        &PlanCommand::Update {
            text: "Quick fix plan".to_string(),
        },
        &initial,
    )
    .expect("valid plan update");
    assert_eq!(
        events,
        vec![PlanEvent::Updated {
            version: 2,
            text: "Quick fix plan".to_string(),
        }]
    );

    let evolved = fold::<PlanDecider>(initial, &events);
    assert_eq!(
        evolved,
        PlanState::Present {
            version: 2,
            text: Some("Quick fix plan".to_string()),
        }
    );

    let second = PlanDecider::decide(
        &PlanCommand::Update {
            text: "Refined plan v3".to_string(),
        },
        &evolved,
    )
    .expect("second plan update");
    assert_eq!(
        second,
        vec![PlanEvent::Updated {
            version: 3,
            text: "Refined plan v3".to_string(),
        }]
    );
    assert_eq!(
        fold::<PlanDecider>(evolved, &second),
        PlanState::Present {
            version: 3,
            text: Some("Refined plan v3".to_string()),
        }
    );
}

#[test]
fn outer_domain_conversions_map_domain_shapes_into_kernel_and_journal_event() {
    let task = Task {
        id: TaskId::from("tsk_1"),
        project_id: ProjectId::from("proj_1"),
        title: "Sample".to_string(),
        description: String::new(),
        kind: TaskKind::QuickFix,
        stage: TaskStage::Inbox,
        workflow_stage: WorkflowStage::Implementation,
        plan_text: None,
        plan_version: 4,
        base_ref: None,
        head_ref: None,
        pr_url: None,
        active_session_id: None,
        active_run_id: None,
        latest_run_id: None,
        budget_override: None,
        revision: Revision(1),
        created_at: Timestamp(100),
        updated_at: Timestamp(100),
    };
    let wire_cmd = UpdateTaskPlanCommand {
        command_id: CommandId::from("cmd_1"),
        task_id: task.id.clone(),
        plan_text: "Mapped plan".to_string(),
        expected_revision: Revision(1),
        created_at: Timestamp(200),
    };

    let state = PlanState::from(&task);
    let command = PlanCommand::from(&wire_cmd);
    let events = PlanDecider::decide(&command, &state).expect("decide");
    let folded = fold::<PlanDecider>(state, &events);
    assert_eq!(
        folded,
        PlanState::Present {
            version: 5,
            text: Some("Mapped plan".to_string()),
        }
    );

    let journal = DomainEvent::from((task.id, Timestamp(200), &events[0]));
    assert_eq!(
        journal,
        DomainEvent::TaskPlanUpdated {
            task_id: TaskId::from("tsk_1"),
            plan_version: 5,
            timestamp: Timestamp(200),
        }
    );
}
