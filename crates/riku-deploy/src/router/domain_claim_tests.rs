use std::collections::{BTreeSet, HashMap};

use crate::config::settings::{FallbackPattern, RoutingSettings};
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
fn a_refused_claim_names_the_routing_state_entry_to_fix_by_hand() {
    let mut state = RoutingState::default();
    deploy(&mut state, "old.site", "shop.example.com").unwrap();

    let err = deploy(&mut state, "b", "shop.example.com")
        .unwrap_err()
        .to_string();

    assert!(
        err.contains("routing/state.toml") && err.contains("[apps.\"old.site\"]"),
        "{err}"
    );
}

#[test]
fn another_apps_claim_on_the_fallback_domain_skips_the_fallback() {
    let settings = RoutingSettings {
        fallback_domain: Some(FallbackPattern::try_from("{app}.apps.example").unwrap()),
        present: true,
        ..RoutingSettings::default()
    };
    let mut state = RoutingState::default();
    deploy(&mut state, "a", "b.apps.example").unwrap();

    let routed = resolve(
        "b",
        &HashMap::new(),
        &settings,
        &mut state,
        &BTreeSet::new(),
        false,
    )
    .unwrap();

    assert!(routed.domains.is_empty(), "domains: {:?}", routed.domains);
    assert!(!routed.fallback);
    let why = routed.fallback_skipped.unwrap_or_default();
    assert!(
        why.contains("b.apps.example") && why.contains("'a'"),
        "{why}"
    );
    assert_eq!(state.entry("a").unwrap().domains, ["b.apps.example"]);
}

#[test]
fn redeploying_an_app_keeps_its_own_domain() {
    let mut state = RoutingState::default();
    deploy(&mut state, "a", "shop.example.com").unwrap();
    deploy(&mut state, "b", "blog.example.com").unwrap();

    deploy(&mut state, "a", "shop.example.com").unwrap();
}
