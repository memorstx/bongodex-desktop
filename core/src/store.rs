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
    pub installation_id: String,
    pub token: Option<String>,
    pub account_name: Option<String>,
    pub setup_done: bool,
    pub sync_every_minutes: u32,
    /// Seconds since 1970, UTC.
    pub last_sync_at: i64,
    pub days: Days,
    pub session: Session,
    pub game: Option<GameState>,
    pub update_attempt: Option<UpdateAttempt>,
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
            installation_id: random_uuid(),
            token: None,
            account_name: None,
            setup_done: false,
            sync_every_minutes: DEFAULT_SYNC_MINUTES,
            last_sync_at: 0,
            days: Days::new(),
            session: Session::default(),
            game: None,
            update_attempt: None,
        }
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

    pub fn unlink(&mut self) {
        self.token = None;
        self.account_name = None;
        self.last_sync_at = 0;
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
        assert_eq!(loaded.installation_id, store.installation_id);
        // Written by 0.1.2.
        fs::write(&path, r#"{"token":"t","days":{"2026-12-24":{"timeZone":"UTC","activeSeconds":5,"idleSeconds":0,"sets":[]}}}"#).unwrap();
        assert_eq!(Store::load(&path).token.as_deref(), Some("t"));
        fs::write(&path, "{").unwrap();
        assert!(!Store::load(&path).setup_done);
        fs::remove_dir_all(folder).unwrap();
    }
}
