//! The part of dispatch `riku` and `rk` share once argv is parsed and the
//! target is known: the app hint, client plugins, the remote dashboard and
//! forwarding. What runs locally is left to each binary.

use crate::cli::{Cli, Commands};
use anyhow::Result;
use clap::ArgMatches;
use riku_args::app_hint::apply_app_hint;

use crate::client_plugins::try_execute_client_plugin;
use crate::plugin_author::Program;
use crate::routing::{build_plugin_args, get_plugin_command};

use super::dashboard::{check_remote_flags, run_remote};
use super::route::forward;
use super::target::{Source, Target};
use super::Server;

/// What is left to do after the shared flow.
pub enum Outcome {
    /// Handled here, nothing left to run.
    Done,
    /// Runs on this machine; the caller decides how.
    Local(Commands),
}

/// Whether a client plugin may stand in for a command on `target`.
///
/// `riku` with a local target runs server code on this machine: as the ssh
/// forced command, or in a shell on the server. There `~/.riku` is the server
/// root, which any app running as the deploy user can write, so a plugin
/// found there could capture the command's arguments, secrets included.
/// `rk` never runs on a server, so its local commands still use plugins.
fn client_plugin_allowed(program: Program, target: &Target) -> bool {
    match target {
        Target::Remote { .. } => true,
        Target::Local => program == Program::Rk,
    }
}

fn run_client_plugin(command: &Commands, target: &Target, program: Program) -> Result<bool> {
    if !client_plugin_allowed(program, target) {
        return Ok(false);
    }
    let name = match get_plugin_command(command) {
        Some(name) => name,
        None => return Ok(false),
    };
    let address = match target {
        Target::Remote { server, .. } => Some(&server.address),
        Target::Local => None,
    };
    try_execute_client_plugin(&name, &build_plugin_args(command, address))
}

#[allow(clippy::question_mark)]
fn on_server(
    argv: &[String],
    matches: &ArgMatches,
    command: &Commands,
    server: &Server,
    source: Source,
    sent_hint: Option<&str>,
    program: &str,
) -> Result<Outcome> {
    if let Commands::Dashboard { .. } = command {
        if let Err(e) = check_remote_flags(matches) {
            return Err(e);
        }
        return run_remote(server, program).map(|()| Outcome::Done);
    }
    match forward(argv, server, source, sent_hint, program) {
        Ok(code) => std::process::exit(code),
        Err(e) => Err(e),
    }
}

/// Fills in the app hint, then runs a matching client plugin, opens the
/// remote dashboard, or forwards to the target server. A forwarded command
/// exits the process with the remote exit code.
///
/// `argv` is the full process argv, program name included. `program` is the
/// binary running, named in messages that show a command to run. It also
/// decides whether a local command may run a client plugin, see
/// [`client_plugin_allowed`].
pub fn run_or_forward(
    argv: &[String],
    matches: &ArgMatches,
    args: Cli,
    target: &Target,
    program: Program,
) -> Result<Outcome> {
    let Cli {
        mut command,
        app_hint,
        ..
    } = args;
    let hint = match target {
        Target::Remote {
            app_hint: remote_hint,
            ..
        } => remote_hint.as_deref(),
        Target::Local => app_hint.as_deref(),
    };
    let hint_used = apply_app_hint(&mut command, hint);

    match run_client_plugin(&command, target, program) {
        Ok(true) => return Ok(Outcome::Done),
        Ok(false) => {}
        Err(e) => return Err(e),
    }
    match target {
        Target::Remote { server, source, .. } => {
            let sent_hint = if hint_used { hint } else { None };
            on_server(
                argv,
                matches,
                &command,
                server,
                *source,
                sent_hint,
                program.name(),
            )
        }
        Target::Local => Ok(Outcome::Local(command)),
    }
}
