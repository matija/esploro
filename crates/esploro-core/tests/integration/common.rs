//! Shared setup for the `integration-db` suite: env-var lookup, pool
//! construction from a bare connection URL, and a mock-runtime `AppState`
//! wired up with one live session so command functions can be called
//! directly.

use std::sync::Arc;

use esploro_core::{AppState, DriverSession, SessionInfo};

/// Reads an env var; returns `None` (letting the caller skip) when unset or
/// empty, so the suite never fails just because a database isn't provisioned.
pub fn env_url(var: &str) -> Option<String> {
    match std::env::var(var) {
        Ok(v) if !v.trim().is_empty() => Some(v),
        _ => None,
    }
}

/// Skips the current test with a message on stdout when `url` is `None`.
/// Used as: `let Some(url) = common::env_url("...") else { return common::skip("...") };`
pub fn skip(reason: &str) {
    assert!(
        std::env::var_os("ESPLORO_REQUIRE_DATABASES").is_none(),
        "Database case skipped: {reason}"
    );
    println!("skipping: {reason}");
}

/// Best-effort extraction of the trailing path segment (the database name)
/// from a `postgres://` or `mysql://` connection URL.
pub fn db_name_from_url(url: &str) -> String {
    let without_query = url.split('?').next().unwrap_or(url);
    without_query
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

pub fn pg_pool(url: &str) -> deadpool_postgres::Pool {
    let mut cfg = deadpool_postgres::Config::new();
    cfg.url = Some(url.to_string());
    cfg.manager = Some(deadpool_postgres::ManagerConfig {
        recycling_method: deadpool_postgres::RecyclingMethod::Verified,
    });
    cfg.create_pool(
        Some(deadpool_postgres::Runtime::Tokio1),
        tokio_postgres::NoTls,
    )
    .expect("failed to build Postgres pool from ESPLORO_TEST_POSTGRES_URL")
}

pub fn mysql_pool(url: &str) -> mysql_async::Pool {
    mysql_async::Pool::new(url)
}

pub struct TestApp {
    pub state: AppState,
    pub session_id: String,
}

impl TestApp {
    pub fn state(&self) -> &AppState {
        &self.state
    }
}

pub async fn setup(driver: DriverSession) -> TestApp {
    let state = AppState::default();
    let session_id = uuid::Uuid::new_v4().to_string();
    state.sessions.lock().await.insert(
        session_id.clone(),
        SessionInfo {
            driver,
            connection_id: "integration-test".into(),
            profile_key: String::new(),
        },
    );
    TestApp { state, session_id }
}

pub async fn setup_pg(url: &str) -> TestApp {
    setup(DriverSession::Postgres(Arc::new(pg_pool(url)))).await
}

pub async fn setup_mysql(url: &str) -> TestApp {
    setup(DriverSession::Mysql(Arc::new(mysql_pool(url)))).await
}

/// Unique-enough table name so concurrent CI runs against the same database
/// don't collide.
pub fn unique_table_name(prefix: &str) -> String {
    format!("{prefix}_{}", uuid::Uuid::new_v4().simple())
}

pub fn url_parts(url: &str) -> (String, String, u16, String) {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (userinfo, hostport) = match authority.rsplit_once('@') {
        Some((u, h)) => (u, h),
        None => ("", authority),
    };
    let username = userinfo.split_once(':').map(|(u, _)| u).unwrap_or(userinfo);
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().unwrap_or(0)),
        None => (hostport.to_string(), 0),
    };
    (username.to_string(), host, port, path.to_string())
}
