//! A planned change to an app's ENV file, shared by `riku config set/unset`
//! and the agent's `config:set/unset`.
//!
//! The change names only the keys it sets or removes, and writing it edits
//! only their lines, so the owner's comments, order, quoting and `$VAR`
//! references stay as written.

// Project rule 16 forbids `?`, and this lint asks for exactly that rewrite.
#![allow(clippy::question_mark)]

use anyhow::Result;
use std::collections::HashMap;

use crate::config::RikuPaths;
use crate::util::env::parse_settings_text;
use crate::util::env_edit::{edited, read_settings_text, KeyEdit};

/// The keys a config change sets and removes, and the ENV it leaves.
pub struct EnvChange {
    sets: Vec<(String, String)>,
    removes: Vec<String>,
    /// The ENV as `parse_settings` reads it once the change is written.
    pub env: HashMap<String, String>,
}

impl EnvChange {
    /// Plan `sets` and `removes` against the current ENV file of `app`.
    /// Nothing is written.
    pub(crate) fn plan(
        paths: &RikuPaths,
        app: &str,
        sets: Vec<(String, String)>,
        removes: Vec<String>,
    ) -> Result<EnvChange> {
        let env_file = paths.env_root.join(app).join("ENV");
        let text = match read_settings_text(&env_file) {
            Ok(text) => text,
            Err(e) => return Err(e),
        };
        let mut change = EnvChange {
            sets,
            removes,
            env: HashMap::new(),
        };
        let after = edited(&text, &change.edits());
        change.env = match parse_settings_text(&env_file, &after) {
            Ok(env) => env,
            Err(e) => return Err(e),
        };
        Ok(change)
    }

    fn edits(&self) -> Vec<KeyEdit<'_>> {
        let sets = self
            .sets
            .iter()
            .map(|(key, value)| KeyEdit::Set(key, value));
        let removes = self.removes.iter().map(|key| KeyEdit::Remove(key));
        sets.chain(removes).collect()
    }

    /// Write the change to the ENV file of `app`.
    pub fn apply(&self, paths: &RikuPaths, app: &str) -> Result<()> {
        crate::deploy::env_setup::edit_env(app, paths, &self.edits())
    }
}
