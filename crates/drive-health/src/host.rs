// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The PC, as the checks see it. Tests swap in a made-up one, so a black screen or
//! a dying disk can be checked without having either.

use std::collections::HashMap;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Out {
    /// `None`: ended by a signal.
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

impl Out {
    pub fn ok(&self) -> bool {
        self.code == Some(0)
    }
    pub fn both(&self) -> String {
        format!("{}{}", self.out, self.err)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fail {
    Missing,
    /// Broken PCs hang; a tool that doesn't answer is stopped.
    Slow,
    Other(String),
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fail::Missing => f.write_str("isn't installed"),
            Fail::Slow => f.write_str("didn't answer in time"),
            Fail::Other(e) => f.write_str(e),
        }
    }
}

pub trait Host: Send + Sync {
    fn run(&self, argv: &[&str]) -> Result<Out, Fail>;
    fn read(&self, path: &str) -> Option<String>;
    /// Names in a folder. `None`: it isn't there or can't be read.
    fn list(&self, path: &str) -> Option<Vec<String>>;
    fn link(&self, path: &str) -> Option<String>;
    /// Follows links.
    fn exists(&self, path: &str) -> bool;
    /// Size and owner. Follows no links.
    fn stat(&self, path: &str) -> Option<(u64, u32)>;
    fn var(&self, name: &str) -> Option<String>;
    fn uid(&self) -> u32;

    /// Standard output of a command that worked.
    fn text(&self, argv: &[&str]) -> Option<String> {
        self.run(argv).ok().filter(Out::ok).map(|o| o.out)
    }
}

const LIMIT: Duration = Duration::from_secs(25);
const MOST: usize = 24 << 20;

pub struct Real;

/// Run with a time limit, no input, English output and a fixed search path.
pub fn run_for(argv: &[&str], limit: Duration) -> Result<Out, Fail> {
    let mut c = Command::new(argv[0]);
    c.args(&argv[1..]).env("LC_ALL", "C.UTF-8").env("LANGUAGE", "C").env("PATH", PATH).env("SYSTEMD_PAGER", "").env("SYSTEMD_COLORS", "0");
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0);
    let mut child = c.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { Fail::Missing } else { Fail::Other(e.to_string()) })?;
    fn soak(mut r: impl Read + Send + 'static) -> std::sync::mpsc::Receiver<Vec<u8>> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut kept, mut buf) = (Vec::new(), [0u8; 65536]);
            while let Ok(n) = r.read(&mut buf) {
                if n == 0 {
                    break;
                }
                // Keep emptying the pipe past the limit, so the tool can finish.
                if kept.len() < MOST {
                    kept.extend_from_slice(&buf[..n]);
                }
            }
            let _ = tx.send(kept);
        });
        rx
    }
    let (o, e) = (soak(child.stdout.take().unwrap()), soak(child.stderr.take().unwrap()));
    let end = Instant::now() + limit;
    let kill = |id: u32| unsafe {
        libc::kill(-(id as i32), libc::SIGKILL);
    };
    let mut nap = 1;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() >= end => {
                kill(child.id());
                // A process stuck on a dead disk can't even be killed: don't wait for it here.
                std::thread::spawn(move || child.wait());
                return Err(Fail::Slow);
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(nap)),
            Err(e) => return Err(Fail::Other(e.to_string())),
        }
        nap = (nap * 2).min(40);
    };
    // Something it left running may hold the pipe open.
    let grace = Duration::from_secs(3);
    let take = |r: std::sync::mpsc::Receiver<Vec<u8>>| r.recv_timeout(grace).map(|b| String::from_utf8_lossy(&b).into_owned());
    match (take(o), take(e)) {
        (Ok(out), Ok(err)) => Ok(Out { code: status.code(), out, err }),
        _ => Err(Fail::Slow),
    }
}

pub const PATH: &str = "/usr/sbin:/usr/bin:/sbin:/bin";

impl Host for Real {
    fn run(&self, argv: &[&str]) -> Result<Out, Fail> {
        run_for(argv, LIMIT)
    }
    fn read(&self, path: &str) -> Option<String> {
        let mut b = Vec::new();
        std::fs::File::open(path).ok()?.take(MOST as u64).read_to_end(&mut b).ok()?;
        Some(String::from_utf8_lossy(&b).into_owned())
    }
    fn list(&self, path: &str) -> Option<Vec<String>> {
        let mut v: Vec<String> = std::fs::read_dir(path).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        Some(v)
    }
    fn link(&self, path: &str) -> Option<String> {
        std::fs::read_link(path).ok().map(|p| p.to_string_lossy().into_owned())
    }
    fn exists(&self, path: &str) -> bool {
        std::path::Path::new(path).exists()
    }
    fn stat(&self, path: &str) -> Option<(u64, u32)> {
        std::fs::symlink_metadata(path).ok().map(|m| (m.len(), m.uid()))
    }
    fn var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|v| !v.is_empty())
    }
    fn uid(&self) -> u32 {
        unsafe { libc::geteuid() }
    }
}

/// A made-up PC. Commands that weren't set up are "not installed".
#[derive(Default)]
pub struct Fake {
    pub commands: HashMap<String, Result<Out, Fail>>,
    pub files: HashMap<String, String>,
    pub links: HashMap<String, String>,
    pub stats: HashMap<String, (u64, u32)>,
    pub vars: HashMap<String, String>,
    pub uid: u32,
}

impl Fake {
    pub fn new() -> Fake {
        Fake { uid: 1000, ..Default::default() }
    }
    pub fn cmd(mut self, line: &str, code: i32, out: &str) -> Fake {
        self.commands.insert(line.into(), Ok(Out { code: Some(code), out: out.into(), err: String::new() }));
        self
    }
    pub fn cmd_err(mut self, line: &str, code: i32, err: &str) -> Fake {
        self.commands.insert(line.into(), Ok(Out { code: Some(code), out: String::new(), err: err.into() }));
        self
    }
    pub fn slow(mut self, line: &str) -> Fake {
        self.commands.insert(line.into(), Err(Fail::Slow));
        self
    }
    pub fn file(mut self, path: &str, text: &str) -> Fake {
        self.files.insert(path.into(), text.into());
        self
    }
    pub fn symlink(mut self, path: &str, to: &str) -> Fake {
        self.links.insert(path.into(), to.into());
        self
    }
    pub fn owned(mut self, path: &str, size: u64, uid: u32) -> Fake {
        self.stats.insert(path.into(), (size, uid));
        self
    }
    pub fn env(mut self, name: &str, v: &str) -> Fake {
        self.vars.insert(name.into(), v.into());
        self
    }
    fn paths(&self) -> impl Iterator<Item = &String> {
        self.files.keys().chain(self.links.keys()).chain(self.stats.keys())
    }
}

impl Host for Fake {
    fn run(&self, argv: &[&str]) -> Result<Out, Fail> {
        self.commands.get(&argv.join(" ")).cloned().unwrap_or(Err(Fail::Missing))
    }
    fn read(&self, path: &str) -> Option<String> {
        self.files.get(path).cloned()
    }
    fn list(&self, path: &str) -> Option<Vec<String>> {
        let p = format!("{}/", path.trim_end_matches('/'));
        let mut v: Vec<String> = self.paths().filter_map(|f| f.strip_prefix(&p)).map(|r| r.split('/').next().unwrap().to_string()).collect();
        v.sort();
        v.dedup();
        (!v.is_empty()).then_some(v)
    }
    fn link(&self, path: &str) -> Option<String> {
        self.links.get(path).cloned()
    }
    fn exists(&self, path: &str) -> bool {
        if let Some(to) = self.links.get(path) {
            return to.starts_with('/') && self.exists(to);
        }
        let p = format!("{}/", path.trim_end_matches('/'));
        self.paths().any(|f| f == path || f.starts_with(&p))
    }
    fn stat(&self, path: &str) -> Option<(u64, u32)> {
        self.stats.get(path).copied().or_else(|| self.files.get(path).map(|t| (t.len() as u64, self.uid)))
    }
    fn var(&self, name: &str) -> Option<String> {
        self.vars.get(name).cloned()
    }
    fn uid(&self) -> u32 {
        self.uid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hanging_tool_is_stopped() {
        let t = Instant::now();
        assert_eq!(run_for(&["sleep", "30"], Duration::from_millis(300)), Err(Fail::Slow));
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_leftover_child_cannot_hold_us_up() {
        let t = Instant::now();
        let _ = run_for(&["sh", "-c", "sleep 30 & echo hi"], Duration::from_secs(2));
        assert!(t.elapsed() < Duration::from_secs(8));
    }

    #[test]
    fn big_output_and_missing_tools() {
        let o = run_for(&["head", "-c", "3000000", "/dev/zero"], LIMIT).unwrap();
        assert_eq!(o.out.len(), 3_000_000);
        assert_eq!(Real.run(&["no-such-tool-here"]), Err(Fail::Missing));
    }
}
