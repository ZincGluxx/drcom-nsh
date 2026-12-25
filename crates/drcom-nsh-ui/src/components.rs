//! Reusable MD3 Expressive Pure-Rust primitives built on Longbridge NSH `0.11.0`,
//! faithfully aligned with `drcom-m3-expressive.pen` (Pages 01–07).

use nsh_core::prelude::*;

use crate::icons::{Icon, scallop_emblem, vector_icon};
use crate::state::{AppState, connection_phase_id};
use crate::theme::{Rgb, ThemeTokens, radii};

/// Vertical corner grouping for `SubPanel` and `SwitchRow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentPos {
    Single,
    Top,
    Middle,
    Bottom,
}

impl SegmentPos {
    pub fn radii(self) -> (f32, f32) {
        match self {
            Self::Single => (radii::CARD, radii::CARD),
            Self::Top => (radii::CARD, radii::SEGMENT_INNER),
            Self::Middle => (radii::SEGMENT_INNER, radii::SEGMENT_INNER),
            Self::Bottom => (radii::SEGMENT_INNER, radii::CARD),
        }
    }
}

/// Horizontal corner grouping for connected `ActionButton` groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupPos {
    Single,
    Left,
    Middle,
    Right,
}

impl GroupPos {
    pub fn radii(self, height: f32) -> (f32, f32) {
        let pill = height * 0.5;
        match self {
            Self::Single => (pill, pill),
            Self::Left => (pill, radii::BUTTON_INNER),
            Self::Middle => (radii::BUTTON_INNER, radii::BUTTON_INNER),
            Self::Right => (radii::BUTTON_INNER, pill),
        }
    }
}

/// Button visual variants matching `drcom-m3-expressive.pen` & audit C1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    PrimaryContainer,
    Tonal,
    /// Hero-embedded secondary pill (`$surface` bg / `$primary` ink per Pencil S2/S4/V3Dz5h).
    OnTonal,
    Secondary,
    Ghost,
    Danger,
    DangerGhost,
}

pub fn button_colors(t: &ThemeTokens, kind: ButtonKind, hovered: bool) -> (Rgb, Rgb, Option<Rgb>) {
    match kind {
        ButtonKind::Primary => (
            if hovered { t.accent_hover } else { t.accent },
            t.primary_button_text,
            None,
        ),
        ButtonKind::PrimaryContainer => (
            if hovered {
                t.primary_container.mix(t.on_primary_container, 0.92)
            } else {
                t.primary_container
            },
            t.on_primary_container,
            None,
        ),
        ButtonKind::Tonal => (
            if hovered {
                t.secondary_container_hover
            } else {
                t.secondary_container
            },
            t.on_secondary_container,
            None,
        ),
        ButtonKind::OnTonal => (
            if hovered {
                t.on_tonal_btn_hover
            } else {
                t.on_tonal_btn_bg
            },
            t.on_tonal_btn_fg,
            Some(t.on_tonal_btn_border),
        ),
        ButtonKind::Secondary => (
            if hovered {
                t.surface_container_highest
            } else {
                t.surface_container_high
            },
            t.heading_text,
            None,
        ),
        ButtonKind::Ghost => (
            if hovered {
                t.surface_container_high
            } else {
                t.window_background
            },
            t.accent,
            None,
        ),
        ButtonKind::Danger => (
            if hovered {
                t.danger_hover
            } else {
                t.error_container
            },
            t.on_error_container,
            None,
        ),
        ButtonKind::DangerGhost => (
            if hovered {
                t.error_container
            } else {
                t.window_background
            },
            t.danger_text,
            None,
        ),
    }
}

/// Applies corner radii per `SegmentPos` to a container view.
pub fn apply_segment_corners<E: Styled>(el: E, pos: SegmentPos) -> E {
    let (top, bot) = pos.radii();
    el.rounded_tl(px(top))
        .rounded_tr(px(top))
        .rounded_bl(px(bot))
        .rounded_br(px(bot))
}

/// Expressive MD3E `TonalPanel` (32px top corners, 12px bottom corners).
pub fn tonal_panel(
    state: AppState,
    tone: impl Fn(&ThemeTokens) -> Rgb + 'static + Clone,
    padding_v: f32,
    padding_h: f32,
    child: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .bg(move || tone(&state.tokens()).to_adaptive())
        .rounded_tl(px(radii::HERO_TOP))
        .rounded_tr(px(radii::HERO_TOP))
        .rounded_bl(px(radii::HERO_BOTTOM))
        .rounded_br(px(radii::HERO_BOTTOM))
        .px(px(padding_h))
        .py(px(padding_v))
        .gap(px(8.0))
        .child(child)
}

/// Semantic connection status pill (`28px` tall, `r: 99`, vector icon + text).
pub fn status_pill(state: AppState) -> impl IntoElement {
    let colors = move || {
        let t = state.tokens();
        let snap = state.snapshot.get();
        let phase = connection_phase_id(snap.connection.phase);
        if phase == 2 {
            (t.tertiary_container, t.on_tertiary_container)
        } else if matches!(phase, 1 | 3 | 5) {
            (t.primary_container, t.on_primary_container)
        } else {
            (t.surface_subtle, t.body_text)
        }
    };

    view()
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(99.0))
        .flex_row()
        .items_center()
        .gap(px(5.0))
        .bg(move || colors().0.to_adaptive())
        .child(when(
            move || connection_phase_id(state.snapshot.get().connection.phase) == 2,
            move || {
                vector_icon(Icon::Check, 14.0, move || {
                    state.tokens().on_tertiary_container
                })
            },
        ))
        .child(when(
            move || connection_phase_id(state.snapshot.get().connection.phase) != 2,
            move || vector_icon(Icon::WifiOff, 14.0, move || colors().1),
        ))
        .child(
            text(move || state.snapshot.get().connection.state_text)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(move || colors().1.to_adaptive()),
        )
}

/// Bottom docked 3-tab MD3E Navigation Bar (`64px` tall, `$surface-container`,
/// `56×32` `r: 99` active indicator, `24×24` vector icons per Pencil S1–S13).
pub fn segmented_tabs(
    state: AppState,
    on_select: impl Fn(u8) + 'static + Clone,
) -> impl IntoElement {
    let items: [(u8, Icon, &str); 3] = [
        (0, Icon::Wifi, "连接"),
        (1, Icon::NetworkDiag, "网络诊断"),
        (2, Icon::Settings, "设置"),
    ];

    let mut bar = view()
        .w_full()
        .h(px(64.0))
        .flex_row()
        .items_center()
        .justify_around()
        .bg(move || state.tokens().surface_container.to_adaptive());

    for (idx, icon, label) in items {
        let on_sel = on_select.clone();
        let tab_btn = view()
            .flex_1()
            .h_full()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.0))
            .cursor_pointer()
            .test_id(&format!("tab-{idx}"))
            .label(label)
            .on_press(move || on_sel(idx))
            .child(
                view()
                    .w(px(56.0))
                    .h(px(32.0))
                    .rounded(px(99.0))
                    .items_center()
                    .justify_center()
                    .bg(move || {
                        let t = state.tokens();
                        if state.active_tab.get() == idx {
                            t.secondary_container.to_adaptive()
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    })
                    .child(vector_icon(icon, 21.0, move || {
                        let t = state.tokens();
                        if state.active_tab.get() == idx {
                            t.on_secondary_container
                        } else {
                            t.body_text
                        }
                    })),
            )
            .child(
                text(label)
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || {
                        let t = state.tokens();
                        if state.active_tab.get() == idx {
                            t.secondary.to_adaptive()
                        } else {
                            t.body_text.to_adaptive()
                        }
                    }),
            );
        bar = bar.child(tab_btn);
    }

    bar
}

/// MD3E expressive button supporting optional leading vector `Icon`, connected
/// corner groups, and explicit corner-radius override (e.g. `16px` squircle).
#[allow(clippy::too_many_arguments)]
pub fn action_button(
    state: AppState,
    label: impl IntoReactive<SharedString>,
    kind: ButtonKind,
    height: f32,
    pos: GroupPos,
    disabled: impl Fn() -> bool + 'static + Clone,
    test_id: &str,
    on_press: impl Fn() + 'static,
) -> View {
    action_button_full(
        state, None, label, kind, height, pos, None, disabled, test_id, on_press,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn action_button_icon(
    state: AppState,
    icon: Icon,
    label: impl IntoReactive<SharedString>,
    kind: ButtonKind,
    height: f32,
    pos: GroupPos,
    disabled: impl Fn() -> bool + 'static + Clone,
    test_id: &str,
    on_press: impl Fn() + 'static,
) -> View {
    action_button_full(
        state,
        Some(icon),
        label,
        kind,
        height,
        pos,
        None,
        disabled,
        test_id,
        on_press,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn action_button_full(
    state: AppState,
    icon: Option<Icon>,
    label: impl IntoReactive<SharedString>,
    kind: ButtonKind,
    height: f32,
    pos: GroupPos,
    radius_override: Option<f32>,
    disabled: impl Fn() -> bool + 'static + Clone,
    test_id: &str,
    on_press: impl Fn() + 'static,
) -> View {
    let hovered = signal(false);
    let (left_r, right_r) = match radius_override {
        Some(r) => (r, r),
        None => pos.radii(height),
    };
    let disabled_bg = disabled.clone();
    let disabled_fg = disabled.clone();
    let disabled_icon = disabled.clone();
    let disabled_click = disabled.clone();
    let disabled_hover = disabled.clone();
    let is_ghost = matches!(kind, ButtonKind::Ghost | ButtonKind::DangerGhost);

    let bg_fn = move || {
        let t = state.tokens();
        if is_ghost && !hovered.get() {
            return AdaptiveColor::TRANSPARENT;
        }
        if disabled_bg() {
            return t.surface_container_high.to_adaptive();
        }
        button_colors(&t, kind, hovered.get()).0.to_adaptive()
    };

    let fg_rgb = move || {
        let t = state.tokens();
        if disabled_fg() {
            return t.outline;
        }
        button_colors(&t, kind, hovered.get()).1
    };

    let fg_icon_rgb = move || {
        let t = state.tokens();
        if disabled_icon() {
            return t.outline;
        }
        button_colors(&t, kind, hovered.get()).1
    };

    let border_fn = move || {
        let t = state.tokens();
        match button_colors(&t, kind, hovered.get()).2 {
            Some(c) => c.to_adaptive(),
            None => AdaptiveColor::TRANSPARENT,
        }
    };

    let has_border = matches!(kind, ButtonKind::OnTonal);
    let font_size = if height >= 52.0 { 16.0 } else { 14.0 };
    let icon_size = if height >= 52.0 { 20.0 } else { 17.0 };
    let pad_x = if is_ghost { 10.0 } else { 14.0 };

    let mut btn = view()
        .h(px(height))
        .px(px(pad_x))
        .rounded_tl(px(left_r))
        .rounded_bl(px(left_r))
        .rounded_tr(px(right_r))
        .rounded_br(px(right_r))
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .bg(bg_fn)
        .cursor_pointer()
        .test_id(test_id)
        .on_mouse_enter(move |_: &MouseEvent| {
            if !disabled_hover() {
                hovered.set(true);
            }
        })
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .on_press(move || {
            if !disabled_click() {
                on_press();
            }
        });

    if let Some(ic) = icon {
        btn = btn.child(vector_icon(ic, icon_size, fg_icon_rgb));
    }

    btn = btn.child(
        text(label)
            .text_size(px(font_size))
            .font_weight(FontWeight::SEMIBOLD)
            .number_of_lines(1)
            .text_color(move || fg_rgb().to_adaptive()),
    );

    if has_border {
        btn = btn.border(px(1.0)).border_color(border_fn);
    }
    btn
}

/// Exact MD3 Filled Text Field from `drcom-m3-expressive.pen` (`S1`/`S3`/`S8`):
/// `56px` tall, `r: [4,4,0,0]`, `$surface-container-highest`, inner `12px` bold
/// label above transparent input, and optional single-line inline trailing toggle.
#[allow(clippy::too_many_arguments)]
pub fn input_field(
    state: AppState,
    label: impl Into<String>,
    placeholder: &str,
    value: impl Fn() -> String + 'static,
    masked: impl Fn() -> bool + 'static,
    el_ref: Option<&ElementRef>,
    test_id: &str,
    on_change: impl Fn(&str) + 'static,
    on_submit: impl Fn(&str) + 'static,
) -> impl IntoElement {
    input_field_with_action(
        state,
        label,
        placeholder,
        value,
        masked,
        el_ref,
        test_id,
        on_change,
        on_submit,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn input_field_with_action(
    state: AppState,
    label: impl Into<String>,
    placeholder: &str,
    value: impl Fn() -> String + 'static,
    masked: impl Fn() -> bool + 'static,
    el_ref: Option<&ElementRef>,
    test_id: &str,
    on_change: impl Fn(&str) + 'static,
    on_submit: impl Fn(&str) + 'static,
    trailing: Option<View>,
) -> impl IntoElement {
    let label_str: String = label.into();
    let focused = signal(false);

    let mut inp = nsh_base::input()
        .w_full()
        .h(px(24.0))
        .p(px(0.0))
        .border(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .text_size(px(15.0))
        .text_color(move || state.tokens().heading_text.to_adaptive())
        .placeholder(placeholder)
        .placeholder_color(move || state.tokens().body_text.with_alpha(150))
        .value(value)
        .masked(masked)
        .test_id(test_id)
        .on_focus(move || focused.set(true))
        .on_blur(move || focused.set(false))
        .on_change(on_change)
        .on_submit(on_submit);

    if let Some(r) = el_ref {
        inp = inp.element_ref(r);
    }

    let mut col = view().flex_1().min_w(px(0.0)).gap(px(1.0));
    if !label_str.is_empty() {
        col = col.child(
            text(label_str)
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .number_of_lines(1)
                .text_color(move || {
                    let t = state.tokens();
                    if focused.get() {
                        t.on_primary_container.to_adaptive()
                    } else {
                        t.body_text.to_adaptive()
                    }
                }),
        );
    }
    col = col.child(inp);

    let mut box_row = view()
        .w_full()
        .h(px(56.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .pl(px(16.0))
        .pr(px(12.0))
        .bg(move || state.tokens().surface_container_highest.to_adaptive())
        .rounded_tl(px(radii::SEGMENT_INNER))
        .rounded_tr(px(radii::SEGMENT_INNER))
        .rounded_bl(px(0.0))
        .rounded_br(px(0.0))
        .border_b(move || if focused.get() { px(2.0) } else { px(1.0) })
        .border_b_color(move || {
            let t = state.tokens();
            if focused.get() {
                t.accent.to_adaptive()
            } else {
                t.outline.to_adaptive()
            }
        })
        .child(col);

    if let Some(action) = trailing {
        box_row = box_row.child(action);
    }
    box_row
}

/// Inline single-line `"显示"` / `"隐藏"` chip rendered inside `input_field_with_action`.
pub fn password_toggle_chip(state: AppState) -> View {
    view()
        .min_w(px(52.0))
        .h(px(36.0))
        .px(px(10.0))
        .rounded(px(99.0))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .test_id("btn-toggle-pw")
        .on_press(move || state.show_password.update(|v| *v = !*v))
        .child(
            text(move || {
                if state.show_password.get() {
                    "隐藏"
                } else {
                    "显示"
                }
            })
            .text_size(px(14.0))
            .font_weight(FontWeight::BOLD)
            .number_of_lines(1)
            .text_color(move || state.tokens().on_primary_container.to_adaptive()),
        )
}

/// MD3E segmented vertical sub-panel (`20px` outer cap, `4px` inner corner, `2px` stack gap).
pub fn sub_panel(
    state: AppState,
    pos: SegmentPos,
    padding_v: f32,
    padding_h: f32,
    child: impl IntoElement,
) -> impl IntoElement {
    apply_segment_corners(
        view()
            .w_full()
            .bg(move || state.tokens().surface_subtle.to_adaptive())
            .px(px(padding_h))
            .py(px(padding_v)),
        pos,
    )
    .child(child)
}

/// Key-value row inside a segmented `SubPanel`, with optional leading vector icon.
pub fn info_row(
    state: AppState,
    pos: SegmentPos,
    label: &'static str,
    value: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    info_row_icon(state, pos, None, label, value, 34.0)
}

pub fn info_row_icon(
    state: AppState,
    pos: SegmentPos,
    icon: Option<Icon>,
    label: &'static str,
    value: impl IntoReactive<SharedString>,
    height: f32,
) -> impl IntoElement {
    let mut left = view().flex_row().items_center().gap(px(10.0));
    if let Some(ic) = icon {
        left = left.child(vector_icon(ic, 18.0, move || state.tokens().body_text));
    }
    left = left.child(
        text(label)
            .text_size(px(14.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || state.tokens().body_text.to_adaptive()),
    );

    apply_segment_corners(
        view()
            .w_full()
            .min_h(px(height))
            .bg(move || state.tokens().surface_subtle.to_adaptive())
            .px(px(14.0))
            .py(px(6.0))
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(left)
            .child(
                text(value)
                    .flex_1()
                    .text_right()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(move || state.tokens().heading_text.to_adaptive())
                    .number_of_lines(1),
            ),
        pos,
    )
}

/// Exact MD3E `SwitchRow` (`52×32` pill track, crisp check icon inside active thumb).
#[allow(clippy::too_many_arguments)]
pub fn switch_row(
    state: AppState,
    pos: SegmentPos,
    title: &'static str,
    subtitle: Option<&'static str>,
    checked: impl Fn() -> bool + 'static + Clone,
    disabled: impl Fn() -> bool + 'static + Clone,
    test_id: &str,
    on_toggle: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let checked_track = checked.clone();
    let checked_thumb = checked.clone();
    let checked_border = checked.clone();
    let checked_click = checked.clone();
    let checked_icon = checked.clone();
    let disabled_click = disabled.clone();
    let disabled_op = disabled.clone();

    let mut label_col = view().flex_1().gap(px(1.0)).child(
        text(title)
            .text_size(px(14.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || state.tokens().body_text.to_adaptive()),
    );
    if let Some(sub) = subtitle {
        label_col = label_col.child(
            text(sub)
                .text_size(px(11.5))
                .text_color(move || state.tokens().body_text.with_alpha(200)),
        );
    }

    let checked_w = checked.clone();
    let checked_h = checked.clone();
    let checked_bg = checked.clone();
    let track = view()
        .w(px(52.0))
        .h(px(32.0))
        .rounded(px(99.0))
        .px(px(4.0))
        .flex_row()
        .items_center()
        .bg(move || {
            let t = state.tokens();
            if checked_track() {
                t.accent.to_adaptive()
            } else {
                t.surface_container_highest.to_adaptive()
            }
        })
        .border(px(1.5))
        .border_color(move || {
            let t = state.tokens();
            if checked_border() {
                t.accent.to_adaptive()
            } else {
                t.outline.to_adaptive()
            }
        })
        .child(
            view()
                .ml(move || if checked_thumb() { px(17.0) } else { px(0.0) })
                .w(move || if checked_w() { px(24.0) } else { px(16.0) })
                .h(move || if checked_h() { px(24.0) } else { px(16.0) })
                .rounded(px(99.0))
                .items_center()
                .justify_center()
                .bg(move || {
                    let t = state.tokens();
                    if checked_bg() {
                        t.primary_button_text.to_adaptive()
                    } else {
                        t.outline.to_adaptive()
                    }
                })
                .child(when(checked_icon, move || {
                    vector_icon(Icon::Check, 13.0, move || state.tokens().accent)
                })),
        );

    let min_h = if subtitle.is_some() { 46.0 } else { 40.0 };
    apply_segment_corners(
        view()
            .w_full()
            .min_h(px(min_h))
            .bg(move || state.tokens().surface_subtle.to_adaptive())
            .px(px(14.0))
            .py(px(if subtitle.is_some() { 6.0 } else { 4.0 }))
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .opacity(move || if disabled_op() { 0.55_f32 } else { 1.0_f32 })
            .cursor_pointer()
            .test_id(test_id)
            .on_press(move || {
                if !disabled_click() {
                    on_toggle(!checked_click());
                }
            })
            .child(label_col)
            .child(track),
        pos,
    )
}

/// Low-CPU MD3E capsule `ProgressStrip` respecting `reduced_motion`.
pub fn progress_strip(
    state: AppState,
    fraction: impl Fn() -> Option<f32> + 'static + Clone,
) -> impl IntoElement {
    let f_bar = fraction.clone();
    view()
        .w_full()
        .h(px(8.0))
        .rounded(px(4.0))
        .bg(move || state.tokens().secondary_container.to_adaptive())
        .overflow_hidden()
        .flex_row()
        .items_center()
        .child(
            view()
                .h(px(8.0))
                .rounded(px(4.0))
                .w(move || {
                    if let Some(p) = f_bar() {
                        percentage(p.clamp(0.06, 1.0) * 100.0)
                    } else if state.reduced_motion() {
                        percentage(45.0)
                    } else {
                        let step = state.progress_tick.get() % 4;
                        percentage(match step {
                            0 => 28.0,
                            1 => 52.0,
                            2 => 76.0,
                            _ => 42.0,
                        })
                    }
                })
                .bg(move || state.tokens().accent.to_adaptive()),
        )
        .child(view().flex_1())
        .child(
            view()
                .w(px(4.0))
                .h(px(4.0))
                .mr(px(2.0))
                .rounded(px(2.0))
                .bg(move || state.tokens().accent.to_adaptive()),
        )
}

/// Warning banner displayed whenever registered MAC mismatches the active adapter.
pub fn mac_mismatch_banner(
    state: AppState,
    message: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    view()
        .w_full()
        .bg(move || state.tokens().warning_container.to_adaptive())
        .rounded(px(radii::BANNER))
        .px(px(12.0))
        .py(px(10.0))
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(vector_icon(Icon::Warning, 18.0, move || {
            state.tokens().on_warning_container
        }))
        .child(
            text(message)
                .flex_1()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || state.tokens().on_warning_container.to_adaptive()),
        )
}

/// Semantic balance pill using `on_*_container` pairs (WCAG ≥ 4.5:1 guaranteed).
pub fn balance_pill(state: AppState) -> impl IntoElement {
    let colors = move || {
        let t = state.tokens();
        match state.snapshot.get().balance.status {
            1 => (t.tertiary_container, t.on_tertiary_container),
            2 | 3 => (t.warning_container, t.on_warning_container),
            4 => (t.error_container, t.on_error_container),
            _ => (t.surface_container_high, t.body_text),
        }
    };
    view()
        .h(px(24.0))
        .px(px(10.0))
        .rounded(px(12.0))
        .items_center()
        .justify_center()
        .bg(move || colors().0.to_adaptive())
        .child(
            text(move || {
                let b = state.snapshot.get().balance;
                if b.available && !b.display.is_empty() {
                    b.display
                } else {
                    "尚未同步余额".into()
                }
            })
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(move || colors().1.to_adaptive()),
        )
}

/// Collapsible failure card matching Pencil S3 (`44×44` error scallop + error-container card).
pub fn failure_banner(state: AppState) -> impl IntoElement {
    view()
        .w_full()
        .gap(px(8.0))
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(scallop_emblem(
                    Icon::Warning,
                    44.0,
                    move || state.tokens().error_container,
                    move || state.tokens().on_error_container,
                ))
                .child(
                    text("连接失败")
                        .flex_1()
                        .text_size(px(24.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(move || state.tokens().heading_text.to_adaptive()),
                )
                .child(
                    view()
                        .h(px(36.0))
                        .px(px(12.0))
                        .rounded(px(99.0))
                        .bg(move || state.tokens().surface_subtle.to_adaptive())
                        .flex_row()
                        .items_center()
                        .gap(px(4.0))
                        .cursor_pointer()
                        .on_press(move || state.failure_expanded.update(|v| *v = !*v))
                        .child(
                            text(move || {
                                if state.failure_expanded.get() {
                                    "收起"
                                } else {
                                    "详情"
                                }
                            })
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(move || state.tokens().body_text.to_adaptive()),
                        ),
                ),
        )
        .child(
            view()
                .w_full()
                .bg(move || state.tokens().error_container.to_adaptive())
                .rounded(px(radii::ENTRY))
                .px(px(16.0))
                .py(px(12.0))
                .gap(px(6.0))
                .child(
                    text(move || state.snapshot.get().failure.message)
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(move || state.tokens().on_error_container.to_adaptive()),
                )
                .child(when(
                    move || state.failure_expanded.get(),
                    move || {
                        view()
                            .gap(px(2.0))
                            .child(
                                text(move || state.snapshot.get().failure.code)
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(move || {
                                        state.tokens().on_error_container.to_adaptive()
                                    }),
                            )
                            .child(
                                text(move || {
                                    let f = state.snapshot.get().failure;
                                    format!("{}  ·  {}  ·  {}", f.stage, f.duration, f.retry)
                                })
                                .text_size(px(12.0))
                                .text_color(move || {
                                    state.tokens().on_error_container.to_adaptive()
                                }),
                            )
                            .child(
                                text(move || state.snapshot.get().failure.time)
                                    .text_size(px(12.0))
                                    .text_color(move || {
                                        state.tokens().on_error_container.to_adaptive()
                                    }),
                            )
                    },
                ))
                .child(when(
                    move || state.snapshot.get().failure.arrears,
                    move || {
                        action_button(
                            state,
                            "去缴费",
                            ButtonKind::Primary,
                            32.0,
                            GroupPos::Single,
                            || false,
                            "btn-failure-pay",
                            move || state.open_pay_url(),
                        )
                    },
                )),
        )
}
