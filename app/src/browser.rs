//! Opens bongodex.com in the person's browser without ever holding up the window.

use tauri::AppHandle;

/// Reports whether the system accepted the page, so that the window can offer another way.
#[cfg(windows)]
pub fn open(_: &AppHandle, url: &str) -> bool {
    use std::{mem::size_of, ptr::null, thread};
    use windows_sys::Win32::{
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
        UI::{
            Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // Some browsers only open from a thread prepared for COM, so this one exists just for that.
    let opening = thread::spawn(move || {
        // SAFETY: `url` ends in zero and outlives the call, and the structure's size is set as the API requires.
        unsafe {
            let prepared = CoInitializeEx(null(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32) >= 0;
            let mut request: SHELLEXECUTEINFOW = std::mem::zeroed();
            request.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
            request.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
            request.lpFile = url.as_ptr();
            request.nShow = SW_SHOWNORMAL;
            let opened = ShellExecuteExW(&mut request) != 0;
            if prepared {
                CoUninitialize();
            }
            opened
        }
    });
    opening.join().unwrap_or(false)
}

#[cfg(not(windows))]
pub fn open(app: &AppHandle, url: &str) -> bool {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(url, None::<&str>).is_ok()
}
