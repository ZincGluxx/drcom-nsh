//! Command-line flag and environment parsing for `drcom-nsh`.

use std::ffi::OsString;

use drcom_nsh_proto::ENV_ISOLATED;

/// Legacy isolated env var accepted for compatibility with `drcom-rs` scripts.
pub const ENV_LEGACY_ISOLATED: &str = "DRCOM_GUI_ISOLATED";

/// Parsed runtime options for the resident host.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostConfig {
    /// Start resident in the tray without immediately spawning the UI window.
    pub start_in_tray: bool,
    /// Headless mode: never spawn `drcom-nsh-ui` (for automated testing).
    pub no_ui: bool,
    /// Side-effect-free isolated mode (`ServiceOptions::for_test()`).
    pub isolated: bool,
    /// Print usage text and exit 0.
    pub show_help: bool,
}

/// Parses CLI arguments and environment variables.
pub fn parse_from_env() -> Result<HostConfig, String> {
    parse_args(
        std::env::args_os().skip(1),
        env_truthy(ENV_ISOLATED) || env_truthy(ENV_LEGACY_ISOLATED),
    )
}

/// Pure argument parser for unit tests.
pub fn parse_args(
    args: impl IntoIterator<Item = OsString>,
    env_isolated: bool,
) -> Result<HostConfig, String> {
    let mut cfg = HostConfig {
        isolated: env_isolated,
        ..HostConfig::default()
    };
    for arg in args {
        let text = arg.to_string_lossy();
        match text.as_ref() {
            "--tray" | "--silent" | "--background" => cfg.start_in_tray = true,
            "--no-ui" => {
                cfg.no_ui = true;
                cfg.start_in_tray = true;
            }
            "--isolated" => cfg.isolated = true,
            "--help" | "-h" => cfg.show_help = true,
            other => return Err(format!("未知参数: {other}")),
        }
    }
    Ok(cfg)
}

pub fn env_truthy(name: &str) -> bool {
    std::env::var(name)
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

pub fn help_text() -> &'static str {
    "\
DrCom 校园网助手（NSH 常驻宿主进程）

用法: drcom-nsh [选项]

选项:
  --tray, --silent, --background  常驻系统托盘，启动时不打开主窗口
  --no-ui                         无界面模式（测试用，不拉起 drcom-nsh-ui）
  --isolated                      隔离模式（仅内存状态，不访问凭证或网络）
  -h, --help                      显示本帮助信息

环境变量:
  DRCOM_NSH_ISOLATED=1            启用隔离模式
  DRCOM_GUI_ISOLATED=1            启用隔离模式（兼容 drcom-rs 测试脚本）
  DRCOM_NSH_UI_BIN=<path>         覆盖前端可执行文件路径（drcom-nsh-ui）
  DRCOM_THEME=<mode>              透传给前端的主题偏好
"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<OsString> {
        list.iter().map(OsString::from).collect()
    }

    #[test]
    fn parses_tray_aliases_and_isolated() {
        for flag in ["--tray", "--silent", "--background"] {
            let cfg = parse_args(args(&[flag]), false).unwrap();
            assert!(cfg.start_in_tray);
            assert!(!cfg.no_ui);
            assert!(!cfg.isolated);
        }
        let cfg = parse_args(args(&["--isolated", "--no-ui"]), false).unwrap();
        assert!(cfg.isolated);
        assert!(cfg.no_ui);
        assert!(cfg.start_in_tray);
    }

    #[test]
    fn env_isolated_enables_isolation_even_without_flag() {
        let cfg = parse_args(args(&[]), true).unwrap();
        assert!(cfg.isolated);
        assert!(!cfg.start_in_tray);
    }

    #[test]
    fn rejects_unknown_flags() {
        assert!(parse_args(args(&["--wat"]), false).is_err());
    }
}
