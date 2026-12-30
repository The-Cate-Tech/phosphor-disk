// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! `phosphor-disk` in the terminal. Links no GTK, so it works on a server too.

use disk_core::cleanup::{Job, Risk};
use disk_core::space::{drive, scan, Progress};
use drive_health::{count, size, Level};
use phosphor_disk::settings::Settings;
use phosphor_disk::text::{tame, when, wrap};
use phosphor_disk::view::{headline, level, Card};
use phosphor_disk::{connector, demo, runner, selftest, window, VERSION};
use std::io::{IsTerminal, Write};
use std::path::Path;

const HELP: &str = "Phosphor Disk: drive health, what's using space, and cleanup that asks first

  phosphor-disk                 open the window (without a desktop: the drive list)
  phosphor-disk drives          every drive and how it's doing
  phosphor-disk drive NAME      everything about one drive, for example sda
  phosphor-disk rate NAME TB    note how many terabytes the maker rates it for (0: forget)
  phosphor-disk space [FOLDER]  what's biggest in a folder (your home folder if left out)
  phosphor-disk cleanup         what could go, and how much that frees
  phosphor-disk clean JOB       do one of those, after asking you
  phosphor-disk cleaned         what was cleaned before
  phosphor-disk log [on|off]    note drive health once a day, also when Disk isn't open
  phosphor-disk link [on|off]   let Phosphor Local AI read the drive and cleanup lists

  --selftest  --tool-schema  --version  --help

Exit code: 0 fine, 1 something needs attention or didn't work, 2 not understood.";

fn main() {
    // `phosphor-disk drives | head` should end quietly.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };
    let a: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    let r = match &a[..] {
        [] => open(),
        ["drives"] => drives(),
        ["drive", n] => one(n),
        ["rate", n, tb] => rate(n, tb),
        ["space"] => space(&std::env::var("HOME").unwrap_or("/".into())),
        ["space", f] => space(f),
        ["cleanup"] => cleanup(),
        ["clean", j] => clean(j),
        ["cleaned"] => cleaned(),
        ["log"] => {
            println!("{}", log_state());
            Ok(0)
        }
        ["log", s @ ("on" | "off")] => runner::set_logging(*s == "on", true).map(|_| {
            println!("{}", log_state());
            0
        }),
        ["link"] => {
            println!("Phosphor Link is {}.", if Settings::load().link { "on" } else { "off" });
            Ok(0)
        }
        ["link", s @ ("on" | "off")] => link(*s == "on"),
        ["call", tool] | ["call", tool, _] => {
            let r = connector::call(tool);
            let code = i32::from(r.is_err());
            println!(
                "{}",
                match r {
                    Ok(v) => serde_json::json!({ "ok": true, "result": v }),
                    Err(e) => serde_json::json!({ "ok": false, "error": e }),
                }
            );
            Ok(code)
        }
        ["--tool-schema"] => {
            println!("{}", serde_json::to_string_pretty(&connector::schema()).unwrap_or_default());
            Ok(0)
        }
        ["--selftest"] => Ok(selftest::run()),
        ["--version" | "-V"] => {
            println!("Phosphor Disk {VERSION}");
            Ok(0)
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            Ok(0)
        }
        _ => {
            eprintln!("That's not something Disk knows. phosphor-disk --help lists what it does.");
            Ok(2)
        }
    };
    std::process::exit(r.unwrap_or_else(|e| {
        eprintln!("{e}");
        1
    }));
}

type Code = Result<i32, String>;

fn color(class: &str, t: &str) -> String {
    if !std::io::stdout().is_terminal() || std::env::var_os("NO_COLOR").is_some() {
        return t.into();
    }
    let c = match class {
        "serious" => "1;31",
        "problem" => "1;33",
        "fine" => "32",
        _ => "2",
    };
    format!("\x1b[{c}m{t}\x1b[0m")
}

fn open() -> Code {
    use std::os::unix::process::CommandExt;
    match window() {
        Some(w) => Err(format!("The window didn't start: {}", std::process::Command::new(w).exec())),
        None => drives(),
    }
}

fn look() -> Result<Vec<Card>, String> {
    let (c, trouble) = runner::look(std::io::stdin().is_terminal())?;
    if let Some(t) = trouble {
        eprintln!("{t}\n");
    }
    Ok(c)
}

fn drives() -> Code {
    let cards = look()?;
    let s = Settings::load();
    println!("{}\n", headline(&cards));
    for c in &cards {
        let (class, word) = level(c.verdict.level);
        println!("{}  {}  ({})", color(class, word), tame(&c.drive.title()), c.drive.name);
        println!("  {}. {}", c.about(), tame(&c.drive.role()));
        if c.verdict.level != Level::Good {
            print!("{}", wrap(&tame(&c.verdict.line), 78, "  "));
        }
        let f: Vec<String> = c.facts(&s).into_iter().map(|(k, v)| format!("{k}: {v}")).collect();
        if !f.is_empty() {
            println!("  {}", f.join(", "));
        }
        if let Some((u, t)) = c.drive.space() {
            println!("  {} of {} used", size(u), size(t));
        }
        if let Some(n) = c.note() {
            println!("  {n}");
        }
        println!();
    }
    println!("More about one: phosphor-disk drive NAME");
    Ok(i32::from(cards.iter().any(|c| c.verdict.level <= Level::Watch)))
}

fn find(cards: Vec<Card>, name: &str) -> Result<Card, String> {
    let n = name.trim_start_matches("/dev/");
    let names: Vec<String> = cards.iter().map(|c| c.drive.name.clone()).collect();
    cards.into_iter().find(|c| c.drive.name == n).ok_or(format!("There's no drive {}. There is: {}", tame(n), names.join(", ")))
}

fn one(name: &str) -> Code {
    let c = find(look()?, name)?;
    let (class, word) = level(c.verdict.level);
    println!("{}  ({})\n{}. {}\n", tame(&c.drive.title()), c.drive.path, c.about(), tame(&c.drive.role()));
    if c.verdict.level == Level::Good {
        println!("{}", color(class, word));
    } else {
        println!("{}  {}", color(class, word), tame(&c.verdict.line));
    }
    for n in &c.verdict.notes {
        println!("\n{}", tame(&n.title));
        print!("{}", wrap(n.what.as_str(), 78, "  "));
    }
    println!();
    for (k, v) in c.facts(&Settings::load()) {
        println!("{k:<28} {v}");
    }
    for (k, v, what) in c.numbers() {
        println!("{k:<28} {v:<12} {what}");
    }
    if let Some(n) = c.note() {
        println!("\n{n}");
    }
    for v in &c.drive.volumes {
        let used = match (v.used, v.room) {
            (Some(u), Some(r)) => format!("{} of {} used", size(u), size(r)),
            _ => size(v.size),
        };
        let with = if v.with.is_empty() { String::new() } else { format!(", spread over {} too", v.with.join(" and ")) };
        println!("\n{}: {} {used}{with}", tame(&v.name), tame(&v.at.join(", ")));
    }
    Ok(i32::from(c.verdict.level <= Level::Watch))
}

fn rate(name: &str, tb: &str) -> Code {
    let n: f64 = tb
        .trim_end_matches("TB")
        .trim()
        .parse()
        .ok()
        .filter(|n: &f64| (0.0..=1e6).contains(n))
        .ok_or("Give the rating as a number of terabytes, like 600")?;
    let c = find(runner::known()?, name)?;
    let mut s = Settings::load();
    if n == 0.0 {
        s.rated.remove(&c.key());
        println!("Forgotten.");
    } else {
        s.rated.insert(c.key(), n);
        println!("{} is rated for {} TB.", tame(&c.drive.title()), phosphor_disk::view::trim(n));
    }
    s.save();
    Ok(0)
}

fn space(folder: &str) -> Code {
    let at = Path::new(folder);
    let s = if demo::on() { demo::space(at) } else { scan(at, &Progress::default())?.ok_or("Stopped")? };
    println!("{}: {} in {} files\n", tame(&s.root.to_string_lossy()), size(s.tree.size), count(s.tree.files));
    for n in s.tree.children.iter().take(20) {
        let part = n.size as f64 / s.tree.size.max(1) as f64;
        println!(
            "{:>8}  {:<20}  {}{}",
            size(n.size),
            "#".repeat((part * 20.0).round() as usize),
            tame(&n.name),
            if n.children.is_empty() { "" } else { "/" }
        );
    }
    if s.tree.children.len() > 20 {
        println!("{:>8}  and {} more", "", s.tree.children.len() - 20);
    }
    if s.closed > 0 {
        println!(
            "\n{} couldn't be looked into with your account, so {} not counted.",
            folders(s.closed),
            if s.closed == 1 { "it's" } else { "they're" }
        );
    }
    if let Some((_, free, all)) = drive(&s.root) {
        println!("\nIts drive has {} free of {}.", size(free), size(all));
    }
    Ok(0)
}

fn folders(n: u64) -> String {
    if n == 1 {
        "1 folder".into()
    } else {
        format!("{} folders", count(n))
    }
}

fn cleanup() -> Code {
    let items = runner::measure();
    for i in &items {
        let how = match &i.frees {
            Ok(0) => "nothing to clean".into(),
            Ok(n) => format!("about {}", size(*n)),
            Err(e) => format!("can't tell: {e}"),
        };
        println!("{}: {how}", i.job.title());
        if i.something() {
            print!("{}{}", wrap(i.job.what(), 78, "  "), wrap(i.job.lasting(), 78, "  "));
            if !i.names.is_empty() {
                println!("  {}", tame(&i.names.join(", ")));
            }
            println!("  {}\n  To do it: phosphor-disk clean {}", i.line, i.job.id());
        }
        println!();
    }
    Ok(0)
}

fn clean(id: &str) -> Code {
    let Some(job) = Job::from_id(id) else {
        return Err(format!("There's no cleanup called {}. phosphor-disk cleanup lists them.", tame(id)));
    };
    let i = runner::measure().into_iter().find(|i| i.job == job).ok_or("That can't be measured")?;
    if !i.something() {
        println!("{}: nothing to clean.", job.title());
        return Ok(0);
    }
    // No --yes on purpose: a person reads this and answers (D6).
    if !std::io::stdin().is_terminal() {
        return Err("Disk asks before it deletes anything, so this needs a terminal.".into());
    }
    println!("{}: about {}", job.title(), size(*i.frees.as_ref().unwrap_or(&0)));
    print!("{}{}", wrap(job.what(), 78, "  "), wrap(job.lasting(), 78, "  "));
    print!("{}", wrap(&format!("This runs: {}", i.line), 78, "  "));
    let word = if job.risk() == Risk::Yours { "delete" } else { "yes" };
    print!("\nType {word} to go ahead: ");
    let _ = std::io::stdout().flush();
    let mut t = String::new();
    let _ = std::io::stdin().read_line(&mut t);
    if t.trim().to_lowercase() != word {
        println!("Nothing was changed.");
        return Ok(0);
    }
    let d = runner::clean(job, true)?;
    if d.worked {
        println!("Done. {} freed.", size(d.freed));
        Ok(0)
    } else {
        Err(format!("It reported an error:\n{}", tame(d.output.trim())))
    }
}

fn cleaned() -> Code {
    let v = runner::cleaned();
    if v.is_empty() {
        println!("Nothing yet.");
    }
    for r in v {
        println!("{}  {}, {}", when(r.time), r.job.title(), if r.worked { format!("{} freed", size(r.freed)) } else { "reported an error".into() });
    }
    Ok(0)
}

fn log_state() -> &'static str {
    match runner::logging() {
        Some(true) => "Drive health is noted once a day.",
        Some(false) => "Drive health isn't noted daily. Without that, Disk can't see what grows.",
        None => "This PC can't say whether drive health is noted daily.",
    }
}

fn link(on: bool) -> Code {
    // A program that a model runs has no terminal, so it can't switch this on for itself.
    if on && !std::io::stdin().is_terminal() {
        return Err("Only a person at a terminal, or in Disk's Settings, can switch this on.".into());
    }
    let mut s = Settings::load();
    s.link = on;
    s.save();
    println!(
        "Phosphor Link is {}.",
        if on { "on. Phosphor Local AI can read the drive list and the cleanup list, and change nothing" } else { "off" }
    );
    Ok(0)
}
