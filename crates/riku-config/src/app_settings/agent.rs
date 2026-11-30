//! `[agent]`: what an AI agent below production scope may change.
//!
//! `staging_keys` names the ENV keys a staging agent may set or unset; every
//! other key needs production scope. Security model: the section is read only
//! from the repo file. A staging agent writes ENV and never riku.toml, so it
//! cannot widen its own list. Each listed key must be one `config:set` can
//! write (trimmed, no `=` or control character, not a riku setting), so the
//! list never names a key that could not match. Errors never echo a listed
//! key.

use super::keys;
use super::Problem;

const SECTION: &str = "agent";
const STAGING_KEYS: &str = "staging_keys";

fn is_writable_env_key(key: &str) -> bool {
    !key.is_empty() && key.trim() == key && !key.contains('=') && !key.chars().any(char::is_control)
}

fn staging_key(value: &toml::Value) -> Result<String, Problem> {
    let path = format!("{SECTION}.{STAGING_KEYS}");
    let key = match value.as_str() {
        Some(key) if is_writable_env_key(key) => key,
        _ => {
            let message = format!("{path} entries must be ENV key names");
            return Err(Problem::at(SECTION, STAGING_KEYS, message));
        }
    };
    if keys::path_for_env(key).is_some() {
        let message = format!("{path} may not list a riku setting");
        return Err(Problem::at(SECTION, STAGING_KEYS, message));
    }
    Ok(key.to_string())
}

/// The keys `[agent]` lists in `table`, or why the section is refused.
pub fn staging_keys(table: &toml::Table) -> Result<Vec<String>, Problem> {
    let mut listed = Vec::new();
    for (name, value) in table {
        if name != STAGING_KEYS {
            let message = format!("unknown key {SECTION}.{name}");
            return Err(Problem::at(SECTION, name, message));
        }
        let entries = match value.as_array() {
            Some(entries) => entries,
            None => {
                let message = format!("{SECTION}.{STAGING_KEYS} must be a list of strings");
                return Err(Problem::at(SECTION, name, message));
            }
        };
        for entry in entries {
            match staging_key(entry) {
                Ok(key) => listed.push(key),
                Err(problem) => return Err(problem),
            }
        }
    }
    Ok(listed)
}
