//! Root `DrComApp` component — Pure-Rust Longbridge NSH `=0.11.0`,
//! faithfully aligned with `drcom-m3-expressive.pen` (Pages 01–07).
//!
//! IMPORTANT: `drcom-nsh-ui` deliberately NEVER calls `set_tray(...)`.
//! The system tray belongs exclusively to the resident `drcom-nsh-host` process.

use std::time::Duration;

use drcom_service::{Command, ProbeKind, Service, ServiceOptions};
use nsh_core::{
    desktop::{WindowAttributes, WindowKind},
    element::desktop::window as app_window,
    prelude::*,
};

use crate::components::{
    ButtonKind, GroupPos, action_button, action_button_icon, segmented_tabs, status_pill,
};
use crate::icons::{Icon, scallop_emblem, vector_icon};
use crate::ipc_client::{BackendMode, PreviewConfig, apply_preview_snapshot, start_backend};
use crate::state::{AppState, TaskDialogKind, connection_phase_id, mask_account};
use crate::theme::radii;
use crate::views::{
    appearance::appearance_view,
    connect::connect_view,
    dialogs::{arrears_dialog_modal, task_dialog_overlay},
    network::network_view,
    network_editor::network_editor_view,
    settings::settings_view,
};

fn initial_snapshot() -> drcom_service::Snapshot {
    Service::new(ServiceOptions::for_test()).snapshot()
}

fn resolve_startup_mode(args: &[String]) -> (BackendMode, PreviewConfig) {
    let preview = if args.iter().any(|a| a == "--preview") {
        PreviewConfig::from_args(args)
    } else {
        PreviewConfig::default()
    };
    let mode = match BackendMode::from_env_and_args(args) {
        Ok(mode) => mode,
        Err(_) => BackendMode::StandaloneIsolated,
    };
    (mode, preview)
}

#[component]
pub fn DrComApp() -> impl IntoElement {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, preview_cfg) = resolve_startup_mode(&args);
    let is_demo_preview = preview_cfg.online || preview_cfg.adapter;
    let init_snap = apply_preview_snapshot(initial_snapshot(), &preview_cfg);
    let state = AppState::new(init_snap);
    if preview_cfg.initial_tab > 0 {
        state.active_tab.set(preview_cfg.initial_tab);
    }
    if preview_cfg.online {
        state.active_username.set("202600001".into());
        state.saved_username.set("202600001".into());
        state.saved_password_present.set(true);
    }
    if preview_cfg.open_appearance {
        state.open_appearance_editor();
    }

    let (client, mut ev_rx) = start_backend(mode);

    // Stream live backend notifications & host events into reactive NSH signals.
    let client_ev = client.clone();
    spawn(async move {
        while let Some(ev) = ev_rx.recv().await {
            if is_demo_preview
                && matches!(
                    ev,
                    crate::ipc_client::BackendEvent::Bootstrapped(_)
                        | crate::ipc_client::BackendEvent::Notification(
                            drcom_service::Notification::State { .. }
                        )
                        | crate::ipc_client::BackendEvent::Snapshot(_)
                )
            {
                // Keep static preview snapshot intact when `--preview-online` / `--preview-adapter` is used.
                continue;
            }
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
                let c_net_hdr = client_net.clone();
                let c_set = client_settings.clone();

                // Pencil-aligned per-tab app bar (S1 / S4 / S6 / S10).
                let header_bar = view()
                    .w_full()
                    .h(move || {
                        let tab = state.active_tab.get();
                        let online = state.snapshot.get().connection.online;
                        if tab == 0 && !online && !state.use_saved.get() {
                            px(32.0)
                        } else if tab == 1 {
                            px(44.0)
                        } else if tab == 2 {
                            px(40.0)
                        } else {
                            px(48.0)
                        }
                    })
                    .px(px(16.0))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex_row()
                            .items_center()
                            .gap(px(10.0))
                            .child(when(
                                move || {
                                    state.active_tab.get() != 0
                                        || state.snapshot.get().connection.online
                                        || state.use_saved.get()
                                },
                                move || {
                                    view()
                                        .child(when(
                                            move || state.active_tab.get() == 0,
                                            move || {
                                                scallop_emblem(
                                                    Icon::Wifi,
                                                    36.0,
                                                    move || state.tokens().primary_container,
                                                    move || state.tokens().on_primary_container,
                                                )
                                            },
                                        ))
                                        .child(when(
                                            move || state.active_tab.get() == 1,
                                            move || {
                                                scallop_emblem(
                                                    Icon::Lan,
                                                    36.0,
                                                    move || state.tokens().primary_container,
                                                    move || state.tokens().on_primary_container,
                                                )
                                            },
                                        ))
                                        .child(when(
                                            move || state.active_tab.get() == 2,
                                            move || {
                                                scallop_emblem(
                                                    Icon::Settings,
                                                    36.0,
                                                    move || state.tokens().primary_container,
                                                    move || state.tokens().on_primary_container,
                                                )
                                            },
                                        ))
                                },
                            ))
                            .child(
                                text(move || match state.active_tab.get() {
                                    1 => "网络诊断",
                                    2 => "设置",
                                    _ if state.snapshot.get().connection.online
                                        || state.use_saved.get()
                                        || compact() =>
                                    {
                                        "DrCom"
                                    }
                                    _ => "DrCom 校园网助手",
                                })
                                .text_size(move || {
                                    if state.active_tab.get() == 0
                                        && !state.snapshot.get().connection.online
                                        && !state.use_saved.get()
                                    {
                                        px(16.0)
                                    } else {
                                        px(22.0)
                                    }
                                })
                                .font_weight(FontWeight::BOLD)
                                .number_of_lines(1)
                                .text_color(move || state.tokens().heading_text.to_adaptive()),
                            ),
                    )
                    .child(when(
                        move || state.active_tab.get() == 0,
                        move || status_pill(state),
                    ))
                    .child(when(
                        move || state.active_tab.get() == 1,
                        move || {
                            let c_p = c_net_hdr.clone();
                            action_button_icon(
                                state,
                                Icon::Refresh,
                                move || {
                                    let p = state.snapshot.get().probe;
                                    if p.busy {
                                        "检测中…"
                                    } else if p.checked_at.is_some() {
                                        "重新检测"
                                    } else {
                                        "一键诊断"
                                    }
                                },
                                ButtonKind::Primary,
                                40.0,
                                GroupPos::Single,
                                move || state.snapshot.get().probe.busy,
                                "btn-probe-all",
                                move || state.trigger_probe(&c_p, ProbeKind::All),
                            )
                        },
                    ))
                    .child(when(
                        move || state.active_tab.get() == 2,
                        move || {
                            let has_saved = move || !state.saved_username.get().trim().is_empty();
                            view()
                                .h(px(28.0))
                                .px(px(10.0))
                                .rounded(px(99.0))
                                .flex_row()
                                .items_center()
                                .gap(px(5.0))
                                .bg(move || {
                                    let t = state.tokens();
                                    if has_saved() {
                                        t.primary_container.to_adaptive()
                                    } else {
                                        t.surface_subtle.to_adaptive()
                                    }
                                })
                                .child(vector_icon(Icon::Person, 15.0, move || {
                                    let t = state.tokens();
                                    if has_saved() {
                                        t.on_primary_container
                                    } else {
                                        t.body_text
                                    }
                                }))
                                .child(
                                    text(move || {
                                        let saved = state.saved_username.get();
                                        if saved.trim().is_empty() {
                                            "偏好自动保存".into()
                                        } else {
                                            format!("已保存 {}", mask_account(&saved))
                                        }
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || {
                                        let t = state.tokens();
                                        if has_saved() {
                                            t.on_primary_container.to_adaptive()
                                        } else {
                                            t.body_text.to_adaptive()
                                        }
                                    }),
                                )
                        },
                    ));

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
                                .pb(move || if compact() { px(6.0) } else { px(10.0) })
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
