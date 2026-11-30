use super::discovery::{client_plugin_path_in, list_client_plugins_in};
use super::execute::{check_owner_and_mode, check_trusted, is_executable};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use tempfile::TempDir;

fn plugin_with_mode(dir: &TempDir, mode: u32) -> std::path::PathBuf {
    let path = dir.path().join("config");
    fs::write(&path, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    path
}

#[test]
fn trusts_a_plugin_only_its_owner_can_write() {
    let dir = TempDir::new().unwrap();
    let path = plugin_with_mode(&dir, 0o755);
    let uid = nix::unistd::geteuid().as_raw();

    assert!(check_trusted(&path, uid).is_ok());
}

#[test]
fn refuses_a_plugin_writable_by_group_or_others() {
    let dir = TempDir::new().unwrap();
    let uid = nix::unistd::geteuid().as_raw();
    for mode in [0o775, 0o757] {
        let path = plugin_with_mode(&dir, mode);
        let err = check_trusted(&path, uid).unwrap_err().to_string();
        assert!(
            err.contains(&path.display().to_string()),
            "mode {mode:o}: {err}"
        );
    }
}

#[test]
fn refuses_a_plugin_owned_by_another_user() {
    let path = std::path::Path::new("/home/me/.config/rk/plugins/config");

    let err = check_owner_and_mode(path, 1001, 0o755, 1000)
        .unwrap_err()
        .to_string();
    assert!(err.contains("not owned by"), "{err}");
    assert!(err.contains(&path.display().to_string()), "{err}");
}

#[test]
fn trusts_a_root_owned_plugin_only_root_can_write() {
    let path = std::path::Path::new("/usr/local/lib/rk/config");
    let uid = 1000;

    assert!(check_owner_and_mode(path, 0, 0o755, uid).is_ok());
    let err = check_owner_and_mode(path, 0, 0o775, uid)
        .unwrap_err()
        .to_string();
    assert!(err.contains("writable by group or others"), "{err}");
}

#[test]
fn test_get_client_plugin_path() {
    let home = TempDir::new().unwrap();

    let path = client_plugin_path_in(home.path(), "test-plugin");
    assert!(path.ends_with(".riku/client-plugins/test-plugin"));
}

#[test]
fn test_is_executable() {
    let temp_dir = TempDir::new().unwrap();
    let script_path = temp_dir.path().join("test-script");

    // Create a script
    let mut file = fs::File::create(&script_path).unwrap();
    writeln!(file, "#!/bin/sh").unwrap();
    writeln!(file, "echo test").unwrap();

    // Should not be executable yet
    assert!(!is_executable(&script_path));

    // Make it executable
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&script_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script_path, perms).unwrap();
    }

    // Should be executable now
    assert!(is_executable(&script_path));
}

#[test]
fn test_list_client_plugins_empty() {
    let home = TempDir::new().unwrap();

    let plugins = list_client_plugins_in(home.path()).unwrap();
    assert!(plugins.is_empty());
}

#[test]
fn test_list_client_plugins() {
    let home = TempDir::new().unwrap();

    // Create plugins directory
    let plugins_dir = home.path().join(".riku").join("client-plugins");
    fs::create_dir_all(&plugins_dir).unwrap();

    // Create a plugin
    let plugin_path = plugins_dir.join("test-plugin");
    let mut file = fs::File::create(&plugin_path).unwrap();
    writeln!(file, "#!/bin/sh").unwrap();

    // Make it executable
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&plugin_path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&plugin_path, perms).unwrap();
    }

    let plugins = list_client_plugins_in(home.path()).unwrap();
    assert_eq!(plugins, vec!["test-plugin"]);
}
