//! Opens the app with Windows, next to the clock. Windows has a switch for each app in its startup settings, and
//! only the person changes that one back on, either there or in the app's window. The copy from the Microsoft Store uses
//! the task in `package.rs` instead, and Windows only lets the person turn that one on again in its settings.

#[cfg(windows)]
mod windows {
    use crate::{package, BACKGROUND_FLAG};
    use std::{env::current_exe, io::Result, thread};
    use tauri::AppHandle;
    use winreg::{
        enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
        RegKey,
    };

    /// The installer removes the app's entry here when it replaces an older version.
    const ENTRIES: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    /// Where Windows keeps its own switch. The installer leaves it alone.
    const SWITCHES: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

    /// The installer uses this name too.
    fn name(app: &AppHandle) -> &str {
        &app.package_info().name
    }

    /// Windows writes an odd first byte when the person turns the app off.
    fn turned_off(app: &AppHandle) -> bool {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(SWITCHES)
            .and_then(|switches| switches.get_raw_value(name(app)))
            .is_ok_and(|switch| switch.bytes.first().is_some_and(|state| state % 2 == 1))
    }

    fn add_entry(app: &AppHandle) -> Result<()> {
        let command = format!("\"{}\" {BACKGROUND_FLAG}", current_exe()?.display());
        let (entries, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey_with_flags(ENTRIES, KEY_SET_VALUE)?;
        entries.set_value(name(app), &command)
    }

    pub fn is_on(app: &AppHandle) -> bool {
        if package::is_packaged() {
            return package::startup_task_is_on();
        }
        let entry = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(ENTRIES)
            .and_then(|entries| entries.get_value::<String, _>(name(app)));
        entry.is_ok() && !turned_off(app)
    }

    pub fn keep_on(app: &AppHandle) {
        if package::is_packaged() {
            // The answer can take a moment, and nothing depends on it.
            thread::spawn(package::enable_startup_task);
            return;
        }
        if turned_off(app) {
            return;
        }
        if let Err(error) = add_entry(app) {
            eprintln!("the app will not open with Windows: {error}");
        }
    }

    pub fn turn_on(app: &AppHandle) {
        if package::is_packaged() {
            package::enable_startup_task();
            return;
        }
        if let Ok(switches) = RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(SWITCHES, KEY_SET_VALUE) {
            // Without a value, Windows takes the app as on.
            let _ = switches.delete_value(name(app));
        }
        keep_on(app);
    }
}

#[cfg(windows)]
pub use windows::{is_on, keep_on, turn_on};

#[cfg(not(windows))]
mod other {
    use tauri::AppHandle;

    pub fn is_on(_: &AppHandle) -> bool {
        true
    }

    pub fn keep_on(_: &AppHandle) {}

    pub fn turn_on(_: &AppHandle) {}
}

#[cfg(not(windows))]
pub use other::{is_on, keep_on, turn_on};
