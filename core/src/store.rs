//! What the app keeps on this computer, in one JSON file.

use crate::{
    game::GameState,
    usage::{Days, Session},
};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};

pub const DEFAULT_SYNC_MINUTES: u32 = 24 * 60;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Store {
    /// The account in use. Its fields sit at the top level, as in versions before 0.1.4.
    #[serde(flatten)]
    pub account: Account,
    pub setup_done: bool,
    pub sync_every_minutes: u32,
    pub update_attempt: Option<UpdateAttempt>,
    /// Connected accounts that wait until Steam uses them again. The latest one is last.
    pub parked: Vec<Account>,
    /// Steam accounts that were already offered to connect. The window opens by itself once for each.
    pub offered: Vec<u32>,
}

/// Everything that belongs to one bongodex account. Each one is a separate installation for bongodex.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Account {
    pub installation_id: String,
    pub token: Option<String>,
    pub account_name: Option<String>,
    /// `None` until bongodex reports it, and while no account is connected.
    pub steam_account: Option<u32>,
    /// Seconds since 1970, UTC.
    pub last_sync_at: i64,
    pub days: Days,
    pub session: Session,
    pub game: Option<GameState>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UpdateAttempt {
    pub version: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            account: Account::default(),
            setup_done: false,
            sync_every_minutes: DEFAULT_SYNC_MINUTES,
            update_attempt: None,
            parked: Vec::new(),
            offered: Vec::new(),
        }
    }
}

impl Default for Account {
    fn default() -> Self {
        Self {
            installation_id: random_uuid(),
            token: None,
            account_name: None,
            steam_account: None,
            last_sync_at: 0,
            days: Days::new(),
            session: Session::default(),
            game: None,
        }
    }
}

impl Account {
    /// Whether Steam is using a different account. Nothing can be recorded for this one then.
    pub fn is_other_than(&self, steam: Option<u32>) -> bool {
        matches!((self.steam_account, steam), (Some(own), Some(steam)) if own != steam)
    }

    pub fn unlink(&mut self) {
        self.token = None;
        self.account_name = None;
        self.steam_account = None;
        self.last_sync_at = 0;
    }
}

impl Store {
    /// A damaged file is set aside so that the app can still start.
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else { return Self::default() };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = fs::rename(path, path.with_extension("damaged.json"));
            Self::default()
        })
    }

    /// Writes a temporary file first, so a power cut never leaves half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec(self)?)?;
        fs::rename(temporary, path)
    }

    /// Brings back the account that Steam is using, or leaves room to connect it. Reports whether anything changed.
    pub fn follow(&mut self, steam: u32) -> bool {
        let waiting = self.parked.iter().position(|account| account.steam_account == Some(steam));
        if self.account.steam_account == Some(steam) || (waiting.is_none() && !self.account.is_other_than(Some(steam))) {
            return false;
        }
        let next = waiting.map(|index| self.parked.remove(index)).unwrap_or_default();
        let previous = std::mem::replace(&mut self.account, next);
        if previous.steam_account.is_some() {
            self.parked.push(previous);
        }
        true
    }
}

fn random_uuid() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system provides random numbers");
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_restart_and_a_damaged_file() {
        let folder = std::env::temp_dir().join(random_uuid());
        let path = folder.join("state.json");
        let mut store = Store::load(&path);
        store.setup_done = true;
        store.save(&path).unwrap();
        let loaded = Store::load(&path);
        assert!(loaded.setup_done);
        assert_eq!(loaded.account.installation_id, store.account.installation_id);
        // Written by 0.1.2.
        fs::write(&path, r#"{"token":"t","days":{"2026-12-24":{"timeZone":"UTC","activeSeconds":5,"idleSeconds":0,"sets":[]}}}"#).unwrap();
        let old = Store::load(&path).account;
        assert_eq!((old.token.as_deref(), old.days["2026-12-24"].active_seconds), (Some("t"), 5));
        fs::write(&path, "{").unwrap();
        assert!(!Store::load(&path).setup_done);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn follows_the_steam_account() {
        let mut store = Store::default();
        assert!(!store.follow(1), "nothing is connected yet");
        store.account.token = Some("one".into());
        assert!(!store.follow(1), "the account's Steam ID is not known yet");
        store.account.steam_account = Some(1);
        assert!(!store.follow(1));
        let first = store.account.installation_id.clone();

        assert!(store.follow(2));
        assert!(store.account.token.is_none() && store.account.installation_id != first);
        assert!(!store.follow(2), "keeps waiting for the new account");
        store.account.token = Some("two".into());
        store.account.steam_account = Some(2);

        assert!(store.follow(1));
        assert_eq!((store.account.token.as_deref(), &store.account.installation_id), (Some("one"), &first));
        assert!(store.follow(3));
        assert!(store.follow(2), "an account that was never connected leaves nothing behind");
        assert_eq!(store.account.token.as_deref(), Some("two"));
        assert_eq!(store.parked.len(), 1);
    }
}
