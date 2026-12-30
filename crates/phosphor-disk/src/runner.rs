// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Asks the drives, and carries out a cleanup that a person agreed to: as root through
//! the helper, or as you.

use crate::demo;
use crate::settings::data_dir;
use crate::text::now;
use crate::view::{cards, Card};
use disk_core::cleanup::{self, Item, Job, Record};
use drive_health::history::FOLDER;
use drive_health::{drives, Answer, Host, Log, Real};
use serde_json::Value;
use std::collections::BTreeMap;
use std::process::{Command, Stdio};

pub const HELPER: &str = "/usr/libexec/phosphor-disk-helper";
const AGAIN: &str = "Reinstall it: sudo dnf reinstall phosphor-disk";

fn root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

/// Ask for permission and run one helper job. On a terminal the password question
/// appears right there, also without a desktop and over SSH.
fn helper(word: &str, terminal: bool) -> Result<Value, String> {
    match Command::new(HELPER).arg("version").stdin(Stdio::null()).output() {
        Ok(o) if String::from_utf8_lossy(&o.stdout).trim() == drive_health::VERSION => {}
        Ok(_) => return Err(format!("The part of Disk that has administrator rights is from another version. {AGAIN}")),
        Err(_) => return Err(format!("The part of Disk that has administrator rights isn't installed. {AGAIN}")),
    }
    let run = |first: Option<&str>| {
        let mut c = Command::new(first.unwrap_or(HELPER));
        if first == Some("pkexec") && !terminal {
            // Without a desktop to ask on, say so instead of waiting for a terminal nobody sees.
            c.arg("--disable-internal-agent");
        }
        if first.is_some() {
            c.arg(HELPER);
        }
        c.arg(word).stdin(if terminal { Stdio::inherit() } else { Stdio::null() }).stderr(Stdio::piped()).stdout(Stdio::piped());
        c.spawn().and_then(|c| c.wait_with_output())
    };
    let look = word == "read-health";
    let nothing = if look { "" } else { " Nothing was changed." };
    let mut asked_sudo = false;
    let mut o = run((!root()).then_some("pkexec"));
    // polkit itself can be what's broken; then sudo asks for the same password. But a
    // wrong password or a "no" is an answer, and sudo must not get a second chance at it.
    let broken = match &o {
        Err(_) => true,
        Ok(x) => x.status.code() == Some(127) && !refused(&String::from_utf8_lossy(&x.stderr)),
    };
    if !root() && terminal && broken {
        asked_sudo = true;
        eprintln!("The usual way to ask for permission doesn't work here, so sudo asks instead.");
        o = Command::new("sudo")
            .args(["--", HELPER, word])
            .stdin(Stdio::inherit())
            .stderr(Stdio::inherit())
            .stdout(Stdio::piped())
            .spawn()
            .and_then(|c| c.wait_with_output());
    }
    let o = o.map_err(|e| format!("Asking for permission didn't work: {e}"))?;
    let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
    match o.status.code() {
        Some(0) => serde_json::from_slice(&o.stdout).map_err(|_| "Disk's helper gave an answer that can't be read".to_string()),
        // sudo has already said on the terminal what was wrong.
        _ if asked_sudo && err.is_empty() => Err(format!("That didn't work.{nothing}")),
        Some(126) => Err(format!("You didn't give permission.{nothing}")),
        Some(127) if refused(&err) => Err(format!("The password wasn't accepted, or this account isn't allowed to do that.{nothing}")),
        Some(127) if look => Err("Permission to ask the drives couldn't be requested here. What's shown is from the last daily note.".into()),
        Some(127) => Err("Permission couldn't be asked for, so nothing was changed. The command shown can be run in a terminal instead.".into()),
        _ => Err(err.lines().last().unwrap_or("It stopped without saying why").trim_start_matches("phosphor-disk-helper: ").to_string()),
    }
}

/// pkexec says 127 both when permission is refused and when it couldn't ask.
fn refused(err: &str) -> bool {
    err.contains("Not authorized")
}

/// Every drive and how it's doing. The second value is what went wrong, if the drives
/// couldn't be asked and the log had to do.
pub fn look(terminal: bool) -> Result<(Vec<Card>, Option<String>), String> {
    if demo::on() {
        return Ok((demo::cards(), None));
    }
    let d = drives(&Real)?;
    let a: Result<BTreeMap<String, Answer>, String> =
        helper("read-health", terminal).and_then(|v| serde_json::from_value(v["drives"].clone()).map_err(|e| e.to_string()));
    let trouble = a.as_ref().err().cloned();
    let a = a.map_err(|_| "The drives couldn't be asked".to_string());
    Ok((cards(d, &a, &Log::load()), trouble))
}

/// What the terminal connector may do: look at the log, never ask for a password.
pub fn known() -> Result<Vec<Card>, String> {
    if demo::on() {
        return Ok(demo::cards());
    }
    Ok(cards(drives(&Real)?, &Err("Not read lately. The user can open Phosphor Disk to read it".into()), &Log::load()))
}

pub fn measure() -> Vec<Item> {
    if demo::on() {
        demo::items()
    } else {
        cleanup::measure(&Real)
    }
}

pub struct Done {
    pub worked: bool,
    pub freed: u64,
    pub output: String,
}

pub fn clean(job: Job, terminal: bool) -> Result<Done, String> {
    if demo::on() {
        return Err("This is the demo. Nothing is really cleaned up.".into());
    }
    if job.needs_root() {
        let v = helper(job.id(), terminal)?;
        return Ok(Done {
            worked: v["worked"].as_bool().unwrap_or(false),
            freed: v["freed"].as_u64().unwrap_or(0),
            output: v["output"].as_str().unwrap_or("").into(),
        });
    }
    let before = cleanup::now(job, &Real);
    let (command, o) = cleanup::perform(job, &Real)?;
    let freed = before.saturating_sub(cleanup::now(job, &Real));
    let r = Record { time: now(), uid: unsafe { libc::geteuid() }, job, command, worked: o.ok(), freed };
    note(&r);
    Ok(Done { worked: o.ok(), freed, output: o.both() })
}

fn note(r: &Record) {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let _ = std::fs::create_dir_all(data_dir());
    let f = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(data_dir().join("cleaned.jsonl"));
    if let (Ok(mut f), Ok(l)) = (f, serde_json::to_string(r)) {
        let _ = writeln!(f, "{l}");
    }
}

/// Everything that was cleaned, newest first.
pub fn cleaned() -> Vec<Record> {
    if demo::on() {
        return vec![];
    }
    let mut v: Vec<Record> = [format!("{FOLDER}/cleaned.jsonl").into(), data_dir().join("cleaned.jsonl")]
        .iter()
        .filter_map(|p: &std::path::PathBuf| std::fs::read_to_string(p).ok())
        .flat_map(|t| t.lines().filter_map(|l| serde_json::from_str(l).ok()).collect::<Vec<Record>>())
        .collect();
    v.sort_by_key(|r| std::cmp::Reverse(r.time));
    v
}

/// Is the daily reading switched on? `None`: this PC can't say.
pub fn logging() -> Option<bool> {
    let o = Real.run(&["systemctl", "is-enabled", "phosphor-disk-log.timer"]).ok()?;
    match o.out.trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    }
}

pub fn set_logging(on: bool, terminal: bool) -> Result<(), String> {
    if demo::on() {
        return Err("This is the demo. Nothing is changed.".into());
    }
    helper(if on { "log-on" } else { "log-off" }, terminal).map(drop)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_refusal_is_not_a_breakdown() {
        assert!(super::refused("Error executing command as another user: Not authorized\n\nThis incident has been reported."));
        assert!(!super::refused("Error executing command as another user: No authentication agent found."));
    }
}
