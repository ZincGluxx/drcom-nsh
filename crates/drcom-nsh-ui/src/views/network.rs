//! `NetworkView` (Tab 1): compact fold-friendly diagnostics (audit L1–L3),
//! 3 probe cards, report copy/export, adapter details, import actions, and recovery card.

use drcom_service::{Command, ProbeKind, RecoveryMode};
use nsh_core::prelude::*;

use crate::components::{
    ButtonKind, GroupPos, SegmentPos, action_button, balance_pill, info_row, mac_mismatch_banner,
    sub_panel, tonal_panel,
};
use crate::ipc_client::BackendClient;
use crate::state::AppState;
use crate::theme::{Rgb, ThemeTokens, radii};

pub fn network_view(state: AppState, client: BackendClient) -> impl IntoElement {
    let c_probe = client.clone();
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

    let action_bar = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .child(
            text("连通性检测与网卡管理")
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || state.tokens().body_text.to_adaptive()),
        )
        .child(action_button(
            state,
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
            34.0,
            GroupPos::Single,
            move || state.snapshot.get().probe.busy,
            "btn-probe-all",
            move || state.trigger_probe(&c_probe, ProbeKind::All),
        ));

    // Audit L3: keep TonalPanel vertical padding consistent >= 10px
    let status_tone = move |t: &ThemeTokens| -> Rgb {
        let s = state.snapshot.get();
        if s.recovery_pending || s.balance.source == "server" {
            t.warning_container
        } else if s.probe.campus_state == 1 && s.probe.ipv4_state == 1 {
            t.tertiary_container
        } else {
            t.primary_container
        }
    };
    let status_fg = move || {
        let t = state.tokens();
        let s = state.snapshot.get();
        if s.recovery_pending || s.balance.source == "server" {
            t.on_warning_container
        } else if s.probe.campus_state == 1 && s.probe.ipv4_state == 1 {
            t.on_tertiary_container
        } else {
            t.on_primary_container
        }
    };

    let status_hero = tonal_panel(
        state,
        status_tone,
        11.0,
        14.0,
        view()
            .w_full()
            .gap(px(4.0))
            .child(
                text(move || state.conclusion_text())
                    .text_size(px(14.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(move || status_fg().to_adaptive()),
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
                .text_color(move || status_fg().to_adaptive()),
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

    let probe_row = move |pos: SegmentPos,
                          name: &'static str,
                          state_fn: fn(&drcom_service::ProbeView) -> u8,
                          val_fn: fn(&drcom_service::ProbeView) -> String| {
        let dot_color = move || {
            let t = state.tokens();
            let s = state_fn(&state.snapshot.get().probe);
            match s {
                1 => t.tertiary,
                2 => t.warning_dot,
                3 => t.danger_text,
                _ => t.body_text,
            }
        };
        sub_panel(
            state,
            pos,
            7.0,
            12.0,
            view()
                .w_full()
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
                                .w(px(7.0))
                                .h(px(7.0))
                                .rounded(px(3.5))
                                .bg(move || dot_color().to_adaptive()),
                        )
                        .child(
                            text(name)
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(move || state.tokens().heading_text.to_adaptive()),
                        ),
                )
                .child(
                    text(move || val_fn(&state.snapshot.get().probe))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                ),
        )
    };

    let probes = view()
        .w_full()
        .gap(px(2.0))
        .child(probe_row(
            SegmentPos::Top,
            "校园网",
            |p| p.campus_state,
            |p| p.campus.clone(),
        ))
        .child(probe_row(
            SegmentPos::Middle,
            "IPv4",
            |p| p.ipv4_state,
            |p| p.ipv4.clone(),
        ))
        .child(probe_row(
            SegmentPos::Bottom,
            "IPv6",
            |p| p.ipv6_state,
            |p| p.ipv6.clone(),
        ));

    let probe_detail = when(
        move || !state.snapshot.get().probe.detail.is_empty(),
        move || {
            view()
                .w_full()
                .bg(move || state.tokens().surface_container.to_adaptive())
                .rounded(px(radii::HERO_BOTTOM))
                .px(px(10.0))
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
        .child(view().flex_1().child(action_button(
            state,
            "复制脱敏报告",
            ButtonKind::Tonal,
            36.0,
            GroupPos::Left,
            || false,
            "btn-copy-diag",
            move || c_copy.request_diagnostics(false),
        )))
        .child(view().flex_1().child(action_button(
            state,
            "导出完整报告",
            ButtonKind::Tonal,
            36.0,
            GroupPos::Right,
            || false,
            "btn-export-diag",
            move || c_export.request_diagnostics(true),
        )));

    let adapter_card = view()
        .w_full()
        .bg(move || state.tokens().surface_subtle.to_adaptive())
        .rounded(px(radii::CARD))
        .px(px(12.0))
        .py(px(8.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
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
            28.0,
            GroupPos::Single,
            move || state.snapshot.get().connection.session_active,
            "btn-net-refresh",
            move || c_refresh.execute(Command::RefreshAdapter),
        ));

    let edit_import_row = view()
        .w_full()
        .flex_row()
        .gap(px(8.0))
        .child(view().flex_1().child(action_button(
            state,
            "编辑 IPv4",
            ButtonKind::Tonal,
            36.0,
            GroupPos::Single,
            || false,
            "btn-open-editor",
            move || c_open_editor.execute(Command::OpenNetworkEditor),
        )))
        .child(view().flex_1().child(action_button(
            state,
            "剪贴板导入",
            ButtonKind::Secondary,
            36.0,
            GroupPos::Single,
            move || state.snapshot.get().connection.session_active,
            "btn-import-clipboard",
            move || state.import_from_clipboard(&c_clip_import),
        )));

    let file_import_row = action_button(
        state,
        "文件导入（info.php / 文本）",
        ButtonKind::Tonal,
        34.0,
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
        .child(info_row(state, SegmentPos::Top, "网关", move || {
            state.snapshot.get().adapter.gateway
        }))
        .child(info_row(state, SegmentPos::Middle, "DNS", move || {
            state.snapshot.get().adapter.dns
        }))
        .child(info_row(state, SegmentPos::Middle, "IPv6", move || {
            let s = state.snapshot.get();
            if s.settings.disable_ipv6 {
                format!("已禁用 · {}", s.adapter.ipv6)
            } else {
                s.adapter.ipv6
            }
        }))
        .child(info_row(state, SegmentPos::Bottom, "MAC", move || {
            state.snapshot.get().adapter.mac
        }));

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
        .bg(move || state.tokens().surface_background.to_adaptive())
        .rounded(px(radii::CARD))
        .px(px(12.0))
        .py(px(12.0))
        .gap(px(8.0))
        .border_1()
        .border_color(move || state.tokens().outline_variant.with_alpha(95))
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
        .gap(px(7.0))
        .child(action_bar)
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
