#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use drcom_nsh_ui::app::DrComApp;
use nsh_core::prelude::Appearance;

fn main() -> std::process::ExitCode {
    let appearance = match std::env::var("DRCOM_THEME").as_deref() {
        Ok("light") => Appearance::Light,
        Ok("dark") => Appearance::Dark,
        _ => Appearance::System,
    };

    #[cfg(target_os = "windows")]
    {
        use nsh_platform_windows::{AppOptions, AppSource, Root, run_app};
        run_app(
            AppSource::Rust(Root::of::<DrComApp>()),
            AppOptions {
                app_id: "org.drcom.nsh.ui".to_owned(),
                title: "DrCom 校园网助手".to_owned(),
                size: (400, 500),
                single_instance: false,
                appearance,
                ..Default::default()
            },
        )
    }

    #[cfg(target_os = "macos")]
    {
        use nsh_platform_macos::{AppOptions, AppSource, Root, run_app};
        run_app(
            AppSource::Rust(Root::of::<DrComApp>()),
            AppOptions {
                app_id: "org.drcom.nsh.ui".to_owned(),
                title: "DrCom 校园网助手".to_owned(),
                size: (400, 500),
                single_instance: false,
                appearance,
                ..Default::default()
            },
        )
    }

    #[cfg(target_os = "linux")]
    {
        use nsh_platform_linux::{AppOptions, AppSource, Root, run_app};
        run_app(
            AppSource::Rust(Root::of::<DrComApp>()),
            AppOptions {
                app_id: "org.drcom.nsh.ui".to_owned(),
                title: "DrCom 校园网助手".to_owned(),
                size: (400, 500),
                single_instance: false,
                appearance,
                ..Default::default()
            },
        )
    }
}
