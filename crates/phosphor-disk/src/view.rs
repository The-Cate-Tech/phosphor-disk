// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! One drive with everything known about it, and the words for it. The window, the
//! terminal and the connector all say it from here.

use crate::settings::Settings;
use crate::text::when;
use drive_health::judge::fahrenheit;
use drive_health::{hours, judge, size, Answer, Drive, Kind, Level, Log, Reading, Verdict};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Card {
    pub drive: Drive,
    pub answer: Answer,
    pub verdict: Verdict,
    /// An older reading that growth is measured against.
    pub before: Option<Reading>,
    /// The reading shown is from the log, not from now.
    pub old: bool,
}

/// Put together the list of drives, what they answered just now, and the log. `answers`
/// is `Err` when nobody could be asked; the log then says how things were.
pub fn cards(drives: Vec<Drive>, answers: &Result<BTreeMap<String, Answer>, String>, log: &Log) -> Vec<Card> {
    let mut v: Vec<Card> = drives
        .into_iter()
        .map(|drive| {
            let fresh = match answers {
                Ok(a) => a.get(&drive.name).cloned().unwrap_or(Answer::No("It was connected a moment ago, so it hasn't been asked yet".into())),
                Err(e) => Answer::No(e.clone()),
            };
            // Asleep, or nobody to ask: the last known reading is better than none, as long as it says so.
            let last = if matches!(fresh, Answer::Asleep) || answers.is_err() { log.last(&drive.model, &drive.serial).cloned() } else { None };
            let old = last.is_some();
            let answer = last.map_or(fresh, Answer::Read);
            let before = if let Answer::Read(r) = &answer { log.before(r) } else { None };
            Card { verdict: judge(&answer, before.as_ref()), drive, answer, before, old }
        })
        .collect();
    v.sort_by_key(|c| (c.verdict.level != Level::BackUpNow, c.verdict.level != Level::Watch, !c.drive.system(), c.drive.name.clone()));
    v
}

pub fn headline(cards: &[Card]) -> String {
    let n = |l: Level| cards.iter().filter(|c| c.verdict.level == l).count();
    let s = |n: usize| if n == 1 { "1 drive".to_string() } else { format!("{n} drives") };
    match (n(Level::BackUpNow), n(Level::Watch), n(Level::Unknown), cards.len()) {
        (_, _, _, 0) => "No drives found".into(),
        (0, 0, 0, 1) => "Your drive is healthy".into(),
        (0, 0, 0, k) => format!("All {k} drives are healthy"),
        (0, 0, u, k) if u == k => "Nothing known about health yet".into(),
        (0, 0, u, k) => format!("{} healthy, {u} can't be told", s(k - u)),
        (0, w, ..) => format!("{} to keep an eye on", s(w)),
        (b, ..) => format!("{} in trouble. Back up now", s(b)),
    }
}

pub fn level(l: Level) -> (&'static str, &'static str) {
    match l {
        Level::BackUpNow => ("serious", "BACK UP NOW"),
        Level::Watch => ("problem", "KEEP AN EYE ON IT"),
        Level::Unknown => ("unknown", "CAN'T TELL"),
        Level::Good => ("fine", "HEALTHY"),
    }
}

impl Card {
    pub fn reading(&self) -> Option<&Reading> {
        if let Answer::Read(r) = &self.answer {
            Some(r)
        } else {
            None
        }
    }

    /// The name in Settings for what you typed in about this drive.
    pub fn key(&self) -> String {
        self.reading().map_or_else(|| format!("{} {}", self.drive.model, self.drive.serial), Reading::key)
    }

    pub fn rated(&self, s: &Settings) -> Option<f64> {
        s.rated.get(&self.key()).copied()
    }

    /// `NVMe SSD, 2 TB`
    pub fn about(&self) -> String {
        format!("{}, {}", self.drive.sort(), size(self.drive.size))
    }

    /// The four things people ask about, each with its value.
    pub fn facts(&self, s: &Settings) -> Vec<(&'static str, String)> {
        let Some(r) = self.reading() else { return vec![] };
        let mut v = vec![];
        if let Some(t) = r.temp {
            v.push(("Temperature", format!("{t} °C ({} °F)", fahrenheit(t))));
        }
        if let Some(h) = r.hours {
            v.push(("Switched on for", hours(h)));
        }
        if let Some(w) = r.written {
            v.push((
                "Written",
                match self.rated(s) {
                    Some(t) => format!("{} of {} TB rated", size(w), trim(t)),
                    None => size(w),
                },
            ));
        }
        if let Some(l) = self.life(s) {
            v.push(("Rated life used", format!("{l}%")));
        }
        v
    }

    /// The drive's own word comes first. With none, your rating and what was written.
    pub fn life(&self, s: &Settings) -> Option<u64> {
        let r = self.reading()?;
        r.used.or_else(|| Some((r.written? as f64 / (self.rated(s)? * 1e12) * 100.0).round() as u64))
    }

    /// All numbers, with what each one means: name, value, meaning.
    pub fn numbers(&self) -> Vec<(&'static str, String, &'static str)> {
        let Some(r) = self.reading() else { return vec![] };
        let mut v = vec![];
        let mut add = |name, n: Option<u64>, old: Option<u64>, unit: &str, what| {
            if let Some(n) = n {
                let was = old.filter(|o| *o != n).map(|o| format!(" (was {o})")).unwrap_or_default();
                v.push((name, format!("{n}{unit}{was}"), what));
            }
        };
        let b = self.before.as_ref();
        add(
            "Spots replaced",
            r.replaced,
            b.and_then(|b| b.replaced),
            "",
            "Bad spots the drive swapped for spare ones. 0 is best; growing is a warning.",
        );
        add("Spots unreadable now", r.unreadable, b.and_then(|b| b.unreadable), "", "Should be 0.");
        add("Unreadable in its own check", r.lost, b.and_then(|b| b.lost), "", "Should be 0.");
        let media = if r.kind == Kind::Nvme { "Media errors" } else { "Errors it couldn't correct" };
        add(media, r.reported, b.and_then(|b| b.reported), "", "Times it couldn't give data back intact. Should be 0.");
        add("Damaged on the way", r.cable, b.and_then(|b| b.cable), "", "Nearly always the cable. Only matters if it grows.");
        add("Spare space left", r.spare, None, "%", "What the drive has left to replace worn parts with.");
        add("Times started", r.starts, None, "", "How often it was switched on.");
        v
    }

    pub fn note(&self) -> Option<String> {
        let r = self.reading()?;
        self.old.then(|| format!("From {}", when(r.time)))
    }
}

pub fn trim(t: f64) -> String {
    format!("{t:.1}").trim_end_matches(".0").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(name: &str, serial: &str) -> Drive {
        Drive { name: name.into(), model: "M".into(), serial: serial.into(), size: 5, ..Default::default() }
    }
    fn r(serial: &str, time: u64, passed: bool) -> Reading {
        Reading { model: "M".into(), serial: serial.into(), passed: Some(passed), time, written: Some(300_000_000_000_000), ..Default::default() }
    }

    #[test]
    fn an_old_reading_says_it_is_old_and_trouble_comes_first() {
        let log = Log(vec![r("a", 100, true)]);
        let a: BTreeMap<_, _> = [("sda".to_string(), Answer::Asleep), ("sdb".into(), Answer::Read(r("b", 200, false)))].into();
        let c = cards(vec![d("sda", "a"), d("sdb", "b"), d("sdc", "c")], &Ok(a), &log);
        assert_eq!(
            c.iter().map(|c| (c.drive.name.as_str(), c.verdict.level, c.old)).collect::<Vec<_>>(),
            [("sdb", Level::BackUpNow, false), ("sda", Level::Good, true), ("sdc", Level::Unknown, false)]
        );
        assert_eq!(headline(&c), "1 drive in trouble. Back up now");
        assert_eq!(headline(&c[1..]), "1 drive healthy, 1 can't be told");
        let c = cards(vec![d("sda", "a"), d("sdb", "b")], &Err("no".into()), &log);
        assert!(c[0].old && !c[1].old && c[1].verdict.line == "no");
    }

    #[test]
    fn your_rating_fills_in_for_a_silent_drive() {
        let c = cards(vec![d("sda", "a")], &Ok([("sda".to_string(), Answer::Read(r("a", 9, true)))].into()), &Log::default());
        let mut s = Settings::default();
        assert_eq!(c[0].life(&s), None);
        s.rated.insert("M a".into(), 600.0);
        assert_eq!(c[0].life(&s), Some(50));
        assert!(c[0].facts(&s).contains(&("Written", "300 TB of 600 TB rated".into())));
    }
}
