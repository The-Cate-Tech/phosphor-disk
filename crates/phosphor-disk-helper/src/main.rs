// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The part of Phosphor Disk that runs as root. It knows seven words and takes nothing
//! else: no file names, no drive names, no commands (D16). The daily timer starts the
//! same program with the word `log`.

use disk_core::cleanup::{self, Job, Record};
use drive_health::history::{Log, FOLDER};
use drive_health::{drives, smart, Answer, Host, Reading, Real};
use serde_json::{json, Map, Value};
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::process::ExitCode;

/// Every word that polkit has its own action for.
const WORDS: [&str; 6] = ["read-health", "clear-package-cache", "trim-log", "remove-old-kernels", "log-on", "log-off"];
const TIMER: &str = "phosphor-disk-log.timer";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let r = match &args[..] {
        [w] if w == "version" => {
            println!("{}", drive_health::VERSION);
            return ExitCode::SUCCESS;
        }
        [w] if w == "log" || WORDS.contains(&w.as_str()) => go(w),
        _ => Err("this isn't something Phosphor Disk does".into()),
    };
    match r {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("phosphor-disk-helper: {e}");
            ExitCode::FAILURE
        }
    }
}

fn go(word: &str) -> Result<Value, String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this part needs administrator rights. Phosphor Disk starts it when it's needed".into());
    }
    // Who asked, for the notes. Then nothing of the caller's surroundings is kept.
    let uid = ["PKEXEC_UID", "SUDO_UID"].iter().find_map(|v| std::env::var(v).ok()?.parse().ok()).unwrap_or(0);
    let names: Vec<_> = std::env::vars_os().map(|v| v.0).collect();
    names.into_iter().for_each(|n| std::env::remove_var(n));
    std::env::set_var("PATH", drive_health::host::PATH);
    std::env::set_var("LC_ALL", "C.UTF-8");
    std::env::set_var("HOME", "/root");
    std::env::set_current_dir("/").map_err(|e| e.to_string())?;
    unsafe {
        libc::umask(0o022);
        // Closing the window or pressing Ctrl+C must not cut a package change in half.
        libc::signal(libc::SIGINT, libc::SIG_IGN);
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
    }
    match word {
        "read-health" => read(timer_on()),
        "log" => read(true),
        "log-on" | "log-off" => {
            let verb = if word == "log-on" { "enable" } else { "disable" };
            let o = Real.run(&["systemctl", verb, "--now", TIMER]).map_err(|e| format!("systemctl {e}"))?;
            if o.ok() {
                Ok(json!({ "worked": true }))
            } else {
                Err(o.both().trim().lines().last().unwrap_or("systemctl reported an error").into())
            }
        }
        w => clean(Job::from_id(w).filter(|j| j.needs_root()).ok_or("no such job")?, uid),
    }
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn timer_on() -> bool {
    Real.run(&["systemctl", "is-enabled", TIMER]).is_ok_and(|o| o.ok())
}

/// Ask every drive how it is. One after another, so several slow ones can't pile up.
fn read(note: bool) -> Result<Value, String> {
    let _lock = lock("health")?;
    let time = now();
    let mut out = Map::new();
    let mut good: Vec<Reading> = vec![];
    for d in drives(&Real)? {
        let a = smart::ask(&Real, &d.path, time);
        if let Answer::Read(r) = &a {
            good.push(r.clone());
        }
        out.insert(d.name, serde_json::to_value(a).map_err(|e| e.to_string())?);
    }
    if note {
        let mut log = Log::load();
        if log.add(&good, time) {
            // Reading worked; not being able to write it down is worth saying, not worth hiding the answer.
            if let Err(e) = whole(&format!("{FOLDER}/health.jsonl"), &log.write()) {
                eprintln!("phosphor-disk-helper: today's readings couldn't be saved: {e}");
            }
        }
    }
    Ok(json!({ "drives": out }))
}

fn clean(job: Job, uid: u32) -> Result<Value, String> {
    let _lock = lock("cleanup")?;
    let before = cleanup::now(job, &Real);
    let (command, o) = cleanup::perform(job, &Real)?;
    let freed = before.saturating_sub(cleanup::now(job, &Real));
    let r = Record { time: now(), uid, job, command, worked: o.ok(), freed };
    let line = serde_json::to_string(&r).map_err(|e| e.to_string())? + "\n";
    let f = OpenOptions::new().create(true).append(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(format!("{FOLDER}/cleaned.jsonl"));
    if let Err(e) = f.and_then(|mut f| f.write_all(line.as_bytes())) {
        eprintln!("phosphor-disk-helper: it's done, but couldn't be written down: {e}");
    }
    Ok(json!({ "worked": o.ok(), "freed": freed, "output": o.both() }))
}

/// Two at once would undo each other's notes.
fn lock(name: &str) -> Result<File, String> {
    let _ = DirBuilder::new().mode(0o755).create(FOLDER);
    let f =
        OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(format!("{FOLDER}/{name}.lock"));
    let f = f.map_err(|e| format!("{FOLDER} can't be written to: {e}"))?;
    // Reading is quick, so wait for it. Cleaning can take minutes.
    let how = if name == "health" { libc::LOCK_EX } else { libc::LOCK_EX | libc::LOCK_NB };
    if unsafe { libc::flock(f.as_raw_fd(), how) } != 0 {
        return Err("Disk is still busy cleaning up. Wait for it to finish".into());
    }
    Ok(f)
}

/// Whole or not at all.
fn whole(path: &str, text: &str) -> std::io::Result<()> {
    let new = format!("{path}.new");
    let _ = std::fs::remove_file(&new);
    let mut f = OpenOptions::new().create_new(true).write(true).mode(0o644).custom_flags(libc::O_NOFOLLOW).open(&new)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(new, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_has_its_own_permission() {
        let p = include_str!("../../../data/io.github.the_cate_tech.PhosphorDisk.policy");
        for w in WORDS {
            assert!(p.contains(&format!("<action id=\"io.github.the_cate_tech.PhosphorDisk.{w}\">")), "{w}");
            assert!(p.contains(&format!("exec.argv1\">{w}<")), "{w}");
        }
        assert_eq!(p.matches("<action id=").count(), WORDS.len());
        // Only looking is free, and only for the person sitting at the PC.
        assert_eq!(p.matches(">yes<").count(), 1);
        let look = p.split("<action id=").find(|a| a.contains("PhosphorDisk.read-health")).unwrap();
        assert!(look.contains("<allow_active>yes<"));
        for j in cleanup::JOBS {
            assert_eq!(j.needs_root(), WORDS.contains(&j.id()), "{j:?}");
        }
    }
}
