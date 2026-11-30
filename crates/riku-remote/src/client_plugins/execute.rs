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

/// Refuses a plugin file that someone other than `uid` could have written:
/// one owned by another user, or writable by its group or by others.
pub(crate) fn check_trusted(path: &Path, uid: u32) -> Result<()> {
    use std::os::unix::fs::MetadataExt;

    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) => return Err(anyhow!("cannot read {}: {e}", path.display())),
    };
    if meta.uid() != uid {
        return Err(anyhow!(
            "refusing client plugin {}: not owned by uid {uid}",
            path.display()
        ));
    }
    if meta.mode() & 0o022 != 0 {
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
