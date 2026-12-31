//! Ties the pieces together: one background loop records time and sends it on schedule.

use crate::{
    api::{steam_account, Api, ApiError, EquippedItem, Installation, LinkPoll, LinkStart, Registration, SyncDay, SyncRequest, APP_VERSION, PLATFORM},
    game,
    platform::Platform,
    store::{Account, Store, UpdateAttempt},
    usage::{Reading, Session, Tracker},
};
use chrono::{DateTime, Local, Timelike, Utc};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Mutex, MutexGuard, TryLockError},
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
    /// Another Steam account is in use, and it isn't connected.
    OtherAccount,
    WaitingForGame,
    Recording,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub activity: Activity,
    pub setup_done: bool,
    pub account_name: Option<String>,
    /// The account that waits while another Steam account is in use.
    pub paused_account: Option<String>,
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
    /// Whether bongodex knows that the app is open.
    announced: bool,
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
    let just_after_the_hour = (jitter..jitter + 5 * 60).contains(&now.rem_euclid(HOUR));
    // Counted in whole hours, so what was sent when the app opened doesn't delay the next turn.
    let hours = now.div_euclid(HOUR) - last_sync_at.div_euclid(HOUR);
    now - last_sync_at >= every * 2 || (just_after_the_hour && hours >= (every / HOUR).max(1))
}

impl Engine {
    pub fn new(origin: &str, platform: Box<dyn Platform>, path: PathBuf) -> Self {
        let store = Store::load(&path);
        let jitter = store.account.installation_id.bytes().map(i64::from).sum::<i64>() % 120;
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
            activity: match (&store.account.token, recording) {
                (None, _) if !store.parked.is_empty() => Activity::OtherAccount,
                (None, _) => Activity::NotLinked,
                (_, true) => Activity::Recording,
                _ => Activity::WaitingForGame,
            },
            setup_done: store.setup_done,
            account_name: store.account.account_name.clone(),
            paused_account: store.parked.last().and_then(|account| account.account_name.clone()),
            game_found: store.account.game.is_some(),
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

    /// Changes to the account that Steam is using. Runs before every [`Engine::tick`].
    pub fn follow_steam(&self) -> bool {
        let Some(steam) = self.platform.steam_account() else { return false };
        let leaving = {
            let account = &self.store().account;
            account.token.is_some() && account.is_other_than(Some(steam))
        };
        if leaving {
            // Every account sees the same presets in the game. bongodex gives each one to whoever reports it first,
            // so this account sends its own before the next one does.
            self.close();
        }
        // The answer to a request in progress belongs to the account that sent it.
        let _sending = match self.sending.try_lock() {
            Err(TryLockError::WouldBlock) => return false,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Ok(guard) => guard,
        };
        if !self.store().follow(steam) {
            return false;
        }
        self.save();
        let mut runtime = self.runtime();
        runtime.tracker.stop();
        runtime.recording = false;
        runtime.error_code = None;
        runtime.next_attempt_at = 0;
        runtime.announced = false;
        true
    }

    /// Whether to open the window to offer connecting the Steam account in use. Only once for each account.
    pub fn claim_offer(&self) -> bool {
        if self.status().activity != Activity::OtherAccount {
            return false;
        }
        let Some(steam) = self.platform.steam_account() else { return false };
        if self.store().offered.contains(&steam) || !self.platform.game_running() {
            return false;
        }
        self.update(|store| store.offered.push(steam));
        true
    }

    /// Records the time since the previous call. Runs every [`TICK`].
    pub fn tick(&self, now: Instant, clock: DateTime<Local>) {
        let elapsed = self.runtime().last_tick.replace(now).map_or(Duration::ZERO, |last| now - last);
        let steam = self.platform.steam_account();
        let (linked, own) = {
            let account = &self.store().account;
            (account.token.is_some(), account.steam_account)
        };
        let playing = linked && self.platform.game_running();
        // Time counts only when it surely belongs to the connected account.
        let recording = playing && own.is_some() && own == steam;
        if playing && steam.is_none() {
            self.runtime().error_code = Some("steam_account_unknown");
        }
        let was_recording = std::mem::replace(&mut self.runtime().recording, recording);
        if !recording {
            self.runtime().tracker.stop();
        } else {
            self.read_game();
            let mut store = self.store();
            let Account { days, session, game, .. } = &mut store.account;
            let game = game.clone().unwrap_or_default();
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
            while store.account.days.len() > MAX_STORED_DAYS {
                store.account.days.pop_first();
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
            self.store().account.game = state;
        }
        found
    }

    pub fn sync_if_due(&self, now: DateTime<Utc>) {
        let now = now.timestamp();
        let due = {
            let store = self.store();
            let account = &store.account;
            // Accounts connected before 0.1.4 learn their Steam ID from the first answer.
            account.token.is_some()
                && (!self.runtime().announced
                    || account.steam_account.is_none()
                    || is_due(now, account.last_sync_at, store.sync_every_minutes, self.jitter))
        };
        if due && now >= self.runtime().next_attempt_at {
            self.runtime().next_attempt_at = now + RETRY_AFTER_SECONDS;
            let _ = self.sync(now);
        }
    }

    pub fn sync(&self, now: i64) -> Result<Vec<EquippedItem>, ApiError> {
        self.send(now, false)
    }

    /// Sends what is left and tells bongodex that the app is closing.
    pub fn close(&self) {
        let _ = self.send(Utc::now().timestamp(), true);
    }

    fn send(&self, now: i64, closing: bool) -> Result<Vec<EquippedItem>, ApiError> {
        let _sending = self.sending.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let Account { token, days, game, steam_account: own, .. } = self.store().account.clone();
        let token = token.ok_or(ApiError::NotLinked)?;
        // Oldest first, so a long time offline catches up in order.
        let sent: Vec<_> = days.iter().take(MAX_DAYS_PER_SYNC).collect();
        let request = SyncRequest {
            app_version: APP_VERSION,
            days: sent.iter().map(|&(day, usage)| SyncDay { day, usage }).collect(),
            state: game.as_ref(),
            // Always those of the connected account, even while Steam uses another one.
            taps: own.and_then(|account| self.platform.taps(account)),
            error_code: self.runtime().error_code,
            computer_name: self.platform.computer_name(),
            closing,
        };
        let response = match self.api.sync(&token, &request) {
            Err(ApiError::NotLinked) => {
                self.update(|store| store.account.unlink());
                return Err(ApiError::NotLinked);
            }
            other => other?,
        };
        self.runtime().announced = true;
        self.update(|store| {
            store.sync_every_minutes = response.config.every_minutes.clamp(15, 60 * 24 * 31);
            let account = &mut store.account;
            account.last_sync_at = now;
            account.steam_account = steam_account(response.steam_id.as_deref()).or(account.steam_account);
            for (day, usage) in &sent {
                // Keep a day that kept growing while it was being sent, and always keep the latest one.
                let latest = account.days.last_key_value().is_some_and(|(last, _)| last == *day);
                if !latest && response.accepted.contains(day) && account.days.get(*day) == Some(*usage) {
                    account.days.remove(*day);
                }
            }
        });
        Ok(response.equipped)
    }

    pub fn register(&self) -> Result<Registration, ApiError> {
        let installation_id = self.store().account.installation_id.clone();
        self.api.register(Installation { installation_id: &installation_id, platform: PLATFORM, app_version: APP_VERSION })
    }

    pub fn start_link(&self) -> Result<LinkStart, ApiError> {
        let installation_id = self.store().account.installation_id.clone();
        self.api.start_link(Installation { installation_id: &installation_id, platform: PLATFORM, app_version: APP_VERSION })
    }

    pub fn poll_link(&self, device_code: &str) -> Result<LinkPoll, ApiError> {
        let result = self.api.poll_link(device_code)?;
        if let LinkPoll::Linked { token, name, steam_id } = &result {
            let _sending = self.sending.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            let linked = steam_account(steam_id.as_deref());
            if linked.zip(self.platform.steam_account()).is_some_and(|(linked, steam)| linked != steam) {
                // The browser was signed in to another account, whose data would mix with this one's.
                let _ = self.api.unlink(token);
                return Ok(LinkPoll::WrongAccount { name: name.clone() });
            }
            self.update(|store| {
                store.parked.retain(|account| linked.is_none() || account.steam_account != linked);
                let account = &mut store.account;
                account.token = Some(token.clone());
                account.account_name = name.clone();
                account.steam_account = linked;
                // Days recorded for another account must never reach this one.
                account.days.clear();
                account.session = Session::default();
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
        let token = self.store().account.token.clone();
        if let Some(token) = token {
            match self.api.unlink(&token) {
                Ok(()) | Err(ApiError::NotLinked) => {}
                Err(error) => return Err(error),
            }
        }
        self.update(|store| {
            store.account.unlink();
            store.account.days.clear();
            store.account.game = None;
            // Whoever disconnects an account doesn't want to be asked to connect it.
            store.offered.extend(self.platform.steam_account());
        });
        self.runtime().tracker.stop();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::taps::Taps;

    #[test]
    fn sends_after_the_hour_once_the_interval_has_passed() {
        let hour = 1_800_000 * 1000 / HOUR * HOUR;
        assert!(is_due(hour + 60, hour - HOUR + 60, 60, 30));
        assert!(!is_due(hour + 10, hour - HOUR, 60, 30), "waits for its turn");
        assert!(!is_due(hour + 90, hour + 60, 60, 30), "already sent");
        assert!(is_due(hour + 60, hour - 20 * 60, 60, 30), "opening the app does not skip a turn");
        assert!(!is_due(hour + 60, hour - HOUR, 1440, 30));
        assert!(!is_due(hour + 1800, hour - 24 * HOUR, 1440, 30));
        assert!(is_due(hour + 1800, hour - 48 * HOUR, 1440, 30), "late computers do not wait");
    }

    struct Pretend(Mutex<Option<u32>>);

    impl Platform for std::sync::Arc<Pretend> {
        fn game_running(&self) -> bool {
            true
        }
        fn steam_account(&self) -> Option<u32> {
            *self.0.lock().unwrap()
        }
        fn idle_for(&self) -> Duration {
            Duration::ZERO
        }
        fn computer_name(&self) -> Option<String> {
            None
        }
        fn game_settings(&self) -> Option<Vec<(String, game::RawValue)>> {
            Some(vec![("EQUIPPED_ITEMS_3_h1".into(), game::RawValue::Text("[1]".into()))])
        }
        fn taps(&self, account: u32) -> Option<Taps> {
            Some(Taps { total: 1000 + account, spent: 400 })
        }
    }

    #[test]
    fn another_steam_account_pauses_and_never_mixes() {
        let path = std::env::temp_dir().join(format!("bongodex-accounts-{}.json", std::process::id()));
        let steam = std::sync::Arc::new(Pretend(Mutex::new(Some(1))));
        let engine = Engine::new("http://localhost:9", Box::new(steam.clone()), path.clone());
        engine.update(|store| {
            store.account.token = Some("one".into());
            store.account.account_name = Some("One".into());
            store.account.steam_account = Some(1);
        });
        let (start, clock) = (Instant::now(), Local::now());
        let play = |from: u32, to: u32| (from..=to).for_each(|step| engine.tick(start + TICK * step, clock));
        let recorded = || engine.store().account.days.values().map(|day| day.active_seconds).sum::<u32>();
        assert!(!engine.follow_steam() && !engine.claim_offer());
        play(0, 2);
        assert_eq!((engine.status().activity, recorded()), (Activity::Recording, 10));

        *steam.0.lock().unwrap() = Some(2);
        play(3, 4);
        assert_eq!(recorded(), 10, "stops even before the accounts change");
        assert!(engine.follow_steam());
        play(5, 6);
        let status = engine.status();
        assert_eq!((status.activity, status.paused_account.as_deref()), (Activity::OtherAccount, Some("One")));
        assert_eq!(recorded(), 0);
        assert!(engine.claim_offer());
        assert!(!engine.claim_offer(), "offers each account once");

        *steam.0.lock().unwrap() = None;
        assert!(!engine.follow_steam(), "Steam closes while it changes accounts");
        engine.update(|store| assert!(store.follow(1)));
        play(7, 8);
        assert_eq!(recorded(), 10, "nothing counts while the Steam account is unknown");
        engine.update(|store| store.account.steam_account = None);
        *steam.0.lock().unwrap() = Some(1);
        play(9, 10);
        assert_eq!(recorded(), 10, "nothing counts until bongodex says which account is connected");
        engine.update(|store| store.account.steam_account = Some(1));
        play(11, 12);
        assert_eq!((engine.status().activity, recorded()), (Activity::Recording, 15));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn sends_its_presets_before_another_account_takes_over() {
        use std::io::Read;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let origin = format!("http://{}", server.local_addr().unwrap());
        let received = std::thread::spawn(move || {
            let (mut request, _) = server.accept().unwrap();
            request.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
            let (mut text, mut part) = (String::new(), [0; 4096]);
            while let Ok(length @ 1..) = request.read(&mut part) {
                text.push_str(&String::from_utf8_lossy(&part[..length]));
            }
            text
        });
        let path = std::env::temp_dir().join(format!("bongodex-leaving-{}.json", std::process::id()));
        let steam = std::sync::Arc::new(Pretend(Mutex::new(Some(2))));
        let engine = Engine::new(&origin, Box::new(steam), path.clone());
        engine.update(|store| {
            store.account.token = Some("one".into());
            store.account.steam_account = Some(1);
            store.account.game = Some(game::GameState { presets: vec![game::Preset { skin: 421, hat: 131, bongos: 0 }], ..Default::default() });
        });
        assert!(engine.follow_steam(), "changes even if bongodex does not answer");
        let request = received.join().unwrap();
        assert!(request.to_lowercase().contains("bearer one") && request.contains("\"skin\": 421"), "{request}");
        assert!(request.contains("\"total\": 1001"), "the taps of the account that leaves: {request}");
        assert_eq!(engine.status().activity, Activity::OtherAccount);
        std::fs::remove_file(path).unwrap();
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
