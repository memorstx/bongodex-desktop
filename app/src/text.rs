//! Copy for the menu next to the clock. The window keeps its own in `ui/text.js`.
//!
//! To add a language, list it in `LANGUAGES`, translate `ui/text.js` and match on `language()` here.

use bongodex_core::engine::Activity;

pub const NAME: &str = "bongodex | desktop";

/// The first one is the default.
const LANGUAGES: [&str; 1] = ["en"];

/// The system's language when the app has it, or the default.
pub fn language() -> &'static str {
    let system = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    let code = system.split(['-', '_']).next().unwrap_or_default();
    LANGUAGES.into_iter().find(|language| *language == code).unwrap_or(LANGUAGES[0])
}

pub fn activity(activity: Activity) -> &'static str {
    match activity {
        Activity::NotLinked => "Not connected",
        Activity::OtherAccount => "Paused: another Steam account",
        Activity::WaitingForGame => "Waiting for Bongo Cat",
        Activity::Recording => "Connected to Bongo Cat",
    }
}

pub fn settings() -> &'static str {
    "Settings"
}

pub fn open_bongodex() -> &'static str {
    "Open bongodex.com"
}

pub fn quit() -> &'static str {
    "Quit"
}
