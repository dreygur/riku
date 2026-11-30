use super::super::test_support::minimal_config;
use super::ProcessManager;
use tempfile::TempDir;

#[test]
fn failed_respawn_keeps_the_worker_and_runs_the_other_restarts() {
    let tmp = TempDir::new().unwrap();
    let doomed_dir = tmp.path().join("doomed");
    std::fs::create_dir(&doomed_dir).unwrap();
    let log = tmp.path().join("test.log");

    let mut doomed = minimal_config(
        "sleep 60",
        doomed_dir.to_str().unwrap(),
        log.to_str().unwrap(),
    );
    doomed.worker.app = "doomed".to_string();
    let healthy = minimal_config(
        "sleep 60",
        tmp.path().to_str().unwrap(),
        log.to_str().unwrap(),
    );

    let mut pm = ProcessManager::new().unwrap();
    pm.spawn_process(&doomed).unwrap();
    pm.spawn_process(&healthy).unwrap();
    std::fs::remove_dir(&doomed_dir).unwrap();

    pm.restart_or_remove_processes(vec![
        "doomed@web.1".to_string(),
        "testapp@web.1".to_string(),
    ]);

    let kept = pm.processes.get("doomed@web.1").map(|p| p.restart_count);
    assert_eq!(
        kept,
        Some(1),
        "a worker whose respawn failed must stay supervised with the attempt counted"
    );
    let restarted = pm.processes.get("testapp@web.1").map(|p| p.restart_count);
    assert_eq!(
        restarted,
        Some(1),
        "a restart queued after a failed one must still run"
    );
    pm.stop_all_processes().unwrap();
}
