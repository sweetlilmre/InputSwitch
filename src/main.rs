//! InputSwitch: switches monitor inputs over DDC/CI with per-setup hotkeys.
//! Written in Rust with no dependencies beyond the Windows API.

#![windows_subsystem = "windows"]

// What the app does: config, hotkeys, monitors, and the tray icon that ties them together.
mod config;
mod hotkey;
mod i18n;
mod json;
mod matcher;
mod monitors;
mod registry;
mod reserved;
mod sys;
mod tray;

// Windows: a small UI toolkit, and the app's two windows.
mod hotkey_editor;
mod main_window;
mod settings_window;
mod ui;

// Support: the command-line diagnostics, and the Windows API declarations.
mod diagnose;
mod ffi;

use ffi::*;

fn main() {
    ui::set_app_name(sys::APP_NAME);
    write_panics_to_crash_file();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a.eq_ignore_ascii_case("--diagnose")) {
        diagnose::run(args.get(1).map(String::as_str));
        return;
    }

    let icc = INITCOMMONCONTROLSEX { dwSize: core::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES };
    unsafe { InitCommonControlsEx(&icc) };
    ui::theme::reload();
    // Now, so the "already running" message is in the user's language.
    i18n::set_language(&config::load().0.language);

    if !claim_single_instance() {
        ui::dialog::alert(0, ui::dialog::Icon::Info, i18n::t("startup.already_running"), i18n::t("startup.already_running_detail"));
        return;
    }
    let open_main_window = args.iter().any(|a| a.eq_ignore_ascii_case("--settings"));
    std::process::exit(tray::run(open_main_window));
}

/// A windowed app has nowhere to print a panic, so a crash would be silent: write it to
/// crash.txt in the settings folder instead.
fn write_panics_to_crash_file() {
    std::panic::set_hook(Box::new(|info| {
        let text = format!("{}\n\n{info}\n\n{}", sys::display_version(), std::backtrace::Backtrace::force_capture());
        let _ = std::fs::create_dir_all(config::dir());
        let _ = std::fs::write(config::dir().join("crash.txt"), text);
    }));
}

/// Claims this config folder for this copy of the app; false if another copy already has it.
/// One copy per folder, so a test copy with its own folder can run beside the real one. The
/// mutex name is the one older versions used, so they can't run side by side either.
fn claim_single_instance() -> bool {
    let name = wide(&format!(r"Local\InputSwitch-6d3f0b8e{}", config::instance_key()));
    // Never closed: holding it for the app's lifetime is what keeps a second copy out.
    unsafe {
        CreateMutexW(core::ptr::null(), 1, name.as_ptr());
        GetLastError() != ERROR_ALREADY_EXISTS
    }
}
