use crate::{commands::connections, AppError, ConnectionProfile, DriverSession, Sessions};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};

use super::{
    activity::ActivityStore,
    local::LocalRequest,
    policy::{McpPolicy, PolicyStore},
};

pub(super) type PasswordLookup = dyn Fn(&str) -> Result<String, AppError> + Send + Sync;
type ActivityChanged = dyn Fn(&ActivityStore) + Send + Sync;

pub struct ToolState {
    pub directory: PathBuf,
    pub policy: Arc<PolicyStore>,
    pub activity: Arc<ActivityStore>,
    pub sessions: Arc<Sessions>,
    pub password: Arc<PasswordLookup>,
    pub activity_changed: Option<Box<ActivityChanged>>,
}

impl ToolState {
    fn policy(&self, local: Option<&LocalRequest>) -> McpPolicy {
        local.map_or_else(|| self.policy.get(), LocalRequest::policy)
    }

    async fn driver(
        &self,
        profile: &ConnectionProfile,
        local: Option<&LocalRequest>,
    ) -> Result<DriverSession, AppError> {
        let sessions = local.map_or(self.sessions.as_ref(), LocalRequest::sessions);
        let id = &profile.id;
        authorize(&self.policy(local), id)?;
        let session = connections::ensure_session(profile, sessions, async |id| {
            authorize(&self.policy(local), id)?;
            let lookup = self.password.clone();
            let profile_id = id.to_owned();
            let password = tokio::task::spawn_blocking(move || lookup(&profile_id))
                .await
                .map_err(|_| AppError::Connection("Credential lookup failed".into()))??;
            authorize(&self.policy(local), id)?;
            Ok(password)
        })
        .await?;
        let sessions = sessions.lock().await;
        authorize(&self.policy(local), id)?;
        sessions
            .get(&session)
            .map(|info| info.driver.clone())
            .ok_or_else(|| AppError::Connection("Session not found".into()))
    }

    fn notify_activity(&self) {
        if let Some(notify) = &self.activity_changed {
            notify(&self.activity);
        }
    }
}

fn authorize(policy: &McpPolicy, id: &str) -> Result<(), AppError> {
    if policy.permits(id) {
        Ok(())
    } else {
        Err(unavailable())
    }
}

fn unavailable() -> AppError {
    AppError::Connection(
        "Connection unavailable. Use list_connections to select an available profile.".into(),
    )
}

pub fn definitions() -> Value {
    json!([
        {"name":"list_connections","description":"List permitted saved connection identifiers and labels without credentials. Does not connect to databases.","inputSchema":{"type":"object","properties":{},"additionalProperties":false}},
        {"name":"execute_query","description":"Execute one read-only SELECT, including CTEs, joins, subqueries and set operations. Supports identifiers, literals, ordinary operators, predicates and CASE. Only unqualified count, sum, avg, min, max, abs, round, lower, upper, length, coalesce and nullif functions are allowed. No writes, casts, table functions, locks, executable comments or multiple statements. Other expressions fail closed. Results are bounded; busy errors are retryable.","inputSchema":{"type":"object","properties":{"connectionId":{"type":"string","minLength":1},"sql":{"type":"string","minLength":1}},"required":["connectionId","sql"],"additionalProperties":false}},
        {"name":"inspect_schema","description":"Page schemas with connectionId, tables/views with schema, or columns with schema and object. Stable name order; concurrent DDL may change pages. Results include truncated, truncationReasons, omittedEntries and nextCursor. Oversized entries are omitted with advancing continuation. Cursors are opaque, target-bound and expire on restart or cache eviction. Payloads are capped at 256,000 UTF-8 bytes.","inputSchema":{"type":"object","properties":{"connectionId":{"type":"string","minLength":1},"schema":{"type":"string","minLength":1},"object":{"type":"string","minLength":1},"limit":{"type":"integer","minimum":1,"maximum":100,"default":50},"cursor":{"type":"string"}},"required":["connectionId"],"additionalProperties":false}}
    ])
}

fn discovery(profiles: &[ConnectionProfile], policy: &McpPolicy) -> Value {
    Value::Array(
        profiles
            .iter()
            .filter(|p| policy.permits(&p.id))
            .map(|p| json!({"connectionId":p.id,"label":p.display_name}))
            .collect(),
    )
}

async fn inspect(
    profiles: &[ConnectionProfile],
    arguments: &Value,
    state: &ToolState,
    local: Option<&LocalRequest>,
) -> Result<Value, AppError> {
    let request =
        super::inspect::Request::parse(arguments).map_err(|e| AppError::Validation(e.into()))?;
    let id = arguments["connectionId"].as_str().unwrap();
    authorize(&state.policy(local), id)?;
    let profile = profiles
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(unavailable)?;
    let result = async {
        let driver = state.driver(profile, local).await?;
        request.execute(&driver).await
    }
    .await;
    authorize(&state.policy(local), id)?;
    result.map_err(|error| {
        AppError::Connection(format!("Cannot inspect connection {id}: {error}. Check the database availability and host/port settings."))
    })
}

pub(crate) async fn call_cancellable(
    state: Option<&ToolState>,
    name: &str,
    arguments: &Value,
    mut cancelled: tokio::sync::watch::Receiver<bool>,
    local: Option<&LocalRequest>,
) -> Result<Value, &'static str> {
    tokio::select! {
        biased;
        _ = cancelled.changed() => Err("Request cancelled"),
        _ = async {
            match local {
                Some(local) => local.cancelled().await,
                None => std::future::pending().await,
            }
        } => Err("Request cancelled"),
        result = call_with_policy(state, name, arguments, local) => {
            if local.is_some_and(LocalRequest::is_cancelled) {
                Err("Request cancelled")
            } else {
                result
            }
        },
    }
}

#[cfg(test)]
async fn call(
    state: Option<&ToolState>,
    name: &str,
    arguments: &Value,
) -> Result<Value, &'static str> {
    call_with_policy(state, name, arguments, None).await
}

fn tool_error(error: AppError) -> Value {
    let text = error.to_string();
    json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": {
            "error": text,
            "kind": error.kind(),
            "retryable": matches!(error, AppError::McpBusy),
        },
        "isError": true
    })
}

async fn call_with_policy(
    state: Option<&ToolState>,
    name: &str,
    arguments: &Value,
    local: Option<&LocalRequest>,
) -> Result<Value, &'static str> {
    let deadline = tokio::time::Instant::now() + super::QUERY_TIMEOUT;
    let valid = arguments.as_object().is_some_and(|args| match name {
        "list_connections" => args.is_empty(),
        "inspect_schema" => super::inspect::Request::parse(arguments).is_ok(),
        "execute_query" => {
            args.len() == 2
                && args
                    .get("sql")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
                && args
                    .get("connectionId")
                    .and_then(Value::as_str)
                    .is_some_and(|s| !s.is_empty())
        }
        _ => false,
    });
    if !valid {
        return Err("Unknown tool or invalid arguments");
    }
    if state.is_some() && matches!(name, "inspect_schema" | "execute_query") {
        if let Some(local) = local {
            if let Err(error) =
                authorize(&local.policy(), arguments["connectionId"].as_str().unwrap())
            {
                return Ok(tool_error(error));
            }
        }
        return Ok(super::database_request(deadline, async |deadline| {
            call_until(state, name, arguments, deadline, local)
                .await
                .map_err(|e| AppError::Validation(e.into()))
        })
        .await
        .unwrap_or_else(tool_error));
    }
    call_until(state, name, arguments, deadline, local).await
}

struct QueryAttempt<'a> {
    state: &'a ToolState,
    id: Option<String>,
    started: std::time::Instant,
}

impl Drop for QueryAttempt<'_> {
    fn drop(&mut self) {
        if let Some(id) = &self.id {
            self.state
                .activity
                .interrupt(id, self.started.elapsed().as_millis() as u64);
            self.state.notify_activity();
        }
    }
}

async fn call_until(
    state: Option<&ToolState>,
    name: &str,
    arguments: &Value,
    deadline: tokio::time::Instant,
    local: Option<&LocalRequest>,
) -> Result<Value, &'static str> {
    let mut activity = None;
    let started = std::time::Instant::now();
    let result = async {
        let state =
            state.ok_or_else(|| AppError::Connection("Application is unavailable".into()))?;
        let policy = state.policy(local);
        if name != "list_connections" {
            authorize(&policy, arguments["connectionId"].as_str().unwrap())?;
        } else if local.is_some() && !policy.enabled {
            return Ok(json!([]));
        }
        let profiles = connections::load_profiles(&state.directory).await;
        if name == "execute_query" {
            let id = arguments["connectionId"].as_str().unwrap();
            let label = profiles
                .as_ref()
                .ok()
                .and_then(|profiles| profiles.iter().find(|p| p.id == id))
                .map(|p| p.display_name.clone());
            activity = state
                .activity
                .begin(id, label, arguments["sql"].as_str().unwrap())
                .ok()
                .map(|id| QueryAttempt {
                    state,
                    id: Some(id),
                    started,
                });
            state.notify_activity();
        }
        let profiles = profiles?;
        match name {
            "list_connections" => Ok(discovery(&profiles, &state.policy(local))),
            "execute_query" => {
                let id = arguments["connectionId"].as_str().unwrap();
                let profile = profiles
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or_else(unavailable)?;
                super::validate_sql(
                    arguments["sql"].as_str().unwrap(),
                    match profile.driver {
                        connections::DbDriver::Postgres => super::SqlDialect::Postgres,
                        connections::DbDriver::Mysql => super::SqlDialect::Mysql,
                    },
                )
                .map_err(AppError::Validation)?;
                let driver = state.driver(profile, local).await?;
                super::query::execute_until(&driver, arguments["sql"].as_str().unwrap(), deadline)
                    .await
            }
            _ => inspect(&profiles, arguments, state, local).await,
        }
    }
    .await;
    if let Some(mut attempt) = activity {
        let id = attempt.id.take().unwrap();
        let _ = attempt
            .state
            .activity
            .finish(&id, started.elapsed().as_millis() as u64, &result);
        attempt.state.notify_activity();
    }
    Ok(match result {
        Ok(value) => {
            json!({"content":[{"type":"text","text":value.to_string()}],"structuredContent": if name == "list_connections" { json!({"connections":value}) } else { value },"isError":false})
        }
        Err(error) => tool_error(error),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_capacity_rejections_advise_retry() {
        for (error, kind, retryable) in [
            (AppError::McpBusy, "Busy", true),
            (
                AppError::Connection("busy: database unavailable".into()),
                "Connection",
                false,
            ),
            (
                AppError::McpTimeout("Query timed out".into()),
                "Timeout",
                false,
            ),
            (
                AppError::Validation("Invalid query".into()),
                "Validation",
                false,
            ),
        ] {
            let text = error.to_string();
            let response = tool_error(error);
            assert_eq!(response["isError"], true);
            assert_eq!(response["structuredContent"]["error"], text);
            assert_eq!(response["structuredContent"]["kind"], kind);
            assert_eq!(response["structuredContent"]["retryable"], retryable);
        }
    }

    fn tool_state(
        grants: &[&str],
        password: impl Fn(&str) -> Result<String, AppError> + Send + Sync + 'static,
    ) -> ToolState {
        let directory =
            std::env::temp_dir().join(format!("esploro-tools-{}", uuid::Uuid::new_v4()));
        let policy = PolicyStore::open(directory.join("policy.json"));
        policy
            .save(super::super::policy::McpPolicy {
                enabled: true,
                permitted_connection_ids: grants.iter().map(|id| (*id).into()).collect(),
                ..Default::default()
            })
            .unwrap();
        ToolState {
            policy: Arc::new(policy),
            activity: Arc::new(ActivityStore::open(directory.join("history.json"))),
            directory,
            sessions: Arc::default(),
            password: Arc::new(password),
            activity_changed: None,
        }
    }

    fn profile(driver: &str) -> ConnectionProfile {
        serde_json::from_value(json!({"id":uuid::Uuid::new_v4().to_string(),"displayName":"Local database","color":null,"folder":null,"driver":driver,"host":"127.0.0.1","port":1,"socketPath":null,"database":"app","username":"secret-user","sslMode":"disable","createdAt":"","updatedAt":""})).unwrap()
    }

    #[tokio::test]
    async fn tools_load_profiles_and_authorize_before_credentials_without_tauri() {
        let granted = profile("postgres");
        let denied = profile("mysql");
        let lookups = Arc::new(std::sync::Mutex::new(Vec::new()));
        let observed = lookups.clone();
        let state = tool_state(&[&granted.id, "missing"], move |id| {
            observed.lock().unwrap().push(id.to_owned());
            Err(AppError::Connection("Fixture lookup reached".into()))
        });
        std::fs::write(
            state.directory.join("connections.json"),
            serde_json::to_vec(&[&granted, &denied]).unwrap(),
        )
        .unwrap();
        let result = call(Some(&state), "list_connections", &json!({}))
            .await
            .unwrap();
        assert_eq!(result["isError"], false);
        assert_eq!(
            result["structuredContent"]["connections"],
            json!([
                {"connectionId":granted.id,"label":granted.display_name}
            ])
        );
        assert!(lookups.lock().unwrap().is_empty());
        for name in ["inspect_schema", "execute_query"] {
            for id in [&denied.id[..], "missing"] {
                let mut args = json!({"connectionId":id});
                if name == "execute_query" {
                    args["sql"] = json!("SELECT 1");
                }
                let result = call(Some(&state), name, &args).await.unwrap();
                assert_eq!(result["isError"], true);
                assert_eq!(
                    result["structuredContent"]["error"],
                    unavailable().to_string()
                );
            }
        }
        assert!(lookups.lock().unwrap().is_empty());
        for (name, args) in [
            ("inspect_schema", json!({"connectionId":granted.id})),
            (
                "execute_query",
                json!({"connectionId":granted.id,"sql":"SELECT 1"}),
            ),
        ] {
            let result = call(Some(&state), name, &args).await.unwrap();
            assert_eq!(result["isError"], true);
            assert!(result["structuredContent"]["error"]
                .as_str()
                .unwrap()
                .contains("Fixture lookup reached"));
        }
        assert_eq!(*lookups.lock().unwrap(), [granted.id.clone(), granted.id]);
        assert!(state.sessions.lock().await.is_empty());
        std::fs::remove_dir_all(&state.directory).unwrap();
    }

    #[tokio::test]
    async fn inspection_reports_missing_keychain_credentials_without_sessions() {
        for driver in ["postgres", "mysql"] {
            let profile = profile(driver);
            let state = tool_state(&[&profile.id], connections::lookup_password);
            let error = inspect(
                std::slice::from_ref(&profile),
                &json!({"connectionId":profile.id}),
                &state,
                None,
            )
            .await
            .unwrap_err()
            .to_string();
            assert!(
                error.contains("Credentials unavailable") && error.contains("Keychain"),
                "{error}"
            );
            assert!(state.sessions.lock().await.is_empty());
            std::fs::remove_dir_all(&state.directory).unwrap();
        }
    }

    #[tokio::test]
    async fn inspection_reports_unreachable_databases_for_both_drivers() {
        let reserved = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = reserved.local_addr().unwrap().port();
        drop(reserved);
        for driver in ["postgres", "mysql"] {
            let mut profile = profile(driver);
            profile.port = port;
            let state = tool_state(&[&profile.id], |_| panic!("must reuse session"));
            let pool = if driver == "postgres" {
                let mut config = deadpool_postgres::Config::new();
                config.host = profile.host.clone();
                config.port = Some(port);
                config.dbname = Some(profile.database.clone());
                config.user = Some(profile.username.clone());
                crate::DriverSession::Postgres(std::sync::Arc::new(
                    config
                        .create_pool(
                            Some(deadpool_postgres::Runtime::Tokio1),
                            tokio_postgres::NoTls,
                        )
                        .unwrap(),
                ))
            } else {
                crate::DriverSession::Mysql(std::sync::Arc::new(mysql_async::Pool::new(
                    mysql_async::OptsBuilder::default()
                        .ip_or_hostname("127.0.0.1")
                        .tcp_port(port),
                )))
            };
            state.sessions.lock().await.insert(
                "existing".into(),
                crate::SessionInfo {
                    driver: pool,
                    connection_id: profile.id.clone(),
                    profile_key: serde_json::to_string(&profile).unwrap(),
                },
            );
            let error = inspect(
                std::slice::from_ref(&profile),
                &json!({"connectionId":profile.id}),
                &state,
                None,
            )
            .await
            .unwrap_err()
            .to_string();
            assert!(error.to_lowercase().contains("refused"), "{error}");
            assert!(
                error.contains("host/port") && error.contains(&profile.id),
                "{error}"
            );
            assert_eq!(state.sessions.lock().await.len(), 1);
            std::fs::remove_dir_all(&state.directory).unwrap();
        }
    }
}
