//! On-demand child process manager for `drcom-nsh-ui`.
//!
//! Each time the user opens the window from the tray (or launches a duplicate
//! host), a fresh `drcom-nsh-ui` process is spawned. When the user closes the
//! window to the tray, `drcom-nsh-ui` exits completely so the OS reclaims 100%
//! of GPU/windowing memory.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use drcom_nsh_proto::{ENV_IPC_ADDR, ENV_IPC_TOKEN, ENV_ISOLATED, ENV_THEME};

/// Environment variable allowing tests to substitute a stub UI binary.
pub const ENV_UI_BIN: &str = "DRCOM_NSH_UI_BIN";

#[cfg(windows)]
const UI_BIN_NAME: &str = "drcom-nsh-ui.exe";
#[cfg(not(windows))]
const UI_BIN_NAME: &str = "drcom-nsh-ui";

/// Result of attempting to open or focus the UI child process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenOutcome {
    Spawned(u32),
    Focused,
    AlreadyStarting,
    Disabled,
    SpawnFailed(String),
}

struct Inner {
    child: Option<Child>,
    ipc_addr: String,
    ipc_token: String,
    isolated: bool,
    disabled: bool,
    override_bin: Option<PathBuf>,
}

/// Thread-safe handle managing the lifecycle of the on-demand UI process.
#[derive(Clone)]
pub struct UiManager {
    inner: Arc<Mutex<Inner>>,
}

impl UiManager {
    pub fn new(
        ipc_addr: String,
        ipc_token: String,
        isolated: bool,
        disabled: bool,
        override_bin: Option<PathBuf>,
    ) -> Self {
        let env_bin = override_bin.or_else(|| {
            std::env::var_os(ENV_UI_BIN)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        });
        Self {
            inner: Arc::new(Mutex::new(Inner {
                child: None,
                ipc_addr,
                ipc_token,
                isolated,
                disabled,
                override_bin: env_bin,
            })),
        }
    }

    /// Resolves the path to the UI binary (`DRCOM_NSH_UI_BIN` or sibling exe).
    pub fn ui_binary_path(&self) -> Result<PathBuf, String> {
        let inner = self
            .inner
            .lock()
            .map_err(|_| "UI 管理器锁已损坏".to_string())?;
        resolve_ui_binary(inner.override_bin.as_deref())
    }

    /// Reaps any exited child handle and reports whether a UI child is alive.
    pub fn reap(&self) -> bool {
        let Ok(mut inner) = self.inner.lock() else {
            return false;
        };
        reap_locked(&mut inner)
    }

    /// PID of the currently running UI child, if alive.
    pub fn alive_pid(&self) -> Option<u32> {
        let mut inner = self.inner.lock().ok()?;
        if reap_locked(&mut inner) {
            inner.child.as_ref().map(Child::id)
        } else {
            None
        }
    }

    /// Opens a fresh `drcom-nsh-ui` process if none is alive; otherwise asks
    /// the running connected UI to focus its window.
    pub fn open_or_focus(
        &self,
        has_connected_client: impl Fn() -> bool,
        send_focus: impl Fn(),
    ) -> OpenOutcome {
        let mut inner = match self.inner.lock() {
            Ok(guard) => guard,
            Err(_) => return OpenOutcome::SpawnFailed("UI 管理器锁已损坏".into()),
        };
        if inner.disabled {
            return OpenOutcome::Disabled;
        }
        if reap_locked(&mut inner) {
            if has_connected_client() {
                send_focus();
                return OpenOutcome::Focused;
            }
            return OpenOutcome::AlreadyStarting;
        }

        let bin = match resolve_ui_binary(inner.override_bin.as_deref()) {
            Ok(path) => path,
            Err(err) => return OpenOutcome::SpawnFailed(err),
        };
        let mut cmd = Command::new(&bin);
        cmd.env(ENV_IPC_ADDR, &inner.ipc_addr)
            .env(ENV_IPC_TOKEN, &inner.ipc_token)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if inner.isolated {
            cmd.env(ENV_ISOLATED, "1");
        }
        if let Ok(theme) = std::env::var(ENV_THEME)
            && !theme.is_empty()
        {
            cmd.env(ENV_THEME, theme);
        }
        match cmd.spawn() {
            Ok(child) => {
                let pid = child.id();
                inner.child = Some(child);
                OpenOutcome::Spawned(pid)
            }
            Err(err) => OpenOutcome::SpawnFailed(format!("无法启动 {}: {err}", bin.display())),
        }
    }

    /// Waits up to `timeout` for the UI child process to exit cleanly.
    pub fn wait_for_exit(&self, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if !self.reap() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    /// Force-kills the UI child only if graceful shutdown timed out.
    pub fn kill_if_alive(&self) {
        if let Ok(mut inner) = self.inner.lock()
            && let Some(mut child) = inner.child.take()
        {
            match child.try_wait() {
                Ok(Some(_)) => {}
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        }
    }
}

fn reap_locked(inner: &mut Inner) -> bool {
    let Some(child) = inner.child.as_mut() else {
        return false;
    };
    match child.try_wait() {
        Ok(Some(_)) | Err(_) => {
            inner.child = None;
            false
        }
        Ok(None) => true,
    }
}

fn resolve_ui_binary(override_bin: Option<&std::path::Path>) -> Result<PathBuf, String> {
    if let Some(path) = override_bin {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        return Err(format!("找不到指定的 UI 程序: {}", path.display()));
    }
    let exe = std::env::current_exe().map_err(|e| format!("无法获取当前程序路径: {e}"))?;
    let dir = exe
        .parent()
        .ok_or_else(|| "无法确定宿主程序所在目录".to_string())?;
    let candidate = dir.join(UI_BIN_NAME);
    if candidate.is_file() {
        Ok(candidate)
    } else {
        Err(format!("找不到前端程序: {}", candidate.display()))
    }
}
