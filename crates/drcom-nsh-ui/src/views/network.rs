//! `NetworkView` (Tab 1): Pencil-aligned S6/S7 layout with 84px status banner,
//! 48×48 Scallop, 36px probe rows with vector icons, connected report/action pill
//! pairs, adapter card, import actions, and recovery card.

use drcom_service::{Command, RecoveryMode};
use nsh_core::prelude::*;

use crate::components::{
    ButtonKind, GroupPos, SegmentPos, action_button, action_button_icon, balance_pill,
    info_row_icon, mac_mismatch_banner, sub_panel,
};
use crate::icons::{Icon, scallop_emblem, vector_icon};
use crate::ipc_client::BackendClient;
use crate::state::AppState;
use crate::theme::radii;

pub fn network_view(state: AppState, client: BackendClient) -> impl IntoElement {
    let c_restore_hero = client.clone();
    let c_copy = client.clone();
    let c_export = client.clone();
    let c_refresh = client.clone();
    let c_open_editor = client.clone();
    let c_clip_import = client.clone();
    let c_file_import = client.clone();
    let c_restore_prev = client.clone();
    let c_restore_auto = client.clone();
    let c_restore_ipv6 = client.clone();

    let status_colors = move || {
        let t = state.tokens();
        let s = state.snapshot.get();
        if s.recovery_pending || s.balance.source == "server" {
            (t.warning_container, t.on_warning_container, Icon::Warning)
        } else if s.probe.campus_state == 1 && s.probe.ipv4_state == 1 {
            (t.tertiary_container, t.on_tertiary_container, Icon::Check)
        } else {
            (t.primary_container, t.on_primary_container, Icon::Lan)
        }
    };

    // Pencil S6: 84px status banner (r: [28, 28, 10, 10]) with 48×48 Scallop.
    let status_hero = view()
        .w_full()
        .min_h(px(84.0))
        .bg(move || status_colors().0.to_adaptive())
        .rounded_tl(px(radii::MODAL))
        .rounded_tr(px(radii::MODAL))
        .rounded_bl(px(10.0))
        .rounded_br(px(10.0))
        .px(px(14.0))
        .py(px(14.0))
        .flex_row()
        .items_center()
        .gap(px(12.0))
        .child(when(
            move || status_colors().2 == Icon::Check,
            move || {
                scallop_emblem(
                    Icon::Check,
                    48.0,
                    move || status_colors().1,
                    move || status_colors().0,
                )
            },
        ))
        .child(when(
            move || status_colors().2 == Icon::Warning,
            move || {
                scallop_emblem(
                    Icon::Warning,
                    48.0,
                    move || status_colors().1,
                    move || status_colors().0,
                )
            },
        ))
        .child(when(
            move || status_colors().2 == Icon::Lan,
            move || {
                scallop_emblem(
                    Icon::Lan,
                    48.0,
                    move || status_colors().1,
                    move || status_colors().0,
                )
            },
        ))
        .child(
            view()
                .flex_1()
                .gap(px(2.0))
                .child(
                    text(move || state.conclusion_text())
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || status_colors().1.to_adaptive()),
                )
                .child(
                    text(move || {
                        let ts = state.snapshot.get().probe.checked_at;
                        match ts {
                            Some(t) => format!("最近检测于 {t}"),
                            None => "点击右上角「一键诊断」检测网络".into(),
                        }
                    })
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || status_colors().1.to_adaptive()),
                ),
        );

    let alert_actions = when(
        move || {
            let s = state.snapshot.get();
            s.recovery_pending || s.balance.source == "server"
        },
        move || {
            let c_r = c_restore_hero.clone();
            view()
                .w_full()
                .flex_row()
                .gap(px(8.0))
                .child(when(
                    move || state.snapshot.get().recovery_pending,
                    move || {
                        let c = c_r.clone();
                        view().flex_1().child(action_button(
                            state,
                            "恢复修改前的配置",
                            ButtonKind::Danger,
                            36.0,
                            GroupPos::Single,
                            || false,
                            "btn-restore-alert",
                            move || state.restore_network(&c, RecoveryMode::Previous),
                        ))
                    },
                ))
                .child(when(
                    move || state.snapshot.get().balance.source == "server",
                    move || {
                        view().flex_1().child(action_button(
                            state,
                            "打开缴费平台",
                            ButtonKind::Secondary,
                            36.0,
                            GroupPos::Single,
                            || false,
                            "btn-open-pay-net",
                            move || state.open_pay_url(),
                        ))
                    },
                ))
        },
    );

    let probes = view()
        .w_full()
        .gap(px(2.0))
        .child(info_row_icon(
            state,
            SegmentPos::Top,
            Some(Icon::School),
            "校园网",
            move || state.snapshot.get().probe.campus,
            36.0,
        ))
        .child(info_row_icon(
            state,
            SegmentPos::Middle,
            Some(Icon::Public),
            "IPv4",
            move || state.snapshot.get().probe.ipv4,
            36.0,
        ))
        .child(info_row_icon(
            state,
            SegmentPos::Bottom,
            Some(Icon::Language),
            "IPv6",
            move || state.snapshot.get().probe.ipv6,
            36.0,
        ));

    let probe_detail = when(
        move || !state.snapshot.get().probe.detail.is_empty(),
        move || {
            view()
                .w_full()
                .bg(move || state.tokens().surface_container.to_adaptive())
                .rounded(px(radii::HERO_BOTTOM))
                .px(px(12.0))
                .py(px(6.0))
                .child(
                    text(move || state.snapshot.get().probe.detail)
                        .text_size(px(11.5))
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                )
        },
    );

    let report_group = view()
        .w_full()
        .flex_row()
        .gap(px(2.0))
        .child(view().flex_1().child(action_button_icon(
            state,
            Icon::Copy,
            "复制脱敏报告",
            ButtonKind::Tonal,
            40.0,
            GroupPos::Left,
            || false,
            "btn-copy-diag",
            move || c_copy.request_diagnostics(false),
        )))
        .child(view().flex_1().child(action_button_icon(
            state,
            Icon::Download,
            "导出完整报告",
            ButtonKind::Tonal,
            40.0,
            GroupPos::Right,
            || false,
            "btn-export-diag",
            move || c_export.request_diagnostics(true),
        )));

    let adapter_card = view()
        .w_full()
        .min_h(px(54.0))
        .bg(move || state.tokens().surface_subtle.to_adaptive())
        .rounded(px(radii::CARD))
        .px(px(12.0))
        .py(px(8.0))
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(vector_icon(Icon::Lan, 22.0, move || state.tokens().accent))
        .child(
            view()
                .flex_1()
                .gap(px(2.0))
                .child(
                    text(move || {
                        let a = state.snapshot.get().adapter;
                        if a.available {
                            a.name
                        } else {
                            "未找到可用网卡".into()
                        }
                    })
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || state.tokens().heading_text.to_adaptive())
                    .number_of_lines(1),
                )
                .child(
                    text(move || format!("IPv4   {}", state.snapshot.get().adapter.ipv4))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                ),
        )
        .child(action_button_icon(
            state,
            Icon::Refresh,
            "刷新",
            ButtonKind::Ghost,
            34.0,
            GroupPos::Single,
            move || state.snapshot.get().connection.session_active,
            "btn-net-refresh",
            move || c_refresh.execute(Command::RefreshAdapter),
        ));

    // Pencil S6: connected PrimaryContainer pair (`编辑 IPv4` | `导入配置`).
    let edit_import_row = view()
        .w_full()
        .flex_row()
        .gap(px(2.0))
        .child(view().flex_1().child(action_button_icon(
            state,
            Icon::Edit,
            "编辑 IPv4",
            ButtonKind::PrimaryContainer,
            40.0,
            GroupPos::Left,
            || false,
            "btn-open-editor",
            move || c_open_editor.execute(Command::OpenNetworkEditor),
        )))
        .child(view().flex_1().child(action_button_icon(
            state,
            Icon::Upload,
            "剪贴板导入",
            ButtonKind::PrimaryContainer,
            40.0,
            GroupPos::Right,
            move || state.snapshot.get().connection.session_active,
            "btn-import-clipboard",
            move || state.import_from_clipboard(&c_clip_import),
        )));

    let file_import_row = action_button_icon(
        state,
        Icon::Download,
        "文件导入（info.php / 文本）",
        ButtonKind::Secondary,
        36.0,
        GroupPos::Single,
        move || state.snapshot.get().connection.session_active,
        "btn-import-file",
        move || {
            let c = c_file_import.clone();
            spawn(async move {
                let picked = file_dialog()
                    .title("选择自助平台 info.php 或文本文件")
                    .filter(FileFilter::new(
                        "文本 / HTML",
                        ["html", "htm", "txt", "php"],
                    ))
                    .open_file()
                    .await;
                if let Ok(Some(path)) = picked {
                    match std::fs::read_to_string(&path) {
                        Ok(raw) if !raw.trim().is_empty() => {
                            c.execute(Command::PreviewSelfService {
                                raw_text: raw,
                                source: "文件".into(),
                            });
                        }
                        Ok(_) => state.notify("所选文件为空"),
                        Err(e) => state.notify(format!("读取文件失败：{e}")),
                    }
                }
            });
        },
    );

    let adapter_details = view()
        .w_full()
        .gap(px(2.0))
        .child(info_row_icon(
            state,
            SegmentPos::Top,
            None,
            "网关",
            move || state.snapshot.get().adapter.gateway,
            34.0,
        ))
        .child(info_row_icon(
            state,
            SegmentPos::Middle,
            None,
            "DNS",
            move || state.snapshot.get().adapter.dns,
            34.0,
        ))
        .child(info_row_icon(
            state,
            SegmentPos::Middle,
            None,
            "IPv6",
            move || {
                let s = state.snapshot.get();
                if s.settings.disable_ipv6 {
                    format!("已禁用 · {}", s.adapter.ipv6)
                } else {
                    s.adapter.ipv6
                }
            },
            34.0,
        ))
        .child(info_row_icon(
            state,
            SegmentPos::Bottom,
            None,
            "MAC",
            move || state.snapshot.get().adapter.mac,
            34.0,
        ));

    let portal_balance = sub_panel(
        state,
        SegmentPos::Single,
        8.0,
        12.0,
        view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                text(move || state.snapshot.get().campus_page)
                    .flex_1()
                    .text_size(px(12.0))
                    .text_color(move || state.tokens().body_text.to_adaptive())
                    .number_of_lines(1),
            )
            .child(balance_pill(state)),
    );

    let recovery_card = view()
        .w_full()
        .bg(move || state.tokens().surface_subtle.to_adaptive())
        .rounded(px(radii::CARD))
        .px(px(12.0))
        .py(px(12.0))
        .gap(px(8.0))
        .child(
            text("网络恢复")
                .text_size(px(14.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().heading_text.to_adaptive()),
        )
        .child(action_button(
            state,
            "恢复修改前的配置",
            ButtonKind::Tonal,
            36.0,
            GroupPos::Single,
            || false,
            "btn-restore-prev",
            move || state.restore_network(&c_restore_prev, RecoveryMode::Previous),
        ))
        .child(
            view()
                .w_full()
                .flex_row()
                .gap(px(2.0))
                .child(view().flex_1().child(action_button(
                    state,
                    "自动获取 IP 和 DNS",
                    ButtonKind::Secondary,
                    36.0,
                    GroupPos::Left,
                    || false,
                    "btn-restore-auto",
                    move || state.restore_network(&c_restore_auto, RecoveryMode::Automatic),
                )))
                .child(view().flex_1().child(action_button(
                    state,
                    "恢复原始 IPv6",
                    ButtonKind::Secondary,
                    36.0,
                    GroupPos::Right,
                    || false,
                    "btn-restore-ipv6",
                    move || state.restore_network(&c_restore_ipv6, RecoveryMode::Ipv6),
                ))),
        );

    view()
        .w_full()
        .gap(px(8.0))
        .child(status_hero)
        .child(alert_actions)
        .child(probes)
        .child(probe_detail)
        .child(report_group)
        .child(adapter_card)
        .child(edit_import_row)
        .child(file_import_row)
        .child(adapter_details)
        .child(when(
            move || !state.snapshot.get().adapter.mac_mismatch_warning.is_empty(),
            move || {
                mac_mismatch_banner(state, move || {
                    state.snapshot.get().adapter.mac_mismatch_warning
                })
            },
        ))
        .child(portal_balance)
        .child(recovery_card)
}
