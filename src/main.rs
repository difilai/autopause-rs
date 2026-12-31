#![windows_subsystem = "windows"]

mod audio;
mod autostart;
mod browser;
mod catalog;
mod config;
mod i18n;
mod players;
mod smtc;
mod state;
mod sysutil;
mod ui;
mod update;
mod worker;

use std::io::Write;
use std::sync::Arc;

use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, LPARAM, WPARAM};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};

const WM_APP_SHOW: u32 = 0x8000 + 2;

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let dir = config::config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("crash.log"))
        {
            let _ = writeln!(file, "panic: {info}");
        }
    }));
}

fn main() {
    install_panic_hook();

    let args: Vec<String> = std::env::args().collect();

    // Скачанный обновлённый exe запускается с этим аргументом: дождаться выхода
    // старого процесса, заменить старый exe и открыть уже новую версию.
    if let Some(pos) = args.iter().position(|a| a == "--apply-update") {
        let old_pid = args
            .get(pos + 1)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        let Some(target) = args.get(pos + 2) else {
            std::process::exit(1);
        };
        let rest = if args.len() > pos + 3 {
            &args[pos + 3..]
        } else {
            &[]
        };
        std::process::exit(update::apply_update(old_pid, target, rest));
    }

    let hidden = args.iter().any(|a| a == "--hidden");
    let window_flag = args.iter().any(|a| a == "--window");

    // один экземпляр: второй запуск просто показывает окно первого
    unsafe {
        let _mutex = CreateMutexW(None, false, w!("YTMDAutoPauseSingleInstance"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(hwnd) = FindWindowW(w!("AutoPauseTrayWnd"), None) {
                if !hwnd.0.is_null() {
                    let _ = PostMessageW(hwnd, WM_APP_SHOW, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }
    }

    let mut cfg = config::load();
    cfg.validate();
    browser::set_direct_resume(cfg.browser_direct_resume);
    if cfg.autostart {
        // обновляем путь в автозапуске (например, после обновления программы)
        let _ = autostart::set(true);
    }

    let show_window = window_flag || !hidden;
    let shared = Arc::new(state::Shared::new(cfg));
    let code = ui::run(shared, show_window);
    std::process::exit(code);
}
