//! Reactive application state, draft management, masking, notice toast,
//! easter eggs, URL/clipboard helpers, and backend event handling.

use std::net::Ipv4Addr;
use std::time::Duration;

use drcom_core::preferences::{Appearance, ColorSource};
use drcom_nsh_proto::{AdapterChoice, BootstrapData, HostEvent};
use drcom_service::{
    Command, ConnectionPhase, Notification, PAY_URL, ProbeKind, RecoveryMode, Snapshot,
    post_login_url,
};
use nsh_core::prelude::{
    Appearance as NshAppearance, ElementRef, Signal, dark, element_ref, set_clipboard_text,
    set_color_scheme, signal, spawn, timer,
};

use crate::ipc_client::{BackendClient, BackendEvent};
use crate::theme::{
    DEFAULT_SEED_HEX, Rgb, ThemeTokens, derive_tokens, parse_hex_color, parse_rgb_channel,
};

/// Connection phase integer codes matching `docs/md3e-design-audit.md` §3.7.
pub fn connection_phase_id(phase: ConnectionPhase) -> u8 {
    match phase {
        ConnectionPhase::Disconnected => 0,
        ConnectionPhase::Connecting => 1,
        ConnectionPhase::Connected => 2,
        ConnectionPhase::Reconnecting => 3,
        ConnectionPhase::Disconnecting => 4,
        ConnectionPhase::WaitingForNetwork => 5,
    }
}

/// Masks an account ID: `<= 4` chars -> `"••••"`, otherwise `first + "••••" + last`.
pub fn mask_account(value: &str) -> String {
    let value = value.trim();
    if value.is_empty() {
        return String::new();
    }
    let mut chars = value.chars();
    if chars.clone().count() <= 4 {
        return "••••".into();
    }
    format!(
        "{}••••{}",
        chars.next().unwrap_or_default(),
        chars.next_back().unwrap_or_default()
    )
}

/// Masks an IPv4 address as `a.b.*.*` for privacy.
pub fn mask_ip(ip: &str) -> String {
    if let Ok(ip) = ip.parse::<Ipv4Addr>() {
        let [a, b, _, _] = ip.octets();
        format!("{a}.{b}.*.*")
    } else {
        "--".into()
    }
}

/// Formats online duration as `MM:SS` or `HH:MM` with tabular-ready digits.
pub fn format_online_clock(seconds: Option<u64>) -> (String, String) {
    let secs = seconds.unwrap_or(0);
    if secs >= 3600 {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        (format!("{h:02}:{m:02}"), "在线时长 · 时 / 分".into())
    } else {
        let m = secs / 60;
        let s = secs % 60;
        (format!("{m:02}:{s:02}"), "在线时长 · 分 / 秒".into())
    }
}

/// Validates that a URL is strictly `http://` or `https://` before opening via OS shell.
pub fn is_safe_http_url(url: &str) -> bool {
    let trimmed = url.trim();
    trimmed.starts_with("http://") || trimmed.starts_with("https://")
}

/// Opens a validated `http://` or `https://` URL using the OS default browser.
pub fn open_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !is_safe_http_url(trimmed) {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        // Use Explorer/ShellExecute-safe `cmd /c start "" <url>` with NO shell metacharacters.
        std::process::Command::new("cmd")
            .args(["/C", "start", "", trimmed])
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(trimmed)
            .spawn()
            .is_ok()
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(trimmed)
            .spawn()
            .is_ok()
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = trimmed;
        false
    }
}

/// Reads plain text from the OS clipboard (Windows via `clipboard-win`).
pub fn read_os_clipboard_text() -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        clipboard_win::get_clipboard_string().map_err(|e| format!("读取剪贴板失败：{e}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("当前平台请使用 NSH 异步剪贴板读取".into())
    }
}

/// Rolls the `disconnect_copy` easter egg once per UI window creation.
/// `0` -> `"我老了！退网！"` / `"江湖再见，后会有期。"`
/// `1` -> `"老了就退网"` / `"是时候安享晚年了。"`
/// `2..20` -> `"断开连接"` / `""`
pub fn roll_disconnect_copy() -> (&'static str, &'static str, bool) {
    match fastrand::u8(0..20) {
        0 => ("我老了！退网！", "江湖再见，后会有期。", true),
        1 => ("老了就退网", "是时候安享晚年了。", true),
        _ => ("断开连接", "", false),
    }
}

/// Full-view or modal dialog kinds rendered by `views::dialogs`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TaskDialogKind {
    None,
    ImportPreview {
        task_id: u64,
        summary: String,
        account_warning: bool,
        account_label: String,
    },
    PortalConsent,
    StaticIpv4Confirm {
        adapter: String,
        ip: String,
        mask: String,
        gateway: String,
        dns: String,
    },
    UpdateInfo,
}

/// Shared reactive state store for `DrComApp`.
#[derive(Clone, Copy)]
pub struct AppState {
    // Navigation & overlays
    pub active_tab: Signal<u8>,
    pub appearance_editing: Signal<bool>,
    pub task_dialog: Signal<TaskDialogKind>,
    pub arrears_visible: Signal<bool>,
    pub arrears_title: Signal<String>,
    pub arrears_message: Signal<String>,
    pub arrears_pay_url: Signal<String>,
    pub clear_pw_confirming: Signal<bool>,
    pub adapter_picker_open: Signal<bool>,

    // Connection / snapshot state
    pub snapshot: Signal<Snapshot>,
    pub bootstrapped: Signal<bool>,
    pub host_connected: Signal<bool>,
    pub isolated: Signal<bool>,
    pub saved_username: Signal<String>,
    pub saved_password_present: Signal<bool>,
    pub active_username: Signal<String>,
    pub adapter_choices: Signal<Vec<AdapterChoice>>,

    // Login form drafts
    pub username: Signal<String>,
    pub password: Signal<String>,
    pub use_saved: Signal<bool>,
    pub show_password: Signal<bool>,
    pub failure_expanded: Signal<bool>,

    // Focus refs for Enter chain (username -> password -> submit)
    pub user_input_ref: ElementRef,
    pub pw_input_ref: ElementRef,

    // IPv4 editor drafts
    pub edit_ip: Signal<String>,
    pub edit_mask: Signal<String>,
    pub edit_gateway: Signal<String>,
    pub edit_dns: Signal<String>,
    pub editor_seeded_visible: Signal<bool>,

    // Import preview checkboxes
    pub import_account: Signal<bool>,
    pub import_balance: Signal<bool>,
    pub import_mac: Signal<bool>,
    pub import_network: Signal<bool>,

    // Diagnostics & notice toast
    pub notice: Signal<String>,
    pub notice_seq: Signal<u64>,
    pub last_diag_text: Signal<String>,

    // Theme & Appearance (applied + editor draft)
    pub theme_scheme: Signal<u8>, // 0=System, 1=Light, 2=Dark
    pub applied_appearance: Signal<Appearance>,
    pub draft_scheme: Signal<u8>,
    pub draft_source: Signal<ColorSource>,
    pub draft_rgb: Signal<Rgb>,
    pub draft_hex: Signal<String>,
    pub draft_r: Signal<String>,
    pub draft_g: Signal<String>,
    pub draft_b: Signal<String>,
    pub draft_color_error: Signal<String>,
    pub draft_reduced: Signal<bool>,

    // Easter egg (rolled once per UI window creation)
    pub disconnect_label: &'static str,
    pub disconnect_hint: &'static str,
    pub disconnect_rare: bool,
    pub disconnect_hovered: Signal<bool>,

    // ProgressStrip animation phase (0..=4)
    pub progress_tick: Signal<u8>,

    // Exiting guard
    pub exiting: Signal<bool>,

    // Optional mirror draft
    pub mirror_url: Signal<String>,

    // Test/UI hooks
    pub close_requested_to_tray: Signal<bool>,
    pub close_requested_quit: Signal<bool>,
}

impl AppState {
    pub fn new(initial_snapshot: Snapshot) -> Self {
        let initial_scheme = match std::env::var("DRCOM_THEME").as_deref() {
            Ok("light") => 1,
            Ok("dark") => 2,
            _ => match initial_snapshot.settings.theme.as_str() {
                "light" => 1,
                "dark" => 2,
                _ => 0,
            },
        };
        let app = initial_snapshot.settings.appearance;
        let seed_rgb = Rgb::from_array(app.rgb);
        let (disconnect_label, disconnect_hint, disconnect_rare) = roll_disconnect_copy();

        let state = Self {
            active_tab: signal(0),
            appearance_editing: signal(false),
            task_dialog: signal(TaskDialogKind::None),
            arrears_visible: signal(false),
            arrears_title: signal("欠费、停机或服务受限".into()),
            arrears_message: signal(String::new()),
            arrears_pay_url: signal(PAY_URL.into()),
            clear_pw_confirming: signal(false),
            adapter_picker_open: signal(false),

            snapshot: signal(initial_snapshot.clone()),
            bootstrapped: signal(false),
            host_connected: signal(true),
            isolated: signal(false),
            saved_username: signal(initial_snapshot.settings.username.clone()),
            saved_password_present: signal(false),
            active_username: signal(String::new()),
            adapter_choices: signal(Vec::new()),

            username: signal(initial_snapshot.settings.username.clone()),
            password: signal(String::new()),
            use_saved: signal(false),
            show_password: signal(false),
            failure_expanded: signal(false),

            user_input_ref: element_ref(),
            pw_input_ref: element_ref(),

            edit_ip: signal(initial_snapshot.network_editor.ip.clone()),
            edit_mask: signal(initial_snapshot.network_editor.mask.clone()),
            edit_gateway: signal(initial_snapshot.network_editor.gateway.clone()),
            edit_dns: signal(initial_snapshot.network_editor.dns.clone()),
            editor_seeded_visible: signal(initial_snapshot.network_editor.visible),

            import_account: signal(true),
            import_balance: signal(true),
            import_mac: signal(true),
            import_network: signal(true),

            notice: signal(String::new()),
            notice_seq: signal(0),
            last_diag_text: signal(String::new()),

            theme_scheme: signal(initial_scheme),
            applied_appearance: signal(app),
            draft_scheme: signal(initial_scheme),
            draft_source: signal(app.source),
            draft_rgb: signal(seed_rgb),
            draft_hex: signal(seed_rgb.to_hex_string()),
            draft_r: signal(seed_rgb.r.to_string()),
            draft_g: signal(seed_rgb.g.to_string()),
            draft_b: signal(seed_rgb.b.to_string()),
            draft_color_error: signal(String::new()),
            draft_reduced: signal(app.reduced_motion),

            disconnect_label,
            disconnect_hint,
            disconnect_rare,
            disconnect_hovered: signal(false),

            progress_tick: signal(0),
            exiting: signal(false),
            mirror_url: signal(String::new()),

            close_requested_to_tray: signal(false),
            close_requested_quit: signal(false),
        };
        state.sync_nsh_color_scheme(initial_scheme);
        state
    }

    pub fn sync_nsh_color_scheme(&self, scheme: u8) {
        let mode = match scheme {
            1 => NshAppearance::Light,
            2 => NshAppearance::Dark,
            _ => NshAppearance::System,
        };
        set_color_scheme(mode);
    }

    /// Returns whether the effective UI palette is currently dark.
    pub fn is_dark(&self) -> bool {
        let scheme = if self.appearance_editing.get() {
            self.draft_scheme.get()
        } else {
            self.theme_scheme.get()
        };
        match scheme {
            1 => false,
            2 => true,
            _ => dark(),
        }
    }

    /// Returns the currently active `ThemeTokens` (live-previewing the draft while in `AppearanceView`).
    pub fn tokens(&self) -> ThemeTokens {
        let seed = if self.appearance_editing.get() {
            self.draft_rgb.get()
        } else {
            Rgb::from_array(self.applied_appearance.get().rgb)
        };
        derive_tokens(seed, self.is_dark())
    }

    /// Returns effective `reduced_motion` flag (live-previewing draft while in `AppearanceView`).
    pub fn reduced_motion(&self) -> bool {
        if self.appearance_editing.get() {
            self.draft_reduced.get()
        } else {
            self.applied_appearance.get().reduced_motion
        }
    }

    /// Shows a transient inverse-surface toast notice that auto-dismisses after 6 seconds.
    pub fn notify(&self, message: impl Into<String>) {
        let msg = message.into();
        if msg.is_empty() {
            self.notice.set(String::new());
            return;
        }
        let next = self.notice_seq.get_untracked().wrapping_add(1);
        self.notice_seq.set(next);
        self.notice.set(msg);

        let notice = self.notice;
        let notice_seq = self.notice_seq;
        spawn(async move {
            timer(Duration::from_secs(6)).await;
            if notice_seq.get_untracked() == next {
                notice.set(String::new());
            }
        });
    }

    pub fn dismiss_notice(&self) {
        self.notice_seq.update(|n| *n = n.wrapping_add(1));
        self.notice.set(String::new());
    }

    /// Switches tabs, resets transient password visibility, and refreshes adapters on Tab 2.
    pub fn switch_tab(&self, tab: u8, client: &BackendClient) {
        let target = tab % 3;
        self.show_password.set(false);
        self.clear_pw_confirming.set(false);
        self.adapter_picker_open.set(false);
        self.active_tab.set(target);
        if target == 2 {
            client.request_adapter_choices();
        }
    }

    /// Applies a `BootstrapData` payload received from `drcom-nsh-host` or standalone isolated service.
    pub fn apply_bootstrap(&self, data: BootstrapData) {
        let has_saved_pw = data
            .saved_password
            .as_deref()
            .is_some_and(|p| !p.is_empty());
        self.isolated.set(data.isolated);
        self.saved_username.set(data.saved_username.clone());
        self.saved_password_present.set(has_saved_pw);
        self.active_username
            .set(data.active_username.unwrap_or_default());
        self.adapter_choices.set(data.adapter_choices);

        if self.username.get_untracked().is_empty() && !data.saved_username.is_empty() {
            self.username.set(data.saved_username.clone());
        }
        if let Some(pw) = data.saved_password
            && self.password.get_untracked().is_empty()
            && !pw.is_empty()
        {
            self.password.set(pw);
        }
        self.use_saved
            .set(!data.saved_username.trim().is_empty() && has_saved_pw);
        self.apply_snapshot(data.snapshot);
        self.bootstrapped.set(true);
    }

    /// Applies a new backend `Snapshot` while keeping user-typed drafts safe.
    pub fn apply_snapshot(&self, snap: Snapshot) {
        // Sync editor inputs only when the editor transitions open or message updates from backend.
        let prev_visible = self.editor_seeded_visible.get_untracked();
        if snap.network_editor.visible && !prev_visible {
            self.edit_ip.set(snap.network_editor.ip.clone());
            self.edit_mask.set(snap.network_editor.mask.clone());
            self.edit_gateway.set(snap.network_editor.gateway.clone());
            self.edit_dns.set(snap.network_editor.dns.clone());
        }
        self.editor_seeded_visible.set(snap.network_editor.visible);

        // Sync appearance/theme when not actively editing draft.
        if !self.appearance_editing.get_untracked() {
            let scheme = match std::env::var("DRCOM_THEME").as_deref() {
                Ok("light") => 1,
                Ok("dark") => 2,
                _ => match snap.settings.theme.as_str() {
                    "light" => 1,
                    "dark" => 2,
                    _ => 0,
                },
            };
            if self.theme_scheme.get_untracked() != scheme {
                self.theme_scheme.set(scheme);
                self.sync_nsh_color_scheme(scheme);
            }
            self.applied_appearance.set(snap.settings.appearance);
        }

        // Sync saved username display.
        self.saved_username.set(snap.settings.username.clone());

        // Reset password visibility when session transitions active.
        let was_active = self.snapshot.get_untracked().connection.session_active;
        if was_active != snap.connection.session_active {
            self.show_password.set(false);
        }

        // Surface import preview dialog when backend asks for confirmation.
        if let Some(preview) = &snap.import_preview
            && preview.visible
        {
            let mut summary_parts = Vec::new();
            if !preview.username.is_empty() {
                summary_parts.push(format!("账号：{}", mask_account(&preview.username)));
            }
            if !preview.balance.is_empty() {
                summary_parts.push(format!("余额：{}", preview.balance));
            }
            if !preview.mac.is_empty() {
                summary_parts.push(format!("登记 MAC：{}", preview.mac));
            }
            if !preview.ipv4.is_empty() {
                summary_parts.push(format!("IPv4：{}", mask_ip(&preview.ipv4)));
            }
            if !preview.message.is_empty() {
                summary_parts.push(preview.message.clone());
            }
            let summary = summary_parts.join("\n");
            self.task_dialog.set(TaskDialogKind::ImportPreview {
                task_id: preview.task_id,
                summary,
                account_warning: preview.account_confirmation_required,
                account_label: mask_account(&preview.username),
            });
            self.import_network.set(!snap.connection.session_active);
        }

        self.snapshot.set(snap);
    }

    /// Processes a single event coming from `ipc_client`.
    pub fn handle_backend_event(&self, event: BackendEvent, client: &BackendClient) {
        match event {
            BackendEvent::Bootstrapped(data) => {
                self.host_connected.set(true);
                self.apply_bootstrap(data);
            }
            BackendEvent::Snapshot(snap) => {
                self.apply_snapshot(snap);
            }
            BackendEvent::Notification(notification) => match notification {
                Notification::State { snapshot } => {
                    self.apply_snapshot(snapshot);
                }
                Notification::HideToTray { .. } => {
                    self.trigger_close_to_tray(client);
                }
                Notification::OpenUrl { url } => {
                    if !open_external_url(&url) {
                        self.notify("已阻止打开非 HTTP/HTTPS 链接");
                    }
                }
                Notification::ArrearsAlert { message, pay_url } => {
                    self.arrears_title.set("欠费、停机或服务受限".into());
                    self.arrears_message.set(message);
                    self.arrears_pay_url.set(if is_safe_http_url(&pay_url) {
                        pay_url
                    } else {
                        PAY_URL.into()
                    });
                    self.arrears_visible.set(true);
                }
                Notification::FillUsername { username } => {
                    let prev = self.username.get_untracked();
                    if prev.trim() != username.trim() {
                        self.password.set(String::new());
                        self.saved_password_present.set(false);
                        self.use_saved.set(false);
                    }
                    self.username.set(username);
                    self.notify("已从导入数据填入账号");
                }
                Notification::ExitReady => {
                    self.exit_process();
                }
            },
            BackendEvent::HostEvent(host_ev) => match host_ev {
                HostEvent::FocusWindow => {
                    let w = nsh_core::element::desktop::current_window();
                    w.show();
                    w.focus();
                }
                HostEvent::CloseWindow => {
                    self.exit_process();
                }
            },
            BackendEvent::DiagnosticsText { full, text } => {
                self.last_diag_text.set(text.clone());
                let text_for_clip = text;
                spawn(async move {
                    let _ = set_clipboard_text(text_for_clip).await;
                });
                if full {
                    // Export full diagnostics into clipboard as a safe non-blocking fallback.
                    self.notify("已生成完整诊断报告并复制到剪贴板");
                } else {
                    self.notify("已复制脱敏诊断报告到剪贴板");
                }
            }
            BackendEvent::AdapterChoices(choices) => {
                self.adapter_choices.set(choices);
            }
            BackendEvent::ActiveUsername(user) => {
                self.active_username.set(user.unwrap_or_default());
            }
            BackendEvent::Feedback { text } => {
                self.notify(text);
            }
            BackendEvent::Error(err) => {
                self.notify(err);
            }
            BackendEvent::Disconnected(reason) => {
                self.host_connected.set(false);
                self.notify(reason);
            }
        }
    }

    /// Submits the login form using current drafts.
    pub fn submit_login(&self, client: &BackendClient) {
        let snap = self.snapshot.get_untracked();
        if snap.network_editor.busy || snap.connection.session_active {
            return;
        }
        let username = self.username.get_untracked().trim().to_owned();
        let password = self.password.get_untracked();
        if username.is_empty() {
            self.notify("请输入校园网账号");
            self.user_input_ref.focus();
            return;
        }
        if password.is_empty() && !self.use_saved.get_untracked() {
            self.notify("请输入校园网密码");
            self.pw_input_ref.focus();
            return;
        }
        let auto_reconnect = snap.settings.auto_reconnect;
        client.execute(Command::Login {
            username,
            password,
            auto_reconnect,
        });
    }

    /// Saves account credentials without altering ordinary preferences.
    pub fn save_account(&self, client: &BackendClient) {
        let username = self.username.get_untracked().trim().to_owned();
        let password = self.password.get_untracked();
        if username.is_empty() {
            self.notify("请先输入账号再保存");
            return;
        }
        if password.is_empty() {
            self.notify("请输入密码后再保存");
            return;
        }
        client.execute(Command::SaveAccount {
            username: username.clone(),
            password,
        });
        self.saved_username.set(username);
        self.saved_password_present.set(true);
        self.use_saved.set(true);
        self.notify("已请求保存账号");
    }

    /// Opens the Appearance editor initialized from currently applied settings.
    pub fn open_appearance_editor(&self) {
        let app = self.applied_appearance.get_untracked();
        let rgb = Rgb::from_array(app.rgb);
        let scheme = self.theme_scheme.get_untracked();
        self.draft_scheme.set(scheme);
        self.draft_source.set(app.source);
        self.draft_rgb.set(rgb);
        self.draft_hex.set(rgb.to_hex_string());
        self.draft_r.set(rgb.r.to_string());
        self.draft_g.set(rgb.g.to_string());
        self.draft_b.set(rgb.b.to_string());
        self.draft_color_error.set(String::new());
        self.draft_reduced.set(app.reduced_motion);
        self.appearance_editing.set(true);
        self.sync_nsh_color_scheme(scheme);
    }

    /// Discards appearance draft edits and restores the applied palette.
    pub fn cancel_appearance_editor(&self) {
        self.appearance_editing.set(false);
        self.draft_color_error.set(String::new());
        self.sync_nsh_color_scheme(self.theme_scheme.get_untracked());
    }

    /// Resets the appearance draft to MD3E defaults (`#2563EB`, System, Theme, reduced=false).
    pub fn reset_appearance_draft(&self) {
        let default_rgb = Rgb::from_hex(DEFAULT_SEED_HEX);
        self.draft_scheme.set(0);
        self.draft_source.set(ColorSource::Theme);
        self.draft_rgb.set(default_rgb);
        self.draft_hex.set(default_rgb.to_hex_string());
        self.draft_r.set(default_rgb.r.to_string());
        self.draft_g.set(default_rgb.g.to_string());
        self.draft_b.set(default_rgb.b.to_string());
        self.draft_color_error.set(String::new());
        self.draft_reduced.set(false);
        self.sync_nsh_color_scheme(0);
    }

    pub fn select_draft_color(&self, rgb: Rgb, source: ColorSource) {
        self.draft_source.set(source);
        self.draft_rgb.set(rgb);
        self.draft_hex.set(rgb.to_hex_string());
        self.draft_r.set(rgb.r.to_string());
        self.draft_g.set(rgb.g.to_string());
        self.draft_b.set(rgb.b.to_string());
        self.draft_color_error.set(String::new());
    }

    pub fn update_draft_hex(&self, text: &str) {
        self.draft_hex.set(text.to_owned());
        if let Some(rgb) = parse_hex_color(text) {
            self.draft_rgb.set(rgb);
            self.draft_r.set(rgb.r.to_string());
            self.draft_g.set(rgb.g.to_string());
            self.draft_b.set(rgb.b.to_string());
            self.draft_color_error.set(String::new());
        } else {
            self.draft_color_error
                .set("请输入有效的 6 位十六进制颜色，例如 #2563EB".into());
        }
    }

    pub fn update_draft_rgb_channel(&self, channel: u8, text: &str) {
        match channel {
            0 => self.draft_r.set(text.to_owned()),
            1 => self.draft_g.set(text.to_owned()),
            _ => self.draft_b.set(text.to_owned()),
        }
        let r = parse_rgb_channel(&self.draft_r.get_untracked());
        let g = parse_rgb_channel(&self.draft_g.get_untracked());
        let b = parse_rgb_channel(&self.draft_b.get_untracked());
        if let (Some(r), Some(g), Some(b)) = (r, g, b) {
            let rgb = Rgb::new(r, g, b);
            self.draft_rgb.set(rgb);
            self.draft_hex.set(rgb.to_hex_string());
            self.draft_color_error.set(String::new());
        } else {
            self.draft_color_error
                .set("RGB 每个通道请输入 0–255 的整数".into());
        }
    }

    pub fn apply_appearance_draft(&self, client: &BackendClient) {
        if !self.draft_color_error.get_untracked().is_empty() {
            return;
        }
        let scheme = self.draft_scheme.get_untracked();
        let theme = match scheme {
            1 => "light",
            2 => "dark",
            _ => "auto",
        }
        .to_owned();
        let appearance = Appearance {
            source: self.draft_source.get_untracked(),
            rgb: self.draft_rgb.get_untracked().to_array(),
            reduced_motion: self.draft_reduced.get_untracked(),
        };
        let snap = self.snapshot.get_untracked();
        self.theme_scheme.set(scheme);
        self.applied_appearance.set(appearance);
        self.appearance_editing.set(false);
        self.sync_nsh_color_scheme(scheme);
        client.execute(Command::SaveAppearance {
            theme,
            appearance: Some(appearance),
            hide_after_login: snap.settings.hide_after_login,
            adapter_id: snap.settings.adapter_id,
        });
        self.notify("已应用外观与颜色");
    }

    /// Triggers close-to-tray behavior: notifies host and exits UI process so OS reclaims 100% RAM.
    pub fn trigger_close_to_tray(&self, client: &BackendClient) {
        self.close_requested_to_tray.set(true);
        if self.exiting.get_untracked() {
            return;
        }
        self.exiting.set(true);
        client.send_ui_closing();
        nsh_core::element::desktop::quit();
    }

    /// Triggers full application quit (`QuitHost` -> bounded timeout exit).
    pub fn trigger_quit_app(&self, client: &BackendClient) {
        self.close_requested_quit.set(true);
        if self.exiting.get_untracked() {
            return;
        }
        self.exiting.set(true);
        client.send_quit_host();
        if !client.is_host_managed() {
            nsh_core::element::desktop::quit();
            return;
        }
        spawn(async move {
            timer(Duration::from_secs(3)).await;
            nsh_core::element::desktop::quit();
        });
    }

    pub fn exit_process(&self) {
        if !self.exiting.get_untracked() {
            self.exiting.set(true);
        }
        nsh_core::element::desktop::quit();
    }

    /// Handles window close button (`×`) according to `minimize_to_tray`.
    pub fn handle_window_close_press(&self, client: &BackendClient) {
        let minimize = self.snapshot.get_untracked().settings.minimize_to_tray;
        if minimize {
            self.trigger_close_to_tray(client);
        } else {
            self.trigger_quit_app(client);
        }
    }

    /// Helper for opening the campus portal notice URL for the active session.
    pub fn open_portal_for_session(&self) {
        let user = self.active_username.get_untracked();
        if user.trim().is_empty() {
            self.notify("当前没有可用的在线账号");
            return;
        }
        let url = post_login_url(&user);
        if !open_external_url(&url) {
            self.notify("打开校园网之窗失败");
        }
    }

    pub fn open_pay_url(&self) {
        let url = self.arrears_pay_url.get_untracked();
        if !open_external_url(&url) {
            let _ = open_external_url(PAY_URL);
        }
    }

    /// Imports raw self-service text from clipboard into backend preview.
    pub fn import_from_clipboard(&self, client: &BackendClient) {
        match read_os_clipboard_text() {
            Ok(raw) if !raw.trim().is_empty() => {
                client.execute(Command::PreviewSelfService {
                    raw_text: raw,
                    source: "剪贴板".into(),
                });
            }
            Ok(_) => self.notify("剪贴板为空，请先复制自助平台信息"),
            Err(err) => self.notify(err),
        }
    }

    /// Builds a diagnostic conclusion string for `NetworkView` & `ConnectView`.
    pub fn conclusion_text(&self) -> &'static str {
        let s = self.snapshot.get();
        let p = &s.probe;
        if s.recovery_pending {
            "上次网络修改未完成，请检查并恢复配置"
        } else if s.balance.source == "server" {
            "账号费用异常，请在自助平台确认服务状态"
        } else if p.busy {
            "正在检测网络…"
        } else if !s.adapter.available {
            "未找到可用网卡，请检查网络连接"
        } else if !s.adapter.mac_mismatch_warning.is_empty() {
            "登记 MAC 不匹配，请核对网卡及自助平台资料"
        } else if p.checked_at.as_ref().is_some_and(|v| v.contains("已过期")) {
            "检测结果已过期，请重新运行网络诊断"
        } else if p.campus_state == 3 {
            "校园网不可达，请核对网络参数"
        } else if p.ipv4_state == 1 || p.ipv6_state == 1 {
            "外网可用"
        } else if p.campus_state == 1 && p.ipv4_state == 3 {
            "校园网可用，外网连接失败"
        } else if p.campus_state == 1 {
            "校园网可用"
        } else {
            "尚未确认连通性，建议运行检测"
        }
    }

    pub fn trigger_probe(&self, client: &BackendClient, kind: ProbeKind) {
        client.execute(Command::Probe { kind });
    }

    pub fn restore_network(&self, client: &BackendClient, mode: RecoveryMode) {
        client.execute(Command::RestoreNetwork { mode });
    }
}
