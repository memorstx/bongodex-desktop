//! Adds up time per local calendar day, split by equipped set and by activity.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Duration};

/// Time without keyboard, mouse or trackpad activity that counts as being away.
pub const IDLE_AFTER: Duration = Duration::from_secs(5 * 60);
/// Longer gaps between readings mean that the computer was asleep, so they are not counted.
const MAX_STEP: Duration = Duration::from_secs(30);
const MAX_SETS: usize = 300;
const MAX_EMOTES: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SetUsage {
    pub items: Vec<u32>,
    pub active: u32,
    pub idle: u32,
}

/// Several emojis are equipped at once, and each one counts the whole time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct EmoteUsage {
    pub item: u32,
    pub active: u32,
    pub idle: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub time_zone: String,
    pub active_seconds: u32,
    pub idle_seconds: u32,
    pub sets: Vec<SetUsage>,
    /// Missing in days recorded before 0.1.3.
    #[serde(default)]
    pub emotes: Vec<EmoteUsage>,
}

pub type Days = BTreeMap<String, Day>;

impl Day {
    fn set(&mut self, items: &[u32]) -> Option<&mut SetUsage> {
        if let Some(index) = self.sets.iter().position(|set| set.items == items) {
            return self.sets.get_mut(index);
        }
        if items.is_empty() || self.sets.len() >= MAX_SETS {
            return None;
        }
        self.sets.push(SetUsage { items: items.to_vec(), ..SetUsage::default() });
        self.sets.last_mut()
    }

    fn emotes<'a>(&'a mut self, equipped: &'a [u32]) -> impl Iterator<Item = &'a mut EmoteUsage> {
        for &item in equipped {
            if self.emotes.len() < MAX_EMOTES && self.emotes.iter().all(|emote| emote.item != item) {
                self.emotes.push(EmoteUsage { item, ..EmoteUsage::default() });
            }
        }
        self.emotes.iter_mut().filter(|emote| equipped.contains(&emote.item))
    }

    fn add(&mut self, items: &[u32], emotes: &[u32], seconds: u32, idle: bool) {
        *(if idle { &mut self.idle_seconds } else { &mut self.active_seconds }) += seconds;
        if let Some(set) = self.set(items) {
            *(if idle { &mut set.idle } else { &mut set.active }) += seconds;
        }
        for emote in self.emotes(emotes) {
            *(if idle { &mut emote.idle } else { &mut emote.active }) += seconds;
        }
    }

    /// The first minutes away were counted as active until the limit was reached.
    fn move_to_idle(&mut self, items: &[u32], emotes: &[u32], seconds: u32) {
        let seconds = match self.set(items) {
            Some(set) => {
                let moved = seconds.min(set.active);
                set.active -= moved;
                set.idle += moved;
                moved
            }
            None => seconds.min(self.active_seconds),
        };
        self.active_seconds -= seconds;
        self.idle_seconds += seconds;
        for emote in self.emotes(emotes) {
            let moved = seconds.min(emote.active);
            emote.active -= moved;
            emote.idle += moved;
        }
    }
}

#[derive(Default)]
pub struct Tracker {
    remainder: Duration,
    /// Active seconds since the last time away.
    active_run: u32,
    away: bool,
}

pub struct Reading<'a> {
    pub day: &'a str,
    pub time_zone: &'a str,
    pub elapsed: Duration,
    pub idle_for: Duration,
    pub items: &'a [u32],
    pub emotes: &'a [u32],
}

impl Tracker {
    /// Call when the game is closed or the account is disconnected.
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub fn record(&mut self, days: &mut Days, reading: Reading) {
        if reading.elapsed > MAX_STEP {
            self.stop();
            return;
        }
        self.remainder += reading.elapsed;
        let seconds = self.remainder.as_secs() as u32;
        self.remainder -= Duration::from_secs(seconds.into());

        let day = days.entry(reading.day.to_owned()).or_default();
        day.time_zone = reading.time_zone.to_owned();
        let away = reading.idle_for >= IDLE_AFTER;
        if away && !self.away {
            // This reading's own seconds are added below.
            let before = reading.idle_for.saturating_sub(reading.elapsed).min(IDLE_AFTER);
            day.move_to_idle(reading.items, reading.emotes, self.active_run.min(before.as_secs() as u32));
        }
        self.active_run = if away { 0 } else { self.active_run.saturating_add(seconds) };
        self.away = away;
        day.add(reading.items, reading.emotes, seconds, away);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(tracker: &mut Tracker, days: &mut Days, day: &str, items: &[u32], seconds: u64, idle_from: Option<u64>) {
        for second in (5..=seconds).step_by(5) {
            tracker.record(days, Reading {
                day,
                time_zone: "UTC",
                elapsed: Duration::from_secs(5),
                idle_for: Duration::from_secs(idle_from.map_or(0, |start| start + second)),
                items,
                emotes: &[494, 526],
            });
        }
    }

    #[test]
    fn splits_time_by_set() {
        let (mut tracker, mut days) = (Tracker::default(), Days::new());
        run(&mut tracker, &mut days, "2027-01-01", &[1, 2], 60, None);
        run(&mut tracker, &mut days, "2027-01-01", &[1, 3], 30, None);
        let day = &days["2027-01-01"];
        assert_eq!((day.active_seconds, day.idle_seconds), (90, 0));
        assert_eq!(day.sets.iter().map(|set| set.active).collect::<Vec<_>>(), [60, 30]);
    }

    #[test]
    fn the_first_minutes_away_become_idle() {
        let (mut tracker, mut days) = (Tracker::default(), Days::new());
        run(&mut tracker, &mut days, "d", &[1], 600, None);
        run(&mut tracker, &mut days, "d", &[1], 600, Some(0));
        let day = &days["d"];
        assert_eq!(day.active_seconds + day.idle_seconds, 1200);
        assert!((600..=605).contains(&day.active_seconds), "{day:?}");
        assert_eq!((day.sets[0].active, day.sets[0].idle), (day.active_seconds, day.idle_seconds));
        assert_eq!(day.emotes.iter().map(|emote| emote.item).collect::<Vec<_>>(), [494, 526]);
        assert!(day.emotes.iter().all(|emote| (emote.active, emote.idle) == (day.active_seconds, day.idle_seconds)));
    }

    #[test]
    fn a_game_opened_while_away_is_only_idle() {
        let (mut tracker, mut days) = (Tracker::default(), Days::new());
        run(&mut tracker, &mut days, "d", &[1], 60, Some(1000));
        assert_eq!((days["d"].active_seconds, days["d"].idle_seconds), (0, 60));
    }

    #[test]
    fn sleep_is_not_counted_and_midnight_starts_a_new_day() {
        let (mut tracker, mut days) = (Tracker::default(), Days::new());
        run(&mut tracker, &mut days, "a", &[1], 10, None);
        tracker.record(&mut days, Reading {
            day: "a", time_zone: "UTC", elapsed: Duration::from_secs(3600), idle_for: Duration::ZERO, items: &[1], emotes: &[],
        });
        run(&mut tracker, &mut days, "b", &[1], 10, None);
        assert_eq!((days["a"].active_seconds, days["b"].active_seconds), (10, 10));
    }

    #[test]
    fn set_totals_never_exceed_the_day() {
        let (mut tracker, mut days) = (Tracker::default(), Days::new());
        for id in 1..=400 {
            run(&mut tracker, &mut days, "d", &[id], 5, None);
        }
        let day = &days["d"];
        assert_eq!((day.active_seconds, day.sets.len()), (2000, MAX_SETS));
        assert!(day.sets.iter().map(|set| set.active).sum::<u32>() <= day.active_seconds);
    }
}
