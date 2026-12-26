use super::{
    activity::ActivityStore, policy::PolicyStore, tools::PasswordLookup, McpListener, ENDPOINT,
};
use crate::{AppError, Sessions};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum McpStatus {
    Starting,
    Running,
    Error { message: String },
    Stopped,
}

pub struct McpHost {
    pub directory: PathBuf,
    pub policy: Arc<PolicyStore>,
    pub activity: Arc<ActivityStore>,
    pub sessions: Arc<Sessions>,
    pub password: Arc<PasswordLookup>,
}

impl McpHost {
    fn tools(&self) -> Arc<super::tools::ToolState> {
        Arc::new(super::tools::ToolState {
            directory: self.directory.clone(),
            policy: self.policy.clone(),
            activity: self.activity.clone(),
            sessions: self.sessions.clone(),
            password: self.password.clone(),
            activity_changed: None,
        })
    }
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

impl McpLifecycle<McpListener> {
    async fn start_with<F, Fut>(&self, token: Result<String, String>, bind: F)
    where
        F: FnOnce(String) -> Fut,
        Fut: std::future::Future<Output = Result<McpListener, String>>,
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

    async fn stop(&self) -> Option<McpListener> {
        let mut inner = self.inner.lock().await;
        match std::mem::replace(&mut *inner, ListenerState::Stopped) {
            ListenerState::Running { listener, .. } => Some(listener),
            _ => None,
        }
    }

    async fn start_enabled(&self, host: &McpHost) {
        if !self.prepare(host.policy.get().enabled).await {
            return;
        }
        let token = tokio::task::spawn_blocking(super::token::load_or_create)
            .await
            .map_err(|_| "MCP token task failed".to_string())
            .and_then(|result| {
                result.map_err(|_| "Cannot access MCP token in Keychain".to_string())
            });
        let tools = host.tools();
        self.start_with(token, |token| async move {
            McpListener::bind_at(
                super::transport::DESKTOP_HOST.parse().unwrap(),
                token,
                Some(tools),
            )
            .await
            .map_err(|error| error.to_string())
        })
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
                eprintln!("MCP shutdown: {error}");
            }
        }
    }
}

impl McpLifecycle {
    pub async fn start(&self, host: &McpHost) {
        let _transition = self.transition.lock().await;
        self.start_enabled(host).await;
    }

    pub async fn set_enabled(&self, host: &McpHost, enabled: bool) -> Result<(), String> {
        let _transition = self.transition.lock().await;
        self.stop_listener().await;
        host.policy
            .update(|policy| policy.enabled = enabled)
            .map_err(|error| error.to_string())?;
        self.start_enabled(host).await;
        Ok(())
    }

    pub async fn set_grants(
        &self,
        host: &McpHost,
        permitted_connection_ids: Vec<String>,
    ) -> Result<(), String> {
        let _transition = self.transition.lock().await;
        self.stop_listener().await;
        host.policy
            .update(|policy| policy.permitted_connection_ids = permitted_connection_ids)
            .map_err(|error| error.to_string())?;
        self.start_enabled(host).await;
        Ok(())
    }

    pub async fn set_local_launch_enabled(
        &self,
        host: &McpHost,
        enabled: bool,
    ) -> Result<(), String> {
        host.policy
            .update(|policy| policy.local_launch_enabled = enabled)
            .map_err(|error| error.to_string())
    }

    pub async fn replace_token(&self, host: &McpHost) -> Result<(), String> {
        let _transition = self.transition.lock().await;
        let token = self
            .replace_with(|| async {
                tokio::task::spawn_blocking(super::token::replace)
                    .await
                    .map_err(|_| "MCP token replacement task failed".to_string())?
                    .map_err(|_| "Cannot replace MCP token in Keychain; MCP is stopped".to_string())
            })
            .await?;
        if self.prepare(host.policy.get().enabled).await {
            let tools = host.tools();
            self.start_with(Ok(token), |token| async move {
                McpListener::bind_at(
                    super::transport::DESKTOP_HOST.parse().unwrap(),
                    token,
                    Some(tools),
                )
                .await
                .map_err(|error| error.to_string())
            })
            .await;
        }
        Ok(())
    }

    pub async fn retry(&self, host: &McpHost) -> Result<(), String> {
        self.start(host).await;
        Ok(())
    }

    pub async fn status(&self) -> McpStatus {
        self.inner.lock().await.status()
    }

    pub async fn token(&self) -> Result<String, String> {
        self.inner
            .lock()
            .await
            .token()
            .map(str::to_owned)
            .ok_or_else(|| "MCP token is unavailable".into())
    }
}

pub fn endpoint() -> String {
    ENDPOINT.into()
}

pub fn executable_path() -> Result<String, String> {
    let path = std::env::current_exe().map_err(|error| error.to_string())?;
    path.into_os_string()
        .into_string()
        .map_err(|_| "Esploro executable path is not valid UTF-8".into())
}

pub fn load_or_create_token() -> Result<String, AppError> {
    super::token::load_or_create().map_err(AppError::from)
}
