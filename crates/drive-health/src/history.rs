// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Readings over time: one line of JSON per drive and day, written by root, readable by
//! everyone on this PC.

use crate::smart::Reading;

pub const FOLDER: &str = "/var/lib/phosphor-disk";
const DAY: u64 = 86_400;
const KEEP: u64 = 3 * 365 * DAY;

#[derive(Clone, Debug, Default)]
pub struct Log(pub Vec<Reading>);

impl Log {
    pub fn load() -> Log {
        Log::read(&std::fs::read_to_string(format!("{FOLDER}/health.jsonl")).unwrap_or_default())
    }

    /// A line that can't be read is left out, not a reason to lose the rest.
    pub fn read(t: &str) -> Log {
        Log(t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect())
    }

    pub fn write(&self) -> String {
        self.0.iter().filter_map(|r| serde_json::to_string(r).ok()).map(|l| l + "\n").collect()
    }

    /// Add today's readings, at most one a day per drive, and drop what's over three years
    /// old. Says whether anything changed. A drive without a serial number can't be told
    /// from another, so it gets no history.
    pub fn add(&mut self, new: &[Reading], now: u64) -> bool {
        let n = self.0.len();
        self.0.retain(|r| r.time + KEEP > now);
        let mut changed = self.0.len() != n;
        for r in new.iter().filter(|r| !r.serial.is_empty()) {
            // A clock that was wrong once must not stop the log for good.
            let lately = self.of(&r.key()).any(|o| o.time <= now && now - o.time < 20 * 3600);
            if !lately {
                self.0.push(r.clone());
                changed = true;
            }
        }
        changed
    }

    pub fn of<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Reading> {
        self.0.iter().filter(move |r| r.key() == key)
    }

    pub fn last(&self, model: &str, serial: &str) -> Option<&Reading> {
        self.0.iter().filter(|r| r.serial == serial && !serial.is_empty() && (r.model == model || model.is_empty())).max_by_key(|r| r.time)
    }

    /// What to compare with: the oldest reading of the last 90 days, from before this one.
    pub fn before(&self, r: &Reading) -> Option<Reading> {
        self.of(&r.key()).filter(|o| o.time < r.time && r.time - o.time < 90 * DAY).min_by_key(|o| o.time).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(time: u64, serial: &str, replaced: u64) -> Reading {
        Reading { time, serial: serial.into(), model: "M".into(), replaced: Some(replaced), ..Default::default() }
    }

    #[test]
    fn once_a_day_and_not_forever() {
        let t0 = 2_000_000_000;
        let mut l = Log::default();
        assert!(l.add(&[r(t0, "a", 0), r(t0, "b", 0), r(t0, "", 0)], t0));
        assert_eq!(l.0.len(), 2);
        assert!(!l.add(&[r(t0 + 3600, "a", 0)], t0 + 3600));
        assert!(l.add(&[r(t0 + DAY, "a", 1)], t0 + DAY));
        let l2 = Log::read(&(l.write() + "damaged line\n"));
        assert_eq!(l2.0, l.0);
        assert_eq!(l.before(&r(t0 + 2 * DAY, "a", 1)).unwrap().replaced, Some(0));
        assert!(l.before(&r(t0 + 200 * DAY, "a", 1)).is_none());
        l.add(&[], t0 + KEEP + 1);
        assert_eq!(l.0.len(), 1);
    }

    #[test]
    fn a_reading_from_the_future_does_not_stop_the_log() {
        let mut l = Log(vec![r(3_000_000_000, "a", 0)]);
        assert!(l.add(&[r(2_000_000_000, "a", 0)], 2_000_000_000));
    }
}
