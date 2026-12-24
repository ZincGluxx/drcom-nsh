//! Root `DrComApp` component — Pure-Rust Longbridge NSH `=0.11.0`.
//!
//! IMPORTANT: `drcom-nsh-ui` deliberately NEVER calls `set_tray(...)`.
//! The system tray belongs exclusively to the resident `drcom-nsh-host` process.

use std::time::Duration;

use drcom_service::{Command, Service, ServiceOptions};
use nsh_core::{
    desktop::{WindowAttributes, WindowKind},
    element::desktop::window as app_window,
    prelude::*,
};

use crate::components::{ButtonKind, GroupPos, action_button, segmented_tabs, status_pill};
use crate::ipc_client::{BackendMode, start_backend};
use crate::state::{AppState, TaskDialogKind, connection_phase_id};
use crate::theme::radii;
use crate::views::{
    appearance::appearance_view,
    connect::connect_view,
    dialogs::{arrears_dialog_modal, task_dialog_overlay},
    network::network_view,
    network_editor::network_editor_view,
    settings::settings_view,
};

/// Creates a clean initial placeholder snapshot for immediate first-frame paint
/// before `BootstrapData` arrives from `drcom-nsh-host`.
fn initial_snapshot() -> drcom_service::Snapshot {
    Service::new(ServiceOptions::for_test()).snapshot()
}

fn resolve_startup_mode() -> BackendMode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match BackendMode::from_env_and_args(&args) {
        Ok(mode) => mode,
        Err(_) => BackendMode::StandaloneIsolated,
    }
}

#[component]
pub fn DrComApp() -> impl IntoElement {
    let state = AppState::new(initial_snapshot());
    let mode = resolve_startup_mode();
    let (client, mut ev_rx) = start_backend(mode);

    // Stream live backend notifications & host events into reactive NSH signals.
    let client_ev = client.clone();
    spawn(async move {
        while let Some(ev) = ev_rx.recv().await {
            state.handle_backend_event(ev, &client_ev);
        }
    });

    // Low-CPU 450ms stepper strictly for connecting ProgressStrip when reduced_motion is off.
    set_interval(Duration::from_millis(450), move || {
        let snap = state.snapshot.get_untracked();
        let phase = connection_phase_id(snap.connection.phase);
        if matches!(phase, 1 | 3) && !state.reduced_motion() {
            state.progress_tick.update(|n| *n = n.wrapping_add(1));
        }
    });

    // Escape closes top-most overlay/editor cleanly.
    let client_esc = client.clone();
    on_key("escape", move |_| {
        if state.arrears_visible.get_untracked() {
            state.arrears_visible.set(false);
        } else if !matches!(state.task_dialog.get_untracked(), TaskDialogKind::None) {
            if let TaskDialogKind::ImportPreview { task_id, .. } = state.task_dialog.get_untracked()
            {
                client_esc.execute(Command::CancelSelfServiceImport { task_id });
            }
            state.task_dialog.set(TaskDialogKind::None);
        } else if state.appearance_editing.get_untracked() {
            state.cancel_appearance_editor();
        } else if state.snapshot.get_untracked().network_editor.visible
            && !state.snapshot.get_untracked().network_editor.busy
        {
            client_esc.execute(Command::CloseNetworkEditor);
        }
    });

    let mut attrs = WindowAttributes::default();
    attrs.min_size = Some(Some(size(px(360.0), px(410.0))));
    attrs.max_size = Some(Some(size(px(540.0), px(700.0))));
    attrs.resizable = Some(true);
    attrs.close_on_press = Some(false);

    let client_close = client.clone();
    app_window()
        .id("main")
        .kind(WindowKind::Normal)
        .title("DrCom 校园网助手")
        .default_size(size(px(400.0), px(500.0)))
        .attributes(attrs)
        .on_close_press(move |_| {
            state.handle_window_close_press(&client_close);
        })
        .content(move || {
            let client_tabs = client.clone();
            let client_connect = client.clone();
            let client_net = client.clone();
            let client_settings = client.clone();
            let client_editor = client.clone();
            let client_app = client.clone();
            let client_dlg = client.clone();

            let compact = move || window().height < px(470.0);
            let show_editor = move || state.snapshot.get().network_editor.visible;
            let show_appearance = move || state.appearance_editing.get();
            let show_task = move || !matches!(state.task_dialog.get(), TaskDialogKind::None);
            let show_arrears = move || state.arrears_visible.get();
            let show_main = move || !show_editor() && !show_appearance() && !show_task();

            let c_tab_bar = client.clone();
            let c_tabs = client_tabs;
            let main_view_builder = move || {
                let c_tab = c_tab_bar.clone();
                let c_rec = c_tabs.clone();
                let c_conn = client_connect.clone();
                let c_net = client_net.clone();
                let c_set = client_settings.clone();

                // Audit L1: persistent compact header bar + StatusPill on all 3 main tabs.
                let header_bar = view()
                    .w_full()
                    .h(move || if compact() { px(36.0) } else { px(38.0) })
                    .px(px(16.0))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                view()
                                    .w(px(28.0))
                                    .h(px(28.0))
                                    .rounded(px(10.0))
                                    .bg(move || state.tokens().primary_container.to_adaptive())
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        text("◉")
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(move || {
                                                state.tokens().on_primary_container.to_adaptive()
                                            }),
                                    ),
                            )
                            .child(
                                text(move || {
                                    if compact() || state.snapshot.get().connection.online {
                                        "DrCom"
                                    } else {
                                        match state.active_tab.get() {
                                            1 => "网络诊断",
                                            2 => "设置",
                                            _ => "DrCom 校园网助手",
                                        }
                                    }
                                })
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || state.tokens().heading_text.to_adaptive()),
                            ),
                    )
                    .child(status_pill(state));

                view()
                    .w_full()
                    .flex_1()
                    .flex_col()
                    .pt(move || if compact() { px(6.0) } else { px(10.0) })
                    .child(header_bar)
                    .child(
                        scroll().flex_1().child(
                            view()
                                .w_full()
                                .px(px(16.0))
                                .pt(px(8.0))
                                .pb(move || if compact() { px(6.0) } else { px(12.0) })
                                .child(when(
                                    move || state.active_tab.get() == 0,
                                    move || connect_view(state, c_conn.clone(), compact),
                                ))
                                .child(when(
                                    move || state.active_tab.get() == 1,
                                    move || network_view(state, c_net.clone()),
                                ))
                                .child(when(
                                    move || state.active_tab.get() == 2,
                                    move || settings_view(state, c_set.clone()),
                                )),
                        ),
                    )
                    .child(when(
                        move || {
                            state.snapshot.get().recovery_pending
                                && state.active_tab.get() != 1
                                && !show_editor()
                        },
                        move || {
                            let c_r = c_rec.clone();
                            view()
                                .w_full()
                                .px(px(16.0))
                                .pb(px(6.0))
                                .child(action_button(
                                    state,
                                    "上次网络操作未完成 · 前往网络诊断",
                                    ButtonKind::Danger,
                                    34.0,
                                    GroupPos::Single,
                                    || false,
                                    "btn-recovery-jump",
                                    move || state.switch_tab(1, &c_r),
                                ))
                        },
                    ))
                    .child(when(
                        move || !state.notice.get().is_empty() && !show_arrears(),
                        move || {
                            view().w_full().px(px(16.0)).pb(px(6.0)).child(
                                view()
                                    .w_full()
                                    .rounded(px(radii::BANNER))
                                    .bg(move || state.tokens().inverse_surface.to_adaptive())
                                    .pl(px(12.0))
                                    .pr(px(8.0))
                                    .py(px(8.0))
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        text(move || state.notice.get())
                                            .flex_1()
                                            .text_size(px(12.0))
                                            .text_color(move || {
                                                state.tokens().inverse_on_surface.to_adaptive()
                                            })
                                            .number_of_lines(5),
                                    )
                                    .child(
                                        view()
                                            .h(px(26.0))
                                            .px(px(10.0))
                                            .rounded(px(13.0))
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .on_press(move || state.dismiss_notice())
                                            .child(
                                                text("关闭")
                                                    .text_size(px(11.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(move || {
                                                        state
                                                            .tokens()
                                                            .inverse_on_surface
                                                            .to_adaptive()
                                                    }),
                                            ),
                                    ),
                            )
                        },
                    ))
                    .child(segmented_tabs(state, move |idx| {
                        state.switch_tab(idx, &c_tab);
                    }))
            };

            view()
                .w_full()
                .h_full()
                .relative()
                .bg(move || state.tokens().window_background.to_adaptive())
                .child(when(show_main, main_view_builder))
                .child(when(show_editor, move || {
                    network_editor_view(state, client_editor.clone())
                }))
                .child(when(show_appearance, move || {
                    appearance_view(state, client_app.clone())
                }))
                .child(when(show_task, move || {
                    task_dialog_overlay(state, client_dlg.clone())
                }))
                .child(when(show_arrears, move || arrears_dialog_modal(state)))
        })
}
