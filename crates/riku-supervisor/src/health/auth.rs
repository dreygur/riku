//! Shared-secret authentication for the mutating control-plane routes.
//!
//! Security model: the read-only `/health` and `/metrics*` routes stay open
//! on `127.0.0.1` with permissive CORS (status data only, low sensitivity).
//! Mutating routes (deploy/restart/stop/destroy/create) are gated by a
//! random token persisted to `control_token_file` with `0600` permissions.
//! The dashboard's server-side proxy reads that file directly and attaches
//! it as `Authorization: Bearer <token>`; the token is never sent to a
//! browser. This stops a malicious page running in a local browser (CORS
//! `Any` + no auth would otherwise let any origin trigger destructive
//! requests via DNS rebinding) from acting on the control plane.

// Project rule 16 forbids `?`, and this lint asks for exactly that rewrite.
#![allow(clippy::question_mark)]

use std::fs;
use std::io;
use std::path::Path;

use anyhow::{anyhow, Result};

use crate::util::fs::write_private;
use crate::util::token::generate_token;

/// Load the control-plane token from disk, generating and persisting a new
/// one on first use. The token file is created with `0600` permissions so
/// only the owning user can read it, with no window where it is wider.
pub fn load_or_create_token(token_file: &Path) -> Result<String> {
    match fs::read_to_string(token_file) {
        Ok(existing) => {
            let trimmed = existing.trim();
            if !trimmed.is_empty() {
                return Ok(trimmed.to_string());
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(anyhow!("reading {}: {e}", token_file.display())),
    }

    let token = generate_token();
    if let Err(e) = write_private(token_file, token.as_bytes()) {
        return Err(e);
    }
    Ok(token)
}

#[cfg(test)]
#[path = "auth_tests.rs"]
mod tests;
