//! Worker scaling: read/apply scaling deltas, prune symlinks.

use anyhow::{anyhow, Result};
use std::collections::HashMap;
use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::config::RikuPaths;
use crate::util::display;
use crate::util::file_names::worker::WorkerName;

/// The counts in an app's SCALING file, `kind=count` per line. A line that
/// is not `kind=count` is an error naming it: skipping it would rewrite the
/// file without that kind and drop it to one copy.
fn read_counts(scaling_path: &std::path::Path) -> Result<HashMap<String, u32>> {
    let mut counts = HashMap::new();
    if !scaling_path.exists() {
        return Ok(counts);
    }
    let content = match fs::read_to_string(scaling_path) {
        Ok(content) => content,
        Err(e) => return Err(anyhow!("cannot read {}: {e}", scaling_path.display())),
    };
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parsed = line
            .split_once('=')
            .and_then(|(key, val)| val.trim().parse::<u32>().ok().map(|count| (key, count)));
        match parsed {
            Some((key, count)) => counts.insert(key.trim().to_string(), count),
            None => {
                return Err(anyhow!(
                    "{}: '{line}' is not a kind=count line",
                    scaling_path.display()
                ))
            }
        };
    }
    Ok(counts)
}

/// Unlink the enabled configs of copies `from..=to` of `kind`.
fn remove_scaled_down(app: &str, kind: &str, from: u32, to: u32, paths: &RikuPaths) -> Result<()> {
    for ordinal in from..=to {
        let config_filename = WorkerName::new(app, kind, ordinal).file_name();
        let enabled_path = paths.workers_enabled.join(&config_filename);
        if !enabled_path.exists() {
            continue;
        }
        if let Err(e) = fs::remove_file(&enabled_path) {
            return Err(anyhow!("cannot remove {}: {e}", enabled_path.display()));
        }
        display::detail(&format!("Removed {config_filename} (scaled down)"));
    }
    Ok(())
}

fn scaling_path(app: &str, paths: &RikuPaths) -> PathBuf {
    paths.env_root.join(app).join("SCALING")
}

/// An app's SCALING file as a deploy found it, `None` when it had none, so a
/// failed deploy can put it back.
pub(crate) struct ScalingBefore(Option<String>);

impl ScalingBefore {
    pub(crate) fn read(app: &str, paths: &RikuPaths) -> Result<Self> {
        let path = scaling_path(app, paths);
        match fs::read_to_string(&path) {
            Ok(text) => Ok(Self(Some(text))),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self(None)),
            Err(e) => Err(anyhow!("cannot read {}: {e}", path.display())),
        }
    }

    /// Write the SCALING file back as it was, or remove one the deploy made.
    pub(crate) fn restore(self, app: &str, paths: &RikuPaths) -> Result<()> {
        let path = scaling_path(app, paths);
        let restored = match self.0 {
            Some(text) => crate::util::write_private(&path, text.as_bytes()),
            None => match fs::remove_file(&path) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e.into()),
            },
        };
        match restored {
            Ok(()) => Ok(()),
            Err(e) => Err(anyhow!("cannot restore {}: {e:#}", path.display())),
        }
    }
}

/// Apply scaling deltas to the SCALING file and return the old and the new
/// worker counts.
#[allow(clippy::question_mark)]
fn write_scaled_counts(
    app: &str,
    paths: &RikuPaths,
    deltas: &HashMap<String, i64>,
    workers: &HashMap<String, String>,
) -> Result<(HashMap<String, u32>, HashMap<String, u32>)> {
    let scaling_path = scaling_path(app, paths);
    let in_file = match read_counts(&scaling_path) {
        Ok(counts) => counts,
        Err(e) => return Err(e),
    };

    // Default to 1 for any worker types not in SCALING
    let mut worker_counts = in_file.clone();
    for kind in workers.keys() {
        worker_counts.entry(kind.clone()).or_insert(1);
    }

    let mut new_counts: HashMap<String, u32> = worker_counts.clone();
    for (kind, delta) in deltas {
        // A kind not in the SCALING file starts from 0, declared or not:
        // `riku ps --scale web=2` sends 2 for it, which must give 2 copies.
        let current = *in_file.get(kind).unwrap_or(&0);
        let new_count = if *delta < 0 {
            current.saturating_sub((-delta) as u32)
        } else {
            current + (*delta as u32)
        };
        new_counts.insert(kind.clone(), new_count);
        display::detail(&format!("Scaling {kind}: {current} to {new_count}"));
    }

    let mut counts: Vec<_> = new_counts.iter().collect();
    counts.sort();
    let scaling_content: String = counts
        .into_iter()
        .map(|(kind, count)| format!("{kind}={count}\n"))
        .collect();
    if let Err(e) = crate::util::create_private_dir(&paths.env_root.join(app)) {
        return Err(anyhow!("cannot create the env dir of '{app}': {e}"));
    }
    if let Err(e) = crate::util::write_private(&scaling_path, scaling_content.as_bytes()) {
        return Err(anyhow!("cannot write {}: {e:#}", scaling_path.display()));
    }
    Ok((worker_counts, new_counts))
}

/// Record the counts a deploy starts with `deltas` applied. Copies above a
/// lowered count keep running: the deploy drains and stops them itself once
/// the build passed, so a failed deploy leaves them serving.
pub(crate) fn record_scaling_deltas(
    app: &str,
    paths: &RikuPaths,
    deltas: &HashMap<String, i64>,
    workers: &HashMap<String, String>,
) -> Result<()> {
    write_scaled_counts(app, paths, deltas, workers).map(|_| ())
}

/// Apply scaling deltas to the SCALING file and return the new worker counts.
/// Also removes symlinks for workers that have been scaled down.
#[allow(clippy::question_mark)]
pub(crate) fn apply_scaling_deltas(
    app: &str,
    paths: &RikuPaths,
    deltas: &HashMap<String, i64>,
    workers: &HashMap<String, String>,
) -> Result<HashMap<String, u32>> {
    let (worker_counts, new_counts) = match write_scaled_counts(app, paths, deltas, workers) {
        Ok(counts) => counts,
        Err(e) => return Err(e),
    };
    for (kind, new_count) in &new_counts {
        let old_count = *worker_counts.get(kind).unwrap_or(&1);
        if *new_count < old_count {
            if let Err(e) = remove_scaled_down(app, kind, new_count + 1, old_count, paths) {
                return Err(e);
            }
        }
    }

    Ok(new_counts)
}

#[cfg(test)]
#[path = "scaling_tests.rs"]
mod tests;
