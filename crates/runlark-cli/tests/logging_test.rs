use reqwest::Client;
use runlark_cli::{AppState, build_router};
use runlark_domain::{
    Revision, Run, RunId, RunStatus, Session, SessionId, SessionStatus, TaskId, Timestamp,
};
use runlark_local::{SessionStore, initialize_schema, open_sqlite};
use serde_json::Value;
use std::fs::{self, File};
use std::path::Path;
use std::process::{Command as StdCommand, Stdio};
use std::time::Duration;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::sync::oneshot;

fn seed_running_run(data_dir: &Path) {
    fs::create_dir_all(data_dir).expect("create data dir");
    let db_path = data_dir.join("runlark.db");
    let conn = open_sqlite(&db_path).expect("open sqlite");
    initialize_schema(&conn).expect("init schema");

    let session = Session {
        id: SessionId::from("sess_log_1"),
        task_id: TaskId::from("task_log_1"),
        cwd: "/workspace".to_string(),
        status: SessionStatus::Active,
        current_revision: Revision(1),
        active_run_id: Some(RunId::from("run_log_1")),
        created_at: Timestamp(1000),
        updated_at: Timestamp(1000),
    };
    SessionStore::create_session(&conn, &session).expect("create session");

    let run = Run {
        id: RunId::from("run_log_1"),
        session_id: session.id,
        status: RunStatus::Running,
        worktree_path: "/workspace".to_string(),
        revision: Revision(1),
        created_at: Timestamp(1000),
        updated_at: Timestamp(1000),
        ..Run::default()
    };
    SessionStore::save_run(&conn, &run).expect("save run");
}

fn send_sigterm(pid: u32) {
    let status = StdCommand::new("kill")
        .args(["-s", "TERM", &pid.to_string()])
        .status()
        .expect("invoke kill -s TERM");
    assert!(status.success(), "kill -s TERM {pid} failed: {status}");
}

async fn wait_for_health(daemon_url: &str) {
    let client = Client::builder()
        .timeout(Duration::from_millis(500))
        .build()
        .expect("build http client");
    let health_url = format!("{daemon_url}/health");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        if let Ok(resp) = client.get(&health_url).send().await
            && resp.status().is_success()
        {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {health_url}"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn extract_listening_url(text: &str) -> Option<String> {
    let marker = "Runlark daemon listening on ";
    for line in text.lines() {
        if let Some(idx) = line.find(marker) {
            let candidate = line[idx + marker.len()..].trim();
            if !candidate.is_empty() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

fn spawn_stream_collector<R>(
    reader: R,
    mut url_tx: Option<oneshot::Sender<String>>,
) -> tokio::task::JoinHandle<Vec<u8>>
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut buf_reader = BufReader::new(reader);
        let mut collected = Vec::new();
        let mut line = Vec::new();
        loop {
            line.clear();
            let bytes_read = buf_reader
                .read_until(b'\n', &mut line)
                .await
                .expect("read child pipe");
            if bytes_read == 0 {
                break;
            }
            if let Some(tx) = url_tx.take() {
                let text = String::from_utf8_lossy(&line);
                if let Some(url) = extract_listening_url(&text) {
                    let _ = tx.send(url);
                } else {
                    url_tx = Some(tx);
                }
            }
            collected.extend_from_slice(&line);
        }
        collected
    })
}

async fn await_listening_url(
    mut stderr_rx: oneshot::Receiver<String>,
    mut stdout_rx: oneshot::Receiver<String>,
) -> String {
    tokio::time::timeout(Duration::from_secs(10), async {
        let mut stderr_open = true;
        let mut stdout_open = true;
        while stderr_open || stdout_open {
            tokio::select! {
                res = &mut stderr_rx, if stderr_open => match res {
                    Ok(url) => return url,
                    Err(_) => stderr_open = false,
                },
                res = &mut stdout_rx, if stdout_open => match res {
                    Ok(url) => return url,
                    Err(_) => stdout_open = false,
                },
            }
        }
        panic!("daemon exited before printing listening URL on stdout or stderr");
    })
    .await
    .expect("timed out waiting for daemon listening line")
}

async fn run_daemon_port_zero(data_dir: &Path, rust_log: Option<&str>) -> (Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_runlark"));
    cmd.args(["daemon", "--port", "0", "--data-dir"])
        .arg(data_dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    match rust_log {
        Some(value) => {
            cmd.env("RUST_LOG", value);
        }
        None => {
            cmd.env_remove("RUST_LOG");
        }
    }

    let mut child = cmd.spawn().expect("spawn runlark daemon");
    let pid = child.id().expect("daemon pid");
    let (stdout_url_tx, stdout_url_rx) = oneshot::channel();
    let (stderr_url_tx, stderr_url_rx) = oneshot::channel();
    let stdout_task = spawn_stream_collector(
        child.stdout.take().expect("stdout pipe"),
        Some(stdout_url_tx),
    );
    let stderr_task = spawn_stream_collector(
        child.stderr.take().expect("stderr pipe"),
        Some(stderr_url_tx),
    );

    let listening_url = await_listening_url(stderr_url_rx, stdout_url_rx).await;
    wait_for_health(&listening_url).await;
    send_sigterm(pid);

    let status = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("daemon did not exit after SIGTERM")
        .expect("wait daemon");
    assert!(status.success(), "daemon exited with {status}");

    let stdout = stdout_task.await.expect("join stdout task");
    let stderr = stderr_task.await.expect("join stderr task");
    (stdout, stderr)
}

async fn wait_until_run_reconciled_and_ready(data_dir: &Path) {
    let db_path = data_dir.join("runlark.db");
    let wasm_cas = data_dir.join("wasm-cas");
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        let reconciled = open_sqlite(&db_path)
            .ok()
            .and_then(|conn| SessionStore::get_run(&conn, &RunId::from("run_log_1")).ok())
            .flatten()
            .is_some_and(|run| run.status == RunStatus::Interrupted);
        if reconciled && wasm_cas.is_dir() {
            // Allow axum::serve + shutdown_signal() right after init_verification_service to arm.
            tokio::time::sleep(Duration::from_millis(100)).await;
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for startup reconciliation in {}",
            db_path.display()
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn daemon_with_rust_log_info_keeps_stdout_empty_and_logs_listening_to_stderr() {
    let temp = TempDir::new().expect("tempdir");
    let data_dir = temp.path().join("daemon-info");

    let (stdout, stderr) = run_daemon_port_zero(&data_dir, Some("info")).await;
    let stderr_text = String::from_utf8_lossy(&stderr);

    assert_eq!(
        stdout.len(),
        0,
        "daemon stdout must be 0 bytes, got: {:?}",
        String::from_utf8_lossy(&stdout)
    );
    assert!(
        stderr_text.contains("listening"),
        "expected 'listening' line on stderr, got: {stderr_text:?}"
    );
}

#[tokio::test]
async fn daemon_default_log_level_shows_reconciled_warning_and_rust_log_error_hides_it() {
    let temp = TempDir::new().expect("tempdir");

    let default_dir = temp.path().join("daemon-default");
    seed_running_run(&default_dir);
    let (stdout_default, stderr_default) = run_daemon_port_zero(&default_dir, None).await;
    let stderr_default_text = String::from_utf8_lossy(&stderr_default);
    assert_eq!(stdout_default.len(), 0, "stdout must remain empty");
    assert!(
        stderr_default_text.contains("Reconciled 1 active runs to interrupted on startup"),
        "expected reconciliation warning on stderr by default, got: {stderr_default_text:?}"
    );

    let error_dir = temp.path().join("daemon-error");
    seed_running_run(&error_dir);
    let mut child = Command::new(env!("CARGO_BIN_EXE_runlark"))
        .args(["daemon", "--port", "0", "--data-dir"])
        .arg(&error_dir)
        .env("RUST_LOG", "error")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .expect("spawn runlark daemon with RUST_LOG=error");

    let pid = child.id().expect("daemon pid");
    let stdout_task = spawn_stream_collector(child.stdout.take().expect("stdout pipe"), None);
    let stderr_task = spawn_stream_collector(child.stderr.take().expect("stderr pipe"), None);

    wait_until_run_reconciled_and_ready(&error_dir).await;
    send_sigterm(pid);

    let status = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("daemon did not exit after SIGTERM")
        .expect("wait daemon");
    assert!(status.success(), "daemon exited with {status}");

    let stdout_error = stdout_task.await.expect("join stdout task");
    let stderr_error = stderr_task.await.expect("join stderr task");
    let stderr_error_text = String::from_utf8_lossy(&stderr_error);
    assert_eq!(stdout_error.len(), 0, "stdout must remain empty");
    assert!(
        !stderr_error_text.contains("INFO") && !stderr_error_text.contains("WARN"),
        "RUST_LOG=error must suppress INFO and WARN lines, got: {stderr_error_text:?}"
    );
}

#[tokio::test]
async fn daemon_invalid_rust_log_prints_single_warning_line_and_falls_back_to_default() {
    let temp = TempDir::new().expect("tempdir");
    let data_dir = temp.path().join("daemon-invalid-filter");

    let (stdout, stderr) = run_daemon_port_zero(&data_dir, Some("invalid[filter")).await;
    let stderr_text = String::from_utf8_lossy(&stderr);

    assert_eq!(stdout.len(), 0, "stdout must remain empty");
    let rust_log_lines: Vec<&str> = stderr_text
        .lines()
        .filter(|line| line.contains("RUST_LOG"))
        .collect();
    assert_eq!(
        rust_log_lines.len(),
        1,
        "expected exactly one diagnostic line for invalid RUST_LOG on stderr, got: {stderr_text:?}"
    );
    assert!(
        stderr_text.contains("listening"),
        "expected fallback to default info level on stderr, got: {stderr_text:?}"
    );
}

#[tokio::test]
async fn cli_subcommand_keeps_json_stdout_clean_under_trace_and_silent_by_default() {
    let temp = TempDir::new().expect("tempdir");
    let db_path = temp.path().join("test.db");
    {
        let conn = open_sqlite(&db_path).expect("open sqlite");
        initialize_schema(&conn).expect("init schema");
    }

    let state = AppState::new(db_path);
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test server");
    let addr = listener.local_addr().expect("local addr");
    let daemon_url = format!("http://{addr}");
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, build_router(state)).await;
    });

    let trace_out = Command::new(env!("CARGO_BIN_EXE_runlark"))
        .args(["--daemon-url", &daemon_url, "--json", "project", "list"])
        .env("RUST_LOG", "trace")
        .output()
        .await
        .expect("run project list with RUST_LOG=trace");
    assert!(
        trace_out.status.success(),
        "project list failed: {}",
        String::from_utf8_lossy(&trace_out.stderr)
    );

    let mut values = serde_json::Deserializer::from_slice(&trace_out.stdout).into_iter::<Value>();
    let parsed = values
        .next()
        .expect("stdout must contain a JSON value")
        .expect("stdout must parse as valid JSON");
    assert!(parsed.is_array() || parsed.is_object());
    assert!(
        values.next().is_none(),
        "stdout must contain only one JSON value, got: {:?}",
        String::from_utf8_lossy(&trace_out.stdout)
    );
    assert!(
        !trace_out.stderr.is_empty(),
        "expected trace log lines on stderr when RUST_LOG=trace"
    );

    let default_out = Command::new(env!("CARGO_BIN_EXE_runlark"))
        .args(["--daemon-url", &daemon_url, "--json", "project", "list"])
        .env_remove("RUST_LOG")
        .output()
        .await
        .expect("run project list with RUST_LOG unset");
    assert!(default_out.status.success());
    assert!(
        default_out.stderr.is_empty(),
        "succeeding non-daemon subcommand with RUST_LOG unset must write nothing to stderr, got: {:?}",
        String::from_utf8_lossy(&default_out.stderr)
    );

    server_handle.abort();
}

#[tokio::test]
async fn stderr_redirected_to_file_contains_no_ansi_escape_sequences() {
    let temp = TempDir::new().expect("tempdir");
    let data_dir = temp.path().join("daemon-file");
    let log_path = temp.path().join("daemon-stderr.log");
    let log_file = File::create(&log_path).expect("create stderr file");

    let mut child = Command::new(env!("CARGO_BIN_EXE_runlark"))
        .args(["daemon", "--port", "0", "--data-dir"])
        .arg(&data_dir)
        .env("TERM", "xterm-256color")
        .env_remove("RUST_LOG")
        .stdout(Stdio::piped())
        .stderr(Stdio::from(log_file))
        .kill_on_drop(true)
        .spawn()
        .expect("spawn runlark daemon with file stderr");

    let pid = child.id().expect("daemon pid");
    let stdout_task = spawn_stream_collector(child.stdout.take().expect("stdout pipe"), None);

    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    let listening_url = loop {
        if let Ok(contents) = fs::read_to_string(&log_path)
            && let Some(url) = extract_listening_url(&contents)
        {
            break url;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for listening line in {}",
            log_path.display()
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    };

    wait_for_health(&listening_url).await;
    send_sigterm(pid);

    let status = tokio::time::timeout(Duration::from_secs(10), child.wait())
        .await
        .expect("daemon did not exit after SIGTERM")
        .expect("wait daemon");
    assert!(status.success(), "daemon exited with {status}");

    let stdout = stdout_task.await.expect("join stdout task");
    assert_eq!(stdout.len(), 0, "stdout must remain empty");

    let contents = fs::read_to_string(&log_path).expect("read stderr log file");
    assert!(
        contents.contains("listening"),
        "expected daemon startup log in redirected file, got: {contents:?}"
    );
    assert!(
        !contents.contains("\x1b["),
        "redirected stderr file must not contain ANSI escape sequences: {contents:?}"
    );
}
