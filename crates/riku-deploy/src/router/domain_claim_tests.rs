use std::collections::{BTreeSet, HashMap};

use crate::config::settings::RoutingSettings;
use crate::router::app_routing::resolve;
use crate::router::routing_state::RoutingState;

fn deploy(state: &mut RoutingState, app: &str, domains: &str) -> anyhow::Result<()> {
    let env = HashMap::from([("RIKU_DOMAINS".to_string(), domains.to_string())]);
    let settings = RoutingSettings::default();
    resolve(app, &env, &settings, state, &BTreeSet::new(), false).map(|_| ())
}

#[test]
fn refuses_a_domain_another_app_serves() {
    let mut state = RoutingState::default();
    deploy(&mut state, "a", "Shop.Example.com, *.apps.example.com").unwrap();

    for claimed in ["shop.example.COM", "*.APPS.example.com"] {
        let err = deploy(&mut state, "b", claimed).unwrap_err().to_string();
        assert!(err.contains("'a'"), "{claimed}: {err}");
    }
    assert!(
        state.entry("b").is_none(),
        "a refused claim must record nothing for b"
    );
}

#[test]
fn redeploying_an_app_keeps_its_own_domain() {
    let mut state = RoutingState::default();
    deploy(&mut state, "a", "shop.example.com").unwrap();
    deploy(&mut state, "b", "blog.example.com").unwrap();

    deploy(&mut state, "a", "shop.example.com").unwrap();
}
