//! Everything the window can ask for.

use crate::{text, tray, App};
use bongodex_core::{
    api::{ApiError, EquippedItem, LinkPoll, Registration},
    engine::Status,
};
use serde::Serialize;
use std::{
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;

type Result<T> = std::result::Result<T, &'static str>;

fn code(error: ApiError) -> &'static str {
    match error {
        ApiError::NotLinked => "notLinked",
        ApiError::Busy => "busy",
        ApiError::Unavailable => "unavailable",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowStatus {
    #[serde(flatten)]
    status: Status,
    autostart: bool,
    language: &'static str,
    version: &'static str,
}

#[tauri::command]
pub fn status(app: AppHandle, state: State<App>) -> WindowStatus {
    WindowStatus {
        status: state.engine.status(),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        language: text::language(),
        version: bongodex_core::api::APP_VERSION,
    }
}

/// The first request the app ever makes. It happens after the person chooses to start.
#[tauri::command(async)]
pub fn begin(state: State<App>) -> Result<Registration> {
    state.engine.register().map_err(code)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkCode {
    user_code: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "result")]
enum LinkResult {
    Linked { name: Option<String>, equipped: Vec<EquippedItem> },
    Expired,
}

#[tauri::command(async)]
pub fn start_link(app: AppHandle, state: State<App>) -> Result<LinkCode> {
    let attempt = state.link_attempt.fetch_add(1, Ordering::SeqCst) + 1;
    let link = state.engine.start_link().map_err(code)?;
    let user_code = link.user_code.clone();
    *state.link_page.lock().unwrap() = format!("/desktop/link?code={user_code}");
    open_link_page(app.clone(), state)?;
    thread::spawn(move || {
        let state = app.state::<App>();
        let deadline = Instant::now() + Duration::from_secs(link.expires_in_seconds);
        let pause = Duration::from_secs(link.poll_seconds.clamp(2, 30));
        let result = loop {
            thread::sleep(pause);
            if state.link_attempt.load(Ordering::SeqCst) != attempt {
                return;
            }
            match state.engine.poll_link(&link.device_code) {
                Ok(LinkPoll::Linked { name, .. }) => {
                    // The app works even if this first look at the game has to wait.
                    let equipped = state.engine.first_sync().unwrap_or_default();
                    break LinkResult::Linked { name, equipped };
                }
                Ok(LinkPoll::Expired) => break LinkResult::Expired,
                _ if Instant::now() >= deadline => break LinkResult::Expired,
                _ => {}
            }
        };
        let _ = app.emit("link", result);
    });
    Ok(LinkCode { user_code })
}

#[tauri::command]
pub fn open_link_page(app: AppHandle, state: State<App>) -> Result<()> {
    let page = state.link_page.lock().unwrap().clone();
    open(&app, &page)
}

fn open(app: &AppHandle, path: &str) -> Result<()> {
    let url = format!("{}{path}", app.state::<App>().engine.origin());
    app.opener().open_url(url, None::<&str>).map_err(|_| "unavailable")
}

/// The window can only open these pages.
#[tauri::command]
pub fn open_page(app: AppHandle, page: &str) -> Result<()> {
    match page {
        "home" => open(&app, "/home"),
        "privacy" => open(&app, &format!("/privacy/desktop?lang={}", text::language())),
        _ => Err("unavailable"),
    }
}

#[tauri::command]
pub fn finish_setup(app: AppHandle, state: State<App>, autostart: bool) -> Result<()> {
    set_autostart(app.clone(), autostart)?;
    state.engine.finish_setup();
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.close();
    }
    Ok(())
}

#[tauri::command]
pub fn set_paused(app: AppHandle, state: State<App>, paused: bool) {
    state.engine.set_paused(paused);
    tray::refresh(&app, &state.engine.status());
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<()> {
    let launcher = app.autolaunch();
    let current = launcher.is_enabled().unwrap_or(false);
    match (current, enabled) {
        (false, true) => launcher.enable(),
        (true, false) => launcher.disable(),
        _ => Ok(()),
    }
    .map_err(|_| "autostart")
}

#[tauri::command(async)]
pub fn unlink(app: AppHandle, state: State<App>, delete_data: bool) -> Result<()> {
    state.engine.unlink(delete_data).map_err(code)?;
    tray::refresh(&app, &state.engine.status());
    Ok(())
}
