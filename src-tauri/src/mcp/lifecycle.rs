use super::{McpListener, ENDPOINT};
use serde::Serialize;
use std::sync::Arc;
use tauri::Manager;
use tokio::sync::Mutex;

#[derive(Clone, Debug, PartialEq, Serialize, specta::Type)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum McpStatus {
    Starting,
    Running,
    Error { message: String },
    Stopped,
}

pub struct McpLifecycle<L = McpListener> {
    inner: Mutex<ListenerState<L>>,
    transition: Mutex<()>,
}

enum ListenerState<L> {
    Starting,
    Running {
        token: String,
        listener: L,
    },
    Error {
        message: String,
        token: Option<String>,
    },
    Stopped,
}

impl<L> ListenerState<L> {
    fn status(&self) -> McpStatus {
        match self {
            Self::Starting => McpStatus::Starting,
            Self::Running { .. } => McpStatus::Running,
            Self::Error { message, .. } => McpStatus::Error {
                message: message.clone(),
            },
            Self::Stopped => McpStatus::Stopped,
        }
    }

    fn token(&self) -> Option<&str> {
        match self {
            Self::Running { token, .. }
            | Self::Error {
                token: Some(token), ..
            } => Some(token),
            _ => None,
        }
    }
}

impl<L> Default for McpLifecycle<L> {
    fn default() -> Self {
        Self {
            transition: Mutex::new(()),
            inner: Mutex::new(ListenerState::Starting),
        }
    }
}

impl<L> McpLifecycle<L> {
    async fn start_with<F, Fut>(&self, token: Result<String, String>, bind: F)
    where
        F: FnOnce(String) -> Fut,
        Fut: std::future::Future<Output = Result<L, String>>,
    {
        let mut inner = self.inner.lock().await;
        if !matches!(*inner, ListenerState::Starting) {
            return;
        }
        *inner = match token {
            Ok(token) => match bind(token.clone()).await {
                Ok(listener) => ListenerState::Running { token, listener },
                Err(message) => ListenerState::Error {
                    message,
                    token: Some(token),
                },
            },
            Err(message) => ListenerState::Error {
                message,
                token: None,
            },
        };
    }

    async fn prepare(&self, enabled: bool) -> bool {
        let mut inner = self.inner.lock().await;
        if matches!(*inner, ListenerState::Running { .. }) {
            return false;
        }
        *inner = if enabled {
            ListenerState::Starting
        } else {
            ListenerState::Stopped
        };
        enabled
    }

    async fn stop(&self) -> Option<L> {
        let mut inner = self.inner.lock().await;
        match std::mem::replace(&mut *inner, ListenerState::Stopped) {
            ListenerState::Running { listener, .. } => Some(listener),
            _ => None,
        }
    }
}

fn desktop_tools<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> tauri::Result<Arc<super::tools::ToolState>> {
    Ok(Arc::new(super::tools::ToolState {
        directory: app.path().app_data_dir()?,
        policy: app
            .state::<Arc<super::policy::PolicyStore>>()
            .inner()
            .clone(),
        activity: app
            .state::<Arc<super::activity::ActivityStore>>()
            .inner()
            .clone(),
        sessions: app.state::<crate::AppState>().sessions.clone(),
        password: Arc::new(crate::commands::connections::lookup_password),
        activity_changed: Some(Box::new(move |store| {
            crate::commands::activity::emit_history(&app, store);
        })),
    }))
}

async fn bind_desktop(token: String, app: tauri::AppHandle) -> Result<McpListener, String> {
    let tools = desktop_tools(app).map_err(|error| error.to_string())?;
    McpListener::bind_at(
        super::transport::DESKTOP_HOST.parse().unwrap(),
        token,
        Some(tools),
    )
    .await
    .map_err(|error| error.to_string())
}

impl McpLifecycle {
    pub async fn start(&self, app: tauri::AppHandle) {
        let _transition = self.transition.lock().await;
        self.start_enabled(app).await;
    }

    async fn start_enabled(&self, app: tauri::AppHandle) {
        if !self
            .prepare(app.state::<Arc<super::policy::PolicyStore>>().get().enabled)
            .await
        {
            return;
        }
        let token = tauri::async_runtime::spawn_blocking(super::token::load_or_create)
            .await
            .map_err(|_| "MCP token task failed".to_string())
            .and_then(|result| {
                result.map_err(|_| "Cannot access MCP token in Keychain".to_string())
            });
        self.start_with(token, |token| async { bind_desktop(token, app).await })
            .await;
    }

    async fn replace_with<F, Fut>(&self, persist: F) -> Result<String, String>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<String, String>>,
    {
        self.stop_listener().await;
        match persist().await {
            Ok(token) => Ok(token),
            Err(message) => {
                *self.inner.lock().await = ListenerState::Error {
                    token: None,
                    message: message.clone(),
                };
                Err(message)
            }
        }
    }

    pub async fn shutdown(&self) {
        let _transition = self.transition.lock().await;
        self.stop_listener().await;
    }

    async fn stop_listener(&self) {
        if let Some(listener) = self.stop().await {
            if let Err(error) = listener.shutdown().await {
                tauri_plugin_log::log::warn!("MCP shutdown: {error}");
            }
        }
    }
}

#[tauri::command]
#[specta::specta]
pub fn get_mcp_policy(
    policy: tauri::State<'_, Arc<super::policy::PolicyStore>>,
) -> super::policy::McpPolicy {
    policy.get()
}

#[tauri::command]
#[specta::specta]
pub async fn set_mcp_enabled(
    app: tauri::AppHandle,
    state: tauri::State<'_, McpLifecycle>,
    enabled: bool,
) -> Result<(), String> {
    let _transition = state.transition.lock().await;
    state.stop_listener().await;
    let store = app.state::<Arc<super::policy::PolicyStore>>();
    store
        .update(|policy| policy.enabled = enabled)
        .map_err(|error| error.to_string())?;
    state.start_enabled(app.clone()).await;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn set_mcp_grants(
    app: tauri::AppHandle,
    state: tauri::State<'_, McpLifecycle>,
    permitted_connection_ids: Vec<String>,
) -> Result<(), String> {
    let _transition = state.transition.lock().await;
    state.stop_listener().await;
    let store = app.state::<Arc<super::policy::PolicyStore>>();
    store
        .update(|policy| policy.permitted_connection_ids = permitted_connection_ids)
        .map_err(|error| error.to_string())?;
    state.start_enabled(app.clone()).await;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn set_mcp_local_launch_enabled(
    store: tauri::State<'_, Arc<super::policy::PolicyStore>>,
    enabled: bool,
) -> Result<(), String> {
    store
        .update(|policy| policy.local_launch_enabled = enabled)
        .map_err(|error| error.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn replace_mcp_token(
    app: tauri::AppHandle,
    state: tauri::State<'_, McpLifecycle>,
) -> Result<(), String> {
    let _transition = state.transition.lock().await;
    let token = state
        .replace_with(|| async {
            tauri::async_runtime::spawn_blocking(super::token::replace)
                .await
                .map_err(|_| "MCP token replacement task failed".to_string())?
                .map_err(|_| "Cannot replace MCP token in Keychain; MCP is stopped".to_string())
        })
        .await?;
    if state
        .prepare(app.state::<Arc<super::policy::PolicyStore>>().get().enabled)
        .await
    {
        state
            .start_with(Ok(token), |token| async { bind_desktop(token, app).await })
            .await;
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn retry_mcp(
    app: tauri::AppHandle,
    state: tauri::State<'_, McpLifecycle>,
) -> Result<(), String> {
    state.start(app).await;
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn get_mcp_status(state: tauri::State<'_, McpLifecycle>) -> Result<McpStatus, String> {
    Ok(state.inner.lock().await.status())
}

#[tauri::command]
#[specta::specta]
pub fn get_mcp_endpoint() -> String {
    ENDPOINT.into()
}

#[tauri::command]
#[specta::specta]
pub fn get_mcp_executable_path() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|error| error.to_string())?;
    path.into_os_string()
        .into_string()
        .map_err(|_| "Esploro executable path is not valid UTF-8".into())
}

#[tauri::command]
#[specta::specta]
pub async fn get_mcp_token(state: tauri::State<'_, McpLifecycle>) -> Result<String, String> {
    state
        .inner
        .lock()
        .await
        .token()
        .map(str::to_owned)
        .ok_or_else(|| "MCP token is unavailable".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn policy_and_token_transitions_cancel_only_mcp_work() {
        use http_body_util::Full;
        use serde_json::json;
        use tauri::Manager;
        let _guard = crate::mcp::CANCELLATION_TESTS.lock().await;
        for transition in ["disable", "revoke", "replace"] {
            let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            let mut context = tauri::test::mock_context(tauri::test::noop_assets());
            context.config_mut().identifier = directory.to_string_lossy().into_owned();
            let policy = super::super::policy::PolicyStore::open(directory.join("policy.json"));
            policy
                .save(super::super::policy::McpPolicy {
                    enabled: true,
                    permitted_connection_ids: vec!["saved".into()],
                    ..Default::default()
                })
                .unwrap();
            let app = tauri::test::mock_builder()
                .manage(Arc::new(policy))
                .manage(Arc::new(super::super::activity::ActivityStore::open(
                    directory.join("activity.json"),
                )))
                .manage(crate::AppState::default())
                .build(context)
                .unwrap();
            let data = app.path().app_data_dir().unwrap();
            std::fs::create_dir_all(&data).unwrap();
            std::fs::write(data.join("connections.json"), json!([{"id":"saved","displayName":"test","driver":"postgres","host":"127.0.0.1","port":1,"database":"test","username":"test","sslMode":"disable","createdAt":"","updatedAt":""}]).to_string()).unwrap();
            let held = app.state::<crate::AppState>();
            let pool = deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(
                tokio_postgres::Config::new(),
                tokio_postgres::NoTls,
            ))
            .build()
            .unwrap();
            held.sessions.lock().await.insert(
                "normal".into(),
                crate::SessionInfo {
                    driver: crate::DriverSession::Postgres(std::sync::Arc::new(pool)),
                    connection_id: "normal".into(),
                    profile_key: String::new(),
                },
            );
            let sessions = held.sessions.lock().await;
            let state = McpLifecycle::default();
            let token = uuid::Uuid::new_v4().to_string();
            state
                .start_with(Ok(token.clone()), |token| async {
                    McpListener::bind_at("127.0.0.1:0".parse().unwrap(), token, None)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await;
            let worker_tools = desktop_tools(app.handle().clone()).unwrap();
            let worker_token = token.clone();
            let caller = match &*state.inner.lock().await {
                ListenerState::Running { listener, .. } => listener.caller(),
                _ => panic!("expected running listener"),
            };
            let work = tokio::spawn(async move {
                let body = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"inspect_schema","arguments":{"connectionId":"saved"}}}).to_string();
                let request = http::Request::post("/mcp")
                    .header("Host", "127.0.0.1:19482")
                    .header("Authorization", format!("Bearer {worker_token}"))
                    .header("Content-Type", "application/json")
                    .header("Accept", "application/json, text/event-stream")
                    .header("mcp-protocol-version", "2025-06-18")
                    .body(Full::new(hyper::body::Bytes::from(body)))
                    .unwrap();
                super::super::transport::handle_with_tools(
                    request,
                    &worker_token,
                    super::super::transport::DESKTOP_HOST,
                    &caller,
                    Some(&worker_tools),
                )
                .await
            });
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            assert!(!work.is_finished());
            match transition {
                "disable" => state.shutdown().await,
                "replace" => {
                    state
                        .replace_with(|| async { Ok("replacement".into()) })
                        .await
                        .unwrap();
                }
                _ => state.stop_listener().await,
            }
            let store = app.state::<Arc<super::super::policy::PolicyStore>>();
            let mut policy = store.get();
            if transition == "disable" {
                policy.enabled = false;
            }
            if transition == "revoke" {
                policy.permitted_connection_ids.clear();
            }
            store.save(policy).unwrap();
            let response = tokio::time::timeout(std::time::Duration::from_secs(2), work)
                .await
                .unwrap()
                .unwrap();
            let result: serde_json::Value = serde_json::from_slice(response.body()).unwrap();
            assert_eq!(result["error"]["code"], -32800, "{transition}: {result}");
            assert_eq!(sessions.len(), 1);
            assert!(sessions.contains_key("normal"));
            drop(sessions);
            std::fs::remove_dir_all(&directory).unwrap();
            std::fs::remove_dir_all(data).ok();
        }
    }

    #[tokio::test]
    async fn repeated_transitions_conflict_retry_and_restart() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = directory.join("policy.json");
        let store = super::super::policy::PolicyStore::open(path.clone());
        let state = McpLifecycle::default();
        assert!(!state.prepare(store.get().enabled).await);
        let mut policy = store.get();
        policy.enabled = true;
        policy.permitted_connection_ids = vec!["saved".into()];
        store.save(policy).unwrap();
        let mut policy = store.get();
        let conflict = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = conflict.local_addr().unwrap();
        assert!(state.prepare(store.get().enabled).await);
        state
            .start_with(Ok("secret".into()), |token| async {
                McpListener::bind_at(address, token, None)
                    .await
                    .map_err(|error| error.to_string())
            })
            .await;
        assert!(matches!(
            state.inner.lock().await.status(),
            McpStatus::Error { .. }
        ));
        drop(conflict);
        for _ in 0..3 {
            let restarted = super::super::policy::PolicyStore::open(path.clone());
            assert_eq!(restarted.get(), policy);
            assert!(state.prepare(restarted.get().enabled).await);
            state
                .start_with(Ok("secret".into()), |token| async {
                    McpListener::bind_at(address, token, None)
                        .await
                        .map_err(|error| error.to_string())
                })
                .await;
            assert_eq!(state.inner.lock().await.status(), McpStatus::Running);
            assert!(!state.prepare(true).await);
            state.stop().await.unwrap().shutdown().await.unwrap();
            assert!(state.stop().await.is_none());
            let released = tokio::net::TcpListener::bind(address).await.unwrap();
            drop(released);
        }
        policy.enabled = false;
        store.save(policy).unwrap();
        let restarted = super::super::policy::PolicyStore::open(path);
        assert_eq!(restarted.get(), store.get());
        assert!(!state.prepare(restarted.get().enabled).await);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[tokio::test]
    async fn replacement_stops_listener_before_persistence_and_stays_stopped_on_failure() {
        let state = McpLifecycle::default();
        let address = "127.0.0.1:0".parse().unwrap();
        state
            .start_with(Ok("old".into()), |token| async {
                McpListener::bind_at(address, token, None)
                    .await
                    .map_err(|error| error.to_string())
            })
            .await;
        let token = state
            .replace_with(|| async {
                assert_eq!(state.inner.lock().await.status(), McpStatus::Stopped);
                Ok("new".into())
            })
            .await
            .unwrap();
        assert_eq!(token, "new");
        assert_eq!(state.inner.lock().await.status(), McpStatus::Stopped);
        assert!(state.prepare(true).await);
        state
            .start_with(Ok(token), |token| async {
                McpListener::bind_at(address, token, None)
                    .await
                    .map_err(|error| error.to_string())
            })
            .await;
        assert_eq!(state.inner.lock().await.status(), McpStatus::Running);
        assert!(state
            .replace_with(|| async {
                assert_eq!(state.inner.lock().await.status(), McpStatus::Stopped);
                Err("Keychain write failed".into())
            })
            .await
            .is_err());
        let inner = state.inner.lock().await;
        assert!(inner.token().is_none());
        assert!(matches!(inner.status(), McpStatus::Error { .. }));
    }

    #[tokio::test]
    async fn success_and_exit() {
        let state = McpLifecycle::default();
        state
            .start_with(Ok("secret".into()), |_| async { Ok(42) })
            .await;
        let inner = state.inner.lock().await;
        assert_eq!(inner.status(), McpStatus::Running);
        assert_eq!(inner.token(), Some("secret"));
        assert!(!serde_json::to_string(&inner.status())
            .unwrap()
            .contains("secret"));
        drop(inner);
        assert_eq!(state.stop().await, Some(42));
        assert_eq!(state.stop().await, None);
        assert!(state.inner.lock().await.token().is_none());
    }

    #[tokio::test]
    async fn token_and_bind_errors() {
        for token_error in [true, false] {
            let state = McpLifecycle::<()>::default();
            let token = if token_error {
                Err("Keychain unavailable".into())
            } else {
                Ok("secret".into())
            };
            state
                .start_with(token, |_| async {
                    assert!(!token_error);
                    Err("Port occupied".into())
                })
                .await;
            assert!(matches!(
                state.inner.lock().await.status(),
                McpStatus::Error { .. }
            ));
            assert_eq!(state.inner.lock().await.token().is_none(), token_error);
            assert_eq!(state.stop().await, None);
            assert!(state.inner.lock().await.token().is_none());
        }
    }

    #[tokio::test]
    async fn exit_before_token_load_finishes_prevents_bind() {
        let state = McpLifecycle::<()>::default();
        state.stop().await;
        state
            .start_with(Ok("secret".into()), |_| async { panic!("must not bind") })
            .await;
        assert_eq!(state.inner.lock().await.status(), McpStatus::Stopped);
    }

    #[tokio::test]
    async fn exit_during_bind_takes_started_listener() {
        let state = McpLifecycle::default();
        let (started, ready) = tokio::sync::oneshot::channel();
        let start = state.start_with(Ok("secret".into()), |_| async {
            started.send(()).unwrap();
            tokio::task::yield_now().await;
            Ok(42)
        });
        let stop = async {
            ready.await.unwrap();
            assert_eq!(state.stop().await, Some(42));
        };
        tokio::join!(start, stop);
        assert_eq!(state.inner.lock().await.status(), McpStatus::Stopped);
    }
}
