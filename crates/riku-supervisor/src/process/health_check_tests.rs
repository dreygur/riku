use super::super::lifecycle_events::EventTarget;
use super::super::test_support::minimal_config;
use super::ProcessManager;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use tempfile::TempDir;

/// Crash events for the riku tree under `home`, with the notify plugin
/// posting to `port`. Passed to the manager, never set in the process
/// environment, so tests running in parallel cannot see each other's.
fn events_to(home: &Path, port: u16) -> EventTarget {
    EventTarget {
        paths: Some(riku_config::RikuPaths::for_tests(home)),
        subscriber_env: vec![(
            "RIKU_NOTIFY_WEBHOOK_URL".to_string(),
            format!("http://127.0.0.1:{port}/incident"),
        )],
    }
}

/// Installs the real `plugins/riku-notify` bundle into `riku_root`,
/// exactly as `riku install-plugins --plugins riku-notify` would, not a
/// test fixture standing in for it.
fn install_real_notify_plugin(riku_root: &Path) {
    // CARGO_MANIFEST_DIR = .../riku/crates/riku-supervisor
    let repo_bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins/riku-notify");
    let dest = riku_root.join("plugins").join("riku-notify");
    std::fs::create_dir_all(dest.join("bin")).unwrap();
    std::fs::copy(
        repo_bundle.join("riku-plugin.toml"),
        dest.join("riku-plugin.toml"),
    )
    .unwrap();
    std::fs::copy(repo_bundle.join("bin/on-event"), dest.join("bin/on-event")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            dest.join("bin/on-event"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
}

/// Spins up a one-shot HTTP listener on `127.0.0.1:0` and returns its
/// port plus a join handle yielding the raw request once received (or
/// `None` past its own deadline): so a plugin that never fires a
/// regression fails the test loudly instead of hanging the suite.
fn one_shot_webhook_listener() -> (u16, std::thread::JoinHandle<Option<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let handle = std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        loop {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\n\r\n");
                    return Some(String::from_utf8_lossy(&buf[..n]).to_string());
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if std::time::Instant::now() > deadline {
                        return None;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(_) => return None,
            }
        }
    });
    (port, handle)
}

/// A real crash, detected through the actual `check_processes()` entry
/// point (not a hand-rolled shortcut), must reach the real
/// `plugins/riku-notify` bundle and deliver a webhook with the crashed
/// process's real exit code, instance id, and restart count.
#[test]
fn crash_triggers_app_restarted_event_through_the_real_notify_plugin() {
    let tmp = TempDir::new().unwrap();
    let riku_root = tmp.path().join(".riku");
    install_real_notify_plugin(&riku_root);

    let (port, received) = one_shot_webhook_listener();

    let log_path = tmp.path().join("test.log");
    let config = minimal_config(
        "sh -c 'exit 42'",
        tmp.path().to_str().unwrap(),
        log_path.to_str().unwrap(),
    );

    let mut pm = ProcessManager::new()
        .expect("ProcessManager::new should succeed")
        .with_events(events_to(tmp.path(), port));
    pm.spawn_process(&config).expect("spawn should succeed");

    // Poll the real production entry point until the crash is detected
    // and restarted, rather than reaching into internals to force it.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        pm.check_processes();
        let restarted = pm
            .processes
            .get("testapp@web.1")
            .map(|p| p.restart_count >= 1)
            .unwrap_or(false);
        if restarted {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "crash was never detected and restarted"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
    }

    let request = received
        .join()
        .expect("webhook listener thread should not panic")
        .expect("plugin never delivered the webhook within the deadline");

    assert!(request.contains("POST /incident"), "got: {request}");
    assert!(
        request.contains("\"event\":\"app.restarted\""),
        "got: {request}"
    );
    assert!(request.contains("\"app\":\"testapp\""), "got: {request}");
    assert!(
        request.contains("\"instance\":\"testapp@web.1\""),
        "got: {request}"
    );
    assert!(request.contains("\"exit_code\":42"), "got: {request}");
    assert!(request.contains("\"restart_count\":1"), "got: {request}");
}

#[test]
fn worker_up_for_ten_minutes_starts_its_restart_count_over() {
    let tmp = TempDir::new().unwrap();
    let log = tmp.path().join("test.log");
    let dir = tmp.path().to_str().unwrap();
    let stable = minimal_config("sleep 60", dir, log.to_str().unwrap());
    let mut fresh = minimal_config("sleep 60", dir, log.to_str().unwrap());
    fresh.worker.app = "fresh".to_string();

    let mut pm = ProcessManager::new().unwrap();
    pm.spawn_process(&stable).unwrap();
    pm.spawn_process(&fresh).unwrap();
    let eleven_minutes_ago = std::time::Instant::now()
        .checked_sub(std::time::Duration::from_secs(11 * 60))
        .unwrap();
    let stable_process = pm.processes.get_mut("testapp@web.1").unwrap();
    stable_process.restart_count = 2;
    stable_process.last_restart = eleven_minutes_ago;
    pm.processes.get_mut("fresh@web.1").unwrap().restart_count = 2;

    pm.check_processes();

    let count_of = |id: &str| pm.processes.get(id).map(|p| p.restart_count);
    assert_eq!(
        count_of("testapp@web.1"),
        Some(0),
        "a worker up longer than the stable window must have its restarts forgiven"
    );
    assert_eq!(
        count_of("fresh@web.1"),
        Some(2),
        "a worker restarted just now must keep its restart count"
    );
    pm.stop_all_processes().unwrap();
}

/// A crash that exceeds `max_restarts` never reaches `restart_process()`,
/// it goes straight to removal, so `app.failed` has its own emit site
/// (`emit_app_failed`, called from the `__remove__` branch). Verify it
/// actually fires, with `max_restarts: 0` so the very first crash
/// detection is already "gave up" and there's no backoff to wait out.
#[test]
fn exhausted_retries_triggers_app_failed_event_through_the_real_notify_plugin() {
    let tmp = TempDir::new().unwrap();
    let riku_root = tmp.path().join(".riku");
    install_real_notify_plugin(&riku_root);

    let (port, received) = one_shot_webhook_listener();

    let log_path = tmp.path().join("test.log");
    let mut config = minimal_config(
        "sh -c 'exit 7'",
        tmp.path().to_str().unwrap(),
        log_path.to_str().unwrap(),
    );
    config.options.max_restarts = 0;

    let mut pm = ProcessManager::new()
        .expect("ProcessManager::new should succeed")
        .with_events(events_to(tmp.path(), port));
    pm.spawn_process(&config).expect("spawn should succeed");

    // Poll the real production entry point until the crash is detected
    // and the process is permanently removed (max_restarts exceeded).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        pm.check_processes();
        if !pm.processes.contains_key("testapp@web.1") {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "crash was never detected and the process was never given up on"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
    }

    let request = received
        .join()
        .expect("webhook listener thread should not panic")
        .expect("plugin never delivered the webhook within the deadline");

    assert!(request.contains("POST /incident"), "got: {request}");
    assert!(
        request.contains("\"event\":\"app.failed\""),
        "got: {request}"
    );
    assert!(request.contains("\"app\":\"testapp\""), "got: {request}");
    assert!(
        request.contains("\"instance\":\"testapp@web.1\""),
        "got: {request}"
    );
    assert!(request.contains("\"exit_code\":7"), "got: {request}");
    assert!(request.contains("\"restart_count\":0"), "got: {request}");
    assert!(request.contains("\"max_restarts\":0"), "got: {request}");
}
