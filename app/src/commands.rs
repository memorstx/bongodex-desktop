//! Everything the window can ask for.

use crate::{browser, show_window, startup, text, tray, App};
use bongodex_core::{
    api::{ApiError, EquippedItem, LinkPoll, LinkStart, Registration},
    engine::{Activity, Status},
};
use serde::Serialize;
use std::{
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};

/// An unanswered code is replaced a few times. After that, the person decides.
const MAX_RENEWALS: u32 = 3;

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
    pending_link: Option<PendingLink>,
    beta: bool,
    opens_with_system: bool,
    language: &'static str,
    version: &'static str,
}

#[tauri::command(async)]
pub fn status(app: AppHandle, state: State<App>) -> WindowStatus {
    WindowStatus {
        status: state.engine.status(),
        pending_link: state.pending_link.lock().unwrap().clone(),
        beta: state.beta.load(Ordering::SeqCst),
        opens_with_system: startup::is_on(&app),
        language: text::language(),
        version: bongodex_core::api::APP_VERSION,
    }
}

/// The first request the app ever makes. It happens after the person chooses to start.
#[tauri::command(async)]
pub fn begin(state: State<App>) -> Result<Registration> {
    let registration = state.engine.register().map_err(code)?;
    state.beta.store(registration.beta, Ordering::SeqCst);
    Ok(registration)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingLink {
    user_code: String,
    url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedLink {
    #[serde(flatten)]
    link: PendingLink,
    /// The browser may refuse to open. The window then shows the address.
    opened: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase", tag = "result")]
enum LinkResult {
    Renewed(PendingLink),
    Linked { name: Option<String>, equipped: Vec<EquippedItem> },
    /// The browser was signed in to an account that Steam isn't using.
    WrongAccount { name: Option<String> },
    Expired,
}

fn remember(state: &App, link: &LinkStart) -> PendingLink {
    let user_code = link.user_code.clone();
    let url = format!("{}/desktop/link?code={user_code}", state.engine.origin());
    let pending = PendingLink { user_code, url };
    *state.pending_link.lock().unwrap() = Some(pending.clone());
    pending
}

#[tauri::command(async)]
pub fn start_link(app: AppHandle, state: State<App>) -> Result<StartedLink> {
    let attempt = state.link_attempt.fetch_add(1, Ordering::SeqCst) + 1;
    let start = state.engine.start_link().map_err(code)?;
    let link = remember(&state, &start);
    let waiting = app.clone();
    thread::spawn(move || wait_for_link(&waiting, attempt, start));
    let opened = browser::open(&app, &link.url);
    Ok(StartedLink { link, opened })
}

fn wait_for_link(app: &AppHandle, attempt: u64, mut link: LinkStart) {
    let state = app.state::<App>();
    let replaced = || state.link_attempt.load(Ordering::SeqCst) != attempt;
    let mut renewals = 0;
    let result = loop {
        match wait_for_answer(&state, &link, replaced) {
            None => return,
            Some(LinkPoll::Linked { name, .. }) => {
                // The app works even if this first look at the game has to wait.
                let equipped = state.engine.first_sync().unwrap_or_default();
                break LinkResult::Linked { name, equipped };
            }
            Some(LinkPoll::WrongAccount { name }) => break LinkResult::WrongAccount { name },
            Some(_) if renewals == MAX_RENEWALS => break LinkResult::Expired,
            Some(_) => {}
        }
        renewals += 1;
        match state.engine.start_link() {
            _ if replaced() => return,
            Ok(next) => {
                link = next;
                let _ = app.emit("link", LinkResult::Renewed(remember(&state, &link)));
            }
            Err(_) => break LinkResult::Expired,
        }
    };
    *state.pending_link.lock().unwrap() = None;
    if matches!(result, LinkResult::Linked { .. } | LinkResult::WrongAccount { .. }) {
        // The person is in the browser at this point.
        show_window(app);
    }
    let _ = app.emit("link", result);
}

/// `None` means that this attempt was cancelled or replaced.
fn wait_for_answer(state: &App, link: &LinkStart, replaced: impl Fn() -> bool) -> Option<LinkPoll> {
    let deadline = Instant::now() + Duration::from_secs(link.expires_in_seconds);
    let pause = Duration::from_secs(link.poll_seconds.clamp(2, 30));
    loop {
        thread::sleep(pause);
        if replaced() {
            return None;
        }
        match state.engine.poll_link(&link.device_code) {
            Ok(answer @ (LinkPoll::Linked { .. } | LinkPoll::WrongAccount { .. } | LinkPoll::Expired)) => return Some(answer),
            _ if Instant::now() >= deadline => return Some(LinkPoll::Expired),
            _ => {}
        }
    }
}

#[tauri::command(async)]
pub fn open_link_page(app: AppHandle, state: State<App>) -> bool {
    let link = state.pending_link.lock().unwrap().clone();
    link.is_some_and(|link| browser::open(&app, &link.url))
}

#[tauri::command]
pub fn cancel_link(state: State<App>) {
    state.link_attempt.fetch_add(1, Ordering::SeqCst);
    *state.pending_link.lock().unwrap() = None;
}

fn open(app: &AppHandle, path: &str) -> Result<()> {
    let url = format!("{}{path}", app.state::<App>().engine.origin());
    browser::open(app, &url).then_some(()).ok_or("browser")
}

/// The window can only open these pages.
#[tauri::command(async)]
pub fn open_page(app: AppHandle, page: &str) -> Result<()> {
    match page {
        "home" => open(&app, "/home"),
        "privacy" => open(&app, &format!("/privacy/desktop?lang={}", text::language())),
        _ => Err("browser"),
    }
}

#[tauri::command]
pub fn finish_setup(app: AppHandle) {
    complete_setup(&app);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.close();
    }
}

/// Setup is complete once an account is connected.
pub fn complete_setup(app: &AppHandle) {
    let engine = &app.state::<App>().engine;
    let status = engine.status();
    let connected = matches!(status.activity, Activity::WaitingForGame | Activity::Recording);
    if connected && !status.setup_done {
        engine.finish_setup();
        startup::keep_on(app);
    }
}

/// Reports whether the app now opens with the system.
#[tauri::command(async)]
pub fn open_with_system(app: AppHandle) -> bool {
    startup::turn_on(&app);
    startup::is_on(&app)
}

#[tauri::command(async)]
pub fn unlink(app: AppHandle, state: State<App>) -> Result<()> {
    state.engine.unlink().map_err(code)?;
    tray::refresh(&app, &state.engine.status());
    Ok(())
}
