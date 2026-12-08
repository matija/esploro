use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tokio::io::AsyncWriteExt;

use deadpool_postgres::{Config as PoolConfig, ManagerConfig, RecyclingMethod, Runtime};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_log::log::info;
use uuid::Uuid;

use crate::db::{
    humanize_connection_error, mysql_conn, CONNECT_TIMEOUT, KEEPALIVE_IDLE, POOL_WAIT_TIMEOUT,
    RECYCLE_TIMEOUT,
};
use crate::{AppError, AppState, DriverSession, SessionInfo, Sessions};

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum DbDriver {
    #[default]
    Postgres,
    Mysql,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum SslMode {
    Disable,
    #[default]
    Prefer,
    Require,
    VerifyFull,
}

#[derive(Serialize, Deserialize, specta::Type, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionProfile {
    pub id: String,
    pub display_name: String,
    pub color: Option<String>,
    pub folder: Option<String>,
    #[serde(default)]
    pub driver: DbDriver,
    /// TCP hostname/IP; None when using socket_path
    pub host: Option<String>,
    pub port: u16,
    /// Unix socket directory path (e.g. /var/run/postgresql)
    pub socket_path: Option<String>,
    pub database: String,
    pub username: String,
    pub ssl_mode: SslMode,
    #[serde(default)]
    pub pool_max_connections: u32,
    pub created_at: String,
    pub updated_at: String,
}

/// What the frontend sends for create/update/test (no timestamps, no id)
#[derive(Deserialize, specta::Type, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionInput {
    pub display_name: String,
    pub color: Option<String>,
    pub folder: Option<String>,
    #[serde(default)]
    pub driver: DbDriver,
    pub host: Option<String>,
    pub port: u16,
    pub socket_path: Option<String>,
    pub database: String,
    pub username: String,
    pub ssl_mode: SslMode,
    #[serde(default)]
    pub pool_max_connections: u32,
}

// ---------------------------------------------------------------------------
// Error helpers
// ---------------------------------------------------------------------------

/// Flatten an error and its source chain into one line. Drivers often repeat
/// part of the cause in their own `Display`, so segments already present are
/// skipped rather than printed twice.
fn error_chain(e: impl std::error::Error) -> String {
    let mut s = e.to_string();
    let mut src = e.source();
    while let Some(err) = src {
        let segment = err.to_string();
        if !s.contains(&segment) {
            s.push_str(": ");
            s.push_str(&segment);
        }
        src = err.source();
    }
    s
}

// ---------------------------------------------------------------------------
// Keychain helpers
// ---------------------------------------------------------------------------

fn keychain_entry(id: &str) -> Result<keyring::Entry, AppError> {
    keyring::Entry::new("esploro", &format!("connection:{id}")).map_err(AppError::from)
}

// ---------------------------------------------------------------------------
// File-storage helpers
// ---------------------------------------------------------------------------

pub(crate) async fn load_profiles(directory: &Path) -> Result<Vec<ConnectionProfile>, AppError> {
    let data = match tokio::fs::read_to_string(directory.join("connections.json")).await {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(AppError::from(e)),
    };
    serde_json::from_str(&data).map_err(AppError::from)
}

async fn save_profiles(directory: &Path, profiles: &[ConnectionProfile]) -> Result<(), AppError> {
    let data = serde_json::to_vec_pretty(profiles)?;
    tokio::fs::create_dir_all(directory).await?;
    let temporary = directory.join(format!(".connections-{}.tmp", Uuid::new_v4()));
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .await?;
    let result = async {
        file.write_all(&data).await?;
        file.sync_all().await?;
        drop(file);
        tokio::fs::rename(&temporary, directory.join("connections.json")).await
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(temporary).await;
    }
    Ok(result?)
}

// ---------------------------------------------------------------------------
// Pool builders
// ---------------------------------------------------------------------------

fn build_pg_pool(
    profile: &ConnectionProfile,
    password: &str,
) -> Result<deadpool_postgres::Pool, AppError> {
    let mut cfg = PoolConfig::new();

    // Unix socket path takes priority; tokio-postgres recognises a host
    // starting with '/' as a socket directory.
    if let Some(socket) = &profile.socket_path {
        cfg.host = Some(socket.clone());
    } else {
        cfg.host = Some(profile.host.clone().unwrap_or_else(|| "localhost".into()));
    }
    cfg.port = Some(profile.port);
    cfg.dbname = Some(profile.database.clone());
    cfg.user = Some(profile.username.clone());
    cfg.password = Some(password.to_string());
    if cfg
        .host
        .as_deref()
        .is_some_and(|host| host.starts_with('/'))
        && matches!(profile.ssl_mode, SslMode::Require | SslMode::VerifyFull)
    {
        return Err(AppError::Validation(
            "Required TLS needs a TCP host instead of a Unix socket".into(),
        ));
    }
    cfg.ssl_mode = Some(match profile.ssl_mode {
        SslMode::Disable => deadpool_postgres::SslMode::Disable,
        SslMode::Prefer => deadpool_postgres::SslMode::Prefer,
        SslMode::Require | SslMode::VerifyFull => deadpool_postgres::SslMode::Require,
    });
    let verify = profile.ssl_mode == SslMode::VerifyFull;
    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(!verify)
        .danger_accept_invalid_hostnames(!verify)
        .build()
        .map_err(|error| AppError::Connection(error.to_string()))?;

    // Bound every phase of connection acquisition; without these a query
    // against an unreachable host hangs forever instead of erroring.
    cfg.connect_timeout = Some(CONNECT_TIMEOUT);
    // Keepalives bound an *in-flight* query when the link dies mid-request
    // (VPN drop): the socket errors out instead of waiting on the 2h default.
    cfg.keepalives = Some(true);
    cfg.keepalives_idle = Some(KEEPALIVE_IDLE);

    let max = pool_max_size(profile.pool_max_connections);
    cfg.pool = Some(deadpool_postgres::PoolConfig {
        max_size: max,
        timeouts: deadpool_postgres::Timeouts {
            wait: Some(POOL_WAIT_TIMEOUT),
            create: Some(CONNECT_TIMEOUT),
            recycle: Some(RECYCLE_TIMEOUT),
        },
        ..Default::default()
    });
    cfg.manager = Some(ManagerConfig {
        recycling_method: RecyclingMethod::Verified,
    });

    cfg.create_pool(
        Some(Runtime::Tokio1),
        postgres_native_tls::MakeTlsConnector::new(tls),
    )
    .map_err(AppError::from)
}

/// Per-profile pool size used when a profile leaves `pool_max_connections` unset.
const DEFAULT_POOL_MAX: usize = 4;

fn pool_max_size(configured: u32) -> usize {
    const HARD_CAP: usize = 10;
    if configured == 0 {
        DEFAULT_POOL_MAX
    } else {
        (configured as usize).min(HARD_CAP)
    }
}

fn build_mysql_pool(
    profile: &ConnectionProfile,
    password: &str,
) -> Result<mysql_async::Pool, AppError> {
    let host = profile.host.as_deref().unwrap_or("localhost");
    let max = pool_max_size(profile.pool_max_connections);
    let constraints = mysql_async::PoolConstraints::new(1, max)
        .unwrap_or_else(|| mysql_async::PoolConstraints::new(1, DEFAULT_POOL_MAX).unwrap());
    let pool_opts = mysql_async::PoolOpts::default().with_constraints(constraints);
    let opts = mysql_async::OptsBuilder::default()
        .ip_or_hostname(host)
        .prefer_socket(false)
        .tcp_port(profile.port)
        .db_name(Some(profile.database.clone()))
        .user(Some(profile.username.clone()))
        .pass(Some(password.to_string()))
        .pool_opts(pool_opts)
        .ssl_opts(match profile.ssl_mode {
            SslMode::Disable => None,
            SslMode::Prefer | SslMode::Require => Some(
                mysql_async::SslOpts::default()
                    .with_danger_accept_invalid_certs(true)
                    .with_danger_skip_domain_validation(true),
            ),
            SslMode::VerifyFull => Some(mysql_async::SslOpts::default()),
        })
        .tcp_keepalive(Some(KEEPALIVE_IDLE.as_millis() as u32));
    Ok(mysql_async::Pool::new(opts))
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub async fn list_connections(app: AppHandle) -> Result<Vec<ConnectionProfile>, AppError> {
    load_profiles(&app.path().app_data_dir()?).await
}

#[tauri::command]
#[specta::specta]
pub async fn create_connection(
    app: AppHandle,
    input: ConnectionInput,
    password: String,
) -> Result<String, AppError> {
    let id = Uuid::new_v4().to_string();
    let now = chrono::Utc::now().to_rfc3339();

    // Store password in Keychain before writing the profile
    keychain_entry(&id)?.set_password(&password)?;

    let profile = ConnectionProfile {
        id: id.clone(),
        display_name: input.display_name,
        color: input.color,
        folder: input.folder,
        driver: input.driver,
        host: input.host,
        port: input.port,
        socket_path: input.socket_path,
        database: input.database,
        username: input.username,
        ssl_mode: input.ssl_mode,
        pool_max_connections: input.pool_max_connections,
        created_at: now.clone(),
        updated_at: now,
    };

    let directory = app.path().app_data_dir()?;
    let mut profiles = load_profiles(&directory).await?;
    profiles.push(profile);
    save_profiles(&directory, &profiles).await?;

    Ok(id)
}

#[tauri::command]
#[specta::specta]
pub async fn update_connection(
    app: AppHandle,
    id: String,
    input: ConnectionInput,
    password: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    let directory = app.path().app_data_dir()?;
    let mut profiles = load_profiles(&directory).await?;
    let profile = profiles
        .iter_mut()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("Connection {id} not found"))?;

    profile.display_name = input.display_name;
    profile.color = input.color;
    profile.folder = input.folder;
    profile.driver = input.driver;
    profile.host = input.host;
    profile.port = input.port;
    profile.socket_path = input.socket_path;
    profile.database = input.database;
    profile.username = input.username;
    profile.ssl_mode = input.ssl_mode;
    profile.pool_max_connections = input.pool_max_connections;
    profile.updated_at = chrono::Utc::now().to_rfc3339();

    if let Some(pwd) = password {
        keychain_entry(&id)?.set_password(&pwd)?;
    }

    let mut sessions = state.sessions.lock().await;
    sessions.retain(|_, info| info.connection_id != id);
    save_profiles(&directory, &profiles).await
}

#[tauri::command]
#[specta::specta]
pub async fn delete_connection(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    // Remove from storage
    let directory = app.path().app_data_dir()?;
    let mut profiles = load_profiles(&directory).await?;
    profiles.retain(|p| p.id != id);
    save_profiles(&directory, &profiles).await?;

    // Remove Keychain entry (best-effort; entry might not exist)
    let _ = keychain_entry(&id).and_then(|e| e.delete_password().map_err(AppError::from));

    // Close any active sessions for this connection
    let mut sessions = state.sessions.lock().await;
    let before = sessions.len();
    sessions.retain(|_, info| info.connection_id != id);
    let removed = before.saturating_sub(sessions.len());
    info!(
        target: "sessions",
        "removed sessions for deleted connection connection_id={id} removed_sessions={removed}",
    );

    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn test_connection(input: ConnectionInput, password: String) -> Result<u64, AppError> {
    let profile = ConnectionProfile {
        id: String::new(),
        display_name: String::new(),
        color: None,
        folder: None,
        driver: input.driver,
        host: input.host,
        port: input.port,
        socket_path: input.socket_path,
        database: input.database,
        username: input.username,
        ssl_mode: input.ssl_mode,
        pool_max_connections: input.pool_max_connections,
        created_at: String::new(),
        updated_at: String::new(),
    };

    let start = Instant::now();
    match profile.driver {
        DbDriver::Postgres => {
            let pool = build_pg_pool(&profile, &password)?;
            let client = pool
                .get()
                .await
                .map_err(|e| AppError::Connection(humanize_connection_error(error_chain(e))))?;
            client
                .execute("SELECT 1", &[])
                .await
                .map_err(|e| AppError::Connection(humanize_connection_error(error_chain(e))))?;
        }
        DbDriver::Mysql => {
            use mysql_async::prelude::Queryable;
            let pool = build_mysql_pool(&profile, &password)?;
            let mut conn = mysql_conn(&pool).await?;
            conn.query_drop("SELECT 1")
                .await
                .map_err(|e| AppError::Connection(humanize_connection_error(error_chain(e))))?;
        }
    }
    Ok(start.elapsed().as_millis() as u64)
}

#[tauri::command]
#[specta::specta]
pub async fn connect(
    app: AppHandle,
    id: String,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let profiles = load_profiles(&app.path().app_data_dir()?).await?;
    let profile = profiles
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("Connection {id} not found"))?;

    ensure_session(profile, &state.sessions, async |id| lookup_password(id)).await
}

pub(crate) fn lookup_password(id: &str) -> Result<String, AppError> {
    keychain_entry(id)?.get_password().map_err(|_| {
        AppError::Connection(format!(
            "Credentials unavailable for connection {id}. Save its password in Keychain and retry."
        ))
    })
}

pub(crate) async fn ensure_session(
    profile: &ConnectionProfile,
    sessions: &Sessions,
    password: impl AsyncFnOnce(&str) -> Result<String, AppError>,
) -> Result<String, AppError> {
    let id = &profile.id;
    let mut sessions = sessions.lock().await;
    let profile_key = serde_json::to_string(profile)?;
    if let Some((session_id, _)) = sessions
        .iter()
        .find(|(_, info)| info.connection_id == *id && info.profile_key == profile_key)
    {
        return Ok(session_id.clone());
    }
    let password = password(id).await?;
    let session_id = Uuid::new_v4().to_string();

    match profile.driver {
        DbDriver::Postgres => {
            let pool = build_pg_pool(profile, &password)?;
            let client = pool
                .get()
                .await
                .map_err(|e| AppError::Connection(humanize_connection_error(error_chain(e))))?;
            client
                .execute("SELECT 1", &[])
                .await
                .map_err(|e| AppError::Connection(humanize_connection_error(error_chain(e))))?;
            drop(client);
            sessions.insert(
                session_id.clone(),
                SessionInfo {
                    driver: DriverSession::Postgres(Arc::new(pool)),
                    connection_id: id.clone(),
                    profile_key: profile_key.clone(),
                },
            );
        }
        DbDriver::Mysql => {
            use mysql_async::prelude::Queryable;
            let pool = build_mysql_pool(profile, &password)?;
            let mut conn = mysql_conn(&pool).await?;
            conn.query_drop("SELECT 1")
                .await
                .map_err(|e| AppError::Connection(humanize_connection_error(error_chain(e))))?;
            drop(conn);
            sessions.insert(
                session_id.clone(),
                SessionInfo {
                    driver: DriverSession::Mysql(Arc::new(pool)),
                    connection_id: id.clone(),
                    profile_key: profile_key.clone(),
                },
            );
        }
    }
    info!(
        target: "sessions",
        "opened session session_id={session_id} connection_id={id} driver={:?}",
        &profile.driver,
    );

    Ok(session_id)
}

#[tauri::command]
#[specta::specta]
pub async fn disconnect(session_id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    let removed = state.sessions.lock().await.remove(&session_id).is_some();
    state.schema_cache.invalidate(&session_id, None, None).await;
    info!(
        target: "sessions",
        "closed session session_id={session_id} removed={removed}",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(driver: DbDriver, port: u16) -> ConnectionProfile {
        ConnectionProfile {
            id: Uuid::new_v4().to_string(),
            display_name: "Test".into(),
            color: None,
            folder: None,
            driver,
            host: Some("127.0.0.1".into()),
            port,
            socket_path: None,
            database: "app".into(),
            username: "test".into(),
            ssl_mode: SslMode::Disable,
            pool_max_connections: 0,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[tokio::test]
    async fn profile_edits_and_deletion_publish_complete_snapshots() {
        use std::io::Read;

        let directory = std::env::temp_dir().join(format!("esploro-profiles-{}", Uuid::new_v4()));
        let path = directory.join("connections.json");
        assert!(load_profiles(&directory).await.unwrap().is_empty());

        let mut profile = profile(DbDriver::Postgres, 5432);
        save_profiles(&directory, std::slice::from_ref(&profile))
            .await
            .unwrap();
        let mut original = std::fs::File::open(&path).unwrap();
        profile.display_name = "Renamed".into();
        save_profiles(&directory, std::slice::from_ref(&profile))
            .await
            .unwrap();
        let edited = load_profiles(&directory).await.unwrap();
        assert_eq!(edited[0].id, profile.id);
        assert_eq!(edited[0].display_name, "Renamed");

        save_profiles(&directory, &[]).await.unwrap();
        assert!(load_profiles(&directory).await.unwrap().is_empty());
        let mut data = String::new();
        original.read_to_string(&mut data).unwrap();
        let snapshot: Vec<ConnectionProfile> = serde_json::from_str(&data).unwrap();
        assert_eq!(snapshot[0].display_name, "Test");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn unreachable_databases_leave_no_sessions_for_both_drivers() {
        let reserved = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = reserved.local_addr().unwrap().port();
        drop(reserved);
        for driver in [DbDriver::Postgres, DbDriver::Mysql] {
            let state = AppState::default();
            let error = ensure_session(&profile(driver, port), &state.sessions, async |_| {
                Ok("test-password".into())
            })
            .await
            .unwrap_err()
            .to_string();
            assert!(error.to_lowercase().contains("refused"), "{error}");
            assert!(!error.contains("test-password"));
            assert!(state.sessions.lock().await.is_empty());
        }
    }

    #[tokio::test]
    async fn concurrent_requests_reuse_one_session_without_reading_credentials() {
        for driver in [DbDriver::Postgres, DbDriver::Mysql] {
            let profile = profile(driver, 1);
            let state = AppState::default();
            let pool = match profile.driver {
                DbDriver::Postgres => {
                    DriverSession::Postgres(Arc::new(build_pg_pool(&profile, "test").unwrap()))
                }
                DbDriver::Mysql => {
                    DriverSession::Mysql(Arc::new(build_mysql_pool(&profile, "test").unwrap()))
                }
            };
            state.sessions.lock().await.insert(
                "existing".into(),
                SessionInfo {
                    driver: pool,
                    connection_id: profile.id.clone(),
                    profile_key: serde_json::to_string(&profile).unwrap(),
                },
            );
            let (first, second) = tokio::join!(
                ensure_session(&profile, &state.sessions, async |_| panic!(
                    "must reuse session"
                )),
                ensure_session(&profile, &state.sessions, async |_| panic!(
                    "must reuse session"
                )),
            );
            assert_eq!(first.unwrap(), "existing");
            assert_eq!(second.unwrap(), "existing");
            assert_eq!(state.sessions.lock().await.len(), 1);
        }
    }
}
