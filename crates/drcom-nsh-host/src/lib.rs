//! Ultra-lightweight resident backend host and native system tray for
//! `drcom-nsh`.
//!
//! Intentionally depends on ZERO UI rendering frameworks (`nsh-*`, `slint`,
//! `wgpu`, Direct2D/DirectWrite) so tray-idle private memory stays minimal.

pub mod cli;
pub mod ipc_server;
pub mod single_instance;
pub mod tray;
pub mod ui_manager;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant};

use drcom_nsh_proto::HostEvent;
use drcom_service::{Command, Notification, Service, ServiceOptions};

use crate::cli::HostConfig;
use crate::ipc_server::IpcServer;
use crate::single_instance::{Launch, claim, instance_name};
use crate::tray::{TrayAction, TrayHandle, TrayState};
use crate::ui_manager::UiManager;

const TICK_INTERVAL: Duration = Duration::from_secs(1);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);
const UI_EXIT_TIMEOUT: Duration = Duration::from_secs(2);

/// Coordinates graceful host shutdown (`Command::Shutdown` -> `ExitReady`).
struct ShutdownGate {
    requested: AtomicBool,
    exit_ready: Mutex<bool>,
    cv: Condvar,
}

impl ShutdownGate {
    fn new() -> Self {
        Self {
            requested: AtomicBool::new(false),
            exit_ready: Mutex::new(false),
            cv: Condvar::new(),
        }
    }

    fn request(&self) {
        self.requested.store(true, Ordering::Release);
        self.cv.notify_all();
    }

    fn is_requested(&self) -> bool {
        self.requested.load(Ordering::Acquire)
    }

    fn mark_exit_ready(&self) {
        if let Ok(mut ready) = self.exit_ready.lock() {
            *ready = true;
            self.cv.notify_all();
        }
    }

    fn wait_exit_ready(&self, timeout: Duration) -> bool {
        let Ok(guard) = self.exit_ready.lock() else {
            return false;
        };
        let (guard, _) = self
            .cv
            .wait_timeout_while(guard, timeout, |ready| !*ready)
            .unwrap_or_else(|e| e.into_inner());
        *guard
    }
}

enum HostMsg {
    Notification(Box<Notification>),
    OpenUi,
    Disconnect,
    Quit,
}

/// Runs the resident `drcom-nsh` host process to completion.
pub fn run_host(config: HostConfig) -> Result<(), String> {
    let name = instance_name(config.isolated);
    let primary = match claim(&name) {
        Launch::Primary(primary) => primary,
        Launch::Duplicate => {
            // Primary host was signaled to open/focus its UI.
            return Ok(());
        }
        Launch::Failed(err) => {
            return Err(format!("单实例初始化失败: {err}"));
        }
    };

    let options = if config.isolated {
        ServiceOptions::for_test()
    } else {
        ServiceOptions::default()
    };
    let service = Service::new(options);

    let (msg_tx, msg_rx) = mpsc::channel::<HostMsg>();
    let gate = Arc::new(ShutdownGate::new());

    // Start authenticated loopback IPC server.
    let quit_tx = msg_tx.clone();
    let quit_gate = Arc::clone(&gate);
    let on_quit = Arc::new(move || {
        quit_gate.request();
        let _ = quit_tx.send(HostMsg::Quit);
    });
    let ipc = IpcServer::start(service.clone(), on_quit, None)
        .map_err(|e| format!("启动 IPC 服务失败: {e}"))?;

    let ui = UiManager::new(
        ipc.addr().to_string(),
        ipc.token().to_string(),
        config.isolated,
        config.no_ui,
        None,
    );

    // Subscribe to backend notifications without blocking service threads.
    let notify_tx = msg_tx.clone();
    let notify_gate = Arc::clone(&gate);
    service.subscribe(Arc::new(move |notification| {
        if matches!(notification, Notification::ExitReady) {
            notify_gate.mark_exit_ready();
        }
        let _ = notify_tx.send(HostMsg::Notification(Box::new(notification)));
    }));

    // Single-instance wakeup event -> open or focus UI.
    let activate_tx = msg_tx.clone();
    primary.listen_activate(move || {
        let _ = activate_tx.send(HostMsg::OpenUi);
    });

    // External per-process quit event (Windows `Local\DrComNsh-Quit-<pid>`) / Unix signals.
    let ext_quit_tx = msg_tx.clone();
    let ext_quit_gate = Arc::clone(&gate);
    if let Err(err) = primary.listen_quit(move || {
        ext_quit_gate.request();
        let _ = ext_quit_tx.send(HostMsg::Quit);
    }) {
        eprintln!("警告: 无法注册外部退出事件: {err}");
    }

    // Native Windows system tray (no-op on non-Windows).
    let initial_snap = service.snapshot();
    let initial_tray = TrayState {
        status_text: initial_snap.connection.state_text.clone(),
        session_active: initial_snap.connection.session_active,
    };
    let tray_tx = msg_tx.clone();
    let tray_gate = Arc::clone(&gate);
    let tray = if config.no_ui {
        None
    } else {
        Some(TrayHandle::spawn(
            initial_tray,
            move |action| match action {
                TrayAction::OpenUi => {
                    let _ = tray_tx.send(HostMsg::OpenUi);
                }
                TrayAction::Disconnect => {
                    let _ = tray_tx.send(HostMsg::Disconnect);
                }
                TrayAction::Quit => {
                    tray_gate.request();
                    let _ = tray_tx.send(HostMsg::Quit);
                }
            },
        ))
    };

    // Spawn the initial UI window unless started in tray/headless mode.
    if !config.start_in_tray && !config.no_ui {
        let _ = ui.open_or_focus(
            || ipc.has_connected_clients(),
            || ipc.broadcast_host_event(HostEvent::FocusWindow),
        );
    }

    let mut next_tick = Instant::now() + TICK_INTERVAL;
    let mut shutting_down = false;
    let mut last_session_active = initial_snap.connection.session_active;

    while !shutting_down {
        #[cfg(not(windows))]
        if single_instance::take_signal_quit() {
            gate.request();
            shutting_down = true;
            break;
        }

        let timeout = next_tick.saturating_duration_since(Instant::now());
        match msg_rx.recv_timeout(timeout) {
            Ok(HostMsg::Notification(notification)) => {
                if let Notification::State { snapshot } = notification.as_ref() {
                    last_session_active = snapshot.connection.session_active;
                }
                handle_notification(
                    notification.as_ref(),
                    &ipc,
                    tray.as_ref(),
                    last_session_active,
                );
            }
            Ok(HostMsg::OpenUi) => {
                if !gate.is_requested() {
                    let _ = ui.open_or_focus(
                        || ipc.has_connected_clients(),
                        || ipc.broadcast_host_event(HostEvent::FocusWindow),
                    );
                }
            }
            Ok(HostMsg::Disconnect) => {
                let _ = service.execute(Command::Logout);
            }
            Ok(HostMsg::Quit) => {
                shutting_down = true;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }

        if Instant::now() >= next_tick {
            let ui_alive = ui.reap();
            let ui_connected = ipc.has_connected_clients();
            // Always use `tick_gui` so wake-from-sleep detection (>35s gap)
            // runs even while the UI window is closed to tray.
            service.tick_gui(ui_alive || ui_connected);
            next_tick = Instant::now() + TICK_INTERVAL;
        }

        if gate.is_requested() {
            shutting_down = true;
        }
    }

    // Graceful shutdown: execute Command::Shutdown, wait bounded for ExitReady,
    // ask UI to close, wait briefly for UI exit, stop IPC, destroy tray icon.
    let _ = service.execute(Command::Shutdown);
    let _ = gate.wait_exit_ready(SHUTDOWN_TIMEOUT);

    // Flush any remaining notifications (including ExitReady) to connected UI.
    while let Ok(msg) = msg_rx.try_recv() {
        if let HostMsg::Notification(notification) = msg {
            if let Notification::State { snapshot } = notification.as_ref() {
                last_session_active = snapshot.connection.session_active;
            }
            handle_notification(
                notification.as_ref(),
                &ipc,
                tray.as_ref(),
                last_session_active,
            );
        }
    }

    ipc.broadcast_host_event(HostEvent::CloseWindow);
    if !ui.wait_for_exit(UI_EXIT_TIMEOUT) {
        ui.kill_if_alive();
    }
    ipc.stop();
    if let Some(tray) = tray {
        tray.close();
    }
    drop(primary);
    Ok(())
}

fn handle_notification(
    notification: &Notification,
    ipc: &IpcServer,
    tray: Option<&TrayHandle>,
    last_session_active: bool,
) {
    match notification {
        Notification::State { snapshot } => {
            if let Some(tray) = tray {
                let status = if !snapshot.tooltip.trim().is_empty() {
                    snapshot.tooltip.clone()
                } else {
                    snapshot.connection.state_text.clone()
                };
                tray.update_state(TrayState {
                    status_text: status,
                    session_active: snapshot.connection.session_active,
                });
            }
        }
        Notification::HideToTray { note } => {
            if let Some(tray) = tray
                && !note.trim().is_empty()
            {
                tray.update_state(TrayState {
                    status_text: note.clone(),
                    session_active: last_session_active,
                });
            }
            ipc.broadcast_host_event(HostEvent::CloseWindow);
        }
        _ => {}
    }
    ipc.broadcast_notification(notification);
}
