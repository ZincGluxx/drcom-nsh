#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use drcom_nsh_host::cli;

fn main() {
    let config = match cli::parse_from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("{err}\n\n{}", cli::help_text());
            std::process::exit(2);
        }
    };
    if config.show_help {
        print!("{}", cli::help_text());
        return;
    }
    if let Err(err) = drcom_nsh_host::run_host(config) {
        eprintln!("drcom-nsh 启动失败: {err}");
        std::process::exit(1);
    }
}
