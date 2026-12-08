use futures_util::{stream::FuturesUnordered, StreamExt};
use serde_json::Value;
use std::{
    ffi::{CStr, OsStr},
    fs::File,
    future::Future,
    io::{self, BufRead, BufReader, Read, Write},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use tokio::{
    io::{unix::AsyncFd, Interest},
    signal::unix::{signal, SignalKind},
    sync::{mpsc, oneshot},
};

use super::{
    activity::ActivityStore, dispatch, policy::PolicyStore, LocalDispatcher, ToolState,
    ACTIVITY_FILE, MAX_HTTP_BODY_BYTES, POLICY_FILE,
};
use crate::{commands::connections::lookup_password, AppError};

#[cfg(test)]
mod tests;

const QUEUE_SIZE: usize = 8;

pub fn run() -> Result<(), &'static str> {
    let directory = account_home()
        .ok_or("Cannot find Esploro's application data directory")?
        .join("Library/Application Support")
        .join(&crate::context().config().identifier);
    run_with_stdio(directory, Arc::new(headless_password))
}

fn account_home() -> Option<PathBuf> {
    let mut account = MaybeUninit::<libc::passwd>::uninit();
    let mut result = std::ptr::null_mut();
    let size = unsafe { libc::sysconf(libc::_SC_GETPW_R_SIZE_MAX) };
    let mut buffer = vec![0; if size > 0 { size as usize } else { 16_384 }];
    let status = unsafe {
        libc::getpwuid_r(
            libc::getuid(),
            account.as_mut_ptr(),
            buffer.as_mut_ptr(),
            buffer.len(),
            &mut result,
        )
    };
    if status != 0 || result.is_null() || unsafe { (*result).pw_dir.is_null() } {
        return None;
    }
    let directory = unsafe { CStr::from_ptr((*result).pw_dir) };
    let home = PathBuf::from(OsStr::from_bytes(directory.to_bytes()));
    home.is_absolute().then_some(home)
}

fn headless_password(id: &str) -> Result<String, AppError> {
    use security_framework::os::macos::keychain::SecKeychain;

    static INTERACTION: Mutex<()> = Mutex::new(());
    let unavailable = || {
        AppError::Connection(
            "Keychain credentials unavailable. Unlock Keychain or approve access in Esploro."
                .into(),
        )
    };
    let _lock = INTERACTION.lock().unwrap();
    let _interaction = SecKeychain::disable_user_interaction().map_err(|_| unavailable())?;
    lookup_password(id).map_err(|_| unavailable())
}

fn run_with_stdio(
    directory: PathBuf,
    password: Arc<super::tools::PasswordLookup>,
) -> Result<(), &'static str> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|_| "Cannot start the MCP runtime")?;
    let result = runtime.block_on(async {
        let mut interrupt = signal(SignalKind::interrupt())
            .map_err(|_| "Cannot handle MCP interrupt signals")?;
        let mut terminate = signal(SignalKind::terminate())
            .map_err(|_| "Cannot handle MCP termination signals")?;
        let local = LocalDispatcher::new(directory.join(POLICY_FILE));
        if !local.enabled() {
            return Err("Local MCP launch is disabled. Enable MCP and allow local launch in Esploro Settings.");
        }
        let shutdown = async {
            tokio::select! {
                _ = interrupt.recv() => {}
                _ = terminate.recv() => {}
            }
        };
        tokio::pin!(shutdown);
        let activity_path = directory.join(ACTIVITY_FILE);
        let activity = tokio::select! {
            _ = &mut shutdown => return Ok(()),
            store = tokio::task::spawn_blocking(move || ActivityStore::open(activity_path)) => {
                store.map_err(|_| "Cannot open MCP activity history")?
            }
        };
        let tools = Arc::new(ToolState {
            policy: Arc::new(PolicyStore::open(directory.join(POLICY_FILE))),
            activity: Arc::new(activity),
            directory,
            sessions: Arc::default(),
            password,
            activity_changed: None,
        });
        let reader = File::from(
            io::stdin().as_fd().try_clone_to_owned().map_err(|_| "Cannot open MCP stdin")?,
        );
        let writer = File::from(
            io::stdout().as_fd().try_clone_to_owned().map_err(|_| "Cannot open MCP stdout")?,
        );
        serve(&local, &tools, reader, writer, shutdown).await
    });
    runtime.shutdown_timeout(Duration::ZERO);
    result
}

#[cfg(feature = "integration-db")]
pub fn run_fixture(
    directory: PathBuf,
    password: Arc<super::tools::PasswordLookup>,
) -> Result<(), &'static str> {
    run_with_stdio(directory, password)
}

fn read_frame(reader: &mut impl BufRead) -> Result<Option<Vec<u8>>, &'static str> {
    let mut frame = Vec::new();
    loop {
        let bytes = reader.fill_buf().map_err(|_| "Cannot read MCP stdin")?;
        if bytes.is_empty() {
            return Ok(None);
        }
        let newline = bytes.iter().position(|byte| *byte == b'\n');
        let len = newline.unwrap_or(bytes.len());
        if frame.len() + len > MAX_HTTP_BODY_BYTES {
            return Err("MCP input exceeds the 128 KiB frame limit");
        }
        frame.reserve_exact(len);
        frame.extend_from_slice(&bytes[..len]);
        reader.consume(len + usize::from(newline.is_some()));
        if newline.is_some() {
            return Ok(Some(frame));
        }
    }
}

fn write_frames(
    mut writer: impl Write,
    mut replies: mpsc::Receiver<Value>,
) -> Result<(), &'static str> {
    while let Some(reply) = replies.blocking_recv() {
        let mut frame = serde_json::to_vec(&reply).map_err(|_| "Cannot encode MCP response")?;
        frame.push(b'\n');
        if let Err(error) = writer.write_all(&frame).and_then(|_| writer.flush()) {
            return if error.kind() == io::ErrorKind::BrokenPipe {
                Ok(())
            } else {
                Err("Cannot write MCP stdout")
            };
        }
    }
    Ok(())
}

#[derive(PartialEq, Eq)]
enum Handshake {
    Start,
    AwaitingNotification,
    Ready,
}

async fn output_closed(writer: Option<AsyncFd<OwnedFd>>) {
    if let Some(writer) = writer {
        while let Ok(mut readiness) = writer.writable().await {
            if readiness.ready().is_write_closed() {
                return;
            }
            readiness.clear_ready();
        }
    }
    std::future::pending().await
}

async fn serve(
    local: &LocalDispatcher,
    tools: &Arc<ToolState>,
    reader: impl Read + Send + 'static,
    writer: impl Write + AsFd + Send + 'static,
    shutdown: impl Future<Output = ()>,
) -> Result<(), &'static str> {
    let (input, mut frames) = mpsc::channel(QUEUE_SIZE);
    let (output, replies) = mpsc::channel(QUEUE_SIZE);
    let (writer_done, mut writer_status) = oneshot::channel();
    let pipe = writer
        .as_fd()
        .try_clone_to_owned()
        .and_then(|fd| AsyncFd::with_interest(fd, Interest::WRITABLE))
        .ok();
    let disconnected = output_closed(pipe);
    tokio::pin!(disconnected);
    thread::Builder::new()
        .name("mcp-stdin".into())
        .spawn(move || {
            let mut reader = BufReader::new(reader);
            loop {
                match read_frame(&mut reader) {
                    Ok(Some(frame)) => {
                        if input.blocking_send(Ok(frame)).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        let _ = input.blocking_send(Err(error));
                        break;
                    }
                    Ok(None) => break,
                }
            }
        })
        .map_err(|_| "Cannot start MCP input")?;
    thread::Builder::new()
        .name("mcp-stdout".into())
        .spawn(move || {
            let _ = writer_done.send(write_frames(writer, replies));
        })
        .map_err(|_| "Cannot start MCP output")?;

    let enqueue = |reply| match output.try_send(reply) {
        Ok(()) | Err(mpsc::error::TrySendError::Closed(_)) => Ok(()),
        Err(mpsc::error::TrySendError::Full(_)) => Err("MCP output queue is full"),
    };
    let mut handshake = Handshake::Start;
    let mut pending = FuturesUnordered::new();
    let mut writer_finished = false;
    tokio::pin!(shutdown);
    let result = loop {
        let bytes = tokio::select! {
            biased;
            _ = &mut shutdown => break Ok(()),
            _ = &mut disconnected => break Ok(()),
            status = &mut writer_status => {
                writer_finished = true;
                break status.unwrap_or(Err("MCP output stopped"));
            }
            Some(sent) = pending.next() => {
                if let Err(error) = sent {
                    break Err(error);
                }
                continue;
            }
            frame = frames.recv() => match frame {
                None => break Ok(()),
                Some(Ok(bytes)) => bytes,
                Some(Err(error)) => break Err(error),
            },
        };
        let message = match dispatch::parse(&bytes) {
            Ok(message) => message,
            Err(error) => {
                if let Err(error) = enqueue(error) {
                    break Err(error);
                }
                continue;
            }
        };
        let method = message.method();
        let response = match method {
            "notifications/initialized" if message.id().is_none() => {
                if handshake == Handshake::AwaitingNotification {
                    handshake = Handshake::Ready;
                }
                continue;
            }
            "initialize" if handshake != Handshake::Start => message
                .id()
                .map(|id| dispatch::error(id.clone(), -32600, "Already initialized")),
            "tools/list" | "tools/call" if handshake != Handshake::Ready => message
                .id()
                .map(|id| dispatch::error(id.clone(), -32002, "MCP initialization is incomplete")),
            "tools/call" if pending.len() == QUEUE_SIZE => message
                .id()
                .map(|id| dispatch::error(id.clone(), -32000, "Too many pending requests")),
            "tools/call" if message.id().is_some() => {
                let enqueue = &enqueue;
                pending.push(async move {
                    let mut sent = Ok(());
                    local
                        .dispatch_message(message, tools, |reply| sent = enqueue(reply))
                        .await;
                    sent
                });
                continue;
            }
            method => {
                let initializing = method == "initialize";
                let mut sent = Ok(());
                local
                    .dispatch_message(message, tools, |reply| {
                        if initializing && reply.get("result").is_some() {
                            handshake = Handshake::AwaitingNotification;
                        }
                        sent = enqueue(reply);
                    })
                    .await;
                if let Err(error) = sent {
                    break Err(error);
                }
                continue;
            }
        };
        if let Some(reply) = response {
            if let Err(error) = enqueue(reply) {
                break Err(error);
            }
        }
    };

    local.stop();
    drop(frames);
    let deadline =
        tokio::time::Instant::now() + crate::db::RECYCLE_TIMEOUT + Duration::from_secs(1);
    let _ = tokio::time::timeout_at(deadline, async {
        while pending.next().await.is_some() {}
        local.wait_for_cleanup().await;
    })
    .await;
    drop(pending);
    drop(output);
    if !writer_finished {
        let flush_deadline = deadline.min(tokio::time::Instant::now() + Duration::from_millis(250));
        if let Ok(Ok(status)) = tokio::time::timeout_at(flush_deadline, writer_status).await {
            result?;
            return status;
        }
    }
    result
}
