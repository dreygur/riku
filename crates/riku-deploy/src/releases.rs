//! Per-app release history for `riku rollback` (repository layer).
//!
//! Each successful deploy appends `"<unix_ts> <sha>"` to
//! `~/.riku/releases/<app>.log`. Rollback redeploys a prior SHA, git-native,
//! fitting Riku's existing model where `apps/<app>` is a git working tree.

use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};

use crate::config::RikuPaths;

/// One recorded release.
pub struct Release {
    pub ts: u64,
    pub sha: String,
}

/// Repository for the release log.
pub struct ReleaseLog<'a> {
    paths: &'a RikuPaths,
}

impl<'a> ReleaseLog<'a> {
    pub fn new(paths: &'a RikuPaths) -> Self {
        Self { paths }
    }

    fn file(&self, app: &str) -> PathBuf {
        self.paths
            .riku_root
            .join("releases")
            .join(format!("{app}.log"))
    }

    /// Append a deployed SHA. A redeploy of the current SHA is a no-op, so the
    /// history isn't padded with duplicate consecutive entries.
    pub fn record(&self, app: &str, sha: &str) -> Result<()> {
        if self.list(app).last().map(|r| r.sha.as_str()) == Some(sha) {
            return Ok(());
        }
        let path = self.file(app);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .with_context(|| format!("opening {}", path.display()))?;
        writeln!(file, "{ts} {sha}")?;
        Ok(())
    }

    /// Delete the app's history, for `riku destroy`, so a new app of the same
    /// name starts with none. A missing history is not an error.
    pub fn forget(&self, app: &str) -> Result<()> {
        let path = self.file(app);
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(anyhow::anyhow!("cannot remove {}: {e}", path.display())),
        }
    }

    /// History, oldest first (the current release is last).
    pub fn list(&self, app: &str) -> Vec<Release> {
        let Ok(text) = std::fs::read_to_string(self.file(app)) else {
            return Vec::new();
        };
        text.lines()
            .filter_map(|line| {
                let (ts, sha) = line.split_once(' ')?;
                Some(Release {
                    ts: ts.trim().parse().ok()?,
                    sha: sha.trim().to_string(),
                })
            })
            .collect()
    }

    /// The default rollback target: the release the current one replaced.
    ///
    /// A rollback is recorded like any deploy, so the log alone cannot tell
    /// it apart. The history is read as a stack instead: a SHA already on it
    /// pops everything recorded after it. With `A B C B` the stack is `A B`
    /// and the target is `A`, never the `C` that was rolled away from.
    pub fn previous(&self, app: &str) -> Option<String> {
        let mut lineage = release_lineage(self.list(app));
        lineage.pop();
        lineage.pop()
    }
}

/// The SHAs still in effect, oldest first, after popping every release a
/// later return to an older SHA undid.
fn release_lineage(history: Vec<Release>) -> Vec<String> {
    history
        .into_iter()
        .fold(Vec::new(), |mut lineage, release| {
            if let Some(at) = lineage.iter().position(|sha| *sha == release.sha) {
                lineage.truncate(at);
            }
            lineage.push(release.sha);
            lineage
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths() -> (tempfile::TempDir, RikuPaths) {
        let tmp = tempfile::tempdir().unwrap();
        let paths = RikuPaths::from_dirs(tmp.path().join(".riku"), tmp.path());
        (tmp, paths)
    }

    #[test]
    fn records_history_and_finds_previous() {
        let (_tmp, paths) = paths();
        let log = ReleaseLog::new(&paths);
        assert!(log.previous("app").is_none());

        log.record("app", "aaa").unwrap();
        log.record("app", "bbb").unwrap();
        log.record("app", "bbb").unwrap(); // duplicate, ignored
        assert_eq!(log.list("app").len(), 2);
        // Current is bbb; previous distinct is aaa.
        assert_eq!(log.previous("app").as_deref(), Some("aaa"));

        log.record("app", "ccc").unwrap();
        assert_eq!(log.previous("app").as_deref(), Some("bbb"));
    }

    #[test]
    fn repeated_rollbacks_walk_back_through_history() {
        let (_tmp, paths) = paths();
        let log = ReleaseLog::new(&paths);
        for sha in ["aaa", "bbb", "ccc"] {
            log.record("app", sha).unwrap();
        }

        let first = log.previous("app").unwrap();
        assert_eq!(first, "bbb", "the first rollback leaves ccc");
        log.record("app", &first).unwrap();

        let second = log.previous("app");
        assert_eq!(
            second.as_deref(),
            Some("aaa"),
            "the second rollback must not return to ccc"
        );
        log.record("app", "aaa").unwrap();
        assert!(log.previous("app").is_none(), "nothing is older than aaa");
    }
}
