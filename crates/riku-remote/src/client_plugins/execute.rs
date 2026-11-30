//! Plugin execution helpers.

use anyhow::{anyhow, Result};
use std::fs;
use std::path::Path;
use std::process::Command;

/// Check if a file is executable.
pub(crate) fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(metadata) = fs::metadata(path) {
            let mode = metadata.permissions().mode();
            return (mode & 0o100) != 0;
        }
        false
    }

    #[cfg(windows)]
    {
        path.extension()
            .map_or(false, |ext| ext == "exe" || ext == "bat" || ext == "cmd")
    }
}

/// Refuses a plugin file that someone other than `uid` or root could have
/// written: one owned by another user, or writable by its group or by
/// others.
///
/// The metadata is read with `fs::metadata`, which follows symlinks, so a
/// linked plugin is judged by its final target, the file `execute_plugin`
/// runs. The link itself and the directories on the way are not checked.
pub(crate) fn check_trusted(path: &Path, uid: u32) -> Result<()> {
    use std::os::unix::fs::MetadataExt;

    match fs::metadata(path) {
        Ok(meta) => check_owner_and_mode(path, meta.uid(), meta.mode(), uid),
        Err(e) => Err(anyhow!("cannot read {}: {e}", path.display())),
    }
}

/// The decision [`check_trusted`] makes from a file's `owner` and `mode`.
pub(crate) fn check_owner_and_mode(path: &Path, owner: u32, mode: u32, uid: u32) -> Result<()> {
    const ROOT_UID: u32 = 0;
    if owner != uid && owner != ROOT_UID {
        return Err(anyhow!(
            "refusing client plugin {}: not owned by uid {uid} or root",
            path.display()
        ));
    }
    if mode & 0o022 != 0 {
        return Err(anyhow!(
            "refusing client plugin {}: writable by group or others. Run: chmod go-w {}",
            path.display(),
            path.display()
        ));
    }
    Ok(())
}

/// Execute a client plugin with the given arguments.
///
/// Plugin interface:
/// - $1: server (e.g., "riku@server.com")
/// - $2: app name
/// - $3: full command (including subcommands)
/// - $4+: additional arguments
pub(crate) fn execute_plugin(plugin_path: &Path, args: &[String]) -> Result<()> {
    let status = Command::new(plugin_path).args(args).status()?;

    if !status.success() {
        return Err(anyhow!(
            "Client plugin '{}' exited with code {}",
            plugin_path.display(),
            status.code().unwrap_or(-1)
        ));
    }

    Ok(())
}
