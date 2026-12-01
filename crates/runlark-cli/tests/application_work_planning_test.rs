use reqwest::Client;
use runlark_cli::application::work_planning;
use runlark_cli::{AppError, AppState, StreamEventNotification, build_router};
use runlark_domain::{BoardCommand, CommandId, Revision, TaskId, Timestamp, UpdateTaskPlanCommand};
use runlark_local::{TaskStore, initialize_schema, open_sqlite, sha256_hex};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;
use tokio::sync::broadcast;

fn init_git_repo(dir: &Path) {
    let run = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .expect("spawn git");
        assert!(out.status.success(), "git {args:?} failed");
    };
    run(&["init"]);
    run(&["config", "user.email", "test@runlark.dev"]);
    run(&["config", "user.name", "Runlark Test"]);
    fs::write(dir.join("README.md"), "# Work Planning Test\n").expect("write readme");
    run(&["add", "README.md"]);
    run(&["commit", "-m", "init"]);
}

async fn start_daemon(temp: &TempDir) -> (Client, String, AppState, tokio::task::JoinHandle<()>) {
    let repo_dir = temp.path().join("repo");
    fs::create_dir_all(&repo_dir).expect("mkdir repo");
    init_git_repo(&repo_dir);

    let db_path = temp.path().join("work_planning.db");
    let conn = open_sqlite(&db_path).expect("open db");
    initialize_schema(&conn).expect("init schema");
    drop(conn);

    let state = AppState::new(db_path);
    let app = build_router(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let base = format!("http://{}", listener.local_addr().expect("local addr"));
    let handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = Client::new();
    let (proj_status, _) = post_json(
        &client,
        &format!("{base}/api/v1/projects"),
        &json!({
            "command_id": "cmd_seed_proj",
            "project_id": "proj_plan",
            "name": "PlanRepo",
            "repo_root": repo_dir.display().to_string(),
            "default_branch": "main"
        }),
    )
    .await;
    assert_eq!(proj_status, 201);

    let (task_status, _) = post_json(
        &client,
        &format!("{base}/api/v1/tasks"),
        &json!({
            "command_id": "cmd_seed_task",
            "task_id": "tsk_plan_1",
            "project_id": "proj_plan",
            "title": "Migrate plan decider",
            "description": "Use decider kernel and repository"
        }),
    )
    .await;
    assert_eq!(task_status, 201);

    (client, base, state, handle)
}

async fn post_json(client: &Client, url: &str, body: &Value) -> (u16, Value) {
    let resp = client.post(url).json(body).send().await.expect("http post");
    let status = resp.status().as_u16();
    let text = resp.text().await.expect("response text");
    let parsed = serde_json::from_str(&text)
        .unwrap_or_else(|e| panic!("non-json response from {url} ({status}): {text} ({e})"));
    (status, parsed)
}

fn drain_notifications(
    rx: &mut broadcast::Receiver<StreamEventNotification>,
) -> Vec<StreamEventNotification> {
    let mut items = Vec::new();
    while let Ok(note) = rx.try_recv() {
        items.push(note);
    }
    items
}

fn count_plan_updated_events(state: &AppState) -> i64 {
    let conn = state.get_connection().expect("db conn");
    conn.query_row(
        "SELECT COUNT(*) FROM events WHERE event_type = 'TaskPlanUpdated'",
        [],
        |row| row.get(0),
    )
    .expect("count TaskPlanUpdated")
}

#[tokio::test]
async fn http_and_chat_plan_updates_share_idempotency_conflicts_and_notifications() {
    let temp = TempDir::new().expect("tempdir");
    let (client, base, state, handle) = start_daemon(&temp).await;
    let mut rx = state.subscribe_events();

    // 1. HTTP plan update: plan_version 1 -> 2, 1 journal row, 1 stream notification.
    let plan_url = format!("{base}/api/v1/tasks/tsk_plan_1/plan");
    let http_body = json!({
        "command_id": "cmd_http_plan_1",
        "plan_text": "1. Define kernel\n2. Add repository"
    });
    let (status, task_json) = post_json(&client, &plan_url, &http_body).await;
    assert_eq!(status, 200);
    assert_eq!(task_json["plan_version"], 2);
    assert_eq!(
        task_json["plan_text"],
        "1. Define kernel\n2. Add repository"
    );
    assert_eq!(task_json["revision"], 2);
    assert_eq!(count_plan_updated_events(&state), 1);
    assert_eq!(
        drain_notifications(&mut rx).len(),
        1,
        "expected exactly 1 notification for applied HTTP plan update"
    );

    // 2. HTTP replay with same command_id and plan_text: no new journal row, 0 notifications.
    let (replay_status, replay_json) = post_json(&client, &plan_url, &http_body).await;
    assert_eq!(replay_status, 200);
    assert_eq!(replay_json["plan_version"], 2);
    assert_eq!(replay_json["revision"], 2);
    assert_eq!(count_plan_updated_events(&state), 1);
    assert!(
        drain_notifications(&mut rx).is_empty(),
        "expected 0 notifications for HTTP replay"
    );

    // 3. HTTP payload conflict: same command_id, different plan_text -> 409 command_payload_conflict.
    let (conflict_status, conflict_json) = post_json(
        &client,
        &plan_url,
        &json!({
            "command_id": "cmd_http_plan_1",
            "plan_text": "tampered HTTP plan"
        }),
    )
    .await;
    assert_eq!(conflict_status, 409);
    assert_eq!(conflict_json["error"], "command_payload_conflict");
    assert_eq!(count_plan_updated_events(&state), 1);
    assert!(drain_notifications(&mut rx).is_empty());

    // 4. Chat /plan update: plan_version 2 -> 3, 1 new journal row, 1 stream notification.
    let chat_url = format!("{base}/api/v1/chat/dispatch");
    let chat_body = json!({
        "command_id": "cmd_chat_plan_1",
        "input": "/plan tsk_plan_1 Refine application service"
    });
    let (chat_status, chat_json) = post_json(&client, &chat_url, &chat_body).await;
    assert_eq!(chat_status, 200);
    assert_eq!(chat_json["command"], "plan");
    assert_eq!(chat_json["data"]["plan_version"], 3);
    assert_eq!(chat_json["data"]["plan_text"], "Refine application service");
    assert_eq!(chat_json["data"]["revision"], 3);
    assert_eq!(count_plan_updated_events(&state), 2);
    assert_eq!(
        drain_notifications(&mut rx).len(),
        1,
        "expected exactly 1 notification for applied chat /plan update"
    );

    // 5. Chat replay with same command_id: current task returned, 0 new rows, 0 notifications.
    let (chat_replay_status, chat_replay_json) = post_json(&client, &chat_url, &chat_body).await;
    assert_eq!(chat_replay_status, 200);
    assert_eq!(chat_replay_json["data"]["plan_version"], 3);
    assert_eq!(count_plan_updated_events(&state), 2);
    assert!(
        drain_notifications(&mut rx).is_empty(),
        "expected 0 notifications for chat /plan replay"
    );

    // 6. Chat payload conflict: same command_id, different plan text -> 409 command_payload_conflict.
    let (chat_conflict_status, chat_conflict_json) = post_json(
        &client,
        &chat_url,
        &json!({
            "command_id": "cmd_chat_plan_1",
            "input": "/plan tsk_plan_1 Different chat plan"
        }),
    )
    .await;
    assert_eq!(chat_conflict_status, 409);
    assert_eq!(chat_conflict_json["error"], "command_payload_conflict");
    assert_eq!(count_plan_updated_events(&state), 2);
    assert!(drain_notifications(&mut rx).is_empty());

    let conn = state.get_connection().expect("db conn");
    let unchanged = TaskStore::get_task(&conn, &TaskId::from("tsk_plan_1"))
        .expect("load task")
        .expect("task present");
    assert_eq!(unchanged.plan_version, 3);
    assert_eq!(
        unchanged.plan_text.as_deref(),
        Some("Refine application service")
    );

    handle.abort();
}

#[tokio::test]
async fn stale_revision_and_rejected_updates_emit_zero_notifications_and_replay_legacy_rows() {
    let temp = TempDir::new().expect("tempdir");
    let (client, base, state, handle) = start_daemon(&temp).await;
    let mut rx = state.subscribe_events();
    let plan_url = format!("{base}/api/v1/tasks/tsk_plan_1/plan");

    // Advance task to revision 2.
    let (status, _) = post_json(
        &client,
        &plan_url,
        &json!({
            "command_id": "cmd_plan_rev_advance",
            "plan_text": "Initial approved plan",
            "expected_revision": 1
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(drain_notifications(&mut rx).len(), 1);

    // Stale expected_revision = 1 must return 409 revision_mismatch (not 500) and 0 notifications.
    let (stale_status, stale_json) = post_json(
        &client,
        &plan_url,
        &json!({
            "command_id": "cmd_plan_stale",
            "plan_text": "Overwrite with stale rev",
            "expected_revision": 1
        }),
    )
    .await;
    assert_eq!(stale_status, 409);
    assert_eq!(stale_json["error"], "revision_mismatch");
    assert_eq!(stale_json["expected_revision"], 1);
    assert_eq!(stale_json["actual_revision"], 2);
    assert!(drain_notifications(&mut rx).is_empty());

    // Blank plan text on an existing task returns 400 invalid_plan with 0 notifications.
    let (blank_status, blank_json) = post_json(
        &client,
        &plan_url,
        &json!({
            "command_id": "cmd_plan_blank",
            "plan_text": "   \n\t  "
        }),
    )
    .await;
    assert_eq!(blank_status, 400);
    assert_eq!(blank_json["error"], "invalid_plan");
    assert!(drain_notifications(&mut rx).is_empty());

    // Missing task takes precedence (404 task_not_found) even when plan_text is blank.
    let (blank_missing_status, blank_missing_json) = post_json(
        &client,
        &format!("{base}/api/v1/tasks/tsk_missing/plan"),
        &json!({
            "command_id": "cmd_plan_blank_missing",
            "plan_text": "   "
        }),
    )
    .await;
    assert_eq!(blank_missing_status, 404);
    assert_eq!(blank_missing_json["error"], "task_not_found");
    assert!(drain_notifications(&mut rx).is_empty());

    // Missing task with valid text returns 404 task_not_found and emits 0 notifications.
    let (missing_status, missing_json) = post_json(
        &client,
        &format!("{base}/api/v1/tasks/tsk_missing/plan"),
        &json!({
            "command_id": "cmd_plan_missing",
            "plan_text": "Valid text"
        }),
    )
    .await;
    assert_eq!(missing_status, 404);
    assert_eq!(missing_json["error"], "task_not_found");
    assert!(drain_notifications(&mut rx).is_empty());

    handle.abort();
}

#[tokio::test]
async fn legacy_ledger_row_replays_and_missing_task_on_replay_returns_not_found() {
    let temp = TempDir::new().expect("tempdir");
    let (client, base, state, handle) = start_daemon(&temp).await;
    let mut rx = state.subscribe_events();
    let plan_url = format!("{base}/api/v1/tasks/tsk_plan_1/plan");

    let (status, _) = post_json(
        &client,
        &plan_url,
        &json!({
            "command_id": "cmd_plan_seed_v2",
            "plan_text": "Initial approved plan",
            "expected_revision": 1
        }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(drain_notifications(&mut rx).len(), 1);

    // Pre-existing board_commands row written in BoardCommand::UpdateTaskPlan format replays cleanly.
    {
        let conn = state.get_connection().expect("db conn");
        let legacy_cmd = BoardCommand::UpdateTaskPlan(UpdateTaskPlanCommand {
            command_id: CommandId::from("cmd_legacy_row"),
            task_id: TaskId::from("tsk_plan_1"),
            plan_text: "Initial approved plan".to_string(),
            expected_revision: Revision(1),
            created_at: Timestamp(1234),
        });
        let payload = serde_json::to_string(&legacy_cmd).expect("json");
        let canonical = serde_json::to_string(&legacy_cmd.canonical_for_hash()).expect("canon");
        let hash = sha256_hex(canonical.as_bytes());
        conn.execute(
            concat!(
                "INSERT INTO board_commands (",
                "command_id, aggregate_type, aggregate_id, command_type, payload, ",
                "payload_hash, expected_revision, status, created_at, updated_at) ",
                "VALUES ('cmd_legacy_row', 'task', 'tsk_plan_1', 'update_task_plan', ?1, ?2, 1, 'acked', 1234, 1234)"
            ),
            [payload.as_str(), hash.as_str()],
        )
        .expect("insert legacy row");
    }

    let (legacy_status, legacy_json) = post_json(
        &client,
        &plan_url,
        &json!({
            "command_id": "cmd_legacy_row",
            "plan_text": "Initial approved plan"
        }),
    )
    .await;
    assert_eq!(legacy_status, 200);
    assert_eq!(legacy_json["plan_version"], 2);
    assert_eq!(count_plan_updated_events(&state), 1);
    assert!(drain_notifications(&mut rx).is_empty());

    // Replaying a ledger row whose target task row is absent returns NotFound, never Absent Ok.
    {
        let mut conn = state.get_connection().expect("db conn");
        conn.execute("DELETE FROM tasks WHERE task_id = 'tsk_plan_1'", [])
            .expect("delete task row");
        let err = work_planning::update_plan(
            &mut conn,
            &state.after_commit,
            &CommandId::from("cmd_legacy_row"),
            &TaskId::from("tsk_plan_1"),
            "Initial approved plan".to_string(),
            None,
            Timestamp(2000),
        )
        .expect_err("replay against missing task row must return NotFound");
        assert!(
            matches!(
                err,
                AppError::NotFound {
                    code: "task_not_found",
                    ..
                }
            ),
            "unexpected replay error: {err:?}"
        );
    }

    handle.abort();
}
