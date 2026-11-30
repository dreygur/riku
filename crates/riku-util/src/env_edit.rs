//! Changing a few keys of an ENV file in place.
//!
//! The ENV file is the app owner's: it holds comments, an order they chose
//! and `$VAR` references that are expanded each time it is read. riku sets
//! its own keys there, so it edits the raw lines of those keys and leaves
//! every other line byte for byte, instead of writing back a parsed map.

// Project rule 16 forbids `?`, and this lint asks for exactly that rewrite.
#![allow(clippy::question_mark)]

use anyhow::{anyhow, Result};
use std::fs;
use std::path::Path;

use super::env::SettingLine;

/// How one key of an ENV file changes.
#[derive(Clone, Copy)]
pub enum KeyEdit<'a> {
    /// Every line of the key becomes `key=value`; a missing key is appended.
    Set(&'a str, &'a str),
    /// Every line of the key is removed.
    Remove(&'a str),
}

impl KeyEdit<'_> {
    fn key(&self) -> &str {
        match self {
            KeyEdit::Set(key, _) | KeyEdit::Remove(key) => key,
        }
    }
}

fn line_key(line: &str) -> Option<&str> {
    match SettingLine::read(line.trim_end_matches(['\n', '\r'])) {
        SettingLine::Assign { key, .. } => Some(key),
        SettingLine::Skip | SettingLine::Malformed => None,
    }
}

fn line_ending(line: &str) -> &str {
    let content = line.trim_end_matches(['\n', '\r']);
    &line[content.len()..]
}

/// `text` with `edits` applied, as [`edit_settings`] would write it.
pub fn edited(text: &str, edits: &[KeyEdit]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut seen: Vec<&str> = Vec::new();
    for line in text.split_inclusive('\n') {
        let edit = line_key(line).and_then(|key| edits.iter().find(|edit| edit.key() == key));
        match edit {
            None => out.push_str(line),
            Some(KeyEdit::Remove(_)) => {}
            Some(KeyEdit::Set(key, value)) => {
                seen.push(key);
                out.push_str(&format!("{key}={value}{}", line_ending(line)));
            }
        }
    }
    for edit in edits {
        let KeyEdit::Set(key, value) = edit else {
            continue;
        };
        if seen.contains(key) {
            continue;
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!("{key}={value}\n"));
    }
    out
}

/// The raw text of the ENV file at `filename`; a missing file is empty.
pub fn read_settings_text(filename: &Path) -> Result<String> {
    match fs::read_to_string(filename) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(anyhow!("failed to read {}: {e}", filename.display())),
    }
}

/// Apply `edits` to the ENV file at `filename`, written `0600` through
/// [`super::fs::write_private`] only when its text changes. A missing file
/// reads as empty. Returns whether the file was written.
pub fn edit_settings(filename: &Path, edits: &[KeyEdit]) -> Result<bool> {
    let text = match read_settings_text(filename) {
        Ok(text) => text,
        Err(e) => return Err(e),
    };
    let changed = edited(&text, edits);
    if changed == text {
        return Ok(false);
    }
    match super::fs::write_private(filename, changed.as_bytes()) {
        Ok(()) => Ok(true),
        Err(e) => Err(anyhow!("failed to write {}: {e}", filename.display())),
    }
}

#[cfg(test)]
#[path = "env_edit_tests.rs"]
mod tests;
