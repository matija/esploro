use super::*;
use serde_json::json;
use std::{
    fs,
    io::{PipeReader, PipeWriter},
    net::TcpListener,
    process::{Child, Command, ExitStatus, Stdio},
    sync::mpsc as sync_channel,
    time::Instant,
};

const WAIT: Duration = Duration::from_secs(8);
const TEST_DIRECTORY: &str = "ESPLORO_STDIO_TEST_DIRECTORY";

struct Fixture(PathBuf);

impl Fixture {
    fn new(port: u16, database: &str, username: &str) -> Self {
        let directory = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        PolicyStore::open(directory.join(POLICY_FILE))
            .update(|policy| {
                policy.enabled = true;
                policy.local_launch_enabled = true;
                policy.permitted_connection_ids.push("saved".into());
            })
            .unwrap();
        fs::write(
            directory.join("connections.json"),
            json!([{
                "id": "saved", "displayName": "Saved", "driver": "postgres",
                "host": "127.0.0.1", "port": port, "database": database,
                "username": username, "sslMode": "disable", "createdAt": "", "updatedAt": ""
            }])
            .to_string(),
        )
        .unwrap();
        Self(directory)
    }

    fn entries(&self) -> Vec<Value> {
        fs::read(self.0.join(ACTIVITY_FILE))
            .ok()
            .map(|bytes| serde_json::from_slice::<Value>(&bytes).unwrap())
            .map(|history| history["entries"].as_array().unwrap().clone())
            .unwrap_or_default()
    }

    fn wait_for_running(&self, count: usize) {
        let started = Instant::now();
        while self
            .entries()
            .iter()
            .filter(|entry| entry["status"] == "running")
            .count()
            != count
        {
            assert!(started.elapsed() < WAIT, "history: {:?}", self.entries());
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn initialize() -> Value {
    json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{
        "protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"pipe-test","version":"1"}
    }})
}

fn initialized() -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/initialized"})
}

fn list(id: u32) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/list"})
}

fn query(id: u32, sql: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{
        "name":"execute_query","arguments":{"connectionId":"saved","sql":sql}
    }})
}

fn cancel(id: u32) -> Value {
    json!({"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":id}})
}

type PipeServer = tokio::task::JoinHandle<Result<(), &'static str>>;

fn pipe_server(
    fixture: &Fixture,
    password: Arc<super::super::tools::PasswordLookup>,
) -> (PipeWriter, PipeReader, PipeServer) {
    let (reader, input) = io::pipe().unwrap();
    let (output, writer) = io::pipe().unwrap();
    let directory = fixture.0.clone();
    let task = tokio::spawn(async move {
        let local = LocalDispatcher::new(directory.join(POLICY_FILE));
        assert!(local.enabled());
        let tools = Arc::new(ToolState {
            policy: Arc::new(PolicyStore::open(directory.join(POLICY_FILE))),
            activity: Arc::new(ActivityStore::open(directory.join(ACTIVITY_FILE))),
            directory,
            sessions: Arc::default(),
            password,
            activity_changed: None,
        });
        serve(&local, &tools, reader, writer, std::future::pending()).await
    });
    (input, output, task)
}

struct Client {
    input: PipeWriter,
    replies: sync_channel::Receiver<Value>,
}

impl Client {
    fn new(input: PipeWriter, output: PipeReader) -> Self {
        let (sender, replies) = sync_channel::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let message: Value = serde_json::from_str(&line.unwrap()).unwrap();
                assert_eq!(message["jsonrpc"], "2.0");
                assert!(message.get("id").is_some());
                assert_ne!(
                    message.get("result").is_some(),
                    message.get("error").is_some()
                );
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        Self { input, replies }
    }

    fn send(&mut self, message: Value) {
        writeln!(self.input, "{message}").unwrap();
    }

    fn reply(&self) -> Value {
        self.replies.recv_timeout(WAIT).unwrap()
    }

    fn handshake(&mut self) {
        self.send(initialize());
        assert_eq!(self.reply()["result"]["protocolVersion"], "2025-06-18");
        self.send(initialized());
    }
}

async fn server_result(task: PipeServer) -> Result<(), &'static str> {
    tokio::time::timeout(WAIT, task).await.unwrap().unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn handshake_and_bounded_frames() {
    let fixture = Fixture::new(1, "test", "test");
    let (input, output, task) = pipe_server(&fixture, Arc::new(|_| panic!("lookup")));
    let mut client = Client::new(input, output);
    client.send(initialized());
    client.send(list(1));
    assert_eq!(client.reply()["error"]["code"], -32002);
    client.send(json!({"jsonrpc":"2.0","id":2,"method":"initialize"}));
    assert_eq!(client.reply()["error"]["code"], -32602);
    client.send(initialize());
    assert_eq!(client.reply()["result"]["protocolVersion"], "2025-06-18");
    client.send(list(3));
    assert_eq!(client.reply()["error"]["code"], -32002);
    client.send(json!({"jsonrpc":"2.0","id":4,"method":"notifications/initialized"}));
    assert_eq!(client.reply()["error"]["code"], -32601);
    client.send(initialized());
    client.send(list(5));
    assert_eq!(
        client.reply()["result"]["tools"],
        super::super::tools::definitions()
    );
    client
        .input
        .write_all(b"{private-input\n\xff\n[]\n")
        .unwrap();
    for code in [-32700, -32700, -32600] {
        let error = client.reply();
        assert_eq!(error["id"], Value::Null);
        assert_eq!(error["error"]["code"], code);
        assert!(!error.to_string().contains("private-input"));
    }
    let mut max = list(6).to_string().into_bytes();
    max.resize(MAX_HTTP_BODY_BYTES, b' ');
    max.push(b'\n');
    client.input.write_all(&max).unwrap();
    assert_eq!(client.reply()["id"], 6);
    client
        .input
        .write_all(&vec![b' '; MAX_HTTP_BODY_BYTES + 1])
        .unwrap();
    assert_eq!(
        server_result(task).await,
        Err("MCP input exceeds the 128 KiB frame limit")
    );
    assert_eq!(
        client.replies.recv_timeout(WAIT),
        Err(sync_channel::RecvTimeoutError::Disconnected)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancellation_eof_and_closed_stdout_interrupt_running_queries() {
    let _guard = crate::mcp::CANCELLATION_TESTS.lock().await;
    let stalled = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = stalled.local_addr().unwrap().port();
    let fixture = Fixture::new(port, "test", "test");
    let (input, output, task) = pipe_server(&fixture, Arc::new(|_| Ok("test".into())));
    let mut client = Client::new(input, output);
    client.handshake();
    client.send(query(1, "SELECT 1"));
    client.send(query(2, "SELECT 2"));
    fixture.wait_for_running(2);
    client.send(query(3, "SELECT 3"));
    let busy = client.reply();
    assert_eq!(busy["id"], 3);
    assert_eq!(busy["result"]["structuredContent"]["retryable"], true);
    let fields = busy["result"]["structuredContent"].as_object().unwrap();
    assert_eq!(fields.len(), 2);
    assert!(fields["error"].as_str().unwrap().starts_with("busy:"));
    client.send(cancel(1));
    let cancelled = client.reply();
    assert_eq!(cancelled["id"], 1);
    assert_eq!(cancelled["error"]["code"], -32800);
    fixture.wait_for_running(1);
    let Client { input, replies } = client;
    drop(input);
    assert_eq!(server_result(task).await, Ok(()));
    assert!(fixture
        .entries()
        .iter()
        .all(|entry| entry["status"] == "interrupted"));
    while replies.recv_timeout(WAIT).is_ok() {}

    let fixture = Fixture::new(port, "test", "test");
    let (mut input, output, task) = pipe_server(&fixture, Arc::new(|_| Ok("test".into())));
    let (sender, response) = sync_channel::channel();
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        let mut line = String::new();
        output.read_line(&mut line).unwrap();
        sender.send((line, output)).unwrap();
    });
    writeln!(input, "{}", initialize()).unwrap();
    let (line, output) = response.recv_timeout(WAIT).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["id"], 0);
    writeln!(input, "{}", initialized()).unwrap();
    writeln!(input, "{}", query(3, "SELECT 3")).unwrap();
    fixture.wait_for_running(1);
    drop(output);
    assert_eq!(server_result(task).await, Ok(()));
    assert_eq!(fixture.entries()[0]["status"], "interrupted");
    drop(input);
}

struct TestChild(Child);

impl TestChild {
    fn wait(&mut self) -> ExitStatus {
        let started = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            assert!(started.elapsed() < WAIT, "child did not exit");
            thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for TestChild {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[test]
fn signals_stop_the_child_with_stdin_open() {
    if let Some(directory) = std::env::var_os(TEST_DIRECTORY) {
        let directory = PathBuf::from(directory);
        let marker = directory.join("credential-lookup-started");
        let outcome = run_with_stdio(
            directory,
            Arc::new(move |_| {
                fs::write(&marker, "").unwrap();
                loop {
                    thread::park();
                }
            }),
        );
        if let Err(error) = outcome {
            eprintln!("{error}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    let child_command = |fixture: &Fixture| {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args([
                "--nocapture",
                "--exact",
                "mcp::stdio::tests::signals_stop_the_child_with_stdin_open",
            ])
            .env(TEST_DIRECTORY, &fixture.0)
            .stdout(Stdio::null());
        command
    };
    let disabled = Fixture::new(1, "test", "test");
    PolicyStore::open(disabled.0.join(POLICY_FILE))
        .update(|policy| policy.local_launch_enabled = false)
        .unwrap();
    let output = child_command(&disabled).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    assert!(
        diagnostic.contains("Local MCP launch is disabled"),
        "{diagnostic}"
    );

    let _occupied = match TcpListener::bind("127.0.0.1:19482") {
        Ok(listener) => Some(listener),
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => None,
        Err(error) => panic!("Cannot occupy the HTTP port: {error}"),
    };
    for signal in ["-TERM", "-INT"] {
        let fixture = Fixture::new(1, "test", "test");
        let profiles = fixture.0.join("connections.json");
        let mut data: Value = serde_json::from_slice(&fs::read(&profiles).unwrap()).unwrap();
        data[0]["displayName"] = json!("x".repeat(256 * 1024));
        fs::write(profiles, serde_json::to_vec(&data).unwrap()).unwrap();
        let mut child = TestChild(
            child_command(&fixture)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap(),
        );
        let mut input = child.0.stdin.take().unwrap();
        for request in [
            initialize(),
            initialized(),
            query(1, "SELECT 1"),
            json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_connections"}}),
        ] {
            writeln!(input, "{request}").unwrap();
        }
        fixture.wait_for_running(1);
        let deadline = Instant::now() + WAIT;
        while !fixture.0.join("credential-lookup-started").exists() {
            assert!(Instant::now() < deadline, "credential lookup did not start");
            thread::sleep(Duration::from_millis(10));
        }
        use std::os::fd::AsRawFd;
        let output = child.0.stdout.as_ref().unwrap();
        loop {
            let mut available = 0;
            assert_eq!(
                unsafe { libc::ioctl(output.as_raw_fd(), libc::FIONREAD, &mut available) },
                0
            );
            if available >= 4096 {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "output writer did not fill the pipe"
            );
            thread::sleep(Duration::from_millis(10));
        }
        assert!(Command::new("/bin/kill")
            .args([signal, &child.0.id().to_string()])
            .status()
            .unwrap()
            .success());
        assert!(child.wait().success());
        assert_eq!(fixture.entries()[0]["status"], "interrupted");
        drop(input);
    }
}

#[test]
fn missing_keychain_password_uses_a_public_error() {
    let id = uuid::Uuid::new_v4().to_string();
    let error = headless_password(&id).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Keychain credentials unavailable. Unlock Keychain or approve access in Esploro."
    );
}

#[cfg(feature = "integration-db")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancellation_and_eof_stop_database_work() {
    let Ok(url) = std::env::var("ESPLORO_TEST_POSTGRES_URL") else {
        assert!(std::env::var_os("ESPLORO_REQUIRE_DATABASES").is_none());
        return;
    };
    let _guard = crate::mcp::CANCELLATION_TESTS.lock().await;
    let config: tokio_postgres::Config = url.parse().unwrap();
    let password = std::str::from_utf8(config.get_password().unwrap())
        .unwrap()
        .to_owned();
    let fixture = Fixture::new(
        config.get_ports()[0],
        config.get_dbname().unwrap(),
        config.get_user().unwrap(),
    );
    let (admin, connection) = config.connect(tokio_postgres::NoTls).await.unwrap();
    tokio::spawn(connection);
    let table = format!("stdio_{}", uuid::Uuid::new_v4().simple());
    admin
        .batch_execute(&format!("CREATE TABLE {table} (id int)"))
        .await
        .unwrap();
    admin
        .batch_execute(&format!(
            "BEGIN; LOCK TABLE {table} IN ACCESS EXCLUSIVE MODE"
        ))
        .await
        .unwrap();
    let (input, output, task) = pipe_server(&fixture, Arc::new(move |_| Ok(password.clone())));
    let mut client = Client::new(input, output);
    client.handshake();
    let first = format!("SELECT 1 FROM {table}");
    let second = format!("SELECT 2 FROM {table}");
    client.send(query(1, &first));
    client.send(query(2, &second));
    async fn wait_for_queries(admin: &tokio_postgres::Client, queries: &[&str], count: i64) {
        tokio::time::timeout(WAIT, async {
            loop {
                admin.simple_query("SELECT pg_stat_clear_snapshot()").await.unwrap();
                let active: i64 = admin.query_one(
                    "SELECT count(*) FROM pg_stat_activity WHERE state = 'active' AND query = ANY($1)",
                    &[&queries],
                ).await.unwrap().get(0);
                if active == count {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        }).await.unwrap_or_else(|_| panic!("expected {count} active queries: {queries:?}"));
    }
    wait_for_queries(&admin, &[&first, &second], 2).await;
    client.send(cancel(1));
    assert_eq!(client.reply()["error"]["code"], -32800);
    wait_for_queries(&admin, &[&first], 0).await;
    drop(client);
    assert_eq!(server_result(task).await, Ok(()));
    wait_for_queries(&admin, &[&second], 0).await;
    assert_eq!(fixture.entries().len(), 2);
    assert!(fixture
        .entries()
        .iter()
        .all(|entry| entry["status"] == "interrupted"));
    admin
        .batch_execute(&format!("ROLLBACK; DROP TABLE {table}"))
        .await
        .unwrap();
}
