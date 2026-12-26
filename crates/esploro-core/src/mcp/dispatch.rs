use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use tokio::sync::watch;

pub const PROTOCOL_VERSION: &str = "2025-06-18";

#[derive(Default)]
pub(crate) struct Caller {
    requests: Mutex<Requests>,
}

#[derive(Default)]
struct Requests {
    active: HashMap<String, watch::Sender<bool>>,
    stopped: bool,
}

struct ActiveRequest {
    caller: Arc<Caller>,
    key: String,
}

impl Drop for ActiveRequest {
    fn drop(&mut self) {
        self.caller
            .requests
            .lock()
            .unwrap()
            .active
            .remove(&self.key);
    }
}

impl Caller {
    pub(crate) fn stop(&self) {
        self.cancel(None);
    }

    fn cancel(&self, key: Option<&str>) {
        let mut requests = self.requests.lock().unwrap();
        if let Some(key) = key {
            if let Some(signal) = requests.active.get(key) {
                signal.send_replace(true);
            }
        } else {
            requests.stopped = true;
            for signal in requests.active.values() {
                signal.send_replace(true);
            }
        }
    }

    fn register(
        self: &Arc<Self>,
        id: &Value,
    ) -> Result<(ActiveRequest, watch::Receiver<bool>), Outcome> {
        let key = id.to_string();
        let mut requests = self.requests.lock().unwrap();
        if requests.stopped {
            return Err(Outcome::Stopped);
        }
        if requests.active.contains_key(&key) {
            return Err(Outcome::Response(error(
                id.clone(),
                -32600,
                "Duplicate active request ID",
            )));
        }
        let (signal, cancelled) = watch::channel(false);
        requests.active.insert(key.clone(), signal);
        Ok((
            ActiveRequest {
                caller: self.clone(),
                key,
            },
            cancelled,
        ))
    }
}

pub(crate) struct Message(Value);
impl Message {
    pub(crate) fn method(&self) -> &str {
        self.0["method"].as_str().unwrap()
    }

    #[cfg(target_os = "macos")]
    pub(super) fn id(&self) -> Option<&Value> {
        self.0.get("id")
    }
}

pub(crate) fn parse(bytes: &[u8]) -> Result<Message, Value> {
    let message: Value = match serde_json::from_slice(bytes) {
        Ok(message) => message,
        Err(_) => return Err(error(Value::Null, -32700, "Parse error")),
    };
    let id = message.get("id");
    let valid_id =
        id.is_none_or(|id| id.is_string() || id.as_i64().is_some() || id.as_u64().is_some());
    let method = message.get("method").and_then(Value::as_str);
    if !message.is_object()
        || message["jsonrpc"] != "2.0"
        || !valid_id
        || method.is_none()
        || message.get("result").is_some()
        || message.get("error").is_some()
        || message
            .get("params")
            .is_some_and(|params| !params.is_object())
    {
        return Err(error(Value::Null, -32600, "Invalid Request"));
    }
    Ok(Message(message))
}

pub(crate) enum Outcome {
    Response(Value),
    Notification,
    Stopped,
}

pub(crate) async fn dispatch(
    message: Message,
    caller: &Arc<Caller>,
    tools: Option<&Arc<super::tools::ToolState>>,
) -> Outcome {
    dispatch_with_policy(message, caller, tools, None).await
}

pub(super) async fn dispatch_with_policy(
    message: Message,
    caller: &Arc<Caller>,
    tools: Option<&Arc<super::tools::ToolState>>,
    local: Option<super::local::LocalRequest>,
) -> Outcome {
    let method = message.method();
    let message = &message.0;
    let id = message.get("id").cloned();
    let Some(id) = id else {
        if method == "initialize" {
            return Outcome::Response(error(Value::Null, -32600, "Invalid Request"));
        }
        if method == "notifications/cancelled" {
            if let Some(request_id) = message["params"].get("requestId") {
                caller.cancel(Some(&request_id.to_string()));
            }
        }
        return Outcome::Notification;
    };
    let (active, cancelled) = match caller.register(&id) {
        Ok(request) => request,
        Err(outcome) => return outcome,
    };
    let params = &message["params"];
    let result = match method {
        "initialize" => {
            if !params["protocolVersion"].is_string()
                || !params["capabilities"].is_object()
                || !params["clientInfo"]["name"].is_string()
                || !params["clientInfo"]["version"].is_string()
            {
                return Outcome::Response(error(id, -32602, "Invalid params"));
            }
            json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {"tools": {}},
                "serverInfo": {"name": "esploro", "version": env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => {
            if params
                .get("cursor")
                .is_some_and(|cursor| !cursor.is_string())
            {
                return Outcome::Response(error(id, -32602, "Invalid params"));
            }
            json!({"tools": super::tools::definitions()})
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Outcome::Response(error(id, -32602, "Invalid params"));
            };
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let tools = tools.cloned();
            let name = name.to_string();
            let work = tokio::spawn(async move {
                let _active = active;
                let work = super::tools::call_cancellable(
                    tools.as_deref(),
                    &name,
                    &arguments,
                    cancelled,
                    local.as_ref(),
                );
                match &local {
                    Some(local) => {
                        crate::db::CLEANUP
                            .scope(local.cleanup().clone(), work)
                            .await
                    }
                    None => work.await,
                }
            });
            match work.await {
                Ok(Ok(result)) => result,
                Ok(Err(message)) => {
                    return Outcome::Response(error(
                        id,
                        if message == "Request cancelled" {
                            -32800
                        } else {
                            -32602
                        },
                        message,
                    ))
                }
                Err(_) => return Outcome::Response(error(id, -32603, "Request failed")),
            }
        }
        _ => return Outcome::Response(error(id, -32601, "Method not found")),
    };
    Outcome::Response(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

pub(super) fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::{
        activity::ActivityStore,
        policy::{McpPolicy, PolicyStore},
        ToolState,
    };

    async fn send(caller: &Arc<Caller>, tools: Option<&Arc<ToolState>>, message: Value) -> Outcome {
        dispatch(
            parse(&serde_json::to_vec(&message).unwrap()).unwrap(),
            caller,
            tools,
        )
        .await
    }

    fn reply(outcome: Outcome) -> Value {
        match outcome {
            Outcome::Response(value) => value,
            _ => panic!("expected a JSON-RPC response"),
        }
    }

    #[tokio::test]
    async fn parses_and_dispatches_without_http() {
        let caller = Arc::default();
        assert_eq!(parse(b"{").err().unwrap()["error"]["code"], -32700);
        for id in [Value::Null, json!(true), json!(1.5), json!([]), json!({})] {
            let message = json!({"jsonrpc":"2.0","id":id,"method":"ping"});
            assert_eq!(
                parse(&serde_json::to_vec(&message).unwrap()).err().unwrap()["error"]["code"],
                -32600
            );
        }
        let initialized = reply(send(&caller, None, json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}})).await);
        assert_eq!(initialized["result"]["protocolVersion"], PROTOCOL_VERSION);
        let listed = reply(
            send(
                &caller,
                None,
                json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
            )
            .await,
        );
        assert_eq!(
            listed["result"]["tools"],
            json!(super::super::tools::definitions())
        );
        assert!(matches!(
            send(
                &caller,
                None,
                json!({"jsonrpc":"2.0","method":"notifications/initialized"})
            )
            .await,
            Outcome::Notification
        ));
    }

    #[tokio::test]
    async fn discovers_granted_connections_and_scopes_cancellation() {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let policy = PolicyStore::open(directory.join("policy.json"));
        policy
            .save(McpPolicy {
                enabled: true,
                permitted_connection_ids: vec!["saved".into()],
                ..Default::default()
            })
            .unwrap();
        std::fs::write(directory.join("connections.json"), br#"[{"id":"saved","displayName":"Saved","driver":"postgres","host":"127.0.0.1","port":1,"database":"test","username":"test","sslMode":"disable","createdAt":"","updatedAt":""}]"#).unwrap();
        let tools = Arc::new(ToolState {
            policy: Arc::new(policy),
            activity: Arc::new(ActivityStore::open(directory.join("activity.json"))),
            directory: directory.clone(),
            sessions: Arc::default(),
            password: Arc::new(|_| panic!("unexpected credential lookup")),
            activity_changed: None,
        });
        let caller = Arc::default();
        let other = Arc::default();
        let discovery = reply(send(&caller, Some(&tools), json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_connections"}})).await);
        assert_eq!(
            discovery["result"]["structuredContent"]["connections"],
            json!([{"connectionId":"saved","label":"Saved"}])
        );
        let (active, cancelled) = caller.register(&json!(1)).ok().unwrap();
        let ping = json!({"jsonrpc":"2.0","id":1,"method":"ping"});
        assert_eq!(
            reply(send(&caller, None, ping.clone()).await)["error"]["code"],
            -32600
        );
        assert_eq!(
            reply(send(&other, None, ping.clone()).await)["result"],
            json!({})
        );
        let mut string_ping = ping.clone();
        string_ping["id"] = json!("1");
        assert_eq!(
            reply(send(&caller, None, string_ping).await)["result"],
            json!({})
        );
        let cancel = |id| json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}});
        assert!(matches!(
            send(&other, None, cancel(json!(1))).await,
            Outcome::Notification
        ));
        assert!(matches!(
            send(&caller, None, cancel(json!("1"))).await,
            Outcome::Notification
        ));
        assert_eq!(
            reply(send(&caller, None, ping.clone()).await)["error"]["code"],
            -32600
        );
        assert!(!*cancelled.borrow());
        assert!(matches!(
            send(&caller, None, cancel(json!(1))).await,
            Outcome::Notification
        ));
        assert!(*cancelled.borrow());
        drop(active);
        assert_eq!(reply(send(&caller, None, ping).await)["result"], json!({}));
        std::fs::remove_dir_all(directory).unwrap();
    }
}
