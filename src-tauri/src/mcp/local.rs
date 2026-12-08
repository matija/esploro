use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::Value;
use tokio::{sync::watch, task::JoinHandle};
use tokio_util::task::TaskTracker;

use super::{
    dispatch::{self, Caller, Outcome},
    policy::{read_policy, McpPolicy},
    ToolState,
};
use crate::Sessions;

pub struct LocalDispatcher {
    policy: Arc<LocalPolicy>,
    caller: Arc<Caller>,
    watcher: JoinHandle<()>,
}

struct LocalPolicy {
    path: PathBuf,
    epoch: Mutex<Arc<Epoch>>,
    cleanup: TaskTracker,
}

#[derive(Default)]
struct Epoch {
    revision: Option<String>,
    sessions: Sessions,
    cancelled: watch::Sender<bool>,
}

#[derive(Clone)]
pub(super) struct LocalRequest {
    policy: Arc<LocalPolicy>,
    epoch: Arc<Epoch>,
}

impl LocalPolicy {
    fn refresh(&self, epoch: &mut Arc<Epoch>) -> McpPolicy {
        let mut policy = read_policy(&self.path).unwrap_or_default();
        if policy.revision != epoch.revision {
            epoch.cancelled.send_replace(true);
            *epoch = Arc::new(Epoch {
                revision: policy.revision.clone(),
                ..Epoch::default()
            });
        }
        policy.enabled &= policy.local_launch_enabled && policy.revision.is_some();
        policy
    }
}

impl LocalRequest {
    pub(super) fn policy(&self) -> McpPolicy {
        let mut epoch = self.policy.epoch.lock().unwrap();
        let policy = self.policy.refresh(&mut epoch);
        if Arc::ptr_eq(&self.epoch, &epoch) {
            policy
        } else {
            McpPolicy::default()
        }
    }

    fn queue(&self, reply: Value, queue: impl FnOnce(Value)) {
        let mut epoch = self.policy.epoch.lock().unwrap();
        self.policy.refresh(&mut epoch);
        if Arc::ptr_eq(&self.epoch, &epoch) {
            queue(reply);
        }
    }

    pub(super) fn sessions(&self) -> &Sessions {
        &self.epoch.sessions
    }

    pub(super) async fn cancelled(&self) {
        let mut signal = self.epoch.cancelled.subscribe();
        let _ = signal.wait_for(|cancelled| *cancelled).await;
    }

    pub(super) fn is_cancelled(&self) -> bool {
        *self.epoch.cancelled.borrow()
    }

    pub(super) fn cleanup(&self) -> &TaskTracker {
        &self.policy.cleanup
    }
}

impl LocalDispatcher {
    pub fn new(path: PathBuf) -> Self {
        let policy = Arc::new(LocalPolicy {
            path,
            epoch: Mutex::default(),
            cleanup: TaskTracker::new(),
        });
        let watcher = tokio::spawn({
            let policy = policy.clone();
            async move {
                let mut timer = tokio::time::interval(Duration::from_millis(250));
                timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    timer.tick().await;
                    policy.refresh(&mut policy.epoch.lock().unwrap());
                }
            }
        });
        Self {
            policy,
            watcher,
            caller: Arc::default(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.policy
            .refresh(&mut self.policy.epoch.lock().unwrap())
            .enabled
    }

    fn request(&self) -> LocalRequest {
        let mut epoch = self.policy.epoch.lock().unwrap();
        self.policy.refresh(&mut epoch);
        LocalRequest {
            policy: self.policy.clone(),
            epoch: epoch.clone(),
        }
    }

    pub async fn dispatch(&self, bytes: &[u8], tools: &Arc<ToolState>, queue: impl FnOnce(Value)) {
        let message = match dispatch::parse(bytes) {
            Ok(message) => message,
            Err(error) => return queue(error),
        };
        self.dispatch_message(message, tools, queue).await;
    }

    pub(super) async fn dispatch_message(
        &self,
        message: dispatch::Message,
        tools: &Arc<ToolState>,
        queue: impl FnOnce(Value),
    ) {
        let request = (message.method() == "tools/call").then(|| self.request());
        if let Outcome::Response(reply) =
            dispatch::dispatch_with_policy(message, &self.caller, Some(tools), request.clone())
                .await
        {
            if let Some(request) = request.filter(|_| reply.get("result").is_some()) {
                request.queue(reply, queue);
            } else {
                queue(reply);
            }
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn stop(&self) {
        self.caller.stop();
    }

    #[cfg(target_os = "macos")]
    pub(super) async fn wait_for_cleanup(&self) {
        self.policy.cleanup.close();
        self.policy.cleanup.wait().await;
    }
}

impl Drop for LocalDispatcher {
    fn drop(&mut self) {
        self.caller.stop();
        self.watcher.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::{
        activity::{ActivityStatus, ActivityStore},
        policy::PolicyStore,
    };
    use serde_json::json;

    async fn call(
        local: &LocalDispatcher,
        tools: &Arc<ToolState>,
        name: &str,
        arguments: Value,
    ) -> Option<Value> {
        let mut reply = None;
        let message = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":arguments}});
        local
            .dispatch(message.to_string().as_bytes(), tools, |value| {
                reply = Some(value)
            })
            .await;
        reply
    }

    #[tokio::test]
    async fn local_policy_transitions_cancel_work_and_drop_only_local_pools() {
        let _guard = crate::mcp::CANCELLATION_TESTS.lock().await;
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let path = directory.join("mcp_policy.json");
        let writer = Arc::new(PolicyStore::open(path.clone()));
        let grant = |policy: &mut McpPolicy| policy.permitted_connection_ids = vec!["saved".into()];
        writer
            .update(|policy| {
                policy.enabled = true;
                grant(policy);
            })
            .unwrap();
        std::fs::write(directory.join("connections.json"), br#"[{"id":"saved","displayName":"Saved","driver":"postgres","host":"127.0.0.1","port":1,"database":"test","username":"test","sslMode":"disable","createdAt":"","updatedAt":""}]"#).unwrap();
        let tools = Arc::new(ToolState {
            directory: directory.clone(),
            policy: writer.clone(),
            activity: Arc::new(ActivityStore::open(directory.join("activity.json"))),
            sessions: Arc::default(),
            password: Arc::new(|_| panic!("unexpected credential lookup")),
            activity_changed: None,
        });
        let local = Arc::new(LocalDispatcher::new(path.clone()));
        let reader = LocalDispatcher::new(path.clone());
        let connections =
            |reply: Value| reply["result"]["structuredContent"]["connections"].clone();
        let discover = || call(&local, &tools, "list_connections", json!({}));
        assert!(!local.enabled());
        assert_eq!(connections(discover().await.unwrap()), json!([]));
        assert!(writer.permits("saved"));
        writer
            .update(|policy| policy.local_launch_enabled = true)
            .unwrap();
        assert!(local.enabled());
        assert_eq!(
            connections(discover().await.unwrap()),
            json!([{"connectionId":"saved","label":"Saved"}])
        );

        let desktop_pool = deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(
            tokio_postgres::Config::new(),
            tokio_postgres::NoTls,
        ))
        .build()
        .unwrap();
        tools.sessions.lock().await.insert(
            "desktop".into(),
            crate::SessionInfo {
                driver: crate::DriverSession::Postgres(Arc::new(desktop_pool)),
                connection_id: "saved".into(),
                profile_key: String::new(),
            },
        );
        for change in [
            "revoke",
            "regrant",
            "local-off",
            "disable",
            "missing",
            "invalid",
        ] {
            writer
                .update(|policy| {
                    policy.enabled = true;
                    policy.local_launch_enabled = true;
                    grant(policy);
                })
                .unwrap();
            assert!(local.enabled());
            let epoch = local.policy.epoch.lock().unwrap().clone();
            let pool = Arc::new(
                deadpool_postgres::Pool::builder(deadpool_postgres::Manager::new(
                    tokio_postgres::Config::new(),
                    tokio_postgres::NoTls,
                ))
                .build()
                .unwrap(),
            );
            let weak_pool = Arc::downgrade(&pool);
            let mut sessions = epoch.sessions.lock().await;
            sessions.insert(
                "local".into(),
                crate::SessionInfo {
                    driver: crate::DriverSession::Postgres(pool),
                    connection_id: "saved".into(),
                    profile_key: String::new(),
                },
            );
            let desktop_sessions = tools.sessions.lock().await;
            let work = tokio::spawn({
                let (local, tools) = (local.clone(), tools.clone());
                async move {
                    call(
                        &local,
                        &tools,
                        "execute_query",
                        json!({"connectionId":"saved","sql":"SELECT 1"}),
                    )
                    .await
                }
            });
            tokio::time::timeout(Duration::from_secs(1), async {
                while !tools
                    .activity
                    .history()
                    .iter()
                    .any(|entry| entry.status == ActivityStatus::Running)
                {
                    assert!(!work.is_finished());
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
            match change {
                "local-off" => writer
                    .update(|policy| policy.local_launch_enabled = false)
                    .unwrap(),
                "disable" => writer.update(|policy| policy.enabled = false).unwrap(),
                "missing" => std::fs::remove_file(&path).unwrap(),
                "invalid" => std::fs::write(&path, "{").unwrap(),
                _ => {
                    writer
                        .update(|policy| policy.permitted_connection_ids.clear())
                        .unwrap();
                    if change == "regrant" {
                        writer.update(grant).unwrap();
                    }
                }
            }
            let updated = tokio::time::Instant::now();
            if change != "regrant" {
                assert_eq!(
                    connections(
                        call(&reader, &tools, "list_connections", json!({}))
                            .await
                            .unwrap()
                    ),
                    json!([])
                );
                for (name, args) in [
                    ("inspect_schema", json!({"connectionId":"saved"})),
                    (
                        "execute_query",
                        json!({"connectionId":"saved","sql":"SELECT 1"}),
                    ),
                ] {
                    let reply = call(&reader, &tools, name, args).await.unwrap();
                    assert!(reply["result"]["structuredContent"]["error"]
                        .as_str()
                        .unwrap()
                        .contains("Connection unavailable"));
                }
            }
            let reply = tokio::time::timeout(Duration::from_secs(1), work)
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            assert!(updated.elapsed() < Duration::from_secs(1), "{change}");
            assert_eq!(reply["error"]["code"], -32800, "{change}: {reply}");
            assert_eq!(
                tools.activity.history()[0].status,
                ActivityStatus::Interrupted
            );
            if change == "local-off" || change == "disable" {
                assert_eq!(writer.permits("saved"), change == "local-off");
            }
            assert_eq!(desktop_sessions["desktop"].connection_id, "saved");
            drop(sessions);
            drop(epoch);
            assert!(weak_pool.upgrade().is_none());
        }
        writer.update(grant).unwrap();
        let request = local.request();
        let message = dispatch::parse(br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_connections"}}"#).unwrap();
        let Outcome::Response(reply) = dispatch::dispatch_with_policy(
            message,
            &local.caller,
            Some(&tools),
            Some(request.clone()),
        )
        .await
        else {
            panic!("expected a successful discovery response");
        };
        assert_eq!(
            connections(reply.clone()),
            json!([{"connectionId":"saved","label":"Saved"}])
        );
        writer
            .update(|policy| policy.permitted_connection_ids.clear())
            .unwrap();
        request.queue(reply, |_| panic!("stale result was queued"));
        drop(local);
        std::fs::remove_dir_all(directory).unwrap();
    }
}
