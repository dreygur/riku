use super::*;
use std::fs;
use tempfile::TempDir;

fn make_paths(tmp: &TempDir) -> RikuPaths {
    crate::config::RikuPaths::for_tests(tmp.path())
}

fn setup_env_dir(paths: &RikuPaths, app: &str) {
    std::fs::create_dir_all(paths.env_root.join(app)).unwrap();
    std::fs::create_dir_all(&paths.nginx_root).unwrap();
}

// --- write_live_env ---

#[test]
fn test_write_live_env_creates_file() -> Result<()> {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    setup_env_dir(&paths, "myapp");

    let env = HashMap::new();
    write_live_env("myapp", &paths, &env)?;

    let live_env_path = paths.env_root.join("myapp").join("LIVE_ENV");
    assert!(live_env_path.exists());
    Ok(())
}

#[test]
fn live_env_is_written_for_an_app_that_never_had_config_set() -> Result<()> {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    assert!(
        !paths.env_root.join("myapp").exists(),
        "fixture must start without an env dir"
    );

    write_live_env("myapp", &paths, &HashMap::new())?;

    assert!(paths.env_root.join("myapp").join("LIVE_ENV").exists());
    Ok(())
}

#[test]
fn test_write_live_env_contains_app_name() -> Result<()> {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    setup_env_dir(&paths, "myapp");

    let env = HashMap::new();
    write_live_env("myapp", &paths, &env)?;

    let content = fs::read_to_string(paths.env_root.join("myapp").join("LIVE_ENV"))?;
    assert!(content.contains("APP=myapp"));
    Ok(())
}

#[test]
fn test_write_live_env_includes_in_memory_vars() -> Result<()> {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    setup_env_dir(&paths, "myapp");

    let mut env = HashMap::new();
    env.insert(
        "DATABASE_URL".to_string(),
        "postgres://localhost/db".to_string(),
    );
    write_live_env("myapp", &paths, &env)?;

    let content = fs::read_to_string(paths.env_root.join("myapp").join("LIVE_ENV"))?;
    assert!(content.contains("DATABASE_URL=postgres://localhost/db"));
    Ok(())
}

fn read_live_env(paths: &RikuPaths, app: &str) -> HashMap<String, String> {
    crate::util::env::parse_resolved_settings(&paths.env_root.join(app).join("LIVE_ENV")).unwrap()
}

#[test]
fn live_env_holds_only_the_env_it_is_given() {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    setup_env_dir(&paths, "myapp");
    fs::write(
        paths.env_root.join("myapp").join("ENV"),
        "DROPPED='x'\nBASE=/srv\nPATHLIKE=$BASE/x\n",
    )
    .unwrap();
    let env = HashMap::from([("PATHLIKE".to_string(), "/srv/x".to_string())]);

    write_live_env("myapp", &paths, &env).unwrap();

    let live = read_live_env(&paths, "myapp");
    assert_eq!(live.get("DROPPED"), None, "LIVE_ENV: {live:?}");
    assert_eq!(live.get("BASE"), None, "LIVE_ENV: {live:?}");
    assert_eq!(live.get("PATHLIKE").map(String::as_str), Some("/srv/x"));
}

#[test]
fn live_env_values_read_back_exactly() {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    let values = [
        ("QUOTED", "'single' \"double\""),
        ("DOLLAR", "$HOME/${APP}"),
        ("HASH", "#not a comment # either"),
        ("SPACES", "  padded  "),
        ("EQUALS", "a=b=c"),
        ("EMPTY", ""),
    ];
    let env: HashMap<String, String> = values
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

    write_live_env("myapp", &paths, &env).unwrap();

    let live = read_live_env(&paths, "myapp");
    for (key, value) in values {
        assert_eq!(live.get(key).map(String::as_str), Some(value), "key {key}");
    }
}

#[test]
fn a_value_with_a_line_break_is_refused_and_live_env_is_not_written() {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    let env = HashMap::from([("CERT".to_string(), "line1\nINJECTED=1".to_string())]);

    let err = write_live_env("myapp", &paths, &env).unwrap_err();

    assert!(err.to_string().contains("CERT"), "error: {err:#}");
    assert!(
        !err.to_string().contains("INJECTED"),
        "error must not echo the value: {err:#}"
    );
    assert!(!paths.env_root.join("myapp").join("LIVE_ENV").exists());
}

#[test]
fn a_setting_key_in_env_stays_out_of_live_env() {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    setup_env_dir(&paths, "myapp");
    fs::write(
        paths.env_root.join("myapp").join("ENV"),
        "RIKU_MAX_CPU_SECONDS=1\nexport RIKU_MAX_CPU_SECONDS=2\nPORT=5000\n",
    )
    .unwrap();
    let env = crate::config::app_config::load_env(&paths, "myapp")
        .unwrap()
        .env;

    write_live_env("myapp", &paths, &env).unwrap();

    let live = read_live_env(&paths, "myapp");
    assert_eq!(live.get("RIKU_MAX_CPU_SECONDS"), None, "LIVE_ENV: {live:?}");
    assert_eq!(live.get("PORT").map(String::as_str), Some("5000"));
}

#[test]
fn live_env_and_its_dir_are_owner_only() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    let env_dir = paths.env_root.join("myapp");
    setup_env_dir(&paths, "myapp");
    fs::set_permissions(&env_dir, fs::Permissions::from_mode(0o755))?;

    write_live_env("myapp", &paths, &HashMap::new())?;

    let mode = |path: &std::path::Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let live_env = env_dir.join("LIVE_ENV");
    assert_eq!(
        mode(&live_env),
        0o600,
        "LIVE_ENV is mode {:o}",
        mode(&live_env)
    );
    assert_eq!(
        mode(&env_dir),
        0o700,
        "env dir is mode {:o}",
        mode(&env_dir)
    );
    Ok(())
}

#[test]
fn test_write_live_env_contains_log_root() -> Result<()> {
    let tmp = TempDir::new().unwrap();
    let paths = make_paths(&tmp);
    setup_env_dir(&paths, "myapp");

    let env = HashMap::new();
    write_live_env("myapp", &paths, &env)?;

    let content = fs::read_to_string(paths.env_root.join("myapp").join("LIVE_ENV"))?;
    assert!(content.contains("LOG_ROOT="));
    Ok(())
}
