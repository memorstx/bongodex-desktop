//! The questions the app asks the operating system. None of them involve reading keys.

use crate::{game::RawValue, taps::Taps};
use std::time::Duration;

pub trait Platform: Send + Sync {
    fn game_running(&self) -> bool;
    /// Steam account in use, or `None` if Steam is closed or nobody is signed in.
    /// It stays on this computer: it only keeps two accounts from mixing.
    fn steam_account(&self) -> Option<u32>;
    /// Time since the last keyboard, mouse or trackpad activity in the whole system.
    fn idle_for(&self) -> Duration;
    /// The name that the person sees for this computer in the system settings.
    fn computer_name(&self) -> Option<String>;
    /// Bongo Cat settings accepted by [`crate::game::is_relevant`]. `None` if they can't be read.
    fn game_settings(&self) -> Option<Vec<(String, RawValue)>>;
    /// Taps of one Steam account, from the statistics that Steam keeps on this computer. `None` if they can't be read.
    fn taps(&self, steam_account: u32) -> Option<Taps>;
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::System;

/// Lets the app start on systems where recording isn't available yet.
#[cfg(not(windows))]
pub struct System;

#[cfg(not(windows))]
impl Platform for System {
    fn game_running(&self) -> bool {
        false
    }
    fn steam_account(&self) -> Option<u32> {
        None
    }
    fn idle_for(&self) -> Duration {
        Duration::ZERO
    }
    fn computer_name(&self) -> Option<String> {
        None
    }
    fn game_settings(&self) -> Option<Vec<(String, RawValue)>> {
        None
    }
    fn taps(&self, _: u32) -> Option<Taps> {
        None
    }
}
