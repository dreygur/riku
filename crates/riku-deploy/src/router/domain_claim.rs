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

use crate::router::routing_state::{RoutingState, STATE_DIR, STATE_FILE};

/// nginx's catch all name, not a domain any app owns.
const CATCH_ALL_NAME: &str = "_";

/// The first of `domains` that another app in `state` serves, with that app.
pub(crate) fn claimed<'a>(
    app: &str,
    domains: &'a [String],
    state: &'a RoutingState,
) -> Option<(&'a str, &'a str)> {
    domains
        .iter()
        .filter(|domain| domain.as_str() != CATCH_ALL_NAME)
        .find_map(|domain| owner_of(app, domain, state).map(|owner| (domain.as_str(), owner)))
}

/// Refuses the first of `domains` that another app in `state` serves,
/// naming that app and its entry in the routing state, since the app may
/// be gone while its entry stays.
pub(crate) fn refuse_claimed(app: &str, domains: &[String], state: &RoutingState) -> Result<()> {
    match claimed(app, domains, state) {
        Some((domain, owner)) => Err(anyhow!(
            "domain {domain} is already served by app '{owner}'; remove it from that app's RIKU_DOMAINS, or, if '{owner}' no longer exists, delete its [apps.\"{owner}\"] entry in {STATE_DIR}/{STATE_FILE} under the riku root"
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
