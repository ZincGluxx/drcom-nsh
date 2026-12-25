//! `NetworkEditorView`: full-view static IPv4 editor overlay hiding bottom tabs.

use drcom_service::Command;
use nsh_core::prelude::*;

use crate::components::{
    ButtonKind, GroupPos, action_button, action_button_icon, input_field, mac_mismatch_banner,
};
use crate::icons::{Icon, vector_icon};
use crate::ipc_client::BackendClient;
use crate::state::{AppState, TaskDialogKind};

pub fn network_editor_view(state: AppState, client: BackendClient) -> impl IntoElement {
    let c_back = client.clone();
    let c_clip = client.clone();
    let c_file = client.clone();
    let c_apply = client.clone();

    let header = view()
        .w_full()
        .h(px(40.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .child(
            view()
                .w(px(36.0))
                .h(px(36.0))
                .rounded(px(99.0))
                .items_center()
                .justify_center()
                .cursor_pointer()
                .test_id("btn-editor-back")
                .on_press(move || {
                    if !state.snapshot.get_untracked().network_editor.busy {
                        c_back.execute(Command::CloseNetworkEditor);
                    }
                })
                .child(vector_icon(Icon::ArrowBack, 22.0, move || {
                    state.tokens().accent
                })),
        )
        .child(
            text("编辑 IPv4")
                .flex_1()
                .text_size(px(22.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().heading_text.to_adaptive()),
        )
        .child(
            view()
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(99.0))
                .items_center()
                .justify_center()
                .bg(move || state.tokens().surface_container.to_adaptive())
                .child(
                    text(move || {
                        let n = state.snapshot.get().network_editor.adapter_name;
                        if n.is_empty() {
                            "未选择网卡".into()
                        } else {
                            n
                        }
                    })
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || state.tokens().body_text.to_adaptive())
                    .number_of_lines(1),
                ),
        );

    let import_bar = view()
        .w_full()
        .flex_row()
        .gap(px(2.0))
        .child(view().flex_1().child(action_button(
            state,
            "剪贴板导入",
            ButtonKind::Tonal,
            34.0,
            GroupPos::Left,
            move || state.snapshot.get().network_editor.busy,
            "btn-editor-import-clip",
            move || state.import_from_clipboard(&c_clip),
        )))
        .child(view().flex_1().child(action_button(
            state,
            "文件导入",
            ButtonKind::Tonal,
            34.0,
            GroupPos::Right,
            move || state.snapshot.get().network_editor.busy,
            "btn-editor-import-file",
            move || {
                let c = c_file.clone();
                spawn(async move {
                    let picked = file_dialog()
                        .title("选择自助平台 info.php 或文本文件")
                        .filter(FileFilter::new(
                            "文本 / HTML",
                            ["html", "htm", "txt", "php"],
                        ))
                        .open_file()
                        .await;
                    if let Ok(Some(path)) = picked
                        && let Ok(raw) = std::fs::read_to_string(&path)
                    {
                        c.execute(Command::PreviewSelfService {
                            raw_text: raw,
                            source: "文件".into(),
                        });
                    }
                });
            },
        )));

    let form = view()
        .w_full()
        .gap(px(8.0))
        .child(input_field(
            state,
            "IPv4 地址",
            "例如 10.60.1.2",
            move || state.edit_ip.get(),
            || false,
            None,
            "input-edit-ip",
            move |v| state.edit_ip.set(v.to_owned()),
            |_| {},
        ))
        .child(input_field(
            state,
            "子网掩码",
            "例如 255.255.255.0",
            move || state.edit_mask.get(),
            || false,
            None,
            "input-edit-mask",
            move |v| state.edit_mask.set(v.to_owned()),
            |_| {},
        ))
        .child(input_field(
            state,
            "默认网关",
            "例如 10.60.1.1",
            move || state.edit_gateway.get(),
            || false,
            None,
            "input-edit-gateway",
            move |v| state.edit_gateway.set(v.to_owned()),
            |_| {},
        ))
        .child(input_field(
            state,
            "DNS · 留空或地址相同时保留原列表",
            "例如 202.198.16.1, 202.198.16.2",
            move || state.edit_dns.get(),
            || false,
            None,
            "input-edit-dns",
            move |v| state.edit_dns.set(v.to_owned()),
            |_| {},
        ));

    let footer = view()
        .w_full()
        .flex_row()
        .gap(px(8.0))
        .child(view().flex_1().child(action_button_icon(
            state,
            Icon::Check,
            "应用 IPv4 设置",
            ButtonKind::Primary,
            48.0,
            GroupPos::Single,
            move || {
                let e = state.snapshot.get().network_editor;
                e.busy || e.adapter_name.is_empty()
            },
            "btn-editor-apply",
            move || {
                let adapter = state.snapshot.get_untracked().network_editor.adapter_name;
                state.task_dialog.set(TaskDialogKind::StaticIpv4Confirm {
                    adapter,
                    ip: state.edit_ip.get_untracked(),
                    mask: state.edit_mask.get_untracked(),
                    gateway: state.edit_gateway.get_untracked(),
                    dns: state.edit_dns.get_untracked(),
                });
                let _ = &c_apply;
            },
        )));

    view()
        .w_full()
        .flex_1()
        .p(px(16.0))
        .gap(px(10.0))
        .bg(move || state.tokens().window_background.to_adaptive())
        .child(header)
        .child(import_bar)
        .child(
            scroll().flex_1().child(
                view()
                    .w_full()
                    .gap(px(8.0))
                    .child(form)
                    .child(
                        text(move || {
                            let m = state.snapshot.get().network_editor.message;
                            if m.is_empty() {
                                "应用静态 IPv4 需要系统管理员权限，修改前将自动保存恢复快照。"
                                    .into()
                            } else {
                                m
                            }
                        })
                        .text_size(px(12.0))
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                    )
                    .child(when(
                        move || !state.snapshot.get().adapter.mac_mismatch_warning.is_empty(),
                        move || {
                            mac_mismatch_banner(state, move || {
                                state.snapshot.get().adapter.mac_mismatch_warning
                            })
                        },
                    )),
            ),
        )
        .child(footer)
}
