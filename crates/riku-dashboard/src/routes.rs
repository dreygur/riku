//! Dashboard HTTP routes: the embedded page and its assets plus a read-only
//! JSON API.

use std::collections::HashMap;

use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{delete, get, post};
use axum::Router;

/// Backup archives routinely exceed axum's default 2 MB body-read limit;
/// raise it for the restore upload only, not the whole router.
const RESTORE_MAX_BYTES: usize = 2 * 1024 * 1024 * 1024;

use super::DashboardState;

pub(crate) fn router(state: DashboardState) -> Router {
    Router::new()
        .route("/", get(super::assets::index))
        .route("/assets/{*path}", get(super::assets::asset))
        .route("/healthz", get(healthz))
        .route("/api/state", get(api_state))
        .route("/api/apps/{app}/releases", get(api_releases))
        .route("/api/apps/{app}/logs", get(super::logs::stream))
        // env editor
        .route(
            "/api/apps/{app}/env",
            get(super::appcfg::get_env).post(super::appcfg::edit_env),
        )
        // app backup + restore + diagnostics
        .route("/api/apps/{app}/backup", post(super::system::backup_app))
        .route(
            "/api/apps/{app}/restore",
            post(super::system::restore_app).route_layer(DefaultBodyLimit::max(RESTORE_MAX_BYTES)),
        )
        .route("/api/doctor", get(super::system::doctor))
        .route("/api/plugins", get(super::installed::list))
        .route("/api/plugins/install", post(super::market::install))
        .route(
            "/api/plugins/{name}",
            axum::routing::delete(super::market::remove_plugin),
        )
        .route(
            "/api/marketplace",
            get(super::market::list_sources).post(super::market::add_source),
        )
        .route("/api/marketplace/search", get(super::market::search))
        .route(
            "/api/marketplace/{name}",
            axum::routing::delete(super::market::remove_source),
        )
        .route(
            "/api/trust",
            get(super::market::list_keys).post(super::market::add_key),
        )
        .route(
            "/api/trust/{name}",
            axum::routing::delete(super::market::remove_key),
        )
        // addons (managed datastores)
        .route(
            "/api/addons",
            get(super::addons::list).post(super::addons::create),
        )
        .route("/api/addons/{instance}", delete(super::addons::deprovision))
        .route("/api/addons/{instance}/bind", post(super::addons::bind))
        .route("/api/addons/{instance}/unbind", post(super::addons::unbind))
        .route("/api/addons/{instance}/backup", post(super::addons::backup))
        .merge(super::mutations::router())
        .with_state(state)
}

async fn healthz() -> &'static str {
    "ok"
}

async fn api_state(
    State(state): State<DashboardState>,
    headers: HeaderMap,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if let Some(denied) = authorize(&state, &headers, &query) {
        return denied;
    }
    // The dump opens the container engine, which runs engine subprocesses.
    let paths = state.paths.clone();
    match tokio::task::spawn_blocking(move || crate::cli::apps::state_json(&paths)).await {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{e}")).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("task failed: {e}"),
        )
            .into_response(),
    }
}

/// GET /api/apps/:app/releases, recorded deploy history (for the rollback UI).
async fn api_releases(
    State(state): State<DashboardState>,
    headers: HeaderMap,
    axum::extract::Path(app): axum::extract::Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    if let Some(denied) = authorize(&state, &headers, &query) {
        return denied;
    }
    let app = match crate::util::validate_app_name(&app) {
        Ok(a) => a,
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };
    Json(release_rows(&state.paths, &app)).into_response()
}

/// The release history, oldest first, one `{ts, sha, rollback_target}`
/// object per release. `rollback_target` is true on the rows holding the SHA
/// `riku rollback` with no `--to` would deploy (`ReleaseLog::previous`).
fn release_rows(paths: &crate::config::RikuPaths, app: &str) -> Vec<serde_json::Value> {
    let log = crate::deploy::releases::ReleaseLog::new(paths);
    let target = log.previous(app);
    log.list(app)
        .into_iter()
        .map(|r| {
            let rollback_target = target.as_deref() == Some(r.sha.as_str());
            serde_json::json!({ "ts": r.ts, "sha": r.sha, "rollback_target": rollback_target })
        })
        .collect()
}

/// Enforce the Host allowlist (DNS-rebinding guard) and the API token. Returns
/// `Some(response)` to deny, `None` to allow.
pub(crate) fn authorize(
    state: &DashboardState,
    headers: &HeaderMap,
    query: &HashMap<String, String>,
) -> Option<Response> {
    // Without a token we only serve loopback Hosts, so a rebinding browser
    // page pointed at 127.0.0.1 with an attacker Host can't read the API.
    if state.token.is_none() && !host_is_loopback(headers) {
        return Some((StatusCode::FORBIDDEN, "non-loopback Host not allowed").into_response());
    }

    if let Some(expected) = &state.token {
        let provided = bearer(headers).or_else(|| query.get("token").map(String::as_str));
        let ok = provided
            .map(|tok| crate::util::secure::constant_time_eq(tok, expected))
            .unwrap_or(false);
        if !ok {
            return Some((StatusCode::UNAUTHORIZED, "missing or invalid token").into_response());
        }
    }
    None
}

fn host_is_loopback(headers: &HeaderMap) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) else {
        // No Host header (e.g. HTTP/1.0): treat as local.
        return true;
    };
    let hostname = host.rsplit_once(':').map(|(h, _)| h).unwrap_or(host);
    matches!(hostname, "localhost" | "127.0.0.1" | "::1" | "[::1]")
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod index_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::RikuPaths;

    fn state(token: Option<&str>) -> DashboardState {
        DashboardState {
            paths: RikuPaths::from_dirs("/tmp/riku-dash-test".into(), std::path::Path::new("/tmp")),
            token: token.map(str::to_string),
        }
    }

    fn headers_with_host(host: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, host.parse().unwrap());
        h
    }

    #[test]
    fn loopback_host_allowed_without_token() {
        let q = HashMap::new();
        assert!(authorize(&state(None), &headers_with_host("localhost:8088"), &q).is_none());
        assert!(authorize(&state(None), &headers_with_host("127.0.0.1"), &q).is_none());
    }

    #[test]
    fn non_loopback_host_rejected_without_token() {
        let q = HashMap::new();
        assert!(authorize(&state(None), &headers_with_host("evil.example.com"), &q).is_some());
    }

    #[test]
    fn token_required_and_checked_when_set() {
        let st = state(Some("secret"));
        let host = headers_with_host("evil.example.com"); // host check skipped when token set
        let mut wrong = HashMap::new();
        wrong.insert("token".to_string(), "nope".to_string());
        assert!(authorize(&st, &host, &wrong).is_some());

        let mut right = HashMap::new();
        right.insert("token".to_string(), "secret".to_string());
        assert!(authorize(&st, &host, &right).is_none());
    }

    #[test]
    fn releases_mark_the_cli_rollback_target() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = RikuPaths::from_dirs(tmp.path().join(".riku"), tmp.path());
        let log = crate::deploy::releases::ReleaseLog::new(&paths);
        for sha in ["aaa", "bbb", "ccc", "bbb"] {
            log.record("shop", sha).unwrap();
        }

        let rows = release_rows(&paths, "shop");
        let targets: Vec<(&str, bool)> = rows
            .iter()
            .map(|row| {
                (
                    row["sha"].as_str().unwrap(),
                    row["rollback_target"].as_bool().unwrap_or(false),
                )
            })
            .collect();
        assert_eq!(
            targets,
            [
                ("aaa", true),
                ("bbb", false),
                ("ccc", false),
                ("bbb", false)
            ],
            "only aaa, the release bbb replaced, is the rollback target"
        );
    }
}
