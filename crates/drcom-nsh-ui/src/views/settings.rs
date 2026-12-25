//! `SettingsView` (Tab 2): Pencil-aligned S10/S11 layout with `68px` Appearance
//! entry card (`44×44` Palette scallop), crisp `40px` segmented switch rows,
//! network card, 2-step `清除密码` (`r: [32,32,12,12]` error container), and quit button.

use drcom_core::preferences::ColorSource;
use drcom_service::Command;
use nsh_core::prelude::*;

use crate::components::{
    ButtonKind, GroupPos, SegmentPos, action_button, action_button_icon, switch_row, tonal_panel,
};
use crate::icons::{Icon, scallop_emblem, vector_icon};
use crate::ipc_client::BackendClient;
use crate::state::{AppState, TaskDialogKind};
use crate::theme::{Rgb, preset_name, radii};

pub fn settings_view(state: AppState, client: BackendClient) -> impl IntoElement {
    let c_prefs_1 = client.clone();
    let c_prefs_2 = client.clone();
    let c_prefs_3 = client.clone();
    let c_tray = client.clone();
    let c_portal = client.clone();
    let c_revoke = client.clone();
    let c_editor = client.clone();
    let c_ipv6 = client.clone();
    let c_clear = client.clone();
    let c_hide = client.clone();
    let c_adapter_sel = client.clone();
    let c_adapter_ref = client.clone();
    let c_quit = client.clone();

    let appearance_summary = move || {
        let scheme = match state.theme_scheme.get() {
            1 => "浅色",
            2 => "深色",
            _ => "跟随系统",
        };
        let app = state.applied_appearance.get();
        let src = match app.source {
            ColorSource::Theme => "主题色",
            ColorSource::Wallpaper => "壁纸颜色",
            ColorSource::Custom => "自定义",
        };
        let rgb = Rgb::from_array(app.rgb);
        let label = preset_name(rgb)
            .map(str::to_owned)
            .unwrap_or_else(|| rgb.to_hex_string());
        format!("{scheme} · {src} · {label}")
    };

    // Pencil S10: 68px Appearance entry card (r: 24, 44×44 Palette scallop).
    let appearance_entry = view()
        .w_full()
        .min_h(px(68.0))
        .bg(move || state.tokens().primary_container.to_adaptive())
        .rounded(px(radii::ENTRY))
        .px(px(16.0))
        .py(px(12.0))
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .cursor_pointer()
        .test_id("btn-open-appearance")
        .on_press(move || state.open_appearance_editor())
        .child(scallop_emblem(
            Icon::Palette,
            44.0,
            move || state.tokens().accent,
            move || state.tokens().primary_button_text,
        ))
        .child(
            view()
                .flex_1()
                .gap(px(2.0))
                .child(
                    text("外观与颜色")
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().on_primary_container.to_adaptive()),
                )
                .child(
                    text(appearance_summary)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || state.tokens().on_primary_container.to_adaptive()),
                ),
        )
        .child(vector_icon(Icon::ChevronRight, 20.0, move || {
            state.tokens().on_primary_container
        }));

    let save_prefs =
        move |client: &BackendClient, auto_login: bool, auto_reconnect: bool, autostart: bool| {
            let s = state.snapshot.get_untracked().settings;
            client.execute(Command::SavePreferences {
                auto_login,
                auto_reconnect,
                autostart,
                minimize_to_tray: s.minimize_to_tray,
                open_portal_on_login: s.open_portal_on_login,
                disable_ipv6: s.disable_ipv6,
            });
        };

    let login_group = view()
        .w_full()
        .gap(px(2.0))
        .child(switch_row(
            state,
            SegmentPos::Top,
            "自动登录",
            None,
            move || state.snapshot.get().settings.auto_login,
            move || state.snapshot.get().connection.session_active,
            "sw-auto-login",
            move |enabled| {
                let s = state.snapshot.get_untracked().settings;
                save_prefs(
                    &c_prefs_1,
                    enabled,
                    s.auto_reconnect,
                    s.start_with_windows.unwrap_or(false),
                );
            },
        ))
        .child(switch_row(
            state,
            SegmentPos::Middle,
            "自动重连",
            None,
            move || state.snapshot.get().settings.auto_reconnect,
            move || state.snapshot.get().connection.session_active,
            "sw-auto-reconnect",
            move |enabled| {
                let s = state.snapshot.get_untracked().settings;
                save_prefs(
                    &c_prefs_2,
                    s.auto_login,
                    enabled,
                    s.start_with_windows.unwrap_or(false),
                );
            },
        ))
        .child(switch_row(
            state,
            SegmentPos::Bottom,
            "开机启动",
            None,
            move || {
                state
                    .snapshot
                    .get()
                    .settings
                    .start_with_windows
                    .unwrap_or(false)
            },
            move || state.snapshot.get().connection.session_active,
            "sw-autostart",
            move |enabled| {
                let s = state.snapshot.get_untracked().settings;
                save_prefs(&c_prefs_3, s.auto_login, s.auto_reconnect, enabled);
            },
        ));

    let behavior_group = view()
        .w_full()
        .gap(px(2.0))
        .child(switch_row(
            state,
            SegmentPos::Top,
            "关闭窗口时收起到托盘",
            None,
            move || state.snapshot.get().settings.minimize_to_tray,
            || false,
            "sw-minimize-tray",
            move |enabled| {
                c_tray.execute(Command::SetMinimizeToTray { enabled });
            },
        ))
        .child(switch_row(
            state,
            SegmentPos::Bottom,
            "登录后打开校园网之窗",
            None,
            move || state.snapshot.get().settings.open_portal_on_login,
            || false,
            "sw-open-portal",
            move |enabled| {
                if enabled && !state.snapshot.get_untracked().settings.portal_consent {
                    state.task_dialog.set(TaskDialogKind::PortalConsent);
                } else {
                    c_portal.execute(Command::SetOpenPortalOnLogin { enabled });
                }
            },
        ));

    let scroll_hint = view()
        .w_full()
        .h(px(20.0))
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            text("更改会自动保存")
                .text_size(px(12.0))
                .text_color(move || state.tokens().body_text.to_adaptive()),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(4.0))
                .child(
                    text("网络与更新")
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                )
                .child(vector_icon(Icon::ChevronDown, 15.0, move || {
                    state.tokens().body_text
                })),
        );

    let network_card = view()
        .w_full()
        .gap(px(8.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    text("网络")
                        .flex_1()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().heading_text.to_adaptive()),
                )
                .child(action_button_icon(
                    state,
                    Icon::Edit,
                    "编辑 IPv4",
                    ButtonKind::PrimaryContainer,
                    38.0,
                    GroupPos::Single,
                    || false,
                    "btn-settings-editor",
                    move || c_editor.execute(Command::OpenNetworkEditor),
                )),
        )
        .child(switch_row(
            state,
            SegmentPos::Single,
            "禁用 IPv6（立即生效）",
            None,
            move || state.snapshot.get().settings.disable_ipv6,
            move || state.snapshot.get().settings.ipv6_busy,
            "sw-disable-ipv6",
            move |enabled| {
                c_ipv6.execute(Command::SetDisableIpv6 { enabled });
            },
        ));

    // Pencil S11: 2-step Clear Saved Password (`r: [32,32,12,12]` error container).
    let clear_pw_row = view()
        .w_full()
        .child(when(
            move || !state.clear_pw_confirming.get(),
            move || {
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(action_button(
                        state,
                        "清除密码",
                        ButtonKind::DangerGhost,
                        34.0,
                        GroupPos::Single,
                        || false,
                        "btn-clear-pw",
                        move || state.clear_pw_confirming.set(true),
                    ))
                    .child(
                        text("偏好自动保存")
                            .text_size(px(12.0))
                            .text_color(move || state.tokens().body_text.to_adaptive()),
                    )
            },
        ))
        .child(when(
            move || state.clear_pw_confirming.get(),
            move || {
                let c = c_clear.clone();
                tonal_panel(
                    state,
                    |t| t.error_container,
                    14.0,
                    16.0,
                    view()
                        .w_full()
                        .gap(px(10.0))
                        .child(
                            text("清除密码并关闭自动登录？")
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(move || {
                                    state.tokens().on_error_container.to_adaptive()
                                }),
                        )
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .gap(px(8.0))
                                .child(view().flex_1().child(action_button(
                                    state,
                                    "取消",
                                    ButtonKind::OnTonal,
                                    40.0,
                                    GroupPos::Single,
                                    || false,
                                    "btn-clear-pw-cancel",
                                    move || state.clear_pw_confirming.set(false),
                                )))
                                .child(view().flex_1().child(action_button(
                                    state,
                                    "确认清除",
                                    ButtonKind::Danger,
                                    40.0,
                                    GroupPos::Single,
                                    || false,
                                    "btn-clear-pw-confirm",
                                    move || {
                                        let s = state.snapshot.get_untracked().settings;
                                        c.execute(Command::ClearSavedPassword {
                                            username: s.username,
                                            auto_reconnect: s.auto_reconnect,
                                            minimize_to_tray: s.minimize_to_tray,
                                            open_portal_on_login: s.open_portal_on_login,
                                            disable_ipv6: s.disable_ipv6,
                                        });
                                        state.password.set(String::new());
                                        state.saved_password_present.set(false);
                                        state.use_saved.set(false);
                                        state.clear_pw_confirming.set(false);
                                    },
                                ))),
                        ),
                )
            },
        ));

    let adapter_bg_card = view()
        .w_full()
        .bg(move || state.tokens().surface_subtle.to_adaptive())
        .rounded(px(radii::CARD))
        .p(px(12.0))
        .gap(px(8.0))
        .child(
            text("外观与后台")
                .text_size(px(14.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().heading_text.to_adaptive()),
        )
        .child(switch_row(
            state,
            SegmentPos::Single,
            "登录成功后自动隐藏",
            None,
            move || state.snapshot.get().settings.hide_after_login,
            || false,
            "sw-hide-after-login",
            move |enabled| {
                let s = state.snapshot.get_untracked().settings;
                c_hide.execute(Command::SaveAppearance {
                    theme: s.theme,
                    appearance: Some(s.appearance),
                    hide_after_login: enabled,
                    adapter_id: s.adapter_id,
                });
            },
        ))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    text("认证网卡")
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || state.tokens().heading_text.to_adaptive()),
                )
                .child(
                    view()
                        .flex_row()
                        .gap(px(6.0))
                        .child(action_button(
                            state,
                            move || {
                                if state.adapter_picker_open.get() {
                                    "收起"
                                } else {
                                    "选择网卡"
                                }
                            },
                            ButtonKind::Secondary,
                            30.0,
                            GroupPos::Single,
                            move || state.snapshot.get().connection.session_active,
                            "btn-toggle-adapter-picker",
                            move || state.adapter_picker_open.update(|v| *v = !*v),
                        ))
                        .child(action_button(
                            state,
                            "刷新列表",
                            ButtonKind::Tonal,
                            30.0,
                            GroupPos::Single,
                            move || state.snapshot.get().connection.session_active,
                            "btn-refresh-adapter-choices",
                            move || c_adapter_ref.request_adapter_choices(),
                        )),
                ),
        )
        .child(when(
            move || state.adapter_picker_open.get(),
            move || {
                let c_sel = c_adapter_sel.clone();
                view().w_full().gap(px(4.0)).child(each(
                    move || state.adapter_choices.get(),
                    |item| item.id.clone(),
                    move |item, _| {
                        let c_one = c_sel.clone();
                        let label = move || item.get().label;
                        view()
                            .w_full()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(12.0))
                            .bg(move || state.tokens().surface_container.to_adaptive())
                            .cursor_pointer()
                            .on_press(move || {
                                let choice = item.get_untracked();
                                let s = state.snapshot.get_untracked().settings;
                                c_one.execute(Command::SaveAppearance {
                                    theme: s.theme,
                                    appearance: Some(s.appearance),
                                    hide_after_login: s.hide_after_login,
                                    adapter_id: if choice.id.is_empty() {
                                        None
                                    } else {
                                        Some(choice.id)
                                    },
                                });
                                state.adapter_picker_open.set(false);
                                state.notify("已切换认证网卡偏好");
                            })
                            .child(
                                text(label)
                                    .text_size(px(12.0))
                                    .text_color(move || state.tokens().heading_text.to_adaptive()),
                            )
                    },
                ))
            },
        ));

    let about_card = view()
        .w_full()
        .bg(move || state.tokens().surface_subtle.to_adaptive())
        .rounded(px(radii::CARD))
        .p(px(12.0))
        .gap(px(8.0))
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text("DrCom 校园网助手（NSH）")
                        .text_size(px(13.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().heading_text.to_adaptive()),
                )
                .child(
                    view()
                        .px(px(8.0))
                        .py(px(2.0))
                        .rounded(px(10.0))
                        .bg(move || state.tokens().secondary_container.to_adaptive())
                        .child(
                            text(move || format!("v{}", state.snapshot.get().app_version))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(move || {
                                    state.tokens().on_secondary_container.to_adaptive()
                                }),
                        ),
                ),
        )
        .child(
            text(format!(
                "双进程按需界面 · rev {}",
                option_env!("DRCOM_GIT_REV").unwrap_or("dev")
            ))
            .text_size(px(11.5))
            .text_color(move || state.tokens().body_text.to_adaptive()),
        )
        .child(action_button_icon(
            state,
            Icon::Power,
            "退出程序",
            ButtonKind::DangerGhost,
            34.0,
            GroupPos::Single,
            || false,
            "btn-quit-app",
            move || state.trigger_quit_app(&c_quit),
        ));

    view()
        .w_full()
        .gap(px(8.0))
        .child(appearance_entry)
        .child(
            text("登录与启动")
                .text_size(px(13.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().accent.to_adaptive()),
        )
        .child(login_group)
        .child(
            text("应用行为")
                .text_size(px(13.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().accent.to_adaptive()),
        )
        .child(behavior_group)
        .child(scroll_hint)
        .child(when(
            move || state.snapshot.get().settings.portal_consent,
            move || {
                let c_rev = c_revoke.clone();
                action_button(
                    state,
                    "撤回校园网之窗授权并关闭自动打开",
                    ButtonKind::Ghost,
                    30.0,
                    GroupPos::Single,
                    || false,
                    "btn-revoke-portal",
                    move || c_rev.execute(Command::SetPortalConsent { agreed: false }),
                )
            },
        ))
        .child(network_card)
        .child(clear_pw_row)
        .child(adapter_bg_card)
        .child(about_card)
}
