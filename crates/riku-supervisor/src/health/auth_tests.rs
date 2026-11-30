use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::*;

#[test]
fn generates_and_persists_token_with_owner_only_perms() {
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("control.token");

    let first = load_or_create_token(&token_file).unwrap();
    assert_eq!(first.len(), 64);

    let perms = fs::metadata(&token_file).unwrap().permissions();
    assert_eq!(perms.mode() & 0o777, 0o600);

    let second = load_or_create_token(&token_file).unwrap();
    assert_eq!(first, second, "token must be stable across reloads");
}

#[test]
fn new_token_is_not_written_through_a_link_at_the_token_path() {
    let dir = tempfile::tempdir().unwrap();
    let token_file = dir.path().join("control.token");
    let leak = dir.path().join("leak");
    std::os::unix::fs::symlink(&leak, &token_file).unwrap();

    let token = load_or_create_token(&token_file).unwrap();

    assert!(!leak.exists(), "token written to the link's target");
    let mode = fs::symlink_metadata(&token_file)
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600, "token file mode is {:o}", mode & 0o777);
    assert_eq!(fs::read_to_string(&token_file).unwrap(), token);
}
