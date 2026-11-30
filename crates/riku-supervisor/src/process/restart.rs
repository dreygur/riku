//! Restarting crashed or unhealthy processes, and dropping the ones that
//! ran out of restarts.

use anyhow::Result;

use super::ProcessManager;

impl ProcessManager {
    /// Third pass: restart processes that need it; entries prefixed
    /// "__remove__" are permanently failed processes that must be removed
    /// without restarting. Limits concurrent restarts to prevent a
    /// thundering herd. A failed restart is logged and the rest still run.
    pub(super) fn restart_or_remove_processes(&mut self, to_restart: Vec<String>) {
        const MAX_RESTARTS_PER_CYCLE: usize = 5;
        let mut restarts_this_cycle = 0;

        for process_id in to_restart {
            if let Some(id) = process_id.strip_prefix("__remove__") {
                // Fire app.failed before removing: this is the one case
                // restart_process() never reaches, and it's the case an
                // admin most needs to hear about (riku has given up, not
                // just self-healed).
                if let Some(p) = self.processes.get(id) {
                    self.events.app_failed(
                        p.config.worker.app.clone(),
                        id.to_string(),
                        p.last_exit_code,
                        p.restart_count,
                        p.config.options.max_restarts,
                    );
                }
                // Remove the dead entry so Drop reaps the zombie child.
                self.processes.remove(id);
                tracing::error!(
                    "Process {} permanently failed; removed from supervision",
                    id
                );
            } else {
                // Stagger restarts to prevent system overload
                if restarts_this_cycle < MAX_RESTARTS_PER_CYCLE {
                    if let Err(e) = self.restart_process(&process_id) {
                        tracing::error!(
                            "Restart of {} failed, retrying on a later cycle: {:#}",
                            process_id,
                            e
                        );
                    }
                    restarts_this_cycle += 1;
                } else {
                    tracing::debug!(
                        "Deferring restart of {} to next cycle (throttling)",
                        process_id
                    );
                }
            }
        }
    }

    /// Restart a specific process.
    ///
    /// The old process is stopped before the new one spawns, since both
    /// would share one cgroup. When the spawn fails, the stopped entry goes
    /// back in with the attempt counted, so the next maintenance cycle sees
    /// it as crashed and retries it under the usual backoff and
    /// `max_restarts` limit.
    pub(super) fn restart_process(&mut self, process_id: &str) -> Result<()> {
        tracing::info!("Restarting process: {}", process_id);

        let Some(mut old) = self.processes.remove(process_id) else {
            return Ok(());
        };
        let config = old.config.clone();
        let new_restart_count = old.restart_count + 1;
        self.stats.mark_restarting(process_id);

        if !old.stopped {
            if let Err(e) = old.stop(process_id) {
                tracing::warn!("cleanup of {process_id} failed: {e:#}");
            }
        }

        if let Err(e) = self.spawn_process(&config) {
            old.restart_count = new_restart_count;
            old.last_restart = std::time::Instant::now();
            self.processes.insert(process_id.to_string(), old);
            return Err(e);
        }

        if let Some(new_process) = self.processes.get_mut(process_id) {
            new_process.restart_count = new_restart_count;
            new_process.last_restart = std::time::Instant::now();
        }

        self.events.app_restarted(
            config.worker.app,
            process_id.to_string(),
            old.last_exit_code,
            new_restart_count,
        );

        Ok(())
    }
}

#[cfg(test)]
#[path = "restart_tests.rs"]
mod tests;
