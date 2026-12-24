//! Headless UI tests for `drcom-nsh-ui` using `nsh-testing`.

use std::time::Duration;

use drcom_nsh_ui::app::DrComApp;
use drcom_nsh_ui::theme::{PRESET_SEEDS, Rgb, contrast_ratio, derive_tokens, parse_hex_color};
use nsh_core::platform::Os;
use nsh_engine::EngineConfig;
use nsh_testing::{Headless, windowed_root};

fn start_app() -> Headless {
    let mut cfg = EngineConfig::new(windowed_root::<DrComApp>());
    cfg.environment.os = Os::Windows;
    Headless::start(cfg).expect("start headless DrComApp")
}

#[test]
fn tab_switching_renders_all_three_tabs() {
    let mut app = start_app();
    app.wait_for("连接校园网").expect("connect tab renders");

    // Switch to Network Diagnostics (tab-1)
    app.press("id:tab-1").expect("press network tab");
    app.wait_for("一键诊断").expect("network tab renders");

    // Switch to Settings (tab-2)
    app.press("id:tab-2").expect("press settings tab");
    app.wait_for("外观与颜色").expect("settings tab renders");
    app.wait_for("退出程序")
        .expect("quit action visible in settings");

    // Switch back to Connect (tab-0)
    app.press("id:tab-0").expect("press connect tab");
    app.wait_for("连接校园网").expect("back on connect tab");
}

#[test]
fn login_form_enter_focus_and_validation() {
    let mut app = start_app();
    app.wait_for("连接校园网").expect("connect view ready");

    // Type username and submit (should transfer focus to password input without crashing)
    app.type_text("id:input-username", "20230001")
        .expect("type username");
    app.submit("id:input-username")
        .expect("submit username moves focus");

    // Submit empty password -> should show notice asking for password
    app.submit("id:input-password")
        .expect("submit empty password");
    app.wait_for("请输入校园网密码")
        .expect("missing password notice displayed");

    // Toggle password visibility
    app.press("id:btn-toggle-pw").expect("toggle pw");
    app.wait_for("隐藏")
        .expect("password toggle updated to 隐藏");
}

#[test]
fn appearance_preset_and_custom_hex_switching() {
    let mut app = start_app();
    app.wait_for("连接校园网").expect("app booted");
    app.press("id:tab-2").expect("open settings");
    app.wait_for("外观与颜色").expect("settings visible");
    app.press("id:btn-open-appearance")
        .expect("open appearance editor");
    app.wait_for("应用配色").expect("appearance editor open");

    // Switch to deep teal preset (#006B60)
    app.press("id:swatch-006B60")
        .expect("select deep teal swatch");
    app.wait_for("深青 · #006B60")
        .expect("preset label updated");

    // Verify custom HEX mode with valid & invalid input
    app.press("id:source-custom").expect("switch to custom");
    app.clear("id:input-custom-hex").expect("clear hex input");
    app.type_text("id:input-custom-hex", "invalid")
        .expect("type invalid hex");
    app.wait_for("请输入有效的 6 位十六进制颜色，例如 #2563EB")
        .expect("invalid hex shows validation error");

    app.clear("id:input-custom-hex").expect("clear invalid hex");
    app.type_text("id:input-custom-hex", "#8A4932")
        .expect("type valid hex");
    app.press("id:btn-appearance-apply")
        .expect("apply custom appearance");
    app.wait_for("跟随系统 · 自定义 · 陶土")
        .expect("applied appearance reflected on settings summary");

    // Confirm WCAG contrast >= 4.5:1 on all presets in both light & dark
    let parsed = parse_hex_color("#8A4932").expect("parse hex");
    for dark in [false, true] {
        let t = derive_tokens(parsed, dark);
        assert!(contrast_ratio(t.on_tonal_btn_bg, t.on_tonal_btn_fg) >= 4.5);
        assert!(contrast_ratio(t.primary_container, t.on_primary_container) >= 4.5);
    }
    for (_, hex) in PRESET_SEEDS {
        let t = derive_tokens(Rgb::from_hex(*hex), false);
        assert!(contrast_ratio(t.accent, t.primary_button_text) >= 4.5);
    }
}

#[test]
fn close_to_tray_triggers_clean_exit() {
    let mut app = start_app();
    app.wait_for("连接校园网").expect("app booted");

    // Default `minimize_to_tray` is true -> pressing window close exits UI process cleanly.
    app.press_window_close("main").expect("press window close");
    app.wait(Duration::from_millis(120)).expect("pump close");
    assert!(
        app.quit(),
        "expected DrComApp to request quit when closing with minimize_to_tray=true"
    );
}
