use std::fs;

use super::*;

fn shop() -> (tempfile::TempDir, RikuPaths) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = RikuPaths::for_tests(tmp.path());
    fs::create_dir_all(paths.app_root.join("shop")).unwrap();
    fs::create_dir_all(paths.env_root.join("shop")).unwrap();
    fs::write(
        paths.env_root.join("shop/ENV"),
        "DATABASE_URL=postgres://u:pw@db/shop\nDEBUG=1\n",
    )
    .unwrap();
    (tmp, paths)
}

#[test]
fn readonly_agent_sees_secret_values_masked() {
    let (_tmp, paths) = shop();

    let shown = cmd_agent_config_show(&paths, &AgentScope::Readonly, "shop");
    let got = cmd_agent_config_get(&paths, &AgentScope::Readonly, "shop", "DATABASE_URL");

    let config = &shown.data.expect("show returned no data")["config"];
    assert_eq!(config["DATABASE_URL"], "***", "show leaked the secret");
    assert_eq!(config["DEBUG"], "1", "plain value was masked");
    let value = &got.data.expect("get returned no data")["value"];
    assert_eq!(value, "***", "get leaked the secret");
}

#[test]
fn readonly_mask_covers_values_that_expand_a_secret() {
    let (_tmp, paths) = shop();
    fs::write(
        paths.env_root.join("shop/ENV"),
        "DATABASE_URL=postgres://u:pw@db/shop\nCOPY=$DATABASE_URL\n",
    )
    .unwrap();

    let got = cmd_agent_config_get(&paths, &AgentScope::Readonly, "shop", "COPY");

    let value = &got.data.expect("get returned no data")["value"];
    assert_eq!(value, "***", "secret leaked through a variable reference");
}

#[test]
fn readonly_mask_covers_a_reference_to_a_secret_redefined_later() {
    let (_tmp, paths) = shop();
    fs::write(
        paths.env_root.join("shop/ENV"),
        "API_KEY=old\nCOPY=$API_KEY\nAPI_KEY=new\n",
    )
    .unwrap();

    let got = cmd_agent_config_get(&paths, &AgentScope::Readonly, "shop", "COPY");

    let value = &got.data.expect("get returned no data")["value"];
    assert_eq!(value, "***", "the earlier secret value leaked");
}

#[test]
fn readonly_mask_covers_an_exported_reference() {
    let (_tmp, paths) = shop();
    fs::write(
        paths.env_root.join("shop/ENV"),
        "API_KEY=old\nexport COPY=$API_KEY\nAPI_KEY=new\n",
    )
    .unwrap();

    let got = cmd_agent_config_get(&paths, &AgentScope::Readonly, "shop", "COPY");

    let value = &got.data.expect("get returned no data")["value"];
    assert_eq!(value, "***", "the exported reference leaked the secret");
}

#[test]
fn staging_agent_sees_secret_values() {
    let (_tmp, paths) = shop();

    let got = cmd_agent_config_get(&paths, &AgentScope::Staging, "shop", "DATABASE_URL");

    let value = &got.data.expect("get returned no data")["value"];
    assert_eq!(value, "postgres://u:pw@db/shop");
}
