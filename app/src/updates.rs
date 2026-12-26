//! Installs new versions from the releases on GitHub. Tauri rejects any file that is not signed
//! with the key that matches the one in `tauri.conf.json`. The copy from the Microsoft Store never uses this.

use crate::{App, BACKGROUND_FLAG};
use std::{
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

/// Leaves the first moments after startup to the rest of the app.
const PAUSE: Duration = Duration::from_secs(60);
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);

pub fn keep_current(app: AppHandle) {
    thread::spawn(move || {
        let mut last_check: Option<Instant> = None;
        loop {
            thread::sleep(PAUSE);
            if !is_unattended(&app) || last_check.is_some_and(|last| last.elapsed() < CHECK_EVERY) {
                continue;
            }
            last_check = Some(Instant::now());
            if let Err(error) = tauri::async_runtime::block_on(update(&app)) {
                eprintln!("the update has to wait: {error}");
            }
        }
    });
}

/// Installing restarts the app, so it waits until setup is done and the window is closed.
fn is_unattended(app: &AppHandle) -> bool {
    let state = app.state::<App>();
    let linking = state.pending_link.lock().unwrap().is_some();
    state.engine.status().setup_done && !linking && app.get_webview_window("main").is_none()
}

async fn update(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    let exiting = app.clone();
    let mut updater = app.updater_builder().on_before_exit(move || {
        exiting.state::<App>().engine.save();
        exiting.cleanup_before_exit();
    });
    // The installer opens the app again with its current arguments and this one.
    if !std::env::args().any(|argument| argument == BACKGROUND_FLAG) {
        updater = updater.installer_arg(BACKGROUND_FLAG);
    }
    let Some(update) = updater.build()?.check().await? else { return Ok(()) };
    let installer = update.download(|_, _| {}, || {}).await?;
    let now = chrono::Utc::now().timestamp();
    if is_unattended(app) && app.state::<App>().engine.claim_update(&update.version, now) {
        // On Windows, this ends the app.
        update.install(installer)?;
    }
    Ok(())
}
