//! Environment variable setup and LIVE_ENV writing for deployed apps.

use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, HashMap};

use crate::config::RikuPaths;
use crate::util::env_edit::{edit_settings, KeyEdit};

/// Whether `parse_resolved_settings` reads `key=value` back as exactly this
/// pair: it splits lines, trims the key, drops `export ` and skips `#`
/// lines, but takes the value verbatim.
fn reads_back_exactly(key: &str, value: &str) -> bool {
    let key_ok = !key.is_empty()
        && !key.starts_with('#')
        && !key.contains(|c: char| c == '=' || c.is_whitespace() || c.is_control());
    key_ok && !value.contains(['\n', '\r'])
}

/// The riku variables every app gets, before its own env.
fn bootstrap_env(app: &str, paths: &RikuPaths) -> BTreeMap<String, String> {
    let mut env = BTreeMap::from([
        ("APP".to_string(), app.to_string()),
        ("LOG_ROOT".to_string(), paths.log_root.display().to_string()),
        (
            "DATA_ROOT".to_string(),
            paths.data_root.join(app).display().to_string(),
        ),
    ]);
    for name in ["HOME", "USER"] {
        if let Ok(value) = std::env::var(name) {
            env.insert(name.to_string(), value);
        }
    }
    env
}

/// Write `LIVE_ENV` file with resolved environment variables for the app.
///
/// The file holds the riku variables (`APP`, `LOG_ROOT`, `DATA_ROOT`,
/// `HOME`, `USER`) with `env` over them, and nothing else: `env` is the
/// merged env the caller loaded, already expanded, so the ENV file is not
/// read again here. Readers take it with `parse_resolved_settings`, which
/// does no unquoting or expansion. A key or value that reader cannot give
/// back exactly, such as a value with a line break, fails the write and
/// leaves the old file in place; the error names the key, not the value.
///
/// It holds the same secrets as `ENV`, so it is `0600` too.
#[allow(clippy::question_mark)]
pub fn write_live_env(app: &str, paths: &RikuPaths, env: &HashMap<String, String>) -> Result<()> {
    let live_env_path = paths.env_root.join(app).join("LIVE_ENV");
    let mut resolved = bootstrap_env(app, paths);
    resolved.extend(env.iter().map(|(k, v)| (k.clone(), v.clone())));

    let mut content = String::new();
    for (key, value) in &resolved {
        if !reads_back_exactly(key, value) {
            return Err(anyhow!(
                "cannot write {}: {key:?} has a name or value LIVE_ENV cannot hold (a line break, or a key with '=', '#' or spaces)",
                live_env_path.display()
            ));
        }
        content.push_str(&format!("{key}={value}\n"));
    }

    if let Err(e) = crate::util::create_private_dir(&paths.env_root.join(app)) {
        return Err(e);
    }
    if let Err(e) = crate::util::write_private(&live_env_path, content.as_bytes()) {
        return Err(anyhow!("cannot write {}: {e}", live_env_path.display()));
    }
    Ok(())
}

/// Apply `edits` to the lines of the app's ENV file, private to the riku
/// user. Every other line, comments, quoting and unexpanded `$VAR`
/// references included, stays as the owner wrote it. Config changes call
/// this, then [`redeploy`].
#[allow(clippy::question_mark)]
pub fn edit_env(app: &str, paths: &RikuPaths, edits: &[KeyEdit]) -> Result<()> {
    let env_dir = paths.env_root.join(app);
    if let Err(e) = crate::util::create_private_dir(&env_dir) {
        return Err(e);
    }
    match edit_settings(&env_dir.join("ENV"), edits) {
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Deploys the app again so it runs with its current ENV.
pub fn redeploy(app: &str, paths: &RikuPaths) -> Result<()> {
    super::do_deploy(app, paths, &HashMap::new(), None)
}

#[cfg(test)]
#[path = "env_setup_tests.rs"]
mod tests;
