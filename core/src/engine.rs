//! Ties the pieces together: one background loop records time and sends it on schedule.

use crate::{
    api::{Api, ApiError, EquippedItem, Installation, LinkPoll, LinkStart, Registration, SyncDay, SyncRequest, APP_VERSION, PLATFORM},
    game,
    platform::Platform,
    store::{Store, UpdateAttempt},
    usage::{Reading, Session, Tracker},
};
use chrono::{DateTime, Local, Timelike, Utc};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

pub const TICK: Duration = Duration::from_secs(5);
const SAVE_EVERY: Duration = Duration::from_secs(60);
const RETRY_AFTER_SECONDS: i64 = 15 * 60;
const HOUR: i64 = 60 * 60;
/// An update that did not work must not restart the app over and over.
const RETRY_UPDATE_AFTER_SECONDS: i64 = 24 * HOUR;
const MAX_DAYS_PER_SYNC: usize = 62;
const MAX_STORED_DAYS: usize = 390;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Activity {
    NotLinked,
    WaitingForGame,
    Recording,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub activity: Activity,
    pub setup_done: bool,
    pub account_name: Option<String>,
    pub game_found: bool,
}

#[derive(Default)]
struct Runtime {
    tracker: Tracker,
    last_tick: Option<Instant>,
    last_save: Option<Instant>,
    recording: bool,
    error_code: Option<&'static str>,
    next_attempt_at: i64,
}

pub struct Engine {
    api: Api,
    platform: Box<dyn Platform>,
    path: PathBuf,
    store: Mutex<Store>,
    runtime: Mutex<Runtime>,
    /// Only one request with data at a time.
    sending: Mutex<()>,
    /// Spreads requests over the first two minutes of the hour.
    jitter: i64,
}

/// Every copy sends just after the hour, so the bongodex database can rest in between.
/// A computer that is never on at that moment sends once it is a whole interval late.
pub fn is_due(now: i64, last_sync_at: i64, every_minutes: u32, jitter: i64) -> bool {
    let every = i64::from(every_minutes) * 60;
    let waited = now - last_sync_at;
    let just_after_the_hour = (jitter..jitter + 5 * 60).contains(&now.rem_euclid(HOUR));
    waited >= every * 2 || (just_after_the_hour && waited >= every - 10 * 60)
}

impl Engine {
    pub fn new(origin: &str, platform: Box<dyn Platform>, path: PathBuf) -> Self {
        let store = Store::load(&path);
        let jitter = store.installation_id.bytes().map(i64::from).sum::<i64>() % 120;
        Self {
            api: Api::new(origin),
            platform,
            path,
            store: Mutex::new(store),
            runtime: Mutex::default(),
            sending: Mutex::default(),
            jitter,
        }
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn runtime(&self) -> MutexGuard<'_, Runtime> {
        self.runtime.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn update(&self, change: impl FnOnce(&mut Store)) {
        let mut store = self.store();
        change(&mut store);
        // The next save retries if the disk was unavailable.
        let _ = store.save(&self.path);
    }

    pub fn save(&self) {
        self.update(|_| {});
    }

    pub fn origin(&self) -> &str {
        self.api.origin()
    }

    pub fn status(&self) -> Status {
        let recording = self.runtime().recording;
        let store = self.store();
        Status {
            activity: match (&store.token, recording) {
                (None, _) => Activity::NotLinked,
                (_, true) => Activity::Recording,
                _ => Activity::WaitingForGame,
            },
            setup_done: store.setup_done,
            account_name: store.account_name.clone(),
            game_found: store.game.is_some(),
        }
    }

    pub fn finish_setup(&self) {
        self.update(|store| store.setup_done = true);
    }

    /// Whether this version can be installed now. The attempt is saved before the app closes.
    pub fn claim_update(&self, version: &str, now: i64) -> bool {
        let tried = self.store().update_attempt.clone();
        if tried.is_some_and(|last| last.version == version && now - last.at < RETRY_UPDATE_AFTER_SECONDS) {
            return false;
        }
        self.update(|store| store.update_attempt = Some(UpdateAttempt { version: version.into(), at: now }));
        true
    }

    /// Records the time since the previous call. Runs every [`TICK`].
    pub fn tick(&self, now: Instant, clock: DateTime<Local>) {
        let elapsed = self.runtime().last_tick.replace(now).map_or(Duration::ZERO, |last| now - last);
        let linked = self.store().token.is_some();
        let recording = linked && self.platform.game_running();
        let was_recording = std::mem::replace(&mut self.runtime().recording, recording);
        if !recording {
            self.runtime().tracker.stop();
        } else {
            self.read_game();
            let mut store = self.store();
            let game = store.game.clone().unwrap_or_default();
            let Store { days, session, .. } = &mut *store;
            self.runtime().tracker.record(days, session, Reading {
                day: &clock.format("%Y-%m-%d").to_string(),
                time_zone: &iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()),
                // The time before the game opened does not count.
                elapsed: if was_recording { elapsed } else { Duration::ZERO },
                idle_for: self.platform.idle_for(),
                items: &game.equipped,
                emotes: &game.emotes,
                theme: game.ui_theme,
                hour: clock.hour() as usize,
                now: clock.timestamp(),
            });
            while store.days.len() > MAX_STORED_DAYS {
                store.days.pop_first();
            }
        }
        if self.runtime().last_save.is_none_or(|last| now - last >= SAVE_EVERY) {
            self.runtime().last_save = Some(now);
            self.save();
        }
    }

    /// Updates the stored game settings and reports whether the game has been played here.
    fn read_game(&self) -> bool {
        let settings = self.platform.game_settings();
        let state = settings.as_deref().and_then(game::parse);
        self.runtime().error_code = match (&settings, &state) {
            (None, _) => Some("game_settings_unreadable"),
            (_, None) => Some("game_settings_unknown"),
            _ => None,
        };
        let found = state.is_some();
        if found {
            self.store().game = state;
        }
        found
    }

    pub fn sync_if_due(&self, now: DateTime<Utc>) {
        let now = now.timestamp();
        let due = {
            let store = self.store();
            store.token.is_some() && is_due(now, store.last_sync_at, store.sync_every_minutes, self.jitter)
        };
        let retry_at = self.runtime().next_attempt_at;
        if due && now >= retry_at && self.sync(now).is_err() {
            self.runtime().next_attempt_at = now + RETRY_AFTER_SECONDS;
        }
    }

    pub fn sync(&self, now: i64) -> Result<Vec<EquippedItem>, ApiError> {
        let _sending = self.sending.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Store { token, days, game, .. } = self.store().clone();
        let token = token.ok_or(ApiError::NotLinked)?;
        // Oldest first, so a long time offline catches up in order.
        let sent: Vec<_> = days.iter().take(MAX_DAYS_PER_SYNC).collect();
        let request = SyncRequest {
            app_version: APP_VERSION,
            days: sent.iter().map(|&(day, usage)| SyncDay { day, usage }).collect(),
            state: game.as_ref(),
            error_code: self.runtime().error_code,
        };
        let response = match self.api.sync(&token, &request) {
            Err(ApiError::NotLinked) => {
                self.update(Store::unlink);
                return Err(ApiError::NotLinked);
            }
            other => other?,
        };
        self.update(|store| {
            store.sync_every_minutes = response.config.every_minutes.clamp(15, 60 * 24 * 31);
            store.last_sync_at = now;
            for (day, usage) in &sent {
                // Keep a day that kept growing while it was being sent, and always keep the latest one.
                let latest = store.days.last_key_value().is_some_and(|(last, _)| last == *day);
                if !latest && response.accepted.contains(day) && store.days.get(*day) == Some(*usage) {
                    store.days.remove(*day);
                }
            }
        });
        Ok(response.equipped)
    }

    pub fn register(&self) -> Result<Registration, ApiError> {
        let installation_id = self.store().installation_id.clone();
        self.api.register(Installation { installation_id: &installation_id, platform: PLATFORM, app_version: APP_VERSION })
    }

    pub fn start_link(&self) -> Result<LinkStart, ApiError> {
        let installation_id = self.store().installation_id.clone();
        self.api.start_link(Installation { installation_id: &installation_id, platform: PLATFORM, app_version: APP_VERSION })
    }

    pub fn poll_link(&self, device_code: &str) -> Result<LinkPoll, ApiError> {
        let result = self.api.poll_link(device_code)?;
        if let LinkPoll::Linked { token, name } = &result {
            self.update(|store| {
                store.token = Some(token.clone());
                store.account_name = name.clone();
                // Days recorded for another account must never reach this one.
                store.days.clear();
                store.session = Session::default();
            });
        }
        Ok(result)
    }

    /// Reads the game once and sends it, so that the app can show what is equipped.
    pub fn first_sync(&self) -> Result<Vec<EquippedItem>, ApiError> {
        self.read_game();
        self.sync(Utc::now().timestamp())
    }

    /// Stops sending and clears this computer. What was already sent is managed on the website.
    pub fn unlink(&self) -> Result<(), ApiError> {
        let _sending = self.sending.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let token = self.store().token.clone();
        if let Some(token) = token {
            match self.api.unlink(&token) {
                Ok(()) | Err(ApiError::NotLinked) => {}
                Err(error) => return Err(error),
            }
        }
        self.update(|store| {
            store.unlink();
            store.days.clear();
            store.game = None;
        });
        self.runtime().tracker.stop();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_after_the_hour_once_the_interval_has_passed() {
        let hour = 1_800_000 * 1000 / HOUR * HOUR;
        assert!(is_due(hour + 60, hour - HOUR + 60, 60, 30));
        assert!(!is_due(hour + 10, hour - HOUR, 60, 30), "waits for its turn");
        assert!(!is_due(hour + 90, hour + 60, 60, 30), "already sent");
        assert!(!is_due(hour + 60, hour - HOUR, 1440, 30));
        assert!(!is_due(hour + 1800, hour - 24 * HOUR, 1440, 30));
        assert!(is_due(hour + 1800, hour - 48 * HOUR, 1440, 30), "late computers do not wait");
    }

    #[test]
    fn a_failed_update_waits_a_day() {
        let path = std::env::temp_dir().join(format!("bongodex-update-{}.json", std::process::id()));
        let engine = Engine::new("http://localhost", Box::new(crate::platform::System), path.clone());
        assert!(engine.claim_update("0.2.0", 1000));
        assert!(!engine.claim_update("0.2.0", 1000 + HOUR));
        assert!(engine.claim_update("0.2.1", 1000 + HOUR), "a newer version does not wait");
        assert!(engine.claim_update("0.2.1", 1000 + 25 * HOUR));
        std::fs::remove_file(path).unwrap();
    }
}
