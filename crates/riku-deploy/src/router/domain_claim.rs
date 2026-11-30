//! Keeps one domain to one app.
//!
//! nginx only warns about two sites with the same `server_name` and serves
//! the first it loaded, and acme.sh and `riku destroy` act on the
//! certificate by domain, so an app that names another app's domain would
//! take its traffic and could touch its certificate.
//!
//! Security: the other apps' domains come only from riku's routing state,
//! which only riku writes, never from another app's ENV. Names are compared
//! without case, and a wildcard only matches the same wildcard.

use anyhow::{anyhow, Result};

use crate::router::routing_state::RoutingState;

/// nginx's catch all name, not a domain any app owns.
const CATCH_ALL_NAME: &str = "_";

/// Refuses the first of `domains` that another app in `state` serves,
/// naming that app.
pub(crate) fn refuse_claimed(app: &str, domains: &[String], state: &RoutingState) -> Result<()> {
    let claimed = domains
        .iter()
        .filter(|domain| domain.as_str() != CATCH_ALL_NAME)
        .find_map(|domain| owner_of(app, domain, state).map(|owner| (domain, owner)));
    match claimed {
        Some((domain, owner)) => Err(anyhow!(
            "domain {domain} is already served by app '{owner}'; remove it there first"
        )),
        None => Ok(()),
    }
}

fn owner_of<'a>(app: &str, domain: &str, state: &'a RoutingState) -> Option<&'a str> {
    state
        .entries()
        .filter(|(other, _)| *other != app)
        .find(|(_, entry)| {
            entry
                .domains
                .iter()
                .any(|served| served.eq_ignore_ascii_case(domain))
        })
        .map(|(other, _)| other)
}

#[cfg(test)]
#[path = "domain_claim_tests.rs"]
mod tests;
