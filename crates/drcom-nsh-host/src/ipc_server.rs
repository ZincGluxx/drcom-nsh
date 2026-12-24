//! Authenticated loopback TCP IPC server for `drcom-nsh-host`.
//!
//! Binds strictly to `127.0.0.1:0`, generates a fresh 256-bit OS-random session
//! token per launch, and requires every connecting client to present
//! `ClientFrame::Auth { token }` within [`AUTH_TIMEOUT`] before receiving any
//! state or executing commands.

use std::io::BufReader;
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use drcom_nsh_proto::{
    AdapterChoice, BootstrapData, ClientFrame, HostEvent, PROTOCOL_VERSION, ServerFrame,
    generate_session_token, read_frame, verify_token, write_frame,
};
use drcom_service::{API_VERSION, Command, CommandFeedback, CommandOutcome, Notification, Service};

/// Maximum time a newly connected peer has to send a valid `Auth` frame.
pub const AUTH_TIMEOUT: Duration = Duration::from_secs(3);
const CLIENT_READ_TIMEOUT: Duration = Duration::from_millis(500);
const CLIENT_WRITE_TIMEOUT: Duration = Duration::from_secs(2);

struct ClientEntry {
    id: u64,
    writer: Arc<Mutex<TcpStream>>,
}

/// Callback invoked when an authenticated UI client requests full host exit.
pub type QuitCallback = Arc<dyn Fn() + Send + Sync>;

/// Callback invoked when the last UI client disconnects / closes to tray.
pub type UiStateCallback = Arc<dyn Fn(bool) + Send + Sync>;

struct ServerInner {
    addr: String,
    token: String,
    stop: AtomicBool,
    next_client_id: AtomicU64,
    clients: Mutex<Vec<ClientEntry>>,
    accept_thread: Mutex<Option<thread::JoinHandle<()>>>,
}

/// Running loopback IPC server.
#[derive(Clone)]
pub struct IpcServer {
    inner: Arc<ServerInner>,
}

impl IpcServer {
    /// Starts the loopback IPC server with a fresh 256-bit session token.
    pub fn start(
        service: Service,
        on_quit: QuitCallback,
        on_ui_connected: Option<UiStateCallback>,
    ) -> std::io::Result<Self> {
        let token = generate_session_token().map_err(|e| std::io::Error::other(e.to_string()))?;
        Self::start_with_token(service, token, on_quit, on_ui_connected)
    }

    /// Starts the server with a caller-supplied token (useful for unit tests).
    pub fn start_with_token(
        service: Service,
        token: String,
        on_quit: QuitCallback,
        on_ui_connected: Option<UiStateCallback>,
    ) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?.to_string();
        let inner = Arc::new(ServerInner {
            addr,
            token,
            stop: AtomicBool::new(false),
            next_client_id: AtomicU64::new(1),
            clients: Mutex::new(Vec::new()),
            accept_thread: Mutex::new(None),
        });
        let server = Self {
            inner: Arc::clone(&inner),
        };
        let accept_inner = Arc::clone(&inner);
        let handle = thread::Builder::new()
            .name("drcom-nsh-ipc-accept".into())
            .spawn(move || {
                accept_loop(listener, accept_inner, service, on_quit, on_ui_connected);
            })?;
        if let Ok(mut slot) = inner.accept_thread.lock() {
            *slot = Some(handle);
        }
        Ok(server)
    }

    /// Bound loopback address (`127.0.0.1:<port>`).
    pub fn addr(&self) -> &str {
        &self.inner.addr
    }

    /// Generated session token required in `ClientFrame::Auth`.
    pub fn token(&self) -> &str {
        &self.inner.token
    }

    /// True when at least one authenticated UI client is currently connected.
    pub fn has_connected_clients(&self) -> bool {
        self.inner
            .clients
            .lock()
            .map(|clients| !clients.is_empty())
            .unwrap_or(false)
    }

    /// Broadcasts a `drcom_service::Notification` to all authenticated clients.
    pub fn broadcast_notification(&self, notification: &Notification) {
        self.broadcast(&ServerFrame::Notification(notification.clone()));
    }

    /// Broadcasts a lifecycle `HostEvent` to all authenticated clients.
    pub fn broadcast_host_event(&self, event: HostEvent) {
        self.broadcast(&ServerFrame::HostEvent(event));
    }

    fn broadcast(&self, frame: &ServerFrame) {
        let writers: Vec<(u64, Arc<Mutex<TcpStream>>)> = match self.inner.clients.lock() {
            Ok(clients) => clients
                .iter()
                .map(|c| (c.id, Arc::clone(&c.writer)))
                .collect(),
            Err(_) => return,
        };
        if writers.is_empty() {
            return;
        }
        let mut dead = Vec::new();
        for (id, writer) in writers {
            let ok = writer
                .lock()
                .map(|mut stream| write_frame(&mut *stream, frame).is_ok())
                .unwrap_or(false);
            if !ok {
                dead.push(id);
            }
        }
        if !dead.is_empty()
            && let Ok(mut clients) = self.inner.clients.lock()
        {
            clients.retain(|c| !dead.contains(&c.id));
        }
    }

    /// Stops accepting new connections and disconnects existing clients.
    pub fn stop(&self) {
        if self.inner.stop.swap(true, Ordering::AcqRel) {
            return;
        }
        // Wake the blocking `listener.accept()` call cleanly with zero polling overhead.
        let _ = TcpStream::connect(&self.inner.addr);
        if let Ok(mut slot) = self.inner.accept_thread.lock()
            && let Some(handle) = slot.take()
        {
            let _ = handle.join();
        }
        let writers: Vec<Arc<Mutex<TcpStream>>> = match self.inner.clients.lock() {
            Ok(mut clients) => clients.drain(..).map(|c| c.writer).collect(),
            Err(_) => return,
        };
        for writer in writers {
            if let Ok(stream) = writer.lock() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
    }
}

fn accept_loop(
    listener: TcpListener,
    inner: Arc<ServerInner>,
    service: Service,
    on_quit: QuitCallback,
    on_ui_connected: Option<UiStateCallback>,
) {
    for incoming in listener.incoming() {
        if inner.stop.load(Ordering::Acquire) {
            break;
        }
        let stream = match incoming {
            Ok(stream) => stream,
            Err(_) => {
                if inner.stop.load(Ordering::Acquire) {
                    break;
                }
                continue;
            }
        };
        let inner = Arc::clone(&inner);
        let service = service.clone();
        let on_quit = Arc::clone(&on_quit);
        let on_ui_connected = on_ui_connected.clone();
        let _ = thread::Builder::new()
            .name("drcom-nsh-ipc-client".into())
            .spawn(move || {
                handle_client(stream, inner, service, on_quit, on_ui_connected);
            });
    }
}

fn handle_client(
    stream: TcpStream,
    inner: Arc<ServerInner>,
    service: Service,
    on_quit: QuitCallback,
    on_ui_connected: Option<UiStateCallback>,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(AUTH_TIMEOUT));
    let _ = stream.set_write_timeout(Some(CLIENT_WRITE_TIMEOUT));

    let read_stream = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut reader = BufReader::new(read_stream);
    let writer = Arc::new(Mutex::new(stream));

    // Mandatory authentication gate before revealing any state or accepting commands.
    let authed = match read_frame::<_, ClientFrame>(&mut reader) {
        Ok(Some(ClientFrame::Auth { token })) if verify_token(&inner.token, &token) => true,
        Ok(Some(ClientFrame::Auth { .. })) => {
            send_frame(
                &writer,
                &ServerFrame::AuthError {
                    message: "认证令牌无效".into(),
                },
            );
            false
        }
        Ok(Some(_)) => {
            send_frame(
                &writer,
                &ServerFrame::AuthError {
                    message: "必须先完成身份认证".into(),
                },
            );
            false
        }
        Ok(None) | Err(_) => false,
    };
    if !authed {
        if let Ok(s) = writer.lock() {
            let _ = s.shutdown(Shutdown::Both);
        }
        return;
    }

    if !send_frame(
        &writer,
        &ServerFrame::AuthOk {
            protocol_version: PROTOCOL_VERSION,
            api_version: API_VERSION,
            app_version: service.app_version().to_string(),
        },
    ) {
        return;
    }

    let _ = reader.get_ref().set_read_timeout(Some(CLIENT_READ_TIMEOUT));
    let client_id = inner.next_client_id.fetch_add(1, Ordering::Relaxed);
    {
        if let Ok(mut clients) = inner.clients.lock() {
            clients.push(ClientEntry {
                id: client_id,
                writer: Arc::clone(&writer),
            });
        }
    }
    if let Some(cb) = &on_ui_connected {
        cb(true);
    }

    while !inner.stop.load(Ordering::Acquire) {
        let frame = match read_frame::<_, ClientFrame>(&mut reader) {
            Ok(Some(frame)) => frame,
            Ok(None) => break,
            Err(drcom_nsh_proto::ProtoError::Io(ref err))
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(_) => break,
        };

        match frame {
            ClientFrame::Auth { .. } => {
                // Already authenticated; ignore duplicate Auth attempts cleanly.
            }
            ClientFrame::GetBootstrap => {
                let data = build_bootstrap(&service);
                if !send_frame(&writer, &ServerFrame::Bootstrap(data)) {
                    break;
                }
            }
            ClientFrame::Execute { id, command } => {
                let is_shutdown = matches!(command, Command::Shutdown);
                let (outcome, feedback) = service.execute_with_feedback(command);
                let response = build_command_response(id, outcome, feedback);
                if !send_frame(&writer, &response) {
                    if is_shutdown {
                        on_quit();
                    }
                    break;
                }
                if is_shutdown {
                    on_quit();
                }
            }
            ClientFrame::DiagnosticsText { id, full } => {
                let text = service.diagnostics_text(full);
                let response = ServerFrame::Response {
                    id,
                    ok: true,
                    snapshot: None,
                    text: Some(text),
                    feedback: None,
                    adapters: None,
                    active_username: None,
                    error: None,
                };
                if !send_frame(&writer, &response) {
                    break;
                }
            }
            ClientFrame::AdapterChoices { id } => {
                let adapters = service
                    .adapter_choices()
                    .into_iter()
                    .map(|(id, label)| AdapterChoice { id, label })
                    .collect();
                let response = ServerFrame::Response {
                    id,
                    ok: true,
                    snapshot: None,
                    text: None,
                    feedback: None,
                    adapters: Some(adapters),
                    active_username: None,
                    error: None,
                };
                if !send_frame(&writer, &response) {
                    break;
                }
            }
            ClientFrame::ActiveUsername { id } => {
                let active = service.active_username();
                let active_username = (!active.is_empty()).then_some(active);
                let response = ServerFrame::Response {
                    id,
                    ok: true,
                    snapshot: None,
                    text: None,
                    feedback: None,
                    adapters: None,
                    active_username: Some(active_username),
                    error: None,
                };
                if !send_frame(&writer, &response) {
                    break;
                }
            }
            ClientFrame::Ping { id } => {
                let response = ServerFrame::Response {
                    id,
                    ok: true,
                    snapshot: None,
                    text: Some("pong".into()),
                    feedback: None,
                    adapters: None,
                    active_username: None,
                    error: None,
                };
                if !send_frame(&writer, &response) {
                    break;
                }
            }
            ClientFrame::UiClosing => {
                break;
            }
            ClientFrame::QuitHost => {
                on_quit();
                // Keep socket briefly alive so Notification::ExitReady and
                // HostEvent::CloseWindow can be delivered during shutdown.
            }
        }
    }

    let remaining = {
        match inner.clients.lock() {
            Ok(mut clients) => {
                clients.retain(|c| c.id != client_id);
                !clients.is_empty()
            }
            Err(_) => false,
        }
    };
    if let Ok(s) = writer.lock() {
        let _ = s.shutdown(Shutdown::Both);
    }
    if let Some(cb) = &on_ui_connected {
        cb(remaining);
    }
}

fn send_frame(writer: &Arc<Mutex<TcpStream>>, frame: &ServerFrame) -> bool {
    writer
        .lock()
        .map(|mut stream| write_frame(&mut *stream, frame).is_ok())
        .unwrap_or(false)
}

fn build_bootstrap(service: &Service) -> BootstrapData {
    let seed = service.form_seed();
    let snapshot = service.snapshot();
    let active = service.active_username();
    let active_username = (!active.is_empty()).then_some(active);
    let adapter_choices = service
        .adapter_choices()
        .into_iter()
        .map(|(id, label)| AdapterChoice { id, label })
        .collect();
    BootstrapData {
        snapshot,
        saved_username: seed.username,
        saved_password: seed.password,
        active_username,
        adapter_choices,
        host_pid: std::process::id(),
        isolated: service.is_isolated(),
    }
}

fn build_command_response(
    id: u64,
    outcome: CommandOutcome,
    feedback: CommandFeedback,
) -> ServerFrame {
    let (snapshot, text) = match outcome {
        CommandOutcome::Snapshot(snap) => (Some(snap), None),
        CommandOutcome::Text(text) => (None, Some(text)),
    };
    let (ok, feedback_str, error) = match feedback {
        CommandFeedback::None => (true, None, None),
        CommandFeedback::SettingsSaved => (true, Some("settings_saved".into()), None),
        CommandFeedback::PasswordCleared => (true, Some("password_cleared".into()), None),
        CommandFeedback::SelfServiceImported {
            ip,
            mask,
            gateway,
            dns,
            save_error,
        } => {
            let payload = serde_json::json!({
                "kind": "self_service_imported",
                "ip": ip,
                "mask": mask,
                "gateway": gateway,
                "dns": dns,
                "save_error": save_error,
            });
            (save_error.is_none(), Some(payload.to_string()), save_error)
        }
        CommandFeedback::Error(msg) => (false, Some(msg.clone()), Some(msg)),
    };
    ServerFrame::Response {
        id,
        ok,
        snapshot,
        text,
        feedback: feedback_str,
        adapters: None,
        active_username: None,
        error,
    }
}
