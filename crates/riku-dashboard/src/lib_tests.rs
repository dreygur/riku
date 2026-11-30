use super::*;

#[tokio::test]
async fn reports_real_port_when_binding_zero() {
    let addr: SocketAddr = "127.0.0.1:0".parse().unwrap();
    let (listener, line) = bind_reporting(addr).await.unwrap();
    let port: u16 = line
        .strip_prefix("riku-dashboard-bound ")
        .and_then(|rest| rest.parse().ok())
        .unwrap_or_else(|| panic!("unexpected report line {line:?}"));
    assert_ne!(port, 0);
    assert_eq!(port, listener.local_addr().unwrap().port());
}

#[test]
fn non_loopback_bind_with_an_empty_token_is_refused() {
    let addr: SocketAddr = "0.0.0.0:8088".parse().unwrap();

    let token = resolve_token(Some(" ".to_string()), Some(String::new()));

    assert_eq!(token, None, "a blank token counted as set");
    assert!(
        check_exposure(addr, token.as_deref()).is_err(),
        "non-loopback bind allowed with a blank token"
    );
}

#[test]
fn blank_token_flag_falls_back_to_the_env_token() {
    let token = resolve_token(Some(String::new()), Some("s3cret".to_string()));

    assert_eq!(token.as_deref(), Some("s3cret"));
}
