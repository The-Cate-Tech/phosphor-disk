// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `--selftest`: does this copy work here? Changes nothing on the PC, needs no network.

use crate::{connector, demo, view};
use disk_core::cleanup::{measure, Job, Risk, JOBS};
use disk_core::space::{scan, Progress};
use disk_core::treemap::{layout, Rect};
use drive_health::host::Fake;
use drive_health::{drives, smart, Answer, Level, Real};

pub fn run() -> i32 {
    let mut bad = 0;
    let mut say = |name: &str, ok: bool| {
        println!("{} {name}", if ok { "ok  " } else { "FAIL" });
        bad += i32::from(!ok);
    };
    say("the list of drives can be read", drives(&Real).is_ok());
    say("a PC that can't be read is an error, not an empty list", drives(&Fake::new()).is_err());
    say("a silent drive is never called healthy", matches!(smart::parse("{}", 0), Answer::No(_)));
    say("trouble comes first", demo::cards().first().is_some_and(|c| c.verdict.level == Level::BackUpNow));
    say("all cleanup jobs can be measured", measure(&Real).len() == JOBS.len());
    say("your files are never deleted as root", JOBS.iter().all(|j| !(j.needs_root() && j.risk() == Risk::Yours)));
    say("unknown jobs are refused", Job::from_id("format-drive").is_none());
    let s = scan(std::path::Path::new("/usr/share"), &Progress::default());
    say("a folder can be measured", s.is_ok_and(|s| s.is_some_and(|s| s.tree.size > 0)));
    let r = layout(&[6, 3, 1], Rect { x: 0.0, y: 0.0, w: 100.0, h: 50.0 });
    say("the map's areas match the sizes", (r[0].w * r[0].h - 3000.0).abs() < 1.0);
    say("the connector offers two questions and no actions", connector::schema().as_array().is_some_and(|a| a.len() == 2));
    say("a headline for no drives", view::headline(&[]) == "No drives found");
    println!("{}", if bad == 0 { "Everything works." } else { "Something doesn't work here." });
    i32::from(bad > 0)
}
