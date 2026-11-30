//! App backup & restore (Track A, Phase 2).
//!
//! Bundles an app's durable state: source (`apps/<app>`), env
//! (`envs/<app>`), volumes (`data/<app>`), and git repo (`repos/<app>.git`),
//! into a `tar.gz`, and restores it.
//!
//! Security: restore extracts an operator-supplied archive, so every member is
//! validated first: no absolute paths, no `..`, and every entry must live
//! under one of *this app's* directories. A crafted archive cannot write
//! elsewhere on disk or touch another app.

use std::fs::{File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{anyhow, bail, Context, Result};

use crate::config::RikuPaths;
use crate::util::validate_app_name;

/// Backup/restore for a single app.
pub struct BackupService<'a> {
    paths: &'a RikuPaths,
}

impl<'a> BackupService<'a> {
    pub fn new(paths: &'a RikuPaths) -> Self {
        Self { paths }
    }

    /// The app's components, as paths relative to `riku_root`.
    fn components(&self, app: &str) -> Vec<String> {
        vec![
            format!("apps/{app}"),
            format!("envs/{app}"),
            format!("data/{app}"),
            format!("repos/{app}.git"),
        ]
    }

    /// Create a `tar.gz` of the app's existing components. Returns the path.
    ///
    /// The archive holds the app's ENV secrets, so it is created `0600` and
    /// exclusively before tar writes a byte into it: an existing file or a
    /// symlink at `out` is refused, never overwritten or followed.
    // Project rule 16 forbids `?`, and this lint asks for exactly that rewrite.
    #[allow(clippy::question_mark)]
    pub fn backup(&self, app: &str, out: Option<&Path>) -> Result<PathBuf> {
        let app = match validate_app_name(app) {
            Ok(app) => app,
            Err(e) => return Err(e),
        };
        let root = &self.paths.riku_root;

        let present: Vec<String> = self
            .components(&app)
            .into_iter()
            .filter(|rel| root.join(rel).exists())
            .collect();
        if present.is_empty() {
            bail!("nothing to back up for app '{app}' (no source/env/data/repo found)");
        }

        let out_path = match out {
            Some(p) => p.to_path_buf(),
            None => match std::env::current_dir() {
                Ok(dir) => dir.join(format!(
                    "{app}-backup-{}.tar.gz",
                    jiff::Timestamp::now().strftime("%Y%m%d-%H%M%S")
                )),
                Err(e) => return Err(anyhow!("cannot read the current directory: {e}")),
            },
        };

        let archive = match create_private_archive(&out_path) {
            Ok(file) => file,
            Err(e) => return Err(e),
        };
        if let Err(e) = write_tar(root, &present, archive) {
            let _ = std::fs::remove_file(&out_path);
            return Err(e);
        }
        Ok(out_path)
    }

    /// Restore an app from a `tar.gz`, after validating every archive member.
    ///
    /// Serialized against a concurrent `do_deploy` (or another restore) of
    /// the same app via the same per-app deploy lock `do_deploy` uses, both
    /// mutate `apps/<app>`, `envs/<app>`, and `data/<app>` in place.
    pub fn restore(&self, app: &str, archive: &Path) -> Result<()> {
        let app = validate_app_name(app)?;
        if !archive.is_file() {
            bail!("backup file '{}' not found", archive.display());
        }
        let _deploy_lock = crate::lock::acquire(&app, self.paths)?;

        let listing = Command::new("tar")
            .arg("-tzf")
            .arg(archive)
            .output()
            .context("listing archive")?;
        if !listing.status.success() {
            bail!("could not read archive '{}'", archive.display());
        }
        let entries: Vec<String> = String::from_utf8_lossy(&listing.stdout)
            .lines()
            .map(str::to_string)
            .collect();
        validate_entries(&app, &entries)?;

        std::fs::create_dir_all(self.paths.riku_root.as_path())?;
        let ok = Command::new("tar")
            .arg("-xzf")
            .arg(archive)
            .arg("-C")
            .arg(&self.paths.riku_root)
            .status()
            .context("running tar")?
            .success();
        if !ok {
            bail!("tar failed extracting the backup");
        }
        Ok(())
    }
}

fn create_private_archive(path: &Path) -> Result<File> {
    let opened = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path);
    match opened {
        Ok(file) => Ok(file),
        Err(e) => Err(anyhow!("cannot create backup file {}: {e}", path.display())),
    }
}

/// Run `tar -czf -` over `members` of `root`, its output going to `archive`.
fn write_tar(root: &Path, members: &[String], archive: File) -> Result<()> {
    let status = Command::new("tar")
        .arg("-czf")
        .arg("-")
        .arg("-C")
        .arg(root)
        .args(members)
        .stdout(Stdio::from(archive))
        .status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(anyhow!("tar failed creating the backup ({status})")),
        Err(e) => Err(anyhow!("cannot run tar: {e}")),
    }
}

fn allowed_prefixes(app: &str) -> [String; 4] {
    [
        format!("apps/{app}"),
        format!("envs/{app}"),
        format!("data/{app}"),
        format!("repos/{app}.git"),
    ]
}

/// Reject any archive member that is absolute, contains `..`, or falls outside
/// this app's directories.
fn validate_entries(app: &str, entries: &[String]) -> Result<()> {
    let prefixes = allowed_prefixes(app);
    for raw in entries {
        let entry = raw.trim().trim_end_matches('/');
        if entry.is_empty() {
            continue;
        }
        if entry.starts_with('/') || entry.split('/').any(|c| c == "..") {
            bail!("refusing to restore unsafe path from archive: '{raw}'");
        }
        let under_app = prefixes
            .iter()
            .any(|p| entry == p || entry.starts_with(&format!("{p}/")));
        if !under_app {
            bail!("archive contains a path outside app '{app}': '{raw}'");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_archive_is_readable_by_its_owner_alone() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = tempfile::tempdir().unwrap();
        let paths = RikuPaths::from_dirs(tmp.path().join(".riku"), tmp.path());
        let env_dir = paths.riku_root.join("envs/myapp");
        std::fs::create_dir_all(&env_dir).unwrap();
        std::fs::write(env_dir.join("ENV"), "SECRET=hunter2\n").unwrap();
        let out = tmp.path().join("myapp.tar.gz");

        BackupService::new(&paths)
            .backup("myapp", Some(&out))
            .unwrap();

        let mode = std::fs::metadata(&out).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "backup mode was {mode:o}");
    }

    #[test]
    fn accepts_entries_under_the_app() {
        let entries = vec![
            "apps/myapp/".into(),
            "apps/myapp/app.py".into(),
            "envs/myapp/ENV".into(),
            "data/myapp/db.sqlite".into(),
            "repos/myapp.git/HEAD".into(),
        ];
        assert!(validate_entries("myapp", &entries).is_ok());
    }

    #[test]
    fn rejects_traversal_absolute_and_other_apps() {
        assert!(validate_entries("myapp", &["../etc/passwd".into()]).is_err());
        assert!(validate_entries("myapp", &["/etc/passwd".into()]).is_err());
        assert!(validate_entries("myapp", &["apps/myapp/../../etc".into()]).is_err());
        // A different app's data must not ride along.
        assert!(validate_entries("myapp", &["apps/otherapp/x".into()]).is_err());
        // A prefix-collision app name is not a match.
        assert!(validate_entries("myapp", &["apps/myapp-evil/x".into()]).is_err());
    }
}
