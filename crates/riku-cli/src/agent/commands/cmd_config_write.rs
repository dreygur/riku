//! `agent config:set` and `config:unset`.
//!
//! Security model: the scope check (staging and up) happens in `execute.rs`.
//! A change that touches a secret-looking key needs a confirm token, bound to
//! the exact request (`confirm::bound_action`). Which keys a request changes
//! is read from the parsed result the config service will write, not from
//! the agent's words. Validation (riku settings, malformed pairs, newlines)
//! is the same service `riku config set` uses, and runs before a token is
//! issued or anything is written.
//!
//! Below production scope, every changed key must be listed under
//! `[agent] staging_keys` in the app's repo `riku.toml`; with no list nothing
//! may change. A free choice of key would let a staging agent run code in the
//! workers (`NODE_OPTIONS`, `LD_PRELOAD`, ...), which only production may do.

use std::collections::HashMap;
use std::path::Path;

use serde_json::json;

use crate::agent::confirm;
use crate::agent::secret_keys::is_secret;
use crate::agent::types::{AgentResponse, AgentScope};
use crate::apps::{config_after_set, config_after_unset};
use crate::config::app_settings::{AppSettings, Source};
use crate::config::RikuPaths;
use crate::deploy::env_setup::{redeploy, write_env};
use crate::util::{existing_app, parse_settings};

/// What the agent asked for, which decides the confirmation action name.
#[derive(Clone, Copy)]
enum ConfigChange {
    Set,
    Unset,
}

impl ConfigChange {
    fn action(self) -> &'static str {
        match self {
            ConfigChange::Set => "config:set",
            ConfigChange::Unset => "config:unset",
        }
    }
}

/// Keys whose value differs between `before` and `after`, added and removed
/// ones included. The secret check runs on these, not on the agent's words,
/// so it sees exactly what the config service parsed and will write.
fn changed_keys(before: &HashMap<String, String>, after: &HashMap<String, String>) -> Vec<String> {
    let mut keys: Vec<String> = after
        .iter()
        .filter(|(key, value)| before.get(*key) != Some(*value))
        .map(|(key, _)| key.clone())
        .chain(
            before
                .keys()
                .filter(|key| !after.contains_key(*key))
                .cloned(),
        )
        .collect();
    keys.sort();
    keys
}

/// The refusal when `keys` holds one the app's repo `riku.toml` does not
/// list under `[agent] staging_keys`, or `None` when every key is listed.
/// No file or no list refuses every key.
fn refuse_unlisted_keys(paths: &RikuPaths, app: &str, keys: &[String]) -> Option<AgentResponse> {
    let settings = match AppSettings::load(&paths.app_settings_repo(app), Source::Repo) {
        Ok(settings) => settings.unwrap_or_default(),
        Err(e) => return Some(AgentResponse::error("CONFIG_FAILED", &e.to_string())),
    };
    let listed = settings.agent_staging_keys();
    let unlisted: Vec<&str> = keys
        .iter()
        .filter(|key| !listed.contains(key))
        .map(String::as_str)
        .collect();
    if unlisted.is_empty() {
        return None;
    }
    let message = format!(
        "{} not in [agent] staging_keys of riku.toml; changing it needs production scope",
        unlisted.join(", ")
    );
    Some(AgentResponse::error("PERMISSION_DENIED", &message))
}

fn apply(
    paths: &RikuPaths,
    app: &str,
    env: &HashMap<String, String>,
    keys: &[String],
) -> AgentResponse {
    if let Err(e) = write_env(app, paths, env) {
        return AgentResponse::error("CONFIG_FAILED", &format!("config not saved: {e}"));
    }
    match redeploy(app, paths) {
        Ok(()) => AgentResponse::success(json!({"app": app, "keys": keys, "redeployed": true})),
        Err(e) => {
            let message = format!("config saved, but the redeploy failed: {e}");
            AgentResponse::error("DEPLOY_FAILED", &message)
        }
    }
}

/// One agent request to change an app's config.
struct Request<'a> {
    scope: &'a AgentScope,
    change: ConfigChange,
    words: &'a [String],
    confirm_token: Option<&'a str>,
}

fn change_config(paths: &RikuPaths, state: &Path, app: &str, request: Request) -> AgentResponse {
    let Request {
        scope,
        change,
        words,
        confirm_token,
    } = request;
    let app = match existing_app(app, &paths.app_root) {
        Ok(app) => app,
        Err(_) => {
            let message = format!("Application '{app}' not found");
            return AgentResponse::error("APP_NOT_FOUND", &message);
        }
    };
    if words.is_empty() {
        return AgentResponse::error("INVALID_PARAMETERS", "Missing keys");
    }
    let mut before = HashMap::new();
    if let Err(e) = parse_settings(&paths.env_root.join(&app).join("ENV"), &mut before) {
        return AgentResponse::error("CONFIG_FAILED", &e.to_string());
    }
    let planned = match change {
        ConfigChange::Set => config_after_set(paths, &app, words),
        ConfigChange::Unset => config_after_unset(paths, &app, words),
    };
    let after = match planned {
        Ok(env) => env,
        Err(e) => return AgentResponse::error("INVALID_PARAMETERS", &e.to_string()),
    };
    let keys = changed_keys(&before, &after);
    if *scope != AgentScope::Production {
        if let Some(refusal) = refuse_unlisted_keys(paths, &app, &keys) {
            return refusal;
        }
    }
    if !keys.iter().any(|key| is_secret(key)) {
        return apply(paths, &app, &after, &keys);
    }
    let bound = confirm::bound_action(change.action(), words);
    if let Some(stop) = confirm::gate(state, change.action(), &bound, &app, confirm_token) {
        return stop;
    }
    apply(paths, &app, &after, &keys)
}

/// Sets `KEY=VALUE` pairs and redeploys.
pub fn cmd_agent_config_set(
    paths: &RikuPaths,
    scope: &AgentScope,
    state: &Path,
    app: &str,
    settings: &[String],
    confirm_token: Option<&str>,
) -> AgentResponse {
    let request = Request {
        scope,
        change: ConfigChange::Set,
        words: settings,
        confirm_token,
    };
    change_config(paths, state, app, request)
}

/// Removes keys and redeploys.
pub fn cmd_agent_config_unset(
    paths: &RikuPaths,
    scope: &AgentScope,
    state: &Path,
    app: &str,
    keys: &[String],
    confirm_token: Option<&str>,
) -> AgentResponse {
    let request = Request {
        scope,
        change: ConfigChange::Unset,
        words: keys,
        confirm_token,
    };
    change_config(paths, state, app, request)
}

#[cfg(test)]
#[path = "cmd_config_write_tests.rs"]
mod tests;
