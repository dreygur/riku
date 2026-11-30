//! Configuration watcher: loads, reloads, and unloads TOML worker configs for the supervisor.

use anyhow::Result;
use notify::Event;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::PoisonError;

use super::config_file::{loadable_config, named_worker};
use crate::daemon::Supervisor;
use crate::CONFIG_RELOAD_LOCK;

impl Supervisor {
    /// Reload all configurations: stop removed configs, start new or
    /// modified ones. A config that fails is logged and the rest still run;
    /// only failing to read the config directory is an error.
    pub(super) fn reload_all_configs(&mut self) -> Result<()> {
        // Acquire lock to prevent race with file watcher events. A prior
        // panic while holding this lock must not permanently break every
        // future reload, so recover the poisoned guard instead of unwrapping.
        let _lock = CONFIG_RELOAD_LOCK
            .lock()
            .unwrap_or_else(PoisonError::into_inner);

        // Scan directory for current config files
        let mut current_configs: HashMap<String, std::path::PathBuf> = HashMap::new();

        if self.config_dir.exists() {
            let entries = match fs::read_dir(&self.config_dir) {
                Ok(entries) => entries,
                Err(e) => return Err(self.unreadable_config_dir(e)),
            };
            for entry in entries {
                let path = match entry {
                    Ok(entry) => entry.path(),
                    Err(e) => return Err(self.unreadable_config_dir(e)),
                };

                if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                    if let Some(filename) = path.file_name().and_then(|s| s.to_str()) {
                        current_configs.insert(filename.to_string(), path);
                    }
                }
            }
        }

        // Stop processes for configs that no longer exist
        let configs_to_remove: Vec<String> = self
            .watched_configs
            .keys()
            .filter(|k| !current_configs.contains_key(*k))
            .cloned()
            .collect();

        for filename in &configs_to_remove {
            tracing::info!("Config file removed: {}", filename);
            if let Err(e) = self.unload_config(filename) {
                tracing::error!("Error unloading config {}: {:#}", filename, e);
                continue;
            }
            self.watched_configs.remove(filename);
        }

        // Load new or modified configs
        for (filename, path) in current_configs {
            if let Some(_old_modified) = self.watched_configs.get(&filename) {
                // Config already loaded, check if modified
                if let Ok(new_metadata) = fs::metadata(&path) {
                    if let Ok(new_modified) = new_metadata.modified() {
                        // Compare with stored modification time
                        if new_modified > *_old_modified {
                            tracing::info!("Config file modified: {}", filename);
                            if let Err(e) = self.handle_modified_config(&path, &filename) {
                                tracing::error!("Error reloading config {}: {}", filename, e);
                            }
                            self.watched_configs.insert(filename, new_modified);
                        }
                    }
                }
            } else {
                // New config
                tracing::info!("New config file detected: {}", filename);
                if let Err(e) = self.load_config_file(&path, &filename) {
                    tracing::error!("Error loading config {}: {}", filename, e);
                }
                if let Ok(metadata) = fs::metadata(&path) {
                    if let Ok(modified) = metadata.modified() {
                        self.watched_configs.insert(filename, modified);
                    }
                }
            }
        }

        let new_count = self.process_manager.get_process_count();
        tracing::info!("Reload complete. Managing {} processes", new_count);
        Ok(())
    }

    /// Load all existing configurations from the config directory.
    ///
    /// A file that fails to load is logged and skipped, so one broken
    /// config cannot keep every other app down. It is still tracked, so
    /// fixing the file brings it up through the watcher.
    pub(super) fn load_initial_configs(&mut self) -> Result<()> {
        if !self.config_dir.exists() {
            return Ok(());
        }

        let entries = match fs::read_dir(&self.config_dir) {
            Ok(entries) => entries,
            Err(e) => return Err(self.unreadable_config_dir(e)),
        };
        for entry in entries {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(e) => return Err(self.unreadable_config_dir(e)),
            };

            if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                if let Some(filename) = path.file_name().and_then(|s| s.to_str()) {
                    if let Err(e) = self.load_config_file(&path, filename) {
                        tracing::error!("Error loading config {}: {:#}", filename, e);
                    }
                    self.track_modified_time(&path, filename);
                }
            }
        }

        Ok(())
    }

    fn unreadable_config_dir(&self, e: std::io::Error) -> anyhow::Error {
        anyhow::anyhow!("cannot read {}: {e}", self.config_dir.display())
    }

    fn track_modified_time(&mut self, path: &Path, filename: &str) {
        if let Ok(modified) = fs::metadata(path).and_then(|metadata| metadata.modified()) {
            self.watched_configs.insert(filename.to_string(), modified);
        }
    }

    fn reset_process_restarts(&mut self, filename: &str) {
        if let Some(name) = named_worker(filename) {
            self.process_manager
                .stats_mut()
                .reset_restarts(&name.to_string());
        }
    }

    /// Handle file system events (create, modify, remove config files).
    ///
    /// A config file that fails to load, reload or unload is logged and
    /// the remaining paths are still handled: one broken file must not
    /// stop the supervisor.
    pub(super) fn handle_file_event(&mut self, event: Event) {
        // Acquire lock to prevent race with manual reload (SIGHUP). See
        // `reload_all_configs` for why a poisoned lock is recovered here.
        let _lock = CONFIG_RELOAD_LOCK
            .lock()
            .unwrap_or_else(PoisonError::into_inner);

        for path in &event.paths {
            if let Some(filename) = path.file_name().and_then(|s| s.to_str()) {
                if path.extension().and_then(|s| s.to_str()) == Some("toml") {
                    if let Err(e) = self.apply_config_event(&event.kind, path, filename) {
                        tracing::error!("Error handling config {}: {:#}", filename, e);
                    }
                }
            }
        }
    }

    // Explicit match over `?` per project convention (.claude/CLAUDE.md rule 16).
    #[allow(clippy::question_mark)]
    fn apply_config_event(
        &mut self,
        kind: &notify::EventKind,
        path: &Path,
        filename: &str,
    ) -> Result<()> {
        match kind {
            notify::EventKind::Create(_) => {
                tracing::info!("New config file detected: {}", filename);
                self.reset_process_restarts(filename);
                if let Err(e) = self.load_config_file(path, filename) {
                    return Err(e);
                }
                self.track_modified_time(path, filename);
            }
            notify::EventKind::Modify(_) => {
                if let Ok(metadata) = fs::metadata(path) {
                    if let Ok(new_modified) = metadata.modified() {
                        if let Some(old_modified) = self.watched_configs.get(filename) {
                            if new_modified > *old_modified {
                                tracing::info!("Config file modified: {}", filename);
                                self.reset_process_restarts(filename);
                                if let Err(e) = self.handle_modified_config(path, filename) {
                                    return Err(e);
                                }
                                self.watched_configs
                                    .insert(filename.to_string(), new_modified);
                            }
                        } else {
                            // File not yet tracked (e.g. atomic-write editors send
                            // Modify before Create). Treat as a new config.
                            tracing::info!("New config file detected via Modify: {}", filename);
                            self.reset_process_restarts(filename);
                            if let Err(e) = self.load_config_file(path, filename) {
                                return Err(e);
                            }
                            self.watched_configs
                                .insert(filename.to_string(), new_modified);
                        }
                    }
                }
            }
            notify::EventKind::Remove(_) => {
                tracing::info!("Config file removed: {}", filename);
                if let Err(e) = self.unload_config(filename) {
                    return Err(e);
                }
                self.watched_configs.remove(filename);
            }
            _ => {}
        }
        Ok(())
    }

    /// Handle a modified worker config.
    ///
    /// If the process is already running and the new config has a health
    /// check configured, deploy it as a probed canary generation instead of
    /// tearing the running process down: `deploy_generation` spawns the new
    /// version alongside the old one and only swaps it in once it passes
    /// its probe window, with the rollback circuit breaker handling
    /// failures. Otherwise (no health check, or not currently running)
    /// fall back to the original unload-then-respawn behavior.
    #[allow(clippy::question_mark)]
    pub(super) fn handle_modified_config(&mut self, path: &Path, filename: &str) -> Result<()> {
        let worker_config = match loadable_config(path, filename) {
            Ok(Some(config)) => config,
            Ok(None) => return Ok(()),
            Err(e) => return Err(e),
        };

        if worker_config.worker.kind.starts_with("cron") {
            return self.load_config_file(path, filename);
        }

        let process_id = worker_config.worker.name().to_string();

        if worker_config.options.health_check.is_some()
            && self.process_manager.is_managed(&process_id)
        {
            return self
                .process_manager
                .deploy_generation(&process_id, worker_config);
        }

        if let Err(e) = self.unload_config(filename) {
            return Err(e);
        }
        self.load_config_file(path, filename)
    }

    /// Schedule `app`'s cron entries (riku.toml `[cron]` or Procfile). Paths come from the environment, as the image watch does,
    /// because the supervisor only knows its worker config directory.
    #[allow(clippy::question_mark)]
    fn load_app_cron_jobs(&mut self, app: &str) -> Result<()> {
        let paths = match riku_config::RikuPaths::from_env() {
            Ok(paths) => paths,
            Err(e) => return Err(e),
        };
        let entries = match riku_config::app_config::load_cron_entries(&paths, app) {
            Ok(entries) => entries,
            Err(e) => return Err(e),
        };
        self.load_cron_jobs(app, &entries)
    }

    /// Load and start a configuration from a TOML file. A file not named
    /// after its worker is logged and skipped.
    pub(super) fn load_config_file(&mut self, path: &Path, filename: &str) -> Result<()> {
        let worker_config = match loadable_config(path, filename) {
            Ok(Some(config)) => config,
            Ok(None) => return Ok(()),
            Err(e) => return Err(e),
        };

        // A cron worker schedules the app's cron entries instead of spawning
        // a persistent process (cron entries are driven by the scheduler).
        if worker_config.worker.kind.starts_with("cron") {
            let app = worker_config.worker.app.clone();
            if let Err(e) = self.load_app_cron_jobs(&app) {
                tracing::error!("Error loading cron jobs for {}: {:#}", app, e);
            }
            return Ok(());
        }

        self.process_manager.spawn_process(&worker_config)
    }

    /// Stop and remove a configuration.
    ///
    /// Stops exactly the one process this config file described, not every
    /// process belonging to the app. A single worker config can be removed
    /// on its own (scaling one ordinal down, or a per-instance delete from
    /// the dashboard); stopping the siblings too would turn "scale web from
    /// 5 to 3" into a brief full outage until they were respawned.
    /// `riku stop` and `riku destroy` remove all of an app's config files,
    /// so this runs once per file and every process stops.
    // Explicit match over `?` per project convention (.claude/CLAUDE.md rule 16).
    #[allow(clippy::question_mark)]
    pub(super) fn unload_config(&mut self, filename: &str) -> Result<()> {
        // `load_config_file` only runs a file named after its worker, so a
        // name that does not parse never started anything.
        let Some(name) = named_worker(filename) else {
            tracing::debug!("{filename} ran no worker, nothing to stop");
            return Ok(());
        };
        let app_name = name.app.as_str();

        if name.kind.starts_with("cron") {
            // Cron jobs live in the in-memory scheduler, not the process
            // manager. There's no scaling concept for cron workers (always
            // ordinal 1), so removing a cron config always means "this
            // app's cron entries changed or it's stopping": purging all of
            // the app's jobs here is correct, not over-eager like the
            // process case would be.
            self.cron_scheduler.remove_app_jobs(app_name);
        } else {
            // The canary goes first, so the canonical marker deploy waits on
            // is the last one to disappear.
            let process_id = name.to_string();
            if let Err(e) = self.process_manager.stop_canaries(&process_id) {
                return Err(e);
            }
            if let Err(e) = self.process_manager.stop_process_by_id(&process_id) {
                return Err(e);
            }
        }

        // `riku stop` removes worker configs but leaves the app's source
        // directory in place (so a later deploy/restart can recreate
        // them): its stats should persist as `[STOPPED]` until then.
        // `riku destroy` removes the app directory too. Only in the
        // latter case should the stats entries be purged; otherwise every
        // destroyed app leaves a permanent ghost row in `/metrics` that
        // nothing ever clears.
        let paths = match riku_config::RikuPaths::from_env() {
            Ok(paths) => paths,
            Err(e) => return Err(e),
        };
        if !paths.app_root.join(app_name).exists() {
            self.process_manager.stats_mut().remove_app(app_name);
            self.cron_scheduler.remove_app_jobs(app_name);
        }
        Ok(())
    }
}
