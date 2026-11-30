//! Git operations for deployment: fetch, reset, and submodule management.

use anyhow::Result;
use std::path::Path;
use std::process::Command;

use crate::util::display;

/// `git` run in the app's working tree. A post-receive hook exports
/// `GIT_DIR` for the bare repo, which would otherwise win over the checkout.
fn git_in_checkout(app_path: &Path) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C")
        .arg(app_path)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE");
    cmd
}

/// The current HEAD commit SHA of the app's working tree, if resolvable.
pub fn head_sha(app_path: &Path) -> Option<String> {
    let out = match git_in_checkout(app_path)
        .args(["rev-parse", "HEAD"])
        .output()
    {
        Ok(out) if out.status.success() => out,
        _ => return None,
    };
    let sha = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!sha.is_empty()).then_some(sha)
}

/// The checked out commit, as the deploy intro names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    /// The first seven characters of the SHA.
    pub short_sha: String,
    /// The first line of the commit message.
    pub subject: String,
}

/// The HEAD commit of the app's working tree, if git can read it.
pub fn head_commit(app_path: &Path) -> Option<Commit> {
    let out = match git_in_checkout(app_path)
        .args(["log", "-1", "--format=%h%n%s", "--abbrev=7"])
        .output()
    {
        Ok(out) if out.status.success() => out,
        _ => return None,
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    let short_sha = match lines.next() {
        Some(sha) if !sha.is_empty() => sha.to_string(),
        _ => return None,
    };
    Some(Commit {
        short_sha,
        subject: lines.next().unwrap_or("").to_string(),
    })
}

/// The branch the bare `repo`'s `HEAD` names: the one a push deploys.
pub fn deploy_branch(repo: &Path) -> Option<String> {
    let out = match Command::new("git")
        .arg("--git-dir")
        .arg(repo)
        .args(["symbolic-ref", "--short", "-q", "HEAD"])
        .output()
    {
        Ok(out) if out.status.success() => out,
        _ => return None,
    };
    let branch = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!branch.is_empty()).then_some(branch)
}

/// Fetch from origin (best-effort). git's own stderr is captured so a failure
/// shows as one warning on the output rail instead of raw `fatal:` lines.
///
/// A checkout without `.git` is skipped: `riku deploy --from` copies a plain
/// directory, which has nothing to fetch into. Without the check, git would
/// also walk up and fetch into whatever repo holds the app root.
pub fn git_fetch(app_path: &Path) {
    if !app_path.join(".git").exists() {
        return;
    }
    let output = Command::new("git")
        .args(["fetch", "--quiet", "origin"])
        .current_dir(app_path)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output();

    match output {
        Ok(out) if out.status.success() => {}
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr);
            let reason = stderr.lines().next().unwrap_or("no message");
            display::warn(&format!("git fetch failed: {reason}"));
        }
        Err(e) => display::warn(&format!("git fetch failed: {e}")),
    }
}

/// Hard-reset the working tree to `newrev`.
///
/// Returns an error if the reset command fails or exits non-zero.
pub fn git_reset(app_path: &Path, newrev: &str) -> Result<()> {
    let status = Command::new("git")
        .args(["reset", "--quiet", "--hard", newrev])
        .current_dir(app_path)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .status()
        .map_err(|e| anyhow::anyhow!("Failed to run git reset: {}", e))?;

    if !status.success() {
        return Err(anyhow::anyhow!(
            "git reset --hard {} failed (exit {}). Deploy aborted.",
            newrev,
            status.code().unwrap_or(-1)
        ));
    }
    Ok(())
}

/// Init and update git submodules. A submodule that cannot be fetched or
/// checked out is an error naming the git command, so the deploy stops
/// before it builds a tree with a missing submodule.
// Project rule 16 forbids `?`, and this lint asks for exactly that rewrite.
#[allow(clippy::question_mark)]
pub fn git_update_submodules(app_path: &Path) -> Result<()> {
    if let Err(e) = run_submodule(app_path, &["init"]) {
        return Err(e);
    }
    run_submodule(app_path, &["update", "--recursive"])
}

fn run_submodule(app_path: &Path, args: &[&str]) -> Result<()> {
    let command = format!("git submodule {}", args.join(" "));
    let status = Command::new("git")
        .arg("submodule")
        .args(args)
        .current_dir(app_path)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(anyhow::anyhow!(
            "{command} failed (exit {})",
            status.code().unwrap_or(-1)
        )),
        Err(e) => Err(anyhow::anyhow!("cannot run {command}: {e}")),
    }
}

/// Fetch latest changes and optionally hard-reset to `newrev`.
///
/// When `newrev` is `Some`, the working tree is reset and submodules are
/// updated; a failure of either is returned.
// Project rule 16 forbids `?`, and this lint asks for exactly that rewrite.
#[allow(clippy::question_mark)]
pub fn sync_app_repo(app_path: &Path, newrev: Option<&str>) -> Result<()> {
    git_fetch(app_path);

    let Some(rev) = newrev else {
        return Ok(());
    };
    if let Err(e) = git_reset(app_path, rev) {
        return Err(e);
    }
    git_update_submodules(app_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;
    use tempfile::TempDir;

    /// Initialize a bare git repo and a working clone, commit one file, and return
    /// both temp directories and the HEAD sha.
    fn make_git_repo() -> (TempDir, TempDir, String) {
        let bare = TempDir::new().unwrap();
        let work = TempDir::new().unwrap();

        // init bare repo
        Command::new("git")
            .args(["init", "--bare", bare.path().to_str().unwrap()])
            .output()
            .unwrap();

        // clone into work tree
        Command::new("git")
            .args([
                "clone",
                bare.path().to_str().unwrap(),
                work.path().to_str().unwrap(),
            ])
            .output()
            .unwrap();

        // configure identity so commits work in CI
        Command::new("git")
            .args([
                "-C",
                work.path().to_str().unwrap(),
                "config",
                "user.email",
                "test@example.com",
            ])
            .output()
            .unwrap();
        Command::new("git")
            .args([
                "-C",
                work.path().to_str().unwrap(),
                "config",
                "user.name",
                "Test",
            ])
            .output()
            .unwrap();

        // create a commit
        std::fs::write(work.path().join("README"), "hello").unwrap();
        Command::new("git")
            .args(["-C", work.path().to_str().unwrap(), "add", "."])
            .output()
            .unwrap();
        Command::new("git")
            .args(["-C", work.path().to_str().unwrap(), "commit", "-m", "init"])
            .output()
            .unwrap();
        Command::new("git")
            .args([
                "-C",
                work.path().to_str().unwrap(),
                "push",
                "origin",
                "HEAD",
            ])
            .output()
            .unwrap();

        // get HEAD sha
        let sha_out = Command::new("git")
            .args(["-C", work.path().to_str().unwrap(), "rev-parse", "HEAD"])
            .output()
            .unwrap();
        let sha = String::from_utf8(sha_out.stdout)
            .unwrap()
            .trim()
            .to_string();

        (bare, work, sha)
    }

    #[test]
    fn test_git_reset_to_valid_rev_succeeds() -> Result<()> {
        let (_bare, work, sha) = make_git_repo();
        git_reset(work.path(), &sha)
    }

    #[test]
    fn test_git_reset_to_invalid_rev_fails() {
        let (_bare, work, _sha) = make_git_repo();
        let result = git_reset(work.path(), "deadbeefdeadbeef");
        assert!(result.is_err(), "Expected error for invalid rev");
    }

    #[test]
    fn test_git_fetch_best_effort_does_not_panic() {
        let (_bare, work, _sha) = make_git_repo();
        // git_fetch is best-effort; calling it on a valid repo must not panic
        git_fetch(work.path());
    }

    #[test]
    fn test_sync_app_repo_without_newrev() -> Result<()> {
        let (_bare, work, _sha) = make_git_repo();
        // None for newrev: only fetches (best-effort), no reset
        sync_app_repo(work.path(), None)
    }

    #[test]
    fn test_sync_app_repo_with_valid_newrev() -> Result<()> {
        let (_bare, work, sha) = make_git_repo();
        sync_app_repo(work.path(), Some(&sha))
    }

    #[test]
    fn test_sync_app_repo_with_invalid_newrev_returns_error() {
        let (_bare, work, _sha) = make_git_repo();
        let result = sync_app_repo(
            work.path(),
            Some("0000000000000000000000000000000000000000"),
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_git_update_submodules_no_submodules() {
        // Repo with no submodules: should complete without panic
        let (_bare, work, _sha) = make_git_repo();
        git_update_submodules(work.path()).unwrap();
    }

    #[test]
    fn unreachable_submodule_fails_the_sync() {
        let (_bare, work, sha) = make_git_repo();
        let missing = work.path().join("no-such-repo");
        std::fs::write(
            work.path().join(".gitmodules"),
            format!(
                "[submodule \"lib\"]\n\tpath = lib\n\turl = {}\n",
                missing.display()
            ),
        )
        .unwrap();
        let in_work = |args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(work.path())
                .args(args)
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?} failed: {out:?}");
        };
        in_work(&[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{sha},lib"),
        ]);
        in_work(&["add", ".gitmodules"]);
        in_work(&["commit", "-m", "add submodule"]);
        let head = head_sha(work.path()).unwrap();

        let err = sync_app_repo(work.path(), Some(&head)).unwrap_err();
        assert!(
            format!("{err:#}").contains("git submodule update"),
            "error should name the git command: {err:#}"
        );
    }
}
