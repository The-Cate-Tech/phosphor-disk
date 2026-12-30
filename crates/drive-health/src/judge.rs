// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! From numbers to words. Fixed rules, no model, no score: every note says which number
//! it comes from, and "can't tell" is never shown as "healthy".

use crate::smart::{Answer, Kind, Reading};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    BackUpNow,
    Watch,
    Unknown,
    Good,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Note {
    pub level: Level,
    pub title: String,
    pub what: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Verdict {
    pub level: Level,
    /// One line for the list.
    pub line: String,
    pub notes: Vec<Note>,
}

fn many(n: u64, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// Hotter than this, in °C, is hotter than drives of its kind are usually built for.
fn too_hot(k: Kind) -> i64 {
    match k {
        Kind::Hdd => 55,
        Kind::Ssd => 70,
        Kind::Nvme => 80,
    }
}

/// `before`: an older reading of the same drive, to see what has grown.
pub fn judge(a: &Answer, before: Option<&Reading>) -> Verdict {
    let r = match a {
        Answer::Read(r) => r,
        Answer::Asleep => {
            return Verdict { level: Level::Unknown, line: "Asleep. Disk doesn't wake a drive just to look at it".into(), notes: vec![] }
        }
        Answer::No(why) => return Verdict { level: Level::Unknown, line: why.clone(), notes: vec![] },
    };
    let mut notes = vec![];
    let mut say = |level: Level, title: String, what: &str| notes.push(Note { level, title, what: what.into() });
    use Level::*;
    let since = |n: u64, old: Option<u64>| match old {
        Some(o) if n > o => format!(", up from {o}"),
        _ => String::new(),
    };
    let grew = |n: Option<u64>, f: fn(&Reading) -> Option<u64>| matches!((n, before.and_then(f)), (Some(n), Some(o)) if n > o);

    if r.passed == Some(false) {
        say(BackUpNow, "The drive says it's failing".into(), "Its own check failed. Drives that say this often stop working soon after. Copy everything that matters to another drive today, then replace this one.");
    }
    if !r.below.is_empty() {
        say(
            BackUpNow,
            format!("Below the maker's own limit: {}", r.below.join(", ")),
            "The company that made the drive set this limit as the point where it expects a failure. Copy what matters to another drive now.",
        );
    }
    if let Some(n) = r.unreadable.filter(|n| *n > 0) {
        let title = format!("{} can't be read right now{}", many(n, "spot", "spots"), since(n, before.and_then(|b| b.unreadable)));
        // Some SSDs (Crucial's MX500 is known for it) show 1 here for a moment and take it back.
        if r.kind == Kind::Ssd {
            say(Watch, title, "On a hard drive this would be serious. Some SSDs show it for a moment and then take it back, without anything being wrong. Look again tomorrow. If it's still there, make sure you have a backup.");
        } else {
            say(BackUpNow, title, "Whatever is stored there may be lost, and more spots often follow. Copy what matters to another drive first. Sometimes this clears up when the drive writes there again.");
        }
    }
    if let Some(n) = r.lost.filter(|n| *n > 0 && r.unreadable.unwrap_or(0) == 0) {
        let g = grew(r.lost, |b| b.lost);
        say(
            if g { BackUpNow } else { Watch },
            format!("The drive once found {} it couldn't read{}", many(n, "spot", "spots"), since(n, before.and_then(|b| b.lost))),
            "Found by the drive's own check. An old, steady number is less of a worry than one that grows. Keep a backup.",
        );
    }
    if let Some(n) = r.replaced.filter(|n| *n > 0) {
        if grew(r.replaced, |b| b.replaced) {
            say(
                BackUpNow,
                format!("{} replaced{}", many(n, "worn-out spot", "worn-out spots"), since(n, before.and_then(|b| b.replaced))),
                "The drive swaps bad spots for spare ones. A number that grows means it's wearing out. Copy what matters to another drive now.",
            );
        } else {
            say(Watch, format!("{} replaced", many(n, "worn-out spot", "worn-out spots")), "The drive swapped bad spots for spare ones. A few that stay the same for months are usually fine. A number that grows is a warning, and Disk watches for that.");
        }
    }
    if let Some(n) = r.reported.filter(|n| *n > 0) {
        let g = grew(r.reported, |b| b.reported);
        say(
            if g { BackUpNow } else { Watch },
            format!("{} the drive couldn't correct{}", many(n, "error", "errors"), since(n, before.and_then(|b| b.reported))),
            "At some point the drive was asked for data and couldn't give it back intact. Keep a backup, and watch whether it grows.",
        );
    }
    if r.kind == Kind::Nvme {
        let w = r.warning;
        if w & 1 != 0 || matches!((r.spare, r.spare_min), (Some(s), Some(m)) if m > 0 && s < m) {
            say(BackUpNow, format!("Almost out of spare space ({}% left)", r.spare.unwrap_or(0)), "The drive replaces worn-out parts from a reserve, and that's nearly used up. Copy what matters to another drive and replace this one.");
        }
        if w & 4 != 0 {
            say(
                BackUpNow,
                "The drive says it can't be relied on any more".into(),
                "It reports too many errors inside itself. Copy what matters to another drive now.",
            );
        }
        if w & 8 != 0 {
            say(
                BackUpNow,
                "The drive has locked itself: it can be read, not written".into(),
                "It does this at the end of its life to protect what's there. Copy everything to a new drive.",
            );
        }
        if w & 16 != 0 {
            say(
                Watch,
                "Its protection against power cuts has failed".into(),
                "A sudden power cut could lose the newest files. Shut the PC down normally and keep a backup.",
            );
        }
    }
    if let Some(u) = r.used.filter(|u| *u >= 90) {
        let what = "Based on how much it was built to write. Many drives go on well past this, but the maker no longer promises it. Plan a replacement, and keep a backup.";
        say(Watch, if u >= 100 { "Past its rated life".into() } else { format!("{u}% of its rated life is used") }, what);
    }
    if let Some(n) = r.cable.filter(|_| grew(r.cable, |b| b.cable)) {
        say(
            Watch,
            format!("Data got damaged on the way to the PC{}", since(n, before.and_then(|b| b.cable))),
            "The drive noticed and sent it again. That's nearly always the cable, not the drive. Shut the PC down, then push the cable in firmly at both ends or replace it.",
        );
    }
    if let Some(t) = r.temp.filter(|t| *t >= too_hot(r.kind) || (r.kind == Kind::Nvme && r.warning & 2 != 0)) {
        say(Watch, format!("It's hot: {t} °C ({} °F)", fahrenheit(t)), "Heat wears drives out and slows them down. Check that air can get to it.");
    }
    notes.sort_by_key(|n| n.level);
    let level = match notes.first() {
        Some(n) => n.level,
        // Numbers without the drive's own yes aren't enough to call it healthy.
        None if r.passed.is_none() => Unknown,
        None => Good,
    };
    let line = match (&notes.first(), level) {
        (Some(n), _) => n.title.clone(),
        (None, Unknown) => "The drive gives numbers, but no verdict of its own".into(),
        _ => "Healthy".into(),
    };
    Verdict { level, line, notes }
}

pub fn fahrenheit(c: i64) -> i64 {
    (c as f64 * 1.8 + 32.0).round() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fine(kind: Kind) -> Reading {
        Reading {
            kind,
            passed: Some(true),
            temp: Some(35),
            replaced: Some(0),
            unreadable: Some(0),
            lost: Some(0),
            cable: Some(4),
            used: Some(3),
            ..Default::default()
        }
    }
    fn at(r: &Reading, b: Option<&Reading>) -> Level {
        judge(&Answer::Read(r.clone()), b).level
    }

    #[test]
    fn healthy_only_when_the_drive_says_so() {
        for k in [Kind::Hdd, Kind::Ssd, Kind::Nvme] {
            assert_eq!(at(&fine(k), None), Level::Good);
        }
        assert_eq!(at(&Reading { passed: None, ..fine(Kind::Hdd) }, None), Level::Unknown);
        for a in [Answer::Asleep, Answer::No("x".into())] {
            assert_eq!(judge(&a, None).level, Level::Unknown);
        }
    }

    #[test]
    fn steady_is_watched_and_growing_is_urgent() {
        let r = Reading { replaced: Some(3), ..fine(Kind::Hdd) };
        assert_eq!((at(&r, None), at(&r, Some(&r))), (Level::Watch, Level::Watch));
        let v = judge(&Answer::Read(r.clone()), Some(&fine(Kind::Hdd)));
        assert_eq!((v.level, v.line.as_str()), (Level::BackUpNow, "3 worn-out spots replaced, up from 0"));
        // A drive that never gave the number before hasn't grown.
        assert_eq!(at(&r, Some(&Reading { replaced: None, ..fine(Kind::Hdd) })), Level::Watch);
    }

    #[test]
    fn the_serious_ones() {
        let f = fine(Kind::Nvme);
        for r in [
            Reading { passed: Some(false), ..f.clone() },
            Reading { unreadable: Some(1), ..f.clone() },
            Reading { below: vec!["Spin Up Time".into()], ..f.clone() },
            Reading { spare: Some(4), spare_min: Some(10), ..f.clone() },
            Reading { warning: 4, ..f.clone() },
            Reading { warning: 8, ..f.clone() },
        ] {
            assert_eq!(at(&r, None), Level::BackUpNow, "{r:?}");
        }
        for r in [
            Reading { used: Some(100), ..f.clone() },
            Reading { temp: Some(81), ..f.clone() },
            Reading { warning: 2, ..f.clone() },
            Reading { warning: 16, ..f.clone() },
        ] {
            assert_eq!(at(&r, None), Level::Watch, "{r:?}");
        }
    }

    #[test]
    fn a_flicker_on_an_ssd_is_no_alarm() {
        assert_eq!(at(&Reading { unreadable: Some(1), ..fine(Kind::Ssd) }, None), Level::Watch);
        assert_eq!(at(&Reading { unreadable: Some(1), ..fine(Kind::Hdd) }, None), Level::BackUpNow);
    }

    #[test]
    fn old_cable_trouble_is_old() {
        let f = fine(Kind::Hdd);
        assert_eq!(at(&f, Some(&f)), Level::Good);
        assert_eq!(at(&Reading { cable: Some(5), ..f.clone() }, Some(&f)), Level::Watch);
    }
}
