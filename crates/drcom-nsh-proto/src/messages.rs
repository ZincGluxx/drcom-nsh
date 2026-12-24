//! Wire message types for the `drcom-nsh-host` <-> `drcom-nsh-ui` IPC channel.

use std::fmt;

use drcom_service::{Command, Notification, Snapshot};
use serde::{Deserialize, Deserializer, Serialize};

/// One selectable network adapter entry presented in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AdapterChoice {
    pub id: String,
    pub label: String,
}

/// Initial state bundle returned by the host after authentication.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootstrapData {
    pub snapshot: Snapshot,
    pub saved_username: String,
    pub saved_password: Option<String>,
    pub active_username: Option<String>,
    pub adapter_choices: Vec<AdapterChoice>,
    pub host_pid: u32,
    pub isolated: bool,
}

impl fmt::Debug for BootstrapData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let redacted_password = self.saved_password.as_ref().map(|_| "[REDACTED]");
        f.debug_struct("BootstrapData")
            .field("snapshot", &self.snapshot)
            .field("saved_username", &self.saved_username)
            .field("saved_password", &redacted_password)
            .field("active_username", &self.active_username)
            .field("adapter_choices", &self.adapter_choices)
            .field("host_pid", &self.host_pid)
            .field("isolated", &self.isolated)
            .finish()
    }
}

/// Lifecycle/window event pushed from host to UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostEvent {
    FocusWindow,
    CloseWindow,
}

/// Request/event frame sent from `drcom-nsh-ui` to `drcom-nsh-host`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ClientFrame {
    /// First frame on every connection; must present the host's session token.
    Auth { token: String },
    /// Requests [`ServerFrame::Bootstrap`] after authentication.
    GetBootstrap,
    /// Executes a [`drcom_service::Command`].
    Execute { id: u64, command: Command },
    /// Requests full or short diagnostics text.
    DiagnosticsText { id: u64, full: bool },
    /// Requests the current list of selectable network adapters.
    AdapterChoices { id: u64 },
    /// Requests the active account username (if any).
    ActiveUsername { id: u64 },
    /// UI is closing cleanly to the tray (host stays alive).
    UiClosing,
    /// User requested full application exit (host shuts down service and exits).
    QuitHost,
    /// Health check / latency ping.
    Ping { id: u64 },
}

impl fmt::Debug for ClientFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auth { .. } => f
                .debug_struct("Auth")
                .field("token", &"[REDACTED]")
                .finish(),
            Self::GetBootstrap => f.write_str("GetBootstrap"),
            Self::Execute { id, command } => {
                let cmd_dbg: &dyn fmt::Debug = match command {
                    Command::Login {
                        username,
                        auto_reconnect,
                        ..
                    } => {
                        return f
                            .debug_struct("Execute")
                            .field("id", id)
                            .field("command", &"Login")
                            .field("username", username)
                            .field("password", &"[REDACTED]")
                            .field("auto_reconnect", auto_reconnect)
                            .finish();
                    }
                    Command::SaveSettings { username, .. } => {
                        return f
                            .debug_struct("Execute")
                            .field("id", id)
                            .field("command", &"SaveSettings")
                            .field("username", username)
                            .field("password", &"[REDACTED]")
                            .finish();
                    }
                    Command::SaveAccount { username, .. } => {
                        return f
                            .debug_struct("Execute")
                            .field("id", id)
                            .field("command", &"SaveAccount")
                            .field("username", username)
                            .field("password", &"[REDACTED]")
                            .finish();
                    }
                    other => other,
                };
                f.debug_struct("Execute")
                    .field("id", id)
                    .field("command", cmd_dbg)
                    .finish()
            }
            Self::DiagnosticsText { id, full } => f
                .debug_struct("DiagnosticsText")
                .field("id", id)
                .field("full", full)
                .finish(),
            Self::AdapterChoices { id } => {
                f.debug_struct("AdapterChoices").field("id", id).finish()
            }
            Self::ActiveUsername { id } => {
                f.debug_struct("ActiveUsername").field("id", id).finish()
            }
            Self::UiClosing => f.write_str("UiClosing"),
            Self::QuitHost => f.write_str("QuitHost"),
            Self::Ping { id } => f.debug_struct("Ping").field("id", id).finish(),
        }
    }
}

/// Response/push frame sent from `drcom-nsh-host` to `drcom-nsh-ui`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum ServerFrame {
    AuthOk {
        protocol_version: u32,
        api_version: u32,
        app_version: String,
    },
    AuthError {
        message: String,
    },
    Bootstrap(BootstrapData),
    Response {
        id: u64,
        ok: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        snapshot: Option<Snapshot>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        feedback: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        adapters: Option<Vec<AdapterChoice>>,
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            deserialize_with = "deserialize_double_option"
        )]
        active_username: Option<Option<String>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    Notification(Notification),
    HostEvent(HostEvent),
}

fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}
