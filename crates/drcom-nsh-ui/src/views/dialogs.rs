//! `TaskDialog` (Import Preview / Portal Consent / Static IPv4 Confirm / Update)
//! and `ArrearsDialog` modal overlay.

use drcom_service::Command;
use nsh_core::prelude::*;

use crate::components::{ButtonKind, GroupPos, SegmentPos, action_button, switch_row, tonal_panel};
use crate::ipc_client::BackendClient;
use crate::state::{AppState, TaskDialogKind};
use crate::theme::{ThemeTokens, radii};

pub fn task_dialog_overlay(state: AppState, client: BackendClient) -> impl IntoElement {
    let c_cancel = client.clone();
    let c_confirm = client.clone();

    let title = move || match state.task_dialog.get() {
        TaskDialogKind::ImportPreview { .. } => "导入资料预览",
        TaskDialogKind::PortalConsent => "校园网之窗隐私授权",
        TaskDialogKind::StaticIpv4Confirm { .. } => "确认应用静态 IPv4",
        TaskDialogKind::UpdateInfo => "软件更新",
        TaskDialogKind::None => "",
    };

    let cancel_label = move || match state.task_dialog.get() {
        TaskDialogKind::ImportPreview { .. } => "取消导入",
        _ => "取消",
    };

    let confirm_label = move || match state.task_dialog.get() {
        TaskDialogKind::ImportPreview {
            account_warning: true,
            ..
        } => "切换并导入",
        TaskDialogKind::ImportPreview { .. } => "确认导入",
        TaskDialogKind::PortalConsent => "同意并开启",
        TaskDialogKind::StaticIpv4Confirm { .. } => "确认应用",
        TaskDialogKind::UpdateInfo => "关闭",
        TaskDialogKind::None => "",
    };

    view()
        .w_full()
        .flex_1()
        .p(px(16.0))
        .gap(px(12.0))
        .bg(move || state.tokens().window_background.to_adaptive())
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
                        .bg(move || state.tokens().primary_container.to_adaptive())
                        .items_center()
                        .justify_center()
                        .child(
                            text("◈").text_size(px(17.0)).text_color(move || {
                                state.tokens().on_primary_container.to_adaptive()
                            }),
                        ),
                )
                .child(
                    text(title)
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().heading_text.to_adaptive()),
                ),
        )
        .child(
            scroll().flex_1().rounded(px(radii::ENTRY)).child(
                view()
                    .w_full()
                    .gap(px(10.0))
                    .child(when(
                        move || {
                            matches!(
                                state.task_dialog.get(),
                                TaskDialogKind::ImportPreview { .. }
                            )
                        },
                        move || import_preview_body(state),
                    ))
                    .child(when(
                        move || matches!(state.task_dialog.get(), TaskDialogKind::PortalConsent),
                        move || portal_consent_body(state),
                    ))
                    .child(when(
                        move || {
                            matches!(
                                state.task_dialog.get(),
                                TaskDialogKind::StaticIpv4Confirm { .. }
                            )
                        },
                        move || ipv4_confirm_body(state),
                    )),
            ),
        )
        .child(
            view()
                .w_full()
                .flex_row()
                .gap(px(10.0))
                .child(view().w(px(114.0)).child(action_button(
                    state,
                    cancel_label,
                    ButtonKind::Secondary,
                    46.0,
                    GroupPos::Single,
                    || false,
                    "btn-dialog-cancel",
                    move || {
                        if let TaskDialogKind::ImportPreview { task_id, .. } =
                            state.task_dialog.get_untracked()
                        {
                            c_cancel.execute(Command::CancelSelfServiceImport { task_id });
                        }
                        state.task_dialog.set(TaskDialogKind::None);
                    },
                )))
                .child(view().flex_1().child(action_button(
                    state,
                    confirm_label,
                    ButtonKind::Primary,
                    46.0,
                    GroupPos::Single,
                    || false,
                    "btn-dialog-confirm",
                    move || {
                        match state.task_dialog.get_untracked() {
                            TaskDialogKind::ImportPreview { task_id, .. } => {
                                let bind = if state.import_account.get_untracked() {
                                    state
                                        .snapshot
                                        .get_untracked()
                                        .import_preview
                                        .map(|p| p.username)
                                        .unwrap_or_default()
                                } else {
                                    state.username.get_untracked()
                                };
                                c_confirm.execute(Command::ConfirmSelfServiceImport {
                                    task_id,
                                    bind_to_username: bind,
                                    update_balance: state.import_balance.get_untracked(),
                                    update_registered_mac: state.import_mac.get_untracked(),
                                    fill_network: state.import_network.get_untracked(),
                                });
                            }
                            TaskDialogKind::PortalConsent => {
                                c_confirm.execute(Command::SetPortalConsent { agreed: true });
                                c_confirm.execute(Command::SetOpenPortalOnLogin { enabled: true });
                            }
                            TaskDialogKind::StaticIpv4Confirm {
                                ip,
                                mask,
                                gateway,
                                dns,
                                ..
                            } => {
                                c_confirm.execute(Command::ApplyNetwork {
                                    ip,
                                    mask,
                                    gateway,
                                    dns,
                                });
                            }
                            TaskDialogKind::UpdateInfo | TaskDialogKind::None => {}
                        }
                        state.task_dialog.set(TaskDialogKind::None);
                    },
                ))),
        )
}

fn import_preview_body(state: AppState) -> impl IntoElement {
    view()
        .w_full()
        .gap(px(8.0))
        .child(when(
            move || {
                matches!(
                    state.task_dialog.get(),
                    TaskDialogKind::ImportPreview {
                        account_warning: true,
                        ..
                    }
                )
            },
            move || {
                tonal_panel(
                    state,
                    |t| t.warning_container,
                    10.0,
                    12.0,
                    text("检测到导入资料属于不同账号，请确认后再绑定写入。")
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || state.tokens().on_warning_container.to_adaptive()),
                )
            },
        ))
        .child(
            view()
                .w_full()
                .bg(move || state.tokens().surface_subtle.to_adaptive())
                .rounded(px(radii::BANNER))
                .p(px(12.0))
                .child(
                    text(move || match state.task_dialog.get() {
                        TaskDialogKind::ImportPreview { summary, .. } => summary,
                        _ => String::new(),
                    })
                    .text_size(px(12.5))
                    .text_color(move || state.tokens().heading_text.to_adaptive()),
                ),
        )
        .child(
            view()
                .w_full()
                .gap(px(2.0))
                .child(switch_row(
                    state,
                    SegmentPos::Top,
                    "填入账号",
                    None,
                    move || state.import_account.get(),
                    || false,
                    "chk-import-account",
                    move |v| state.import_account.set(v),
                ))
                .child(switch_row(
                    state,
                    SegmentPos::Middle,
                    "同步余额",
                    None,
                    move || state.import_balance.get(),
                    || false,
                    "chk-import-balance",
                    move |v| state.import_balance.set(v),
                ))
                .child(switch_row(
                    state,
                    SegmentPos::Middle,
                    "同步登记 MAC",
                    None,
                    move || state.import_mac.get(),
                    || false,
                    "chk-import-mac",
                    move |v| state.import_mac.set(v),
                ))
                .child(switch_row(
                    state,
                    SegmentPos::Bottom,
                    "填入网络编辑器",
                    None,
                    move || state.import_network.get(),
                    move || state.snapshot.get().connection.session_active,
                    "chk-import-network",
                    move |v| state.import_network.set(v),
                )),
        )
}

fn portal_consent_body(state: AppState) -> impl IntoElement {
    tonal_panel(
        state,
        |t| t.warning_container,
        12.0,
        14.0,
        view()
            .w_full()
            .gap(px(6.0))
            .child(
                text("开启后，登录成功时将在默认浏览器打开校园网之窗页面。")
                    .text_size(px(13.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || state.tokens().on_warning_container.to_adaptive()),
            )
            .child(
                text("• URL 中将包含当前登录账号（仅发送到 login.jlu.edu.cn）。")
                    .text_size(px(12.0))
                    .text_color(move || state.tokens().on_warning_container.to_adaptive()),
            )
            .child(
                text("• 您可以随时在「设置」中撤回授权并关闭自动打开。")
                    .text_size(px(12.0))
                    .text_color(move || state.tokens().on_warning_container.to_adaptive()),
            ),
    )
}

fn ipv4_confirm_body(state: AppState) -> impl IntoElement {
    tonal_panel(
        state,
        |t| t.warning_container,
        12.0,
        14.0,
        text(move || match state.task_dialog.get() {
            TaskDialogKind::StaticIpv4Confirm {
                adapter,
                ip,
                mask,
                gateway,
                dns,
            } => format!(
                "网卡：{adapter}\nIPv4：{ip}\n子网掩码：{mask}\n默认网关：{gateway}\nDNS：{}",
                if dns.trim().is_empty() {
                    "保留原列表".into()
                } else {
                    dns
                }
            ),
            _ => String::new(),
        })
        .text_size(px(12.5))
        .text_color(move || state.tokens().on_warning_container.to_adaptive()),
    )
}

/// Centered modal card for account arrears / restriction notifications.
pub fn arrears_dialog_modal(state: AppState) -> impl IntoElement {
    view()
        .absolute()
        .top(px(0.0))
        .left(px(0.0))
        .right(px(0.0))
        .bottom(px(0.0))
        .bg(ThemeTokens::modal_scrim())
        .items_center()
        .justify_center()
        .p(px(18.0))
        .child(
            view()
                .w_full()
                .max_w(px(344.0))
                .rounded(px(radii::MODAL))
                .bg(move || state.tokens().surface_container_high.to_adaptive())
                .p(px(20.0))
                .gap(px(12.0))
                .child(
                    view()
                        .w(px(52.0))
                        .h(px(52.0))
                        .rounded(px(18.0))
                        .bg(move || state.tokens().error_container.to_adaptive())
                        .items_center()
                        .justify_center()
                        .child(
                            text("⚠").text_size(px(24.0)).text_color(move || {
                                state.tokens().on_error_container.to_adaptive()
                            }),
                        ),
                )
                .child(
                    text(move || state.arrears_title.get())
                        .text_size(px(19.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().heading_text.to_adaptive()),
                )
                .child(
                    text(move || state.arrears_message.get())
                        .text_size(px(13.0))
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                )
                .child(
                    view()
                        .w_full()
                        .rounded(px(radii::SUBPANEL))
                        .bg(move || state.tokens().surface_subtle.to_adaptive())
                        .border_1()
                        .border_color(move || state.tokens().outline_variant.to_adaptive())
                        .px(px(10.0))
                        .py(px(8.0))
                        .child(
                            text(move || state.arrears_pay_url.get())
                                .text_size(px(11.5))
                                .text_color(move || state.tokens().accent.to_adaptive()),
                        ),
                )
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .gap(px(8.0))
                        .child(view().flex_1().child(action_button(
                            state,
                            "关闭",
                            ButtonKind::Secondary,
                            42.0,
                            GroupPos::Single,
                            || false,
                            "btn-arrears-close",
                            move || state.arrears_visible.set(false),
                        )))
                        .child(view().flex_1().child(action_button(
                            state,
                            "前往缴费",
                            ButtonKind::Primary,
                            42.0,
                            GroupPos::Single,
                            || false,
                            "btn-arrears-pay",
                            move || {
                                state.open_pay_url();
                                state.arrears_visible.set(false);
                            },
                        ))),
                ),
        )
}
