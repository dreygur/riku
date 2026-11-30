use super::*;
use crate::config::create_worker_config;
use crate::RELOAD_COUNTER;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use tempfile::TempDir;

fn write_sleep_worker_config(config_dir: &std::path::Path, log_dir: &std::path::Path) {
    let config = create_worker_config(
        "sighuptest",
        "web",
        "sleep 60",
        1,
        HashMap::new(),
        "/tmp",
        log_dir.join("web.1.log").to_str().unwrap(),
    );
    let toml_str = toml::to_string(&config).unwrap();
    std::fs::write(config_dir.join("sighuptest@web.1.toml"), toml_str).unwrap();
}

/// End-to-end regression test for the SIGHUP hot-reload path: fires a
/// *real* `SIGHUP` at this test process via `nix::sys::signal::kill`
/// (not a direct function call), proving the async
/// `tokio::signal::unix` listener spawned by `spawn_sighup_listener`
/// actually catches process-level signal delivery: not just that the
/// reload logic works when called directly.
///
/// Also proves the reload is non-destructive: a worker whose config
/// file didn't change keeps the exact same PID across the reload, i.e.
/// `reload_all_configs`'s mtime diff against `watched_configs` (the
/// live process tree) correctly skips it rather than restarting
/// everything on every SIGHUP.
#[test]
fn test_sighup_triggers_reload_without_disturbing_unchanged_worker() {
    let tmp = TempDir::new().unwrap();
    let riku_root = tmp.path().join(".riku");
    let config_dir = riku_root.join("workers-enabled");
    let log_dir = riku_root.join("logs");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::create_dir_all(&log_dir).unwrap();

    write_sleep_worker_config(&config_dir, &log_dir);

    let mut supervisor = Supervisor::new(config_dir.clone()).unwrap();
    supervisor.load_initial_configs().unwrap();
    assert_eq!(
        supervisor.process_manager.get_process_count(),
        1,
        "the sleep worker should be spawned by load_initial_configs"
    );

    let pid_before = supervisor
        .process_manager
        .list_processes()
        .into_iter()
        .find(|p| p.process_id == "sighuptest@web.1")
        .expect("worker should be registered before reload")
        .pid;

    // Start the real async listener under test, then fire an actual
    // SIGHUP at this process: exercising real kernel signal delivery
    // end to end, not a synthetic counter bump.
    crate::spawn_sighup_listener();
    RELOAD_COUNTER.store(0, Ordering::SeqCst);

    nix::sys::signal::kill(nix::unistd::Pid::this(), nix::sys::signal::Signal::SIGHUP)
        .expect("failed to send SIGHUP to self");

    // The listener runs on its own thread/runtime asynchronously, so
    // poll briefly rather than assuming instant delivery.
    let mut caught = false;
    for _ in 0..50 {
        if RELOAD_COUNTER.load(Ordering::SeqCst) > 0 {
            caught = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        caught,
        "tokio::signal::unix SIGHUP listener did not observe the signal within 1s"
    );

    // Mirror exactly what the main loop does on a pending reload.
    RELOAD_COUNTER.store(0, Ordering::SeqCst);
    supervisor.reload_all_configs().unwrap();

    assert_eq!(
        supervisor.process_manager.get_process_count(),
        1,
        "reload must not have added or removed the worker"
    );
    let pid_after = supervisor
        .process_manager
        .list_processes()
        .into_iter()
        .find(|p| p.process_id == "sighuptest@web.1")
        .expect("worker should still be registered after reload")
        .pid;
    assert_eq!(
        pid_before, pid_after,
        "an unchanged worker config must not be restarted by a SIGHUP reload \
             (same PID before and after)"
    );

    supervisor.process_manager.stop_all_processes().unwrap();
}

/// Writes `<app>@web.1.toml` running `sleep 60` in `working_dir`.
fn write_web_worker(
    config_dir: &std::path::Path,
    app: &str,
    working_dir: &std::path::Path,
) -> std::path::PathBuf {
    let config = create_worker_config(
        app,
        "web",
        "sleep 60",
        1,
        HashMap::new(),
        working_dir.to_str().unwrap(),
        config_dir.join(format!("{app}.log")).to_str().unwrap(),
    );
    let path = config_dir.join(format!("{app}@web.1.toml"));
    std::fs::write(&path, toml::to_string(&config).unwrap()).unwrap();
    path
}

fn is_managed(supervisor: &Supervisor, process_id: &str) -> bool {
    supervisor
        .process_manager
        .list_processes()
        .iter()
        .any(|p| p.process_id == process_id)
}

#[test]
fn unspawnable_config_does_not_abort_startup() {
    let tmp = TempDir::new().unwrap();
    let config_dir = tmp.path().join("workers-enabled");
    std::fs::create_dir_all(&config_dir).unwrap();
    write_web_worker(&config_dir, "badapp", &tmp.path().join("missing"));
    write_web_worker(&config_dir, "goodapp", tmp.path());

    let mut supervisor = Supervisor::new(config_dir).unwrap();
    supervisor
        .load_initial_configs()
        .expect("a config whose worker cannot spawn must not abort startup");

    assert!(
        is_managed(&supervisor, "goodapp@web.1"),
        "the healthy config must still be running after the bad one failed"
    );
    supervisor.process_manager.stop_all_processes().unwrap();
}

#[test]
fn unspawnable_config_event_does_not_skip_the_rest() {
    let tmp = TempDir::new().unwrap();
    let config_dir = tmp.path().join("workers-enabled");
    std::fs::create_dir_all(&config_dir).unwrap();
    let bad = write_web_worker(&config_dir, "badapp", &tmp.path().join("missing"));
    let good = write_web_worker(&config_dir, "goodapp", tmp.path());

    let mut supervisor = Supervisor::new(config_dir).unwrap();
    let event = notify::Event {
        kind: notify::EventKind::Create(notify::event::CreateKind::File),
        paths: vec![bad, good],
        attrs: notify::event::EventAttributes::default(),
    };
    supervisor.handle_file_event(event);

    assert!(
        is_managed(&supervisor, "goodapp@web.1"),
        "a config after a failing one in the same event must still load"
    );
    supervisor.process_manager.stop_all_processes().unwrap();
}

#[test]
fn rewritten_toml_resets_restart_count() {
    let tmp = TempDir::new().unwrap();
    let riku_root = tmp.path().join(".riku");
    let config_dir = riku_root.join("workers-enabled");
    let log_dir = riku_root.join("logs");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::create_dir_all(&log_dir).unwrap();

    let toml_path = config_dir.join("testapp@web.1.toml");
    let config = create_worker_config(
        "testapp",
        "web",
        "sleep 30",
        1,
        HashMap::new(),
        "/tmp",
        log_dir.join("web.1.log").to_str().unwrap(),
    );
    let toml_str = toml::to_string(&config).unwrap();
    std::fs::write(&toml_path, &toml_str).unwrap();

    // The deploy writes the TOML again after a restart was counted. The
    // Create path is used because a Modify unloads first, and unloading an
    // app without an app directory drops its stats row, which would reset
    // the count on its own.
    let mut supervisor = Supervisor::new(config_dir.clone()).unwrap();

    let process_id = "testapp@web.1";
    supervisor.process_manager.stats_mut().register_process(
        process_id.to_string(),
        "testapp".to_string(),
        "web".to_string(),
        1,
    );
    supervisor
        .process_manager
        .stats_mut()
        .mark_restarting(process_id);
    supervisor
        .process_manager
        .stats_mut()
        .mark_restarting(process_id);

    let event = notify::Event {
        kind: notify::EventKind::Create(notify::event::CreateKind::File),
        paths: vec![toml_path],
        attrs: notify::event::EventAttributes::default(),
    };
    supervisor.handle_file_event(event);

    let count = supervisor
        .process_manager
        .stats()
        .get_all_stats()
        .into_iter()
        .flat_map(|app| app.processes)
        .find(|p| p.process_id == process_id)
        .map(|p| p.restart_count)
        .unwrap_or(u32::MAX);
    assert_eq!(
        count, 0,
        "a worker TOML written again by a deploy must start its restart count at 0"
    );

    supervisor.process_manager.stop_all_processes().unwrap();
}
