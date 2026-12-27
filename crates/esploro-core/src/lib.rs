#![allow(dead_code)]

pub mod connections;
pub mod data;
pub mod db;
pub mod error;
pub mod keychain;
pub mod license;
pub mod mcp;
pub mod roles;
pub mod saved_queries;
pub mod schema;
mod timestamp;

pub use error::AppError;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Mutex;

pub use connections::ConnectionProfile;
pub use connections::{lookup_password, ConnectionInput, DbDriver, SslMode};
pub use schema::SchemaCache;

#[derive(Clone)]
pub enum DriverSession {
    Postgres(Arc<deadpool_postgres::Pool>),
    Mysql(Arc<mysql_async::Pool>),
}

pub struct SessionInfo {
    pub driver: DriverSession,
    pub connection_id: String,
    pub profile_key: String,
}

pub type Sessions = Mutex<HashMap<String, SessionInfo>>;

pub struct AppState {
    pub sessions: Arc<Sessions>,
    pub banner_dismissed: Mutex<bool>,
    pub schema_cache: SchemaCache,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            sessions: Arc::default(),
            banner_dismissed: Mutex::new(false),
            schema_cache: SchemaCache::default(),
        }
    }
}

/// The per-user app-data directory for bundle id `app.esploro`.
pub fn app_data_dir() -> Result<PathBuf, AppError> {
    if let Ok(override_dir) = std::env::var("ESPLORO_APP_DATA_DIR") {
        return Ok(PathBuf::from(override_dir));
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| AppError::Io("HOME is not set".into()))?;
    Ok(home.join("Library/Application Support/app.esploro"))
}

pub fn ensure_dir(dir: &Path) -> Result<(), AppError> {
    std::fs::create_dir_all(dir).map_err(AppError::from)
}
