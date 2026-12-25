//! Backend transport layer for `drcom-nsh-ui`:
//! - Host-managed mode: connects to `drcom-nsh-host` over authenticated loopback TCP (`drcom-nsh-proto`)
//! - Standalone preview/isolated mode: runs an in-process `drcom_service::Service::new(ServiceOptions::for_test())`

use std::io::{BufReader, BufWriter};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use drcom_nsh_proto::{
    AdapterChoice, BootstrapData, ClientFrame, ENV_IPC_ADDR, ENV_IPC_TOKEN, HostEvent, ServerFrame,
    read_frame, write_frame,
};
use drcom_service::{
    Command, CommandFeedback, CommandOutcome, Notification, Service, ServiceOptions, Snapshot,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

/// Events pushed from the background backend transport to the NSH UI thread.
#[derive(Debug, Clone)]
pub enum BackendEvent {
    Bootstrapped(BootstrapData),
    Notification(Notification),
    HostEvent(HostEvent),
    DiagnosticsText { full: bool, text: String },
    AdapterChoices(Vec<AdapterChoice>),
    ActiveUsername(Option<String>),
    Feedback { text: String },
    Snapshot(Snapshot),
    Error(String),
    Disconnected(String),
}

/// Outgoing commands sent from the NSH UI thread to the background transport.
#[derive(Debug)]
enum BackendRequest {
    Execute(Command),
    DiagnosticsText { full: bool },
    AdapterChoices,
    ActiveUsername,
    UiClosing,
    QuitHost,
}

/// Startup configuration resolved from environment variables and CLI args.
#[derive(Debug, Clone)]
pub enum BackendMode {
    /// Normal two-process mode connected to `drcom-nsh-host`.
    HostIpc { addr: String, token: String },
    /// Standalone in-process isolated mode (`--preview` / `--isolated` / `nsh-testing`).
    StandaloneIsolated,
}

impl BackendMode {
    pub fn from_env_and_args(args: &[String]) -> Result<Self, String> {
        let addr = std::env::var(ENV_IPC_ADDR).ok().filter(|s| !s.is_empty());
        let token = std::env::var(ENV_IPC_TOKEN).ok().filter(|s| !s.is_empty());
        if let (Some(addr), Some(token)) = (addr, token) {
            return Ok(Self::HostIpc { addr, token });
        }
        let preview_or_isolated = args
            .iter()
            .any(|a| matches!(a.as_str(), "--preview" | "--isolated"));
        if preview_or_isolated || std::env::var("DRCOM_NSH_ISOLATED").as_deref() == Ok("1") {
            return Ok(Self::StandaloneIsolated);
        }
        Err(format!(
            "未检测到宿主进程连接参数（{ENV_IPC_ADDR} / {ENV_IPC_TOKEN}）。\n\
             请启动主程序 drcom-nsh，或传入 --preview / --isolated 进入独立预览模式。"
        ))
    }
}

/// Handle held by the UI state to issue commands without blocking rendering.
#[derive(Clone)]
pub struct BackendClient {
    tx: UnboundedSender<BackendRequest>,
    is_host_managed: bool,
    exit_sent: Arc<Mutex<bool>>,
}

impl BackendClient {
    pub fn is_host_managed(&self) -> bool {
        self.is_host_managed
    }

    pub fn execute(&self, command: Command) {
        let _ = self.tx.send(BackendRequest::Execute(command));
    }

    pub fn request_diagnostics(&self, full: bool) {
        let _ = self.tx.send(BackendRequest::DiagnosticsText { full });
    }

    pub fn request_adapter_choices(&self) {
        let _ = self.tx.send(BackendRequest::AdapterChoices);
    }

    pub fn request_active_username(&self) {
        let _ = self.tx.send(BackendRequest::ActiveUsername);
    }

    pub fn send_ui_closing(&self) {
        if let Ok(mut guard) = self.exit_sent.lock() {
            if *guard {
                return;
            }
            *guard = true;
        }
        let _ = self.tx.send(BackendRequest::UiClosing);
    }

    pub fn send_quit_host(&self) {
        if let Ok(mut guard) = self.exit_sent.lock() {
            if *guard {
                return;
            }
            *guard = true;
        }
        let _ = self.tx.send(BackendRequest::QuitHost);
    }

    /// Creates a client backed by a custom channel for unit/headless tests.
    #[cfg(test)]
    pub fn for_test() -> (Self, UnboundedSender<BackendEvent>) {
        let (req_tx, mut req_rx) = unbounded_channel::<BackendRequest>();
        let (ev_tx, _ev_rx) = unbounded_channel::<BackendEvent>();
        thread::spawn(move || while req_rx.blocking_recv().is_some() {});
        (
            Self {
                tx: req_tx,
                is_host_managed: false,
                exit_sent: Arc::new(Mutex::new(false)),
            },
            ev_tx,
        )
    }
}

/// Spawns the backend transport thread for `mode`.
pub fn start_backend(mode: BackendMode) -> (BackendClient, UnboundedReceiver<BackendEvent>) {
    let (ev_tx, ev_rx) = unbounded_channel::<BackendEvent>();
    let (req_tx, req_rx) = unbounded_channel::<BackendRequest>();
    let is_host_managed = matches!(mode, BackendMode::HostIpc { .. });

    thread::Builder::new()
        .name("drcom-nsh-ui-ipc".into())
        .spawn(move || match mode {
            BackendMode::HostIpc { addr, token } => run_host_ipc(addr, token, req_rx, ev_tx),
            BackendMode::StandaloneIsolated => run_standalone_isolated(req_rx, ev_tx),
        })
        .expect("spawn backend IPC thread");

    (
        BackendClient {
            tx: req_tx,
            is_host_managed,
            exit_sent: Arc::new(Mutex::new(false)),
        },
        ev_rx,
    )
}

fn run_host_ipc(
    addr: String,
    token: String,
    mut req_rx: UnboundedReceiver<BackendRequest>,
    ev_tx: UnboundedSender<BackendEvent>,
) {
    let stream = match TcpStream::connect(&addr) {
        Ok(s) => s,
        Err(e) => {
            let _ = ev_tx.send(BackendEvent::Disconnected(format!("无法连接宿主进程：{e}")));
            return;
        }
    };
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));

    let read_stream = match stream.try_clone() {
        Ok(s) => s,
        Err(e) => {
            let _ = ev_tx.send(BackendEvent::Disconnected(format!("克隆连接失败：{e}")));
            return;
        }
    };

    let mut writer = BufWriter::new(stream);
    let mut reader = BufReader::new(read_stream);

    if let Err(e) = write_frame(&mut writer, &ClientFrame::Auth { token }) {
        let _ = ev_tx.send(BackendEvent::Disconnected(format!("发送认证帧失败：{e}")));
        return;
    }
    match read_frame::<_, ServerFrame>(&mut reader) {
        Ok(Some(ServerFrame::AuthOk { .. })) => {}
        Ok(Some(ServerFrame::AuthError { message })) => {
            let _ = ev_tx.send(BackendEvent::Disconnected(format!(
                "宿主进程拒绝认证：{message}"
            )));
            return;
        }
        Ok(other) => {
            let _ = ev_tx.send(BackendEvent::Disconnected(format!(
                "宿主认证响应异常：{other:?}"
            )));
            return;
        }
        Err(e) => {
            let _ = ev_tx.send(BackendEvent::Disconnected(format!("读取认证响应失败：{e}")));
            return;
        }
    }

    if let Err(e) = write_frame(&mut writer, &ClientFrame::GetBootstrap) {
        let _ = ev_tx.send(BackendEvent::Disconnected(format!(
            "请求初始化状态失败：{e}"
        )));
        return;
    }
    match read_frame::<_, ServerFrame>(&mut reader) {
        Ok(Some(ServerFrame::Bootstrap(data))) => {
            let _ = ev_tx.send(BackendEvent::Bootstrapped(data));
        }
        Ok(other) => {
            let _ = ev_tx.send(BackendEvent::Disconnected(format!(
                "初始化响应异常：{other:?}"
            )));
            return;
        }
        Err(e) => {
            let _ = ev_tx.send(BackendEvent::Disconnected(format!(
                "读取初始化状态失败：{e}"
            )));
            return;
        }
    }

    // Clear read timeout for long-lived event streaming.
    let _ = reader.get_ref().set_read_timeout(None);

    let pending_diag = Arc::new(Mutex::new(std::collections::HashMap::<u64, bool>::new()));
    let pending_diag_reader = Arc::clone(&pending_diag);
    let ev_tx_reader = ev_tx.clone();
    let reader_handle = thread::Builder::new()
        .name("drcom-nsh-ui-ipc-rx".into())
        .spawn(move || {
            loop {
                match read_frame::<_, ServerFrame>(&mut reader) {
                    Ok(Some(ServerFrame::Notification(n))) => {
                        let _ = ev_tx_reader.send(BackendEvent::Notification(n));
                    }
                    Ok(Some(ServerFrame::HostEvent(ev))) => {
                        let _ = ev_tx_reader.send(BackendEvent::HostEvent(ev));
                    }
                    Ok(Some(ServerFrame::Bootstrap(data))) => {
                        let _ = ev_tx_reader.send(BackendEvent::Bootstrapped(data));
                    }
                    Ok(Some(ServerFrame::Response {
                        id,
                        ok,
                        snapshot,
                        text,
                        feedback,
                        adapters,
                        active_username,
                        error,
                    })) => {
                        let diag_full = pending_diag_reader
                            .lock()
                            .ok()
                            .and_then(|mut map| map.remove(&id));
                        if let Some(snap) = snapshot {
                            let _ = ev_tx_reader.send(BackendEvent::Snapshot(snap));
                        }
                        if let Some(list) = adapters {
                            let _ = ev_tx_reader.send(BackendEvent::AdapterChoices(list));
                        }
                        if let Some(user) = active_username {
                            let _ = ev_tx_reader.send(BackendEvent::ActiveUsername(user));
                        }
                        if let Some(t) = text {
                            if let Some(full) = diag_full {
                                let _ = ev_tx_reader
                                    .send(BackendEvent::DiagnosticsText { full, text: t });
                            } else {
                                let _ = ev_tx_reader.send(BackendEvent::Feedback { text: t });
                            }
                        }
                        if let Some(fb) = feedback
                            && !fb.is_empty()
                        {
                            let msg = format_feedback_message(&fb);
                            if !msg.is_empty() {
                                let _ = ev_tx_reader.send(BackendEvent::Feedback { text: msg });
                            }
                        }
                        if !ok && let Some(err) = error {
                            let _ = ev_tx_reader.send(BackendEvent::Error(err));
                        }
                    }
                    Ok(Some(ServerFrame::AuthOk { .. } | ServerFrame::AuthError { .. })) => {}
                    Ok(None) => {
                        let _ = ev_tx_reader
                            .send(BackendEvent::Disconnected("宿主进程已断开连接".into()));
                        break;
                    }
                    Err(e) => {
                        let _ =
                            ev_tx_reader.send(BackendEvent::Disconnected(format!("连接中断：{e}")));
                        break;
                    }
                }
            }
        })
        .expect("spawn IPC reader thread");

    let next_id = AtomicU64::new(1);
    while let Some(req) = req_rx.blocking_recv() {
        let frame = match req {
            BackendRequest::Execute(command) => ClientFrame::Execute {
                id: next_id.fetch_add(1, Ordering::Relaxed),
                command,
            },
            BackendRequest::DiagnosticsText { full } => {
                let id = next_id.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut map) = pending_diag.lock() {
                    map.insert(id, full);
                }
                ClientFrame::DiagnosticsText { id, full }
            }
            BackendRequest::AdapterChoices => ClientFrame::AdapterChoices {
                id: next_id.fetch_add(1, Ordering::Relaxed),
            },
            BackendRequest::ActiveUsername => ClientFrame::ActiveUsername {
                id: next_id.fetch_add(1, Ordering::Relaxed),
            },
            BackendRequest::UiClosing => {
                let _ = write_frame(&mut writer, &ClientFrame::UiClosing);
                break;
            }
            BackendRequest::QuitHost => {
                let _ = write_frame(&mut writer, &ClientFrame::QuitHost);
                // Keep reading until ExitReady or EOF (bounded by UI exit timer).
                continue;
            }
        };
        if let Err(e) = write_frame(&mut writer, &frame) {
            let _ = ev_tx.send(BackendEvent::Error(format!("发送命令失败：{e}")));
            break;
        }
    }

    drop(writer);
    let _ = reader_handle.join();
}

fn run_standalone_isolated(
    mut req_rx: UnboundedReceiver<BackendRequest>,
    ev_tx: UnboundedSender<BackendEvent>,
) {
    let service = Service::new(ServiceOptions::for_test());
    let ev_tx_sub = ev_tx.clone();
    service.subscribe(Arc::new(move |notification| {
        let _ = ev_tx_sub.send(BackendEvent::Notification(notification));
    }));

    let seed = service.form_seed();
    let initial_snap = service.snapshot();
    let adapters = adapter_choices_from_snapshot(&initial_snap);
    let active = service.active_username();
    let bootstrap = BootstrapData {
        snapshot: initial_snap,
        saved_username: seed.username,
        saved_password: seed.password,
        active_username: (!active.is_empty()).then_some(active),
        adapter_choices: adapters,
        host_pid: std::process::id(),
        isolated: true,
    };
    let _ = ev_tx.send(BackendEvent::Bootstrapped(bootstrap));

    while let Some(req) = req_rx.blocking_recv() {
        match req {
            BackendRequest::Execute(command) => {
                let (outcome, feedback) = service.execute_with_feedback(command);
                match outcome {
                    CommandOutcome::Snapshot(snapshot) => {
                        let _ = ev_tx.send(BackendEvent::Snapshot(snapshot));
                    }
                    CommandOutcome::Text(text) => {
                        let _ = ev_tx.send(BackendEvent::Feedback { text });
                    }
                }
                match feedback {
                    CommandFeedback::None => {}
                    CommandFeedback::SettingsSaved => {
                        let _ = ev_tx.send(BackendEvent::Feedback {
                            text: "已保存设置".into(),
                        });
                    }
                    CommandFeedback::PasswordCleared => {
                        let _ = ev_tx.send(BackendEvent::Feedback {
                            text: "已清除保存的密码".into(),
                        });
                    }
                    CommandFeedback::SelfServiceImported { save_error, .. } => {
                        let msg = save_error.unwrap_or_else(|| "已导入自助平台资料".into());
                        let _ = ev_tx.send(BackendEvent::Feedback { text: msg });
                    }
                    CommandFeedback::Error(err) => {
                        let _ = ev_tx.send(BackendEvent::Error(err));
                    }
                }
            }
            BackendRequest::DiagnosticsText { full } => {
                let text = match service.execute(Command::DiagnosticsText) {
                    CommandOutcome::Text(t) => t,
                    CommandOutcome::Snapshot(_) => String::new(),
                };
                let _ = ev_tx.send(BackendEvent::DiagnosticsText { full, text });
            }
            BackendRequest::AdapterChoices => {
                let list = adapter_choices_from_snapshot(&service.snapshot());
                let _ = ev_tx.send(BackendEvent::AdapterChoices(list));
            }
            BackendRequest::ActiveUsername => {
                let active = service.active_username();
                let _ = ev_tx.send(BackendEvent::ActiveUsername(
                    (!active.is_empty()).then_some(active),
                ));
            }
            BackendRequest::UiClosing => break,
            BackendRequest::QuitHost => {
                let _ = service.execute(Command::Shutdown);
                break;
            }
        }
    }
}

fn adapter_choices_from_snapshot(snap: &Snapshot) -> Vec<AdapterChoice> {
    if snap.adapter.available && !snap.adapter.name.is_empty() {
        vec![AdapterChoice {
            id: snap.settings.adapter_id.clone().unwrap_or_default(),
            label: format!("{} ({})", snap.adapter.name, snap.adapter.ipv4),
        }]
    } else {
        Vec::new()
    }
}

/// Optional demo overrides used exclusively when `--preview` is passed.
#[derive(Debug, Clone, Default)]
pub struct PreviewConfig {
    pub initial_tab: u8,
    pub open_appearance: bool,
    pub online: bool,
    pub adapter: bool,
}

impl PreviewConfig {
    pub fn from_args(args: &[String]) -> Self {
        let mut cfg = Self::default();
        for arg in args {
            match arg.as_str() {
                "--preview-online" => {
                    cfg.online = true;
                    cfg.adapter = true;
                }
                "--preview-adapter" => cfg.adapter = true,
                "--preview-tab=connect" => cfg.initial_tab = 0,
                "--preview-tab=network" => cfg.initial_tab = 1,
                "--preview-tab=settings" => cfg.initial_tab = 2,
                "--preview-tab=appearance" => {
                    cfg.initial_tab = 2;
                    cfg.open_appearance = true;
                }
                _ => {}
            }
        }
        cfg
    }
}

/// Applies `--preview-adapter` / `--preview-online` demo data onto an isolated snapshot.
pub fn apply_preview_snapshot(mut snap: Snapshot, cfg: &PreviewConfig) -> Snapshot {
    if cfg.adapter || cfg.online {
        snap.adapter.available = true;
        snap.adapter.name = "以太网 · Realtek PCIe GbE".into();
        snap.adapter.ipv4 = "10.0.0.9".into();
        snap.adapter.mac = "AA:BB:CC:DD:EE:66".into();
        snap.adapter.gateway = "10.0.0.1".into();
        snap.adapter.dns = "202.198.16.1, 202.198.16.2".into();
        snap.adapter.ipv6 = "2001:da8::9".into();
        snap.connection.detail = "网卡已就绪，输入账号和密码即可连接".into();
    }
    if cfg.online {
        snap.connection.phase = drcom_service::ConnectionPhase::Connected;
        snap.connection.state_text = "已连接".into();
        snap.connection.detail = "已连接，正在保持在线".into();
        snap.connection.online = true;
        snap.connection.session_active = true;
        snap.connection.online_seconds = Some(754);
        snap.connection.online_duration = "12 分 34 秒".into();
        snap.settings.username = "202600001".into();
        snap.settings.auto_login = true;
        snap.settings.auto_reconnect = true;
        snap.settings.start_with_windows = Some(false);
        snap.balance.available = true;
        snap.balance.estimated_yuan = 160;
        snap.balance.display = "预计余额  160 元".into();
        snap.balance.note = "余额记录于 2026 年 10 月 · 2 月和 7 月免扣".into();
        snap.balance.status = 1;
        snap.balance.account_bound = true;
        snap.balance.source = "local".into();
        snap.probe.campus = "可达 · 2 ms".into();
        snap.probe.ipv4 = "正常".into();
        snap.probe.ipv6 = "可达".into();
        snap.probe.campus_state = 1;
        snap.probe.ipv4_state = 1;
        snap.probe.ipv6_state = 1;
        snap.probe.checked_at = Some("10:26 检测".into());
        snap.campus_page = "校园网和外网均可用".into();
    }
    snap
}

fn format_feedback_message(raw: &str) -> String {
    match raw {
        "settings_saved" => "已保存设置".into(),
        "password_cleared" => "已清除保存的密码".into(),
        other if other.trim_start().starts_with('{') => {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(other)
                && val.get("kind").and_then(|v| v.as_str()) == Some("self_service_imported")
            {
                if let Some(err) = val
                    .get("save_error")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                {
                    return format!("已导入自助平台资料（保存提示：{err}）");
                }
                return "已导入自助平台资料".into();
            }
            other.to_owned()
        }
        other => other.to_owned(),
    }
}
