#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod commands;
mod package;
mod startup;
mod text;
mod tray;
mod updates;

use bongodex_core::{
    engine::{Engine, TICK},
    platform::System,
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// Test builds can point somewhere else at compile time. Released builds cannot be redirected.
const ORIGIN: &str = match option_env!("BONGODEX_ORIGIN") {
    Some(origin) => origin,
    None => "https://bongodex.com",
};
pub const BACKGROUND_FLAG: &str = "--background";

pub struct App {
    pub engine: Arc<Engine>,
    /// Identifies the current attempt to connect, so that an older one stops asking.
    pub link_attempt: AtomicU64,
    /// What the window shows while it waits, so that it can be closed and opened again.
    pub pending_link: Mutex<Option<commands::PendingLink>>,
    pub beta: AtomicBool,
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title(text::NAME)
        .inner_size(440.0, 664.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .theme(Some(tauri::Theme::Dark))
        .build();
    if let Err(error) = window {
        eprintln!("the window could not open: {error}");
    }
}

fn record_in_background(app: AppHandle, engine: Arc<Engine>) {
    thread::spawn(move || {
        let mut shown = None;
        loop {
            if engine.follow_steam() {
                // A code that was waiting belongs to the previous account.
                commands::cancel_link(app.state());
                let _ = app.emit("account", ());
            }
            engine.tick(Instant::now(), chrono::Local::now());
            engine.sync_if_due(chrono::Utc::now());
            let status = engine.status();
            let current = status.activity;
            if shown.replace(current) != Some(current) {
                tray::refresh(&app, &status);
            }
            if engine.claim_offer() {
                show_window(&app);
            }
            thread::sleep(TICK);
        }
    });
}

/// Tells bongodex that the app closed. A slow connection doesn't hold the exit for long.
fn say_goodbye(engine: Arc<Engine>) {
    engine.save();
    let (done, wait) = mpsc::channel();
    thread::spawn(move || {
        engine.close();
        let _ = done.send(());
    });
    let _ = wait.recv_timeout(Duration::from_secs(3));
}

fn is_background(arguments: &[String]) -> bool {
    arguments.iter().any(|argument| argument == BACKGROUND_FLAG)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            if !is_background(&arguments) {
                show_window(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::begin,
            commands::start_link,
            commands::open_link_page,
            commands::cancel_link,
            commands::open_page,
            commands::finish_setup,
            commands::open_with_system,
            commands::unlink,
        ])
        .setup(|app| {
            let path = app.path().app_local_data_dir()?.join("state.json");
            let engine = Arc::new(Engine::new(ORIGIN, Box::new(System), path));
            app.manage(App {
                engine: engine.clone(),
                link_attempt: AtomicU64::new(0),
                pending_link: Mutex::default(),
                beta: AtomicBool::new(false),
            });
            tray::create(app.handle(), &engine.status())?;
            let background =
                is_background(&std::env::args().collect::<Vec<_>>()) || package::opened_by_startup_task();
            let setup_done = engine.status().setup_done;
            if !background || !setup_done {
                show_window(app.handle());
            }
            if setup_done && !tauri::is_dev() {
                // Installing a newer version by hand removes the entry, and setup may have finished in the other copy.
                startup::keep_on(app.handle());
            }
            record_in_background(app.handle().clone(), engine);
            if !package::is_packaged() {
                updates::keep_current(app.handle().clone());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("bongodex Desktop starts")
        .run(|app, event| match event {
            // Closing the window keeps the app next to the clock.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            // The last step only confirms, so closing the window there is the same as finishing.
            RunEvent::WindowEvent { event: WindowEvent::Destroyed, .. } => commands::complete_setup(app),
            RunEvent::Exit => say_goodbye(app.state::<App>().engine.clone()),
            _ => {}
        });
}
