//! `AppearanceView`: System/Light/Dark, 6 canonical MD3E presets,
//! custom HEX/RGB bidirectional inputs with validation, live preview bar,
//! `减少动态效果` switch, and `恢复默认`.

use drcom_core::preferences::ColorSource;
use nsh_core::prelude::*;

use crate::components::{ButtonKind, GroupPos, SegmentPos, action_button, input_field, switch_row};
use crate::ipc_client::BackendClient;
use crate::state::AppState;
use crate::theme::{PRESET_SEEDS, Rgb, is_light_swatch, preset_name, radii};

pub fn appearance_view(state: AppState, client: BackendClient) -> impl IntoElement {
    let header = view()
        .w_full()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(view().w(px(48.0)).child(action_button(
            state,
            "←",
            ButtonKind::Ghost,
            34.0,
            GroupPos::Single,
            || false,
            "btn-appearance-back",
            move || state.cancel_appearance_editor(),
        )))
        .child(
            text("外观与颜色")
                .flex_1()
                .text_size(px(20.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().heading_text.to_adaptive()),
        )
        .child(action_button(
            state,
            "恢复默认",
            ButtonKind::Ghost,
            32.0,
            GroupPos::Single,
            || false,
            "btn-appearance-reset",
            move || state.reset_appearance_draft(),
        ));

    // 3-way color scheme selector (System / Light / Dark)
    let scheme_bar = view()
        .w_full()
        .flex_row()
        .gap(px(2.0))
        .child(scheme_btn(state, 0, "跟随系统", GroupPos::Left))
        .child(scheme_btn(state, 1, "浅色", GroupPos::Middle))
        .child(scheme_btn(state, 2, "深色", GroupPos::Right));

    // 3-way source selector (Theme / Wallpaper / Custom)
    let source_bar = view()
        .w_full()
        .flex_row()
        .gap(px(2.0))
        .child(source_btn(
            state,
            ColorSource::Theme,
            "主题色",
            GroupPos::Left,
        ))
        .child(source_btn(
            state,
            ColorSource::Wallpaper,
            "壁纸颜色",
            GroupPos::Middle,
        ))
        .child(source_btn(
            state,
            ColorSource::Custom,
            "自定义",
            GroupPos::Right,
        ));

    let preset_swatches = {
        let mut row = view()
            .w_full()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(6.0));
        for (name, hex) in PRESET_SEEDS {
            let rgb = Rgb::from_hex(*hex);
            let check_color = if is_light_swatch(rgb) {
                Rgb::from_hex(0x10141C)
            } else {
                Rgb::from_hex(0xFFFFFF)
            };
            row = row.child(
                view()
                    .w(px(44.0))
                    .h(px(44.0))
                    .rounded(move || {
                        if state.draft_rgb.get() == rgb {
                            px(radii::SUBPANEL)
                        } else {
                            px(22.0)
                        }
                    })
                    .bg(rgb.to_adaptive())
                    .border(move || {
                        if state.draft_rgb.get() == rgb {
                            px(2.0)
                        } else {
                            px(0.0)
                        }
                    })
                    .border_color(move || state.tokens().heading_text.to_adaptive())
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .test_id(&format!("swatch-{hex:06X}"))
                    .label(*name)
                    .on_press(move || state.select_draft_color(rgb, ColorSource::Theme))
                    .child(when(
                        move || state.draft_rgb.get() == rgb,
                        move || {
                            text("✓")
                                .text_size(px(18.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(check_color.to_adaptive())
                        },
                    )),
            );
        }
        row
    };

    let theme_panel = when(
        move || state.draft_source.get() == ColorSource::Theme,
        move || {
            view()
                .w_full()
                .gap(px(10.0))
                .child(
                    text(move || {
                        let rgb = state.draft_rgb.get();
                        let name = preset_name(rgb).unwrap_or("自定义种子");
                        format!("{name} · {}", rgb.to_hex_string())
                    })
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(move || state.tokens().body_text.to_adaptive()),
                )
                .child(preset_swatches.clone())
        },
    );

    let wallpaper_panel = when(
        move || state.draft_source.get() == ColorSource::Wallpaper,
        move || {
            view()
                .w_full()
                .bg(move || state.tokens().surface_subtle.to_adaptive())
                .rounded(px(radii::CARD))
                .p(px(14.0))
                .gap(px(6.0))
                .child(
                    text("壁纸取色")
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().heading_text.to_adaptive()),
                )
                .child(
                    text("仅在本机取色，保存选中的颜色，不保存图片。当前 NSH 版本可使用「自定义」输入任意十六进制或 RGB 颜色。")
                        .text_size(px(12.0))
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                )
        },
    );

    let custom_panel = when(
        move || state.draft_source.get() == ColorSource::Custom,
        move || {
            view()
                .w_full()
                .gap(px(8.0))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            view()
                                .w(px(40.0))
                                .h(px(40.0))
                                .rounded(px(20.0))
                                .bg(move || state.draft_rgb.get().to_adaptive())
                                .border_1()
                                .border_color(move || state.tokens().outline_variant.to_adaptive()),
                        )
                        .child(view().flex_1().child(input_field(
                            state,
                            "十六进制颜色 HEX",
                            "#2563EB",
                            move || state.draft_hex.get(),
                            || false,
                            None,
                            "input-custom-hex",
                            move |v| state.update_draft_hex(v),
                            |_| {},
                        ))),
                )
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .gap(px(8.0))
                        .child(view().flex_1().child(input_field(
                            state,
                            "R",
                            "37",
                            move || state.draft_r.get(),
                            || false,
                            None,
                            "input-custom-r",
                            move |v| state.update_draft_rgb_channel(0, v),
                            |_| {},
                        )))
                        .child(view().flex_1().child(input_field(
                            state,
                            "G",
                            "99",
                            move || state.draft_g.get(),
                            || false,
                            None,
                            "input-custom-g",
                            move |v| state.update_draft_rgb_channel(1, v),
                            |_| {},
                        )))
                        .child(view().flex_1().child(input_field(
                            state,
                            "B",
                            "235",
                            move || state.draft_b.get(),
                            || false,
                            None,
                            "input-custom-b",
                            move |v| state.update_draft_rgb_channel(2, v),
                            |_| {},
                        ))),
                )
                .child(when(
                    move || !state.draft_color_error.get().is_empty(),
                    move || {
                        text(move || state.draft_color_error.get())
                            .text_size(px(12.0))
                            .text_color(move || state.tokens().danger_text.to_adaptive())
                    },
                ))
        },
    );

    let live_preview =
        view()
            .w_full()
            .h(px(60.0))
            .rounded(px(radii::CARD))
            .bg(move || state.tokens().primary_container.to_adaptive())
            .px(px(14.0))
            .flex_row()
            .items_center()
            .justify_between()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        view()
                            .w(px(34.0))
                            .h(px(34.0))
                            .rounded(px(12.0))
                            .bg(move || state.tokens().accent.to_adaptive())
                            .items_center()
                            .justify_center()
                            .child(text("◉").text_size(px(16.0)).text_color(move || {
                                state.tokens().primary_button_text.to_adaptive()
                            })),
                    )
                    .child(
                        text("连接校园网")
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(move || state.tokens().on_primary_container.to_adaptive()),
                    ),
            )
            .child(
                view()
                    .px(px(10.0))
                    .py(px(4.0))
                    .rounded(px(12.0))
                    .bg(move || state.tokens().tertiary_container.to_adaptive())
                    .child(
                        text("✓ 已连接")
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || state.tokens().on_tertiary_container.to_adaptive()),
                    ),
            );

    let footer = view()
        .w_full()
        .flex_row()
        .gap(px(8.0))
        .child(view().w(px(106.0)).child(action_button(
            state,
            "取消",
            ButtonKind::Secondary,
            46.0,
            GroupPos::Single,
            || false,
            "btn-appearance-cancel",
            move || state.cancel_appearance_editor(),
        )))
        .child(view().flex_1().child(action_button(
            state,
            "应用配色",
            ButtonKind::Primary,
            46.0,
            GroupPos::Single,
            move || !state.draft_color_error.get().is_empty(),
            "btn-appearance-apply",
            move || state.apply_appearance_draft(&client),
        )));

    view()
        .w_full()
        .flex_1()
        .p(px(16.0))
        .gap(px(10.0))
        .bg(move || state.tokens().window_background.to_adaptive())
        .child(header)
        .child(scheme_bar)
        .child(source_bar)
        .child(
            scroll().flex_1().child(
                view()
                    .w_full()
                    .gap(px(12.0))
                    .child(theme_panel)
                    .child(wallpaper_panel)
                    .child(custom_panel)
                    .child(switch_row(
                        state,
                        SegmentPos::Single,
                        "减少动态效果",
                        Some("停用进度条动画并降低过渡动效"),
                        move || state.draft_reduced.get(),
                        || false,
                        "sw-reduced-motion",
                        move |v| state.draft_reduced.set(v),
                    )),
            ),
        )
        .child(live_preview)
        .child(footer)
}

fn scheme_btn(state: AppState, idx: u8, label: &'static str, pos: GroupPos) -> impl IntoElement {
    let (lr, rr) = pos.radii(34.0);
    view()
        .flex_1()
        .h(px(34.0))
        .rounded_tl(px(lr))
        .rounded_bl(px(lr))
        .rounded_tr(px(rr))
        .rounded_br(px(rr))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .test_id(&format!("scheme-{idx}"))
        .bg(move || {
            let t = state.tokens();
            if state.draft_scheme.get() == idx {
                t.secondary_container.to_adaptive()
            } else {
                t.surface_container.to_adaptive()
            }
        })
        .on_press(move || {
            state.draft_scheme.set(idx);
            state.sync_nsh_color_scheme(idx);
        })
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    let t = state.tokens();
                    if state.draft_scheme.get() == idx {
                        t.on_secondary_container.to_adaptive()
                    } else {
                        t.body_text.to_adaptive()
                    }
                }),
        )
}

fn source_btn(
    state: AppState,
    src: ColorSource,
    label: &'static str,
    pos: GroupPos,
) -> impl IntoElement {
    let (lr, rr) = pos.radii(34.0);
    let id = match src {
        ColorSource::Theme => "theme",
        ColorSource::Wallpaper => "wallpaper",
        ColorSource::Custom => "custom",
    };
    view()
        .flex_1()
        .h(px(34.0))
        .rounded_tl(px(lr))
        .rounded_bl(px(lr))
        .rounded_tr(px(rr))
        .rounded_br(px(rr))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .test_id(&format!("source-{id}"))
        .bg(move || {
            let t = state.tokens();
            if state.draft_source.get() == src {
                t.secondary_container.to_adaptive()
            } else {
                t.surface_container.to_adaptive()
            }
        })
        .on_press(move || {
            state.draft_source.set(src);
        })
        .child(
            text(label)
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    let t = state.tokens();
                    if state.draft_source.get() == src {
                        t.on_secondary_container.to_adaptive()
                    } else {
                        t.body_text.to_adaptive()
                    }
                }),
        )
}
