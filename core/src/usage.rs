//! Adds up time per local calendar day, split by equipped set and by activity.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, time::Duration};

/// Time without keyboard, mouse or trackpad activity that counts as being away.
pub const IDLE_AFTER: Duration = Duration::from_secs(5 * 60);
/// Longer gaps between readings mean that the computer was asleep, so they are not counted.
const MAX_STEP: Duration = Duration::from_secs(30);
const MAX_SETS: usize = 300;
const MAX_ITEMS: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SetUsage {
    pub items: Vec<u32>,
    pub active: u32,
    pub idle: u32,
}

/// Time of one emoji or theme. Several emojis are equipped at once, and each one counts the whole time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemUsage {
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
    pub emotes: Vec<ItemUsage>,
    /// From here on, missing in days recorded before 0.1.3.
    #[serde(default)]
    pub themes: Vec<ItemUsage>,
    /// Active seconds in each hour of the day.
    #[serde(default)]
    pub hours: [u32; 24],
    #[serde(default)]
    pub sessions: u32,
    #[serde(default)]
    pub longest_session: u32,
    #[serde(default)]
    pub set_changes: u32,
}

/// The game being open. A break shorter than [`SESSION_GAP`], such as an update of this app, does not end it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Session {
    /// Seconds since 1970, UTC.
    pub last_seen: i64,
    pub seconds: u32,
}

const SESSION_GAP: i64 = 5 * 60;

pub type Days = BTreeMap<String, Day>;

/// Finds or adds the entries of the items in use.
fn in_use<'a>(list: &'a mut Vec<ItemUsage>, items: &'a [u32]) -> impl Iterator<Item = &'a mut ItemUsage> {
    for &item in items {
        if list.len() < MAX_ITEMS && list.iter().all(|entry| entry.item != item) {
            list.push(ItemUsage { item, ..ItemUsage::default() });
        }
    }
    list.iter_mut().filter(|entry| items.contains(&entry.item))
}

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

    fn add(&mut self, reading: &Reading, seconds: u32, idle: bool) {
        *(if idle { &mut self.idle_seconds } else { &mut self.active_seconds }) += seconds;
        if let Some(set) = self.set(reading.items) {
            *(if idle { &mut set.idle } else { &mut set.active }) += seconds;
        }
        for used in in_use(&mut self.emotes, reading.emotes).chain(in_use(&mut self.themes, reading.theme.as_slice())) {
            *(if idle { &mut used.idle } else { &mut used.active }) += seconds;
        }
        if !idle {
            self.hours[reading.hour] += seconds;
        }
    }

    /// The first minutes away were counted as active until the limit was reached.
    fn move_to_idle(&mut self, reading: &Reading, seconds: u32) {
        let seconds = match self.set(reading.items) {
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
        for used in in_use(&mut self.emotes, reading.emotes).chain(in_use(&mut self.themes, reading.theme.as_slice())) {
            let moved = seconds.min(used.active);
            used.active -= moved;
            used.idle += moved;
        }
        // Those minutes can start in an earlier hour.
        let mut left = seconds;
        for hour in self.hours[..=reading.hour].iter_mut().rev() {
            let moved = left.min(*hour);
            *hour -= moved;
            left -= moved;
        }
    }
}

#[derive(Default)]
pub struct Tracker {
    remainder: Duration,
    /// Active seconds since the last time away.
    active_run: u32,
    away: bool,
    last_items: Option<Vec<u32>>,
}

pub struct Reading<'a> {
    pub day: &'a str,
    pub time_zone: &'a str,
    pub elapsed: Duration,
    pub idle_for: Duration,
    pub items: &'a [u32],
    pub emotes: &'a [u32],
    pub theme: Option<u32>,
    /// Local hour, from 0 to 23.
    pub hour: usize,
    /// Seconds since 1970, UTC.
    pub now: i64,
}

impl Tracker {
    /// Call when the game is closed or the account is disconnected.
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    pub fn record(&mut self, days: &mut Days, session: &mut Session, reading: Reading) {
        if reading.elapsed > MAX_STEP {
            self.stop();
            return;
        }
        self.remainder += reading.elapsed;
        let seconds = self.remainder.as_secs() as u32;
        self.remainder -= Duration::from_secs(seconds.into());

        let day = days.entry(reading.day.to_owned()).or_default();
        day.time_zone = reading.time_zone.to_owned();
        if !(0..=SESSION_GAP).contains(&(reading.now - session.last_seen)) {
            *session = Session::default();
            day.sessions += 1;
        }
        session.last_seen = reading.now;
        session.seconds += seconds;
        day.longest_session = day.longest_session.max(session.seconds);
        if self.last_items.as_deref().is_some_and(|last| last != reading.items) {
            day.set_changes += 1;
        }
        self.last_items = Some(reading.items.to_vec());
        let away = reading.idle_for >= IDLE_AFTER;
        if away && !self.away {
            // This reading's own seconds are added below.
            let before = reading.idle_for.saturating_sub(reading.elapsed).min(IDLE_AFTER);
            day.move_to_idle(&reading, self.active_run.min(before.as_secs() as u32));
        }
        self.active_run = if away { 0 } else { self.active_run.saturating_add(seconds) };
        self.away = away;
        day.add(&reading, seconds, away);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: i64 = 1_800_000_000;

    fn run(tracker: &mut Tracker, days: &mut Days, day: &str, items: &[u32], seconds: u64, idle_from: Option<u64>) {
        for second in (5..=seconds).step_by(5) {
            tracker.record(days, &mut Session::default(), Reading {
                day,
                time_zone: "UTC",
                elapsed: Duration::from_secs(5),
                idle_for: Duration::from_secs(idle_from.map_or(0, |start| start + second)),
                items,
                emotes: &[494, 526],
                theme: Some(1192),
                hour: 21,
                now: START,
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
        assert_eq!(day.themes, [ItemUsage { item: 1192, active: day.active_seconds, idle: day.idle_seconds }]);
        assert_eq!(day.hours[21], day.active_seconds);
    }

    #[test]
    fn counts_sessions_and_set_changes() {
        let (mut tracker, mut days, mut session) = (Tracker::default(), Days::new(), Session::default());
        let mut play = |tracker: &mut Tracker, from: i64, seconds: i64, items: &[u32]| {
            for step in (0..=seconds).step_by(5) {
                tracker.record(&mut days, &mut session, Reading {
                    day: "d", time_zone: "UTC", items, emotes: &[], theme: None, hour: 21, now: START + from + step,
                    elapsed: Duration::from_secs(if step == 0 { 0 } else { 5 }), idle_for: Duration::ZERO,
                });
            }
        };
        play(&mut tracker, 0, 600, &[1]);
        play(&mut tracker, 600, 300, &[2]);
        // This app restarts and the game stays open.
        tracker.stop();
        play(&mut tracker, 960, 60, &[2]);
        // The game is closed for an hour. Whatever is equipped next is not a change.
        tracker.stop();
        play(&mut tracker, 5000, 120, &[3]);
        let day = &days["d"];
        assert_eq!((day.sessions, day.longest_session, day.set_changes), (2, 960, 1));
        assert_eq!(day.active_seconds, 1080);
    }

    #[test]
    fn minutes_away_leave_the_hour_they_started_in() {
        let mut day = Day { active_seconds: 400, ..Day::default() };
        (day.hours[20], day.hours[21]) = (300, 100);
        let reading = Reading {
            day: "d", time_zone: "UTC", items: &[], emotes: &[], theme: None, hour: 21, now: START,
            elapsed: Duration::ZERO, idle_for: IDLE_AFTER,
        };
        day.move_to_idle(&reading, 300);
        assert_eq!((day.hours[20], day.hours[21], day.active_seconds), (100, 0, 100));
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
        tracker.record(&mut days, &mut Session::default(), Reading {
            day: "a", time_zone: "UTC", elapsed: Duration::from_secs(3600), idle_for: Duration::ZERO, items: &[1], emotes: &[],
            theme: None, hour: 21, now: START,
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
