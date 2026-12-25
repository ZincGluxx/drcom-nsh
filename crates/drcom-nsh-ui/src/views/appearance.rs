//! `AppearanceView`: exact Pencil Page 07 (`zJNEU`) layout with ArrowBack,
//! connected Primary+Check scheme/source selectors, `46×46` Palette scallop,
//! `53×44` swatches (r: 14 selected + vector Check, r: 99 unselected),
//! `64px` live preview card (`40×40` Wifi scallop), and `48px` footer buttons.

use drcom_core::preferences::ColorSource;
use nsh_core::prelude::*;

use crate::components::{
    ButtonKind, GroupPos, SegmentPos, action_button, action_button_icon, input_field, switch_row,
};
use crate::icons::{Icon, scallop_emblem, vector_icon};
use crate::ipc_client::BackendClient;
use crate::state::AppState;
use crate::theme::{PRESET_SEEDS, Rgb, is_light_swatch, preset_name, radii};

pub fn appearance_view(state: AppState, client: BackendClient) -> impl IntoElement {
    let header = view()
        .w_full()
        .h(px(40.0))
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(
            view()
                .w(px(36.0))
                .h(px(36.0))
                .rounded(px(99.0))
                .items_center()
                .justify_center()
                .cursor_pointer()
                .test_id("btn-appearance-back")
                .on_press(move || state.cancel_appearance_editor())
                .child(vector_icon(Icon::ArrowBack, 22.0, move || {
                    state.tokens().accent
                })),
        )
        .child(
            text("外观与颜色")
                .flex_1()
                .text_size(px(22.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().heading_text.to_adaptive()),
        )
        .child(action_button(
            state,
            "恢复默认",
            ButtonKind::Ghost,
            36.0,
            GroupPos::Single,
            || false,
            "btn-appearance-reset",
            move || state.reset_appearance_draft(),
        ));

    // Connected 3-way color scheme selector (40px, active = Primary + Check).
    let scheme_bar = view()
        .w_full()
        .flex_row()
        .gap(px(2.0))
        .child(scheme_btn(state, 0, "跟随系统", GroupPos::Left))
        .child(scheme_btn(state, 1, "浅色", GroupPos::Middle))
        .child(scheme_btn(state, 2, "深色", GroupPos::Right));

    // Connected 3-way source selector (44px, active = Primary + Check).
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
        let mut row = view().w_full().flex_row().items_center().gap(px(10.0));
        for (name, hex) in PRESET_SEEDS {
            let rgb = Rgb::from_hex(*hex);
            let check_color = if is_light_swatch(rgb) {
                Rgb::from_hex(0x10141C)
            } else {
                Rgb::from_hex(0xFFFFFF)
            };
            row = row.child(
                view()
                    .flex_1()
                    .h(px(44.0))
                    .rounded(move || {
                        if state.draft_rgb.get() == rgb {
                            px(radii::SUBPANEL)
                        } else {
                            px(99.0)
                        }
                    })
                    .bg(rgb.to_adaptive())
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .test_id(&format!("swatch-{hex:06X}"))
                    .label(*name)
                    .on_press(move || state.select_draft_color(rgb, ColorSource::Theme))
                    .child(when(
                        move || state.draft_rgb.get() == rgb,
                        move || vector_icon(Icon::Check, 22.0, move || check_color),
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
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .gap(px(12.0))
                        .child(scallop_emblem(
                            Icon::Palette,
                            46.0,
                            move || state.tokens().primary_container,
                            move || state.tokens().on_primary_container,
                        ))
                        .child(
                            view()
                                .flex_1()
                                .gap(px(2.0))
                                .child(
                                    text(move || {
                                        let rgb = state.draft_rgb.get();
                                        let name = preset_name(rgb).unwrap_or("自定义种子");
                                        format!("{name} · {}", rgb.to_hex_string())
                                    })
                                    .text_size(px(16.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(move || state.tokens().heading_text.to_adaptive()),
                                )
                                .child(
                                    text(move || {
                                        if state.draft_rgb.get() == Rgb::from_hex(0x2563EB) {
                                            "DrCom 默认主题"
                                        } else {
                                            "预设主题"
                                        }
                                    })
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || state.tokens().body_text.to_adaptive()),
                                ),
                        ),
                )
                .child(preset_swatches.clone())
                .child(
                    text("选择主题色后，背景、文字和按钮会随明暗模式调整。")
                        .text_size(px(12.5))
                        .text_color(move || state.tokens().body_text.to_adaptive()),
                )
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

    // Pencil zJNEU: 64px live preview card with 40×40 Wifi scallop.
    let live_preview = view()
        .w_full()
        .h(px(64.0))
        .rounded(px(radii::CARD))
        .bg(move || state.tokens().primary_container.to_adaptive())
        .px(px(12.0))
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(scallop_emblem(
            Icon::Wifi,
            40.0,
            move || state.tokens().accent,
            move || state.tokens().primary_button_text,
        ))
        .child(
            text("连接校园网")
                .flex_1()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(move || state.tokens().on_primary_container.to_adaptive()),
        )
        .child(
            view()
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(99.0))
                .flex_row()
                .items_center()
                .gap(px(5.0))
                .bg(move || state.tokens().tertiary_container.to_adaptive())
                .child(vector_icon(Icon::Check, 14.0, move || {
                    state.tokens().on_tertiary_container
                }))
                .child(
                    text("已连接")
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || state.tokens().on_tertiary_container.to_adaptive()),
                ),
        );

    let footer = view()
        .w_full()
        .flex_row()
        .gap(px(8.0))
        .child(view().w(px(110.0)).child(action_button(
            state,
            "取消",
            ButtonKind::Secondary,
            48.0,
            GroupPos::Single,
            || false,
            "btn-appearance-cancel",
            move || state.cancel_appearance_editor(),
        )))
        .child(view().flex_1().child(action_button_icon(
            state,
            Icon::Check,
            "应用配色",
            ButtonKind::Primary,
            48.0,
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
                    .gap(px(10.0))
                    .child(theme_panel)
                    .child(wallpaper_panel)
                    .child(custom_panel)
                    .child(switch_row(
                        state,
                        SegmentPos::Single,
                        "减少动态效果",
                        None,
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
    let (lr, rr) = pos.radii(40.0);
    view()
        .flex_1()
        .h(px(40.0))
        .rounded_tl(px(lr))
        .rounded_bl(px(lr))
        .rounded_tr(px(rr))
        .rounded_br(px(rr))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .cursor_pointer()
        .test_id(&format!("scheme-{idx}"))
        .bg(move || {
            let t = state.tokens();
            if state.draft_scheme.get() == idx {
                t.accent.to_adaptive()
            } else {
                t.surface_container.to_adaptive()
            }
        })
        .on_press(move || {
            state.draft_scheme.set(idx);
            state.sync_nsh_color_scheme(idx);
        })
        .child(when(
            move || state.draft_scheme.get() == idx,
            move || {
                vector_icon(Icon::Check, 16.0, move || {
                    state.tokens().primary_button_text
                })
            },
        ))
        .child(
            text(label)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    let t = state.tokens();
                    if state.draft_scheme.get() == idx {
                        t.primary_button_text.to_adaptive()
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
    let (lr, rr) = pos.radii(44.0);
    let id = match src {
        ColorSource::Theme => "theme",
        ColorSource::Wallpaper => "wallpaper",
        ColorSource::Custom => "custom",
    };
    view()
        .flex_1()
        .h(px(44.0))
        .rounded_tl(px(lr))
        .rounded_bl(px(lr))
        .rounded_tr(px(rr))
        .rounded_br(px(rr))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .cursor_pointer()
        .test_id(&format!("source-{id}"))
        .bg(move || {
            let t = state.tokens();
            if state.draft_source.get() == src {
                t.accent.to_adaptive()
            } else {
                t.surface_container.to_adaptive()
            }
        })
        .on_press(move || {
            state.draft_source.set(src);
        })
        .child(when(
            move || state.draft_source.get() == src,
            move || {
                vector_icon(Icon::Check, 16.0, move || {
                    state.tokens().primary_button_text
                })
            },
        ))
        .child(
            text(label)
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || {
                    let t = state.tokens();
                    if state.draft_source.get() == src {
                        t.primary_button_text.to_adaptive()
                    } else {
                        t.body_text.to_adaptive()
                    }
                }),
        )
}
