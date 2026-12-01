-- Seeded schema-5 fixture exercising every v1..v5 table and stored lifecycle variant.

INSERT INTO projects (
    project_id, name, repo_root, default_branch, max_concurrent_runs,
    budget_policy_json, policy_digest, revision, created_at, updated_at
) VALUES (
    'prj_v5_seed',
    'Runlark V5 Seed',
    '/workspace/v5-seed',
    'main',
    2,
    '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}',
    'pol_v5_seed',
    1,
    1700000000000,
    1700000000000
);

INSERT INTO tasks (
    task_id, project_id, title, description, kind, stage, workflow_stage,
    plan_text, plan_version, base_ref, head_ref, pr_url, active_session_id,
    active_run_id, latest_run_id, budget_override_json, revision, created_at, updated_at
) VALUES
    ('tsk_v5_inbox', 'prj_v5_seed', 'Inbox task', 'Task in inbox stage', 'standard', 'inbox', 'clarification', NULL, 1, 'main', NULL, NULL, NULL, NULL, NULL, NULL, 1, 1700000000100, 1700000000100),
    ('tsk_v5_ready', 'prj_v5_seed', 'Ready task', 'Task in ready stage', 'standard', 'ready', 'plan', 'Step 1: migrate safely', 1, 'main', NULL, NULL, 'ses_v5_active', 'run_v5_queued', 'run_v5_queued', NULL, 2, 1700000000200, 1700000000200),
    ('tsk_v5_in_progress', 'prj_v5_seed', 'In-progress task', 'Task in in_progress stage', 'standard', 'in_progress', 'implementation', 'Step 1: implement', 2, 'main', 'feat/v5', NULL, 'ses_v5_active', 'run_v5_running', 'run_v5_running', NULL, 3, 1700000000300, 1700000000300),
    ('tsk_v5_acceptance', 'prj_v5_seed', 'Acceptance task', 'Task in acceptance stage', 'standard', 'acceptance', 'human_acceptance', 'Step 1: verify', 2, 'main', 'feat/accept', NULL, 'ses_v5_active', NULL, 'run_v5_waiting', NULL, 4, 1700000000400, 1700000000400),
    ('tsk_v5_done', 'prj_v5_seed', 'Done task', 'Task in done stage', 'quick_fix', 'done', 'human_acceptance', NULL, 1, 'main', 'fix/done', 'https://github.com/runlark/runlark/pull/1', 'ses_v5_archived', NULL, 'run_v5_completed', NULL, 5, 1700000000500, 1700000000500);

INSERT INTO sessions (
    session_id, task_id, cwd, status, current_revision, active_run_id, created_at, updated_at
) VALUES
    ('ses_v5_active', 'tsk_v5_in_progress', '/workspace/v5-seed/.runlark/worktrees/run_v5_running', 'active', 3, 'run_v5_running', 1700000001000, 1700000001500),
    ('ses_v5_archived', 'tsk_v5_done', '/workspace/v5-seed/.runlark/worktrees/run_v5_completed', 'archived', 2, NULL, 1700000000600, 1700000000900);

INSERT INTO dsh_cursors (session_id, last_seq, updated_at)
VALUES ('ses_v5_active', 2, 1700000001500);

INSERT INTO runs (
    run_id, session_id, status, worktree_path, revision, created_at, updated_at,
    task_id, project_id, workflow_stage, task_kind, workflow_digest, base_sha, head_sha,
    plan_version, policy_digest, budget_json, cost_summary_json, repair_attempts, pr_url
) VALUES
    ('run_v5_queued', 'ses_v5_active', 'queued', '/workspace/v5-seed/.runlark/worktrees/run_v5_queued', 1, 1700000001100, 1700000001100, 'tsk_v5_ready', 'prj_v5_seed', 'implementation', 'standard', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', NULL, 1, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":0,"held_micro_usd":0,"unknown_attempts":0,"unknown_reasons":[]}', 0, NULL),
    ('run_v5_running', 'ses_v5_active', 'running', '/workspace/v5-seed/.runlark/worktrees/run_v5_running', 2, 1700000001200, 1700000001250, 'tsk_v5_in_progress', 'prj_v5_seed', 'implementation', 'standard', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', 'bbbb2222', 2, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":0,"held_micro_usd":5000,"unknown_attempts":0,"unknown_reasons":[]}', 0, NULL),
    ('run_v5_waiting', 'ses_v5_active', 'waiting_for_approval', '/workspace/v5-seed/.runlark/worktrees/run_v5_waiting', 2, 1700000001300, 1700000001350, 'tsk_v5_acceptance', 'prj_v5_seed', 'clarification', 'standard', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', 'cccc3333', 2, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":4000,"held_micro_usd":0,"unknown_attempts":0,"unknown_reasons":[]}', 0, NULL),
    ('run_v5_cancel_req', 'ses_v5_active', 'cancel_requested', '/workspace/v5-seed/.runlark/worktrees/run_v5_cancel_req', 3, 1700000001400, 1700000001450, 'tsk_v5_in_progress', 'prj_v5_seed', 'implementation', 'standard', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', NULL, 2, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":0,"held_micro_usd":0,"unknown_attempts":0,"unknown_reasons":[]}', 0, NULL),
    ('run_v5_stopped', 'ses_v5_archived', 'stopped', '/workspace/v5-seed/.runlark/worktrees/run_v5_stopped', 3, 1700000001500, 1700000001550, 'tsk_v5_ready', 'prj_v5_seed', 'implementation', 'standard', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', NULL, 1, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":0,"held_micro_usd":0,"unknown_attempts":0,"unknown_reasons":[]}', 0, NULL),
    ('run_v5_completed', 'ses_v5_archived', 'completed', '/workspace/v5-seed/.runlark/worktrees/run_v5_completed', 4, 1700000001600, 1700000001650, 'tsk_v5_done', 'prj_v5_seed', 'human_acceptance', 'quick_fix', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', 'dddd4444', 1, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":12500,"held_micro_usd":0,"unknown_attempts":0,"unknown_reasons":[]}', 0, 'https://github.com/runlark/runlark/pull/1'),
    ('run_v5_failed', 'ses_v5_archived', 'failed', '/workspace/v5-seed/.runlark/worktrees/run_v5_failed', 2, 1700000001700, 1700000001750, 'tsk_v5_ready', 'prj_v5_seed', 'verification', 'standard', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', 'eeee5555', 1, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":2000,"held_micro_usd":0,"unknown_attempts":0,"unknown_reasons":[]}', 1, NULL),
    ('run_v5_interrupted', 'ses_v5_active', 'interrupted', '/workspace/v5-seed/.runlark/worktrees/run_v5_interrupted', 2, 1700000001800, 1700000001850, 'tsk_v5_in_progress', 'prj_v5_seed', 'implementation', 'standard', '3333333333333333333333333333333333333333333333333333333333333333', 'aaaa1111', 'ffff6666', 2, 'pol_v5_seed', '{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false}', '{"known_micro_usd":0,"held_micro_usd":0,"unknown_attempts":1,"unknown_reasons":["usage omitted on restart"]}', 0, NULL);

INSERT INTO events (run_id, seq, event_type, payload, created_at) VALUES
    ('run_v5_completed', 1, 'RunStarted', '{"run_id":"run_v5_completed"}', 1700000001600),
    ('run_v5_completed', 2, 'RunCompleted', '{"run_id":"run_v5_completed"}', 1700000001650);

INSERT INTO commands (
    command_id, session_id, run_id, command_type, payload, payload_hash,
    expected_revision, status, dispatch_attempts, error_message, created_at, updated_at
) VALUES
    ('cmd_v5_acked', 'ses_v5_archived', 'run_v5_completed', 'SendPrompt', '{"type":"SendPrompt","payload":{"command_id":"cmd_v5_acked","session_id":"ses_v5_archived","run_id":"run_v5_completed","prompt":"Apply fix","expected_revision":1,"created_at":1700000001600}}', 'hash_cmd_v5_acked', 1, 'acked', 1, NULL, 1700000001600, 1700000001620),
    ('cmd_v5_dispatched', 'ses_v5_active', 'run_v5_running', 'SendPrompt', '{"type":"SendPrompt","payload":{"command_id":"cmd_v5_dispatched","session_id":"ses_v5_active","run_id":"run_v5_running","prompt":"Continue implementation","expected_revision":2,"created_at":1700000001200}}', 'hash_cmd_v5_dispatched', 2, 'dispatched', 1, NULL, 1700000001200, 1700000001210);

INSERT INTO questions (
    question_id, session_id, run_id, prompt, options_json, status, answer_json, created_at, updated_at
) VALUES
    ('qst_v5_open', 'ses_v5_active', 'run_v5_waiting', 'Which migration strategy?', '["Expand/contract","Abort"]', 'pending', NULL, 1700000001320, 1700000001320),
    ('qst_v5_answered', 'ses_v5_archived', 'run_v5_completed', 'Proceed with quick fix?', '["Proceed","Cancel"]', 'answered', '"Proceed"', 1700000001610, 1700000001630);

INSERT INTO attempts (
    attempt_id, run_id, attempt_no, workflow_stage, started_at, ended_at,
    outcome_json, cost_micro_usd, unknown_cost_reason, repair_reason
) VALUES
    ('att_v5_known', 'run_v5_completed', 1, 'implementation', 1700000001605, 1700000001640, '{"status":"succeeded"}', 12500, NULL, NULL),
    ('att_v5_unknown', 'run_v5_interrupted', 1, 'implementation', 1700000001805, 1700000001850, '{"status":"unknown","reason":"interrupted"}', NULL, 'usage omitted on restart', NULL);

INSERT INTO artifacts (digest_sha256, kind, media_type, size_bytes, created_at) VALUES
    ('1111111111111111111111111111111111111111111111111111111111111111', 'diff', 'text/x-diff', 512, 1700000001642),
    ('2222222222222222222222222222222222222222222222222222222222222222', 'evidence_bundle', 'application/json', 256, 1700000001645);

INSERT INTO run_artifacts (run_id, digest_sha256, label, created_at) VALUES
    ('run_v5_completed', '1111111111111111111111111111111111111111111111111111111111111111', 'diff', 1700000001642),
    ('run_v5_completed', '2222222222222222222222222222222222222222222222222222222222222222', 'evidence_bundle', 1700000001645);

INSERT INTO decisions (
    decision_id, task_id, run_id, kind, actor, plan_version, head_sha, base_sha,
    policy_digest, evidence_digest, comment, created_at
) VALUES (
    'dec_v5_accept',
    'tsk_v5_done',
    'run_v5_completed',
    'accept',
    'human:owner',
    1,
    'dddd4444',
    'aaaa1111',
    'pol_v5_seed',
    '2222222222222222222222222222222222222222222222222222222222222222',
    'Verified on fixture',
    1700000001648
);

INSERT INTO board_commands (
    command_id, aggregate_type, aggregate_id, command_type, payload, payload_hash,
    expected_revision, status, error_message, created_at, updated_at
) VALUES (
    'bcmd_v5_create_project',
    'project',
    'prj_v5_seed',
    'create_project',
    '{"type":"CreateProject","payload":{"command_id":"bcmd_v5_create_project","project_id":"prj_v5_seed","name":"Runlark V5 Seed","repo_root":"/workspace/v5-seed","default_branch":"main","budget_policy":{"max_attempts":3,"max_duration_ms":1800000,"max_spend_micro_usd":5000000,"allow_unknown_cost_repair":false},"policy_digest":"pol_v5_seed","created_at":1700000000000}}',
    'hash_bcmd_v5_create_project',
    0,
    'acked',
    NULL,
    1700000000000,
    1700000000000
);

INSERT INTO team_workspaces (
    workspace_id, server_url, name, slug, created_by, revision, last_cursor_seq, created_at, updated_at
) VALUES (
    'wsp_v5_seed',
    'https://team.runlark.example',
    'Runlark Team',
    'runlark-team',
    'usr_v5_owner',
    1,
    5,
    1700000002000,
    1700000002100
);

INSERT INTO team_members (workspace_id, user_id, display_name, role, joined_at)
VALUES ('wsp_v5_seed', 'usr_v5_owner', 'Owner', 'owner', 1700000002000);

INSERT INTO team_runners (
    runner_id, workspace_id, owner_user_id, name, status, last_heartbeat_at, created_at
) VALUES (
    'rnr_v5_primary', 'wsp_v5_seed', 'usr_v5_owner', 'dev-workstation', 'online', 1700000002100, 1700000002050
);

INSERT INTO project_sync_bindings (
    project_id, ownership_mode, workspace_id, server_url, ownership_epoch, last_cursor_seq, updated_at
) VALUES (
    'prj_v5_seed', 'team_managed', 'wsp_v5_seed', 'https://team.runlark.example', 1, 5, 1700000002100
);

INSERT INTO task_comments (
    comment_id, task_id, run_id, author_user_id, author_display_name, body, created_at
) VALUES (
    'cmt_v5_1', 'tsk_v5_in_progress', 'run_v5_running', 'usr_v5_owner', 'Owner', 'Keep v5 seed intact', 1700000002200
);

INSERT INTO offline_drafts (
    draft_id, project_id, task_id, draft_kind, payload_json, base_revision,
    sync_state, conflict_server_revision, conflict_reason, created_at, updated_at
) VALUES (
    'drf_v5_1', 'prj_v5_seed', 'tsk_v5_inbox', 'task_comment', '{"body":"Offline note"}', 1, 'pending', NULL, NULL, 1700000002300, 1700000002300
);

INSERT INTO sync_outbox (
    command_id, workspace_id, project_id, draft_id, command_type, payload_json,
    expected_revision, status, last_error, conflict_server_revision, created_at, updated_at
) VALUES (
    'scmd_v5_1', 'wsp_v5_seed', 'prj_v5_seed', 'drf_v5_1', 'add_comment', '{"body":"Offline note"}', 1, 'pending', NULL, NULL, 1700000002310, 1700000002310
);

INSERT INTO run_ownership (
    run_id, assigned_runner_id, lease_epoch, runner_unreachable, updated_at
) VALUES (
    'run_v5_running', 'rnr_v5_primary', 1, 0, 1700000002100
);

INSERT INTO team_auth_sessions (
    server_url, user_id, display_name, bearer_token, default_workspace_id, runner_id, runner_name, updated_at
) VALUES (
    'https://team.runlark.example',
    'usr_v5_owner',
    'Owner',
    'canary-test-token-v5-seed',
    'wsp_v5_seed',
    'rnr_v5_primary',
    'dev-workstation',
    1700000002100
);

INSERT INTO runner_buffered_events (
    run_id, seq, workspace_id, runner_id, lease_epoch, status, workflow_stage,
    head_sha, base_sha, event_type, payload_json, created_at, flushed
) VALUES (
    'run_v5_running', 1, 'wsp_v5_seed', 'rnr_v5_primary', 1, 'running', 'implementation',
    'bbbb2222', 'aaaa1111', 'StepStarted', '{"step":"implement"}', 1700000002150, 0
);

INSERT INTO synced_cas_blobs (workspace_id, digest_sha256, uploaded_at)
VALUES ('wsp_v5_seed', '2222222222222222222222222222222222222222222222222222222222222222', 1700000002160);
