//! `ConnectView` (Tab 0): offline login, saved-account hero, connecting progress strip,
//! online duration timer with `OnTonal` balance button (audit C1), `校园网之窗`,
//! and the rare `disconnect_copy` easter egg.

use drcom_service::Command;
use nsh_core::prelude::*;

use crate::components::{
    ButtonKind, GroupPos, SegmentPos, action_button, failure_banner, info_row, input_field,
    mac_mismatch_banner, progress_strip, tonal_panel,
};
use crate::ipc_client::BackendClient;
use crate::state::{AppState, connection_phase_id, format_online_clock, mask_account, mask_ip};
use crate::theme::radii;

pub fn connect_view(
    state: AppState,
    client: BackendClient,
    compact: impl Fn() -> bool + 'static + Clone,
) -> impl IntoElement {
    let client_offline = client.clone();
    let client_connecting = client.clone();
    let client_online = client.clone();
    let compact_offline = compact.clone();

    view()
        .w_full()
        .gap(move || if compact() { px(6.0) } else { px(8.0) })
        .child(when(
            move || !state.snapshot.get().connection.session_active,
            move || offline_section(state, client_offline.clone(), compact_offline.clone()),
        ))
        .child(when(
            move || {
                let c = state.snapshot.get().connection;
                c.session_active && !c.online
            },
            move || connecting_section(state, client_connecting.clone()),
        ))
        .child(when(
            move || {
                let c = state.snapshot.get().connection;
                c.session_active && c.online
            },
            move || online_section(state, client_online.clone()),
        ))
        .child(when(
            move || !state.snapshot.get().adapter.mac_mismatch_warning.is_empty(),
            move || {
                mac_mismatch_banner(state, move || {
                    state.snapshot.get().adapter.mac_mismatch_warning
                })
            },
        ))
}

fn has_failure(state: AppState) -> bool {
    let snap = state.snapshot.get();
    !snap.connection.online
        && !snap.failure.message.is_empty()
        && snap.failure.message != "本次运行尚未发生连接问题"
}

fn offline_section(
    state: AppState,
    client: BackendClient,
    compact: impl Fn() -> bool + 'static + Clone,
) -> impl IntoElement {
    let client_submit_pw = client.clone();
    let client_login_btn = client.clone();
    let client_save_btn = client.clone();
    let client_refresh = client.clone();
    let client_sync_bal = client.clone();
    let compact_hero = compact.clone();
    let compact_hint = compact.clone();
    let compact_btn = compact.clone();
    let compact_bal = compact.clone();

    let pw_ref = state.pw_input_ref;
    let user_ref = state.user_input_ref;

    let hero_or_failure = view()
        .w_full()
        .gap(px(8.0))
        .child(when(
            move || has_failure(state),
            move || failure_banner(state),
        ))
        .child(when(
            move || !state.use_saved.get() && !compact_hero() && !has_failure(state),
            move || {
                view()
                    .w_full()
                    .h(px(64.0))
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        view()
                            .w(px(56.0))
                            .h(px(56.0))
                            .rounded(px(20.0))
                            .items_center()
                            .justify_center()
                            .bg(move || state.tokens().primary_container.to_adaptive())
                            .child(
                                text("◉")
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(move || {
                                        state.tokens().on_primary_container.to_adaptive()
                                    }),
                            ),
                    )
                    .child(
                        view()
                            .flex_1()
                            .gap(px(2.0))
                            .child(
                                text("连接校园网")
                                    .text_size(px(24.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(move || state.tokens().heading_text.to_adaptive()),
                            )
                            .child(
                                text(move || state.snapshot.get().connection.detail)
                                    .text_size(px(12.0))
                                    .text_color(move || state.tokens().body_text.to_adaptive())
                                    .number_of_lines(2),
                            ),
                    )
            },
        ));

    let saved_card = when(
        move || state.use_saved.get(),
        move || {
            tonal_panel(
                state,
                |t| t.primary_container,
                14.0,
                16.0,
                view()
                    .w_full()
                    .gap(px(8.0))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(text("●").text_size(px(10.0)).text_color(move || {
                                state.tokens().on_primary_container.to_adaptive()
                            }))
                            .child(
                                text("已保存账号")
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || {
                                        state.tokens().on_primary_container.to_adaptive()
                                    }),
                            ),
                    )
                    .child(
                        text(move || mask_account(&state.saved_username.get()))
                            .text_size(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(move || state.tokens().on_primary_container.to_adaptive()),
                    )
                    .child(
                        text(move || state.snapshot.get().connection.detail)
                            .text_size(px(12.0))
                            .text_color(move || state.tokens().on_primary_container.to_adaptive()),
                    )
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .gap(px(2.0))
                            .child(
                                action_button(
                                    state,
                                    "切换账号",
                                    ButtonKind::OnTonal,
                                    34.0,
                                    GroupPos::Left,
                                    || false,
                                    "btn-switch-account",
                                    move || {
                                        state.username.set(String::new());
                                        state.password.set(String::new());
                                        state.use_saved.set(false);
                                        state.show_password.set(false);
                                    },
                                )
                                .flex_1(),
                            )
                            .child(
                                action_button(
                                    state,
                                    "重新输入密码",
                                    ButtonKind::OnTonal,
                                    34.0,
                                    GroupPos::Right,
                                    || false,
                                    "btn-reenter-password",
                                    move || {
                                        state.password.set(String::new());
                                        state.use_saved.set(false);
                                        state.show_password.set(false);
                                    },
                                )
                                .flex_1(),
                            ),
                    ),
            )
        },
    );

    let credentials_form = when(
        move || !state.use_saved.get(),
        move || {
            let client_sub = client_submit_pw.clone();
            view()
                .w_full()
                .gap(px(8.0))
                .child(when(
                    move || {
                        !state.saved_username.get().trim().is_empty()
                            && state.saved_password_present.get()
                    },
                    move || {
                        action_button(
                            state,
                            "返回已保存账号",
                            ButtonKind::Ghost,
                            30.0,
                            GroupPos::Single,
                            || false,
                            "btn-return-saved",
                            move || {
                                state.username.set(state.saved_username.get_untracked());
                                state.use_saved.set(true);
                                state.show_password.set(false);
                            },
                        )
                    },
                ))
                .child(input_field(
                    state,
                    "校园网账号",
                    "请输入账号",
                    move || state.username.get(),
                    || false,
                    Some(&user_ref),
                    "input-username",
                    move |v| {
                        state.username.set(v.to_owned());
                        state.show_password.set(false);
                    },
                    move |_| {
                        pw_ref.focus();
                    },
                ))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_end()
                        .gap(px(6.0))
                        .child(view().flex_1().child(input_field(
                            state,
                            "密码",
                            "请输入密码",
                            move || state.password.get(),
                            move || !state.show_password.get(),
                            Some(&pw_ref),
                            "input-password",
                            move |v| state.password.set(v.to_owned()),
                            move |_| state.submit_login(&client_sub),
                        )))
                        .child(
                            action_button(
                                state,
                                move || {
                                    if state.show_password.get() {
                                        "隐藏"
                                    } else {
                                        "显示"
                                    }
                                },
                                ButtonKind::Secondary,
                                34.0,
                                GroupPos::Single,
                                || false,
                                "btn-toggle-pw",
                                move || state.show_password.update(|v| *v = !*v),
                            )
                            .w(px(54.0)),
                        ),
                )
        },
    );

    let cta_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(view().flex_1().child(action_button(
            state,
            move || {
                let s = state.snapshot.get();
                if s.network_editor.busy {
                    "网络设置中…".to_owned()
                } else if has_failure(state) {
                    "重新连接".to_owned()
                } else {
                    "连接校园网".to_owned()
                }
            },
            ButtonKind::Primary,
            if compact_btn() { 48.0 } else { 52.0 },
            GroupPos::Single,
            move || state.snapshot.get().network_editor.busy,
            "btn-connect",
            move || state.submit_login(&client_login_btn),
        )))
        .child(when(
            move || !state.use_saved.get(),
            move || {
                let c_save = client_save_btn.clone();
                view().w(px(102.0)).child(action_button(
                    state,
                    "保存账号",
                    ButtonKind::Tonal,
                    52.0,
                    GroupPos::Single,
                    move || state.snapshot.get().network_editor.busy,
                    "btn-save-account",
                    move || state.save_account(&c_save),
                ))
            },
        ));

    let adapter_card = view()
        .w_full()
        .min_h(px(56.0))
        .bg(move || state.tokens().surface_subtle.to_adaptive())
        .rounded(px(radii::CARD))
        .px(px(12.0))
        .py(px(10.0))
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(
            view()
                .w(px(32.0))
                .h(px(32.0))
                .rounded(px(10.0))
                .items_center()
                .justify_center()
                .bg(move || state.tokens().surface_container.to_adaptive())
                .child(
                    text("◈")
                        .text_size(px(15.0))
                        .text_color(move || state.tokens().accent.to_adaptive()),
                ),
        )
        .child(
            view()
                .flex_1()
                .gap(px(1.0))
                .child(
                    text(move || {
                        let a = state.snapshot.get().adapter;
                        if a.available {
                            a.name
                        } else {
                            "未找到可用网卡".into()
                        }
                    })
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || state.tokens().heading_text.to_adaptive())
                    .number_of_lines(1),
                )
                .child(
                    text(move || format!("IPv4  {}", state.snapshot.get().adapter.ipv4))
                        .text_size(px(11.5))
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                ),
        )
        .child(action_button(
            state,
            "刷新",
            ButtonKind::Ghost,
            30.0,
            GroupPos::Single,
            || false,
            "btn-refresh-adapter",
            move || client_refresh.execute(Command::RefreshAdapter),
        ));

    let balance_bar = when(
        move || compact_bal() || state.use_saved.get() || state.snapshot.get().balance.available,
        move || {
            let c_bal = client_sync_bal.clone();
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .px(px(4.0))
                .child(
                    text(move || {
                        let b = state.snapshot.get().balance;
                        if b.available && !b.display.is_empty() {
                            b.display
                        } else {
                            "尚未同步余额".into()
                        }
                    })
                    .text_size(px(12.0))
                    .text_color(move || state.tokens().body_text.to_adaptive()),
                )
                .child(action_button(
                    state,
                    "同步余额",
                    ButtonKind::Ghost,
                    28.0,
                    GroupPos::Single,
                    || false,
                    "btn-sync-balance-offline",
                    move || {
                        state.import_from_clipboard(&c_bal);
                    },
                ))
        },
    );

    view()
        .w_full()
        .gap(px(8.0))
        .child(hero_or_failure)
        .child(saved_card)
        .child(credentials_form)
        .child(cta_row)
        .child(when(
            move || !compact_hint() && !state.use_saved.get() && !has_failure(state),
            move || {
                text(move || {
                    state
                        .snapshot
                        .get()
                        .settings
                        .config_status
                        .unwrap_or_else(|| "保存账号后，密码将存入系统安全存储".into())
                })
                .text_size(px(11.5))
                .text_color(move || state.tokens().body_text.to_adaptive())
            },
        ))
        .child(adapter_card)
        .child(balance_bar)
}

fn connecting_section(state: AppState, client: BackendClient) -> impl IntoElement {
    let client_cancel = client.clone();
    view()
        .w_full()
        .gap(px(10.0))
        .child(tonal_panel(
            state,
            |t| t.surface_subtle,
            18.0,
            16.0,
            view()
                .w_full()
                .gap(px(10.0))
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            view()
                                .w(px(36.0))
                                .h(px(36.0))
                                .rounded(px(12.0))
                                .items_center()
                                .justify_center()
                                .bg(move || state.tokens().primary_container.to_adaptive())
                                .child(text("⟳").text_size(px(18.0)).text_color(move || {
                                    state.tokens().on_primary_container.to_adaptive()
                                })),
                        )
                        .child(
                            view()
                                .flex_1()
                                .gap(px(2.0))
                                .child(
                                    text(move || state.snapshot.get().connection.state_text)
                                        .text_size(px(19.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(move || {
                                            state.tokens().heading_text.to_adaptive()
                                        }),
                                )
                                .child(
                                    text(move || state.snapshot.get().connection.detail)
                                        .text_size(px(12.0))
                                        .text_color(move || state.tokens().body_text.to_adaptive()),
                                ),
                        ),
                )
                .child(progress_strip(state, move || {
                    let phase = connection_phase_id(state.snapshot.get().connection.phase);
                    if phase == 5 { Some(0.15) } else { None }
                }))
                .child(
                    text(move || {
                        let phase = connection_phase_id(state.snapshot.get().connection.phase);
                        if phase == 5 {
                            "正在等待可用的网络连接"
                        } else {
                            "网卡就绪 › 认证握手 › 建立保活"
                        }
                    })
                    .text_size(px(11.5))
                    .text_color(move || state.tokens().body_text.to_adaptive()),
                ),
        ))
        .child(
            text(move || {
                format!(
                    "网卡：{}  ·  断线后将按设置自动重连",
                    state.snapshot.get().adapter.name
                )
            })
            .text_size(px(12.0))
            .text_color(move || state.tokens().body_text.to_adaptive()),
        )
        .child(action_button(
            state,
            move || {
                let phase = connection_phase_id(state.snapshot.get().connection.phase);
                if phase == 4 {
                    "正在断开…"
                } else {
                    "取消连接"
                }
            },
            ButtonKind::Tonal,
            48.0,
            GroupPos::Single,
            move || connection_phase_id(state.snapshot.get().connection.phase) == 4,
            "btn-cancel-connect",
            move || client_cancel.execute(Command::Logout),
        ))
}

fn online_section(state: AppState, client: BackendClient) -> impl IntoElement {
    let client_logout = client.clone();
    let client_bal_hero = client.clone();
    let client_bal_low = client.clone();

    let hero = tonal_panel(
        state,
        |t| t.primary_container,
        12.0,
        16.0,
        view()
            .w_full()
            .gap(px(10.0))
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        view()
                            .w(px(54.0))
                            .h(px(54.0))
                            .rounded(px(18.0))
                            .items_center()
                            .justify_center()
                            .bg(move || state.tokens().accent.to_adaptive())
                            .child(
                                text("✓")
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(move || {
                                        state.tokens().primary_button_text.to_adaptive()
                                    }),
                            ),
                    )
                    .child(
                        view()
                            .flex_1()
                            .gap(px(1.0))
                            .child(
                                text(move || {
                                    format_online_clock(
                                        state.snapshot.get().connection.online_seconds,
                                    )
                                    .1
                                })
                                .text_size(px(11.5))
                                .text_color(move || {
                                    state.tokens().on_primary_container.to_adaptive()
                                }),
                            )
                            .child(
                                text(move || {
                                    format_online_clock(
                                        state.snapshot.get().connection.online_seconds,
                                    )
                                    .0
                                })
                                .text_size(px(36.0))
                                .font_weight(FontWeight::BOLD)
                                .tabular_nums()
                                .text_color(move || {
                                    state.tokens().on_primary_container.to_adaptive()
                                }),
                            ),
                    )
                    .child(
                        view()
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(12.0))
                            .bg(move || state.tokens().tertiary_container.to_adaptive())
                            .child(
                                text("UDP 保活")
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(move || {
                                        state.tokens().on_tertiary_container.to_adaptive()
                                    }),
                            ),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        text(move || {
                            let b = state.snapshot.get().balance;
                            if b.available && !b.display.is_empty() {
                                b.display
                            } else {
                                "校园网在线".into()
                            }
                        })
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().on_primary_container.to_adaptive()),
                    )
                    .child(when(
                        move || {
                            !state.active_username.get().is_empty()
                                && state.snapshot.get().balance.available
                        },
                        move || {
                            let c = client_bal_hero.clone();
                            // Uses OnTonal variant fixing audit finding C1!
                            action_button(
                                state,
                                "同步余额",
                                ButtonKind::OnTonal,
                                30.0,
                                GroupPos::Single,
                                || false,
                                "btn-sync-balance-hero",
                                move || state.import_from_clipboard(&c),
                            )
                        },
                    )),
            ),
    );

    let info_stack = view()
        .w_full()
        .gap(px(2.0))
        .child(info_row(state, SegmentPos::Top, "账号", move || {
            let active = state.active_username.get();
            if active.is_empty() {
                mask_account(&state.saved_username.get())
            } else {
                mask_account(&active)
            }
        }))
        .child(info_row(state, SegmentPos::Middle, "网卡", move || {
            state.snapshot.get().adapter.name
        }))
        .child(info_row(state, SegmentPos::Bottom, "IPv4", move || {
            mask_ip(&state.snapshot.get().adapter.ipv4)
        }));

    let summary_row = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .px(px(4.0))
        .child(
            text(move || state.conclusion_text())
                .flex_1()
                .text_size(px(12.0))
                .text_color(move || state.tokens().body_text.to_adaptive())
                .number_of_lines(1),
        )
        .child(
            text(move || {
                state
                    .snapshot
                    .get()
                    .probe
                    .checked_at
                    .unwrap_or_else(|| "尚未检测".into())
            })
            .text_size(px(11.5))
            .text_color(move || state.tokens().body_text.to_adaptive()),
        );

    let disconnect_label = state.disconnect_label;
    let disconnect_hint = state.disconnect_hint;
    let disconnect_rare = state.disconnect_rare;

    let disconnect_btn = view()
        .flex_1()
        .on_mouse_enter(move |_: &MouseEvent| state.disconnect_hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| state.disconnect_hovered.set(false))
        .child(action_button(
            state,
            move || {
                let phase = connection_phase_id(state.snapshot.get().connection.phase);
                if phase == 4 {
                    "正在断开…"
                } else {
                    disconnect_label
                }
            },
            if disconnect_rare {
                ButtonKind::Danger
            } else {
                ButtonKind::Secondary
            },
            46.0,
            GroupPos::Single,
            move || connection_phase_id(state.snapshot.get().connection.phase) == 4,
            "btn-disconnect",
            move || client_logout.execute(Command::Logout),
        ));

    let actions = view()
        .w_full()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(when(
            move || !state.active_username.get().is_empty(),
            move || {
                view().flex_1().child(action_button(
                    state,
                    "校园网之窗",
                    ButtonKind::Tonal,
                    46.0,
                    GroupPos::Single,
                    move || connection_phase_id(state.snapshot.get().connection.phase) != 2,
                    "btn-open-portal",
                    move || state.open_portal_for_session(),
                ))
            },
        ))
        .child(disconnect_btn);

    let note_caption = text(move || {
        if state.disconnect_hovered.get() && !disconnect_hint.is_empty() {
            disconnect_hint.to_owned()
        } else {
            state.snapshot.get().balance.note
        }
    })
    .text_size(px(11.5))
    .text_color(move || state.tokens().body_text.to_adaptive());

    view()
        .w_full()
        .gap(px(8.0))
        .child(hero)
        .child(info_stack)
        .child(summary_row)
        .child(actions)
        .child(note_caption)
        .child(when(
            move || {
                !state.snapshot.get().balance.available || state.active_username.get().is_empty()
            },
            move || {
                let c = client_bal_low.clone();
                action_button(
                    state,
                    "同步余额",
                    ButtonKind::Ghost,
                    30.0,
                    GroupPos::Single,
                    || false,
                    "btn-sync-balance-low",
                    move || state.import_from_clipboard(&c),
                )
            },
        ))
}
