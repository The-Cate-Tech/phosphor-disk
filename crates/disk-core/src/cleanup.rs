// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! The cleanup list. Five jobs and no more: each is one fixed command that takes nothing
//! from outside, so there is no way to point it at another file (D16). The window, the
//! terminal and the helper that runs as root all build the command here.

use crate::space::{mounts, total};
use drive_health::host::{run_for, Host, Out};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::PathBuf;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Job {
    // As administrator, through the helper.
    ClearPackageCache,
    TrimLog,
    RemoveOldKernels,
    // As you.
    RemoveUnusedRuntimes,
    EmptyTrash,
}

pub const JOBS: [Job; 5] = [Job::ClearPackageCache, Job::TrimLog, Job::RemoveOldKernels, Job::RemoveUnusedRuntimes, Job::EmptyTrash];

/// How careful to be before saying yes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Risk {
    /// Comes back by itself if it's ever needed.
    None,
    /// Gone for good, but nothing of yours.
    Small,
    /// Your own files.
    Yours,
}

/// What to keep of the system's log.
const LOG_KEEP: u64 = 200 << 20;
const KERNELS_KEEP: usize = 2;

impl Job {
    pub fn id(self) -> &'static str {
        match self {
            Job::ClearPackageCache => "clear-package-cache",
            Job::TrimLog => "trim-log",
            Job::RemoveOldKernels => "remove-old-kernels",
            Job::RemoveUnusedRuntimes => "remove-unused-runtimes",
            Job::EmptyTrash => "empty-trash",
        }
    }

    pub fn from_id(id: &str) -> Option<Job> {
        JOBS.into_iter().find(|j| j.id() == id)
    }

    pub fn needs_root(self) -> bool {
        matches!(self, Job::ClearPackageCache | Job::TrimLog | Job::RemoveOldKernels)
    }

    pub fn title(self) -> &'static str {
        match self {
            Job::ClearPackageCache => "Downloaded packages",
            Job::TrimLog => "Old system logs",
            Job::RemoveOldKernels => "Old kernels",
            Job::RemoveUnusedRuntimes => "Unused Flatpak runtimes",
            Job::EmptyTrash => "Trash",
        }
    }

    pub fn what(self) -> &'static str {
        match self {
            Job::ClearPackageCache => "Packages that dnf downloaded and has already installed. It keeps them only to save time.",
            Job::TrimLog => "The oldest part of the system's log. The newest 200 MB stay, which is usually weeks.",
            Job::RemoveOldKernels => "Older versions of the core of Linux, kept so the PC can still start if a new one doesn't. The newest two stay, and so does the one running now.",
            Job::RemoveUnusedRuntimes => "Shared parts that Flatpak apps needed once. No app installed now uses them.",
            Job::EmptyTrash => "Files you deleted, on every drive that's attached now.",
        }
    }

    pub fn risk(self) -> Risk {
        match self {
            Job::ClearPackageCache | Job::RemoveUnusedRuntimes => Risk::None,
            Job::TrimLog | Job::RemoveOldKernels => Risk::Small,
            Job::EmptyTrash => Risk::Yours,
        }
    }

    /// What it means for someone who says yes.
    pub fn lasting(self) -> &'static str {
        match self {
            Job::ClearPackageCache => "Safe. dnf downloads a package again if it ever needs it.",
            Job::TrimLog => "The old entries are gone for good. Keep them if you're still looking into a problem from back then.",
            Job::RemoveOldKernels => "Gone for good, but two stay. Skip this if the newest kernel gives you trouble.",
            Job::RemoveUnusedRuntimes => "Safe. Flatpak downloads a runtime again if a new app needs it.",
            Job::EmptyTrash => "These are your own files, and this can't be undone. Look through the Trash first.",
        }
    }

    /// Exactly what runs. `None`: there's nothing to do.
    pub fn command(self, h: &dyn Host) -> Option<Vec<String>> {
        let fixed: &[&str] = match self {
            Job::ClearPackageCache => &["dnf", "clean", "packages"],
            Job::TrimLog => &["journalctl", "--vacuum-size=200M"],
            Job::RemoveUnusedRuntimes => &["flatpak", "uninstall", "--unused", "--assumeyes"],
            Job::EmptyTrash => &["gio", "trash", "--empty"],
            // By name. dnf's own --oldinstallonly keeps only the newest and the running
            // kernel, whatever limit it's given, so often there'd be nothing to fall back on (D27).
            Job::RemoveOldKernels => {
                let names: Vec<String> = kernel_packages(h).ok()?.into_iter().map(|p| p.0).collect();
                if names.is_empty() {
                    return None;
                }
                return Some(["dnf", "remove", "--assumeyes", "--noautoremove"].map(String::from).into_iter().chain(names).collect());
            }
        };
        Some(fixed.iter().map(|s| s.to_string()).collect())
    }

    pub fn line(self, h: &dyn Host) -> String {
        let c = self.command(h).unwrap_or_default().join(" ");
        format!("{}{c}", if self.needs_root() { "sudo " } else { "" })
    }
}

/// One entry of the list, as measured now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub job: Job,
    /// `Err`: couldn't be measured, and why. That's not the same as nothing.
    pub frees: Result<u64, String>,
    /// What exactly goes, where a name says something.
    pub names: Vec<String>,
    /// The command that does it.
    pub line: String,
}

impl Item {
    pub fn something(&self) -> bool {
        matches!(self.frees, Ok(n) if n > 0)
    }
}

pub fn measure(h: &dyn Host) -> Vec<Item> {
    JOBS.into_iter()
        .map(|job| {
            let r = match job {
                Job::ClearPackageCache => packages(h),
                Job::TrimLog => log(h),
                Job::RemoveOldKernels => kernels(h),
                Job::RemoveUnusedRuntimes => runtimes(h),
                Job::EmptyTrash => trash(h),
            };
            let line = job.line(h);
            match r {
                Ok((n, names)) => Item { job, frees: Ok(n), names, line },
                Err(e) => Item { job, frees: Err(e), names: vec![], line },
            }
        })
        .collect()
}

type Found = Result<(u64, Vec<String>), String>;

fn packages(h: &dyn Host) -> Found {
    let top = "/var/cache/dnf";
    let mut n = 0;
    for repo in h.list(top).ok_or("dnf's folder can't be read")? {
        for f in h.list(&format!("{top}/{repo}/packages")).unwrap_or_default() {
            if f.ends_with(".rpm") {
                n += h.stat(&format!("{top}/{repo}/packages/{f}")).map_or(0, |s| s.0);
            }
        }
    }
    Ok((n, vec![]))
}

/// journalctl removes whole closed files, oldest first, until the rest fits.
fn log(h: &dyn Host) -> Found {
    let top = "/var/log/journal";
    if !h.exists(top) {
        return Ok((0, vec![]));
    }
    let (mut all, mut closed) = (0, vec![]);
    for m in h.list(top).ok_or("The log's folder can't be read")? {
        for f in h.list(&format!("{top}/{m}")).unwrap_or_default() {
            let size = h.stat(&format!("{top}/{m}/{f}")).map_or(0, |s| s.0);
            all += size;
            if f.contains('@') {
                // system@<id>-<number>-<time>.journal; a damaged one has no such name and goes first.
                let time = f.strip_suffix(".journal").and_then(|f| u64::from_str_radix(f.rsplit('-').next()?, 16).ok()).unwrap_or(0);
                closed.push((time, size));
            }
        }
    }
    closed.sort_unstable();
    let mut gone = 0;
    for (_, s) in closed {
        if all - gone <= LOG_KEEP {
            break;
        }
        gone += s;
    }
    Ok((gone, vec![]))
}

/// Packages that Rocky keeps in several versions, one set for each kernel. Others that start
/// with "kernel" (kernel-headers, kernel-tools) exist once, and other software needs them.
const PER_KERNEL: [&str; 8] = [
    "kernel",
    "kernel-core",
    "kernel-devel",
    "kernel-devel-matched",
    "kernel-modules",
    "kernel-modules-core",
    "kernel-modules-extra",
    "kernel-modules-extra-matched",
];

/// The packages of the old kernels, with their sizes.
fn kernel_packages(h: &dyn Host) -> Result<Vec<(String, u64)>, String> {
    let old = old_kernels(h);
    if old.is_empty() {
        return Ok(vec![]);
    }
    let ask = ["rpm", "-qa", "--qf", "%{NAME} %{VERSION}-%{RELEASE}.%{ARCH} %{SIZE}\\n", "kernel*"];
    let t = h.text(&ask).ok_or("The list of installed packages can't be read")?;
    let mut v = vec![];
    for l in t.lines() {
        let [name, version, size] = l.split_whitespace().collect::<Vec<_>>()[..] else { continue };
        if PER_KERNEL.contains(&name) && old.iter().any(|o| o == version) {
            v.push((format!("{name}-{version}"), size.parse().unwrap_or(0)));
        }
    }
    v.sort();
    Ok(v)
}

fn kernels(h: &dyn Host) -> Found {
    let p = kernel_packages(h)?;
    if p.is_empty() {
        return Ok((0, vec![]));
    }
    let old = old_kernels(h);
    // The start file is made on this PC, so no package lists its size.
    let start: u64 = old.iter().filter_map(|k| h.stat(&format!("/boot/initramfs-{k}.img"))).map(|s| s.0).sum();
    Ok((p.iter().map(|p| p.1).sum::<u64>() + start, old))
}

/// Installed kernels that would go.
pub fn old_kernels(h: &dyn Host) -> Vec<String> {
    let mut v: Vec<String> =
        h.list("/lib/modules").unwrap_or_default().into_iter().filter(|k| h.exists(&format!("/lib/modules/{k}/vmlinuz"))).collect();
    v.sort_by(|a, b| newer(b, a));
    let now = h.read("/proc/sys/kernel/osrelease").map(|k| k.trim().to_string()).unwrap_or_default();
    v.into_iter().skip(KERNELS_KEEP).filter(|k| *k != now).collect()
}

/// The way RPM compares versions: numbers as numbers.
fn newer(a: &str, b: &str) -> Ordering {
    let cut = |s: &str| {
        let mut v: Vec<String> = vec![];
        let mut digit = None;
        for c in s.chars() {
            if !c.is_ascii_alphanumeric() {
                digit = None;
            } else if digit == Some(c.is_ascii_digit()) {
                v.last_mut().unwrap().push(c);
            } else {
                digit = Some(c.is_ascii_digit());
                v.push(c.into());
            }
        }
        v
    };
    let (x, y) = (cut(a), cut(b));
    for (p, q) in x.iter().zip(&y) {
        let o = match (p.parse::<u64>(), q.parse::<u64>()) {
            (Ok(p), Ok(q)) => p.cmp(&q),
            (Ok(_), _) => Ordering::Greater,
            (_, Ok(_)) => Ordering::Less,
            _ => p.cmp(q),
        };
        if o != Ordering::Equal {
            return o;
        }
    }
    x.len().cmp(&y.len())
}

/// `3.1 MB`, with whatever kind of space Flatpak puts in it.
fn spoken(s: &str) -> Option<u64> {
    let s = s.trim();
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let unit = match s[end..].trim_matches(|c: char| c.is_whitespace() || c == '\u{a0}') {
        "bytes" | "byte" | "B" => 1.0,
        "kB" | "KB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    Some((s[..end].parse::<f64>().ok()? * unit) as u64)
}

fn runtimes(h: &dyn Host) -> Found {
    // Without anyone to answer, Flatpak prints what it would remove and says no by itself.
    let o = match h.run(&["flatpak", "uninstall", "--unused"]) {
        Ok(o) => o,
        Err(drive_health::host::Fail::Missing) => return Ok((0, vec![])),
        Err(e) => return Err(format!("flatpak {e}")),
    };
    let unused: Vec<(String, String)> = o
        .out
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').map(str::trim).collect();
            let num = c.first()?.strip_suffix('.')?;
            if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
                return None;
            }
            let i = c.iter().skip(1).position(|x| x.contains('.'))? + 1;
            Some((c[i].to_string(), c.get(i + 1)?.to_string()))
        })
        .collect();
    if unused.is_empty() {
        return if o.ok() || o.out.contains("Nothing unused") { Ok((0, vec![])) } else { Err("Flatpak didn't say what's unused".into()) };
    }
    let sizes = h.text(&["flatpak", "list", "--all", "--columns=ref,size"]).unwrap_or_default();
    let n = unused
        .iter()
        .filter_map(|(id, branch)| {
            let l = sizes.lines().find(|l| {
                let r: Vec<&str> = l.split('\t').next().unwrap_or("").trim().split('/').collect();
                matches!(r[..], [i, _, b] if i == id && b == branch)
            })?;
            spoken(l.split('\t').nth(1)?)
        })
        .sum::<u64>();
    // At least say there is something, even if Flatpak gives no size.
    Ok((n.max(1), unused.into_iter().map(|(i, b)| format!("{i} {b}")).collect()))
}

/// Your trash in your home folder and on every attached drive.
pub fn trashes(h: &dyn Host) -> Vec<PathBuf> {
    let data = h.var("XDG_DATA_HOME").filter(|d| d.starts_with('/')).or(h.var("HOME").map(|d| format!("{d}/.local/share")));
    let mut v: Vec<PathBuf> = data.into_iter().map(|d| PathBuf::from(d).join("Trash")).collect();
    let mut m: Vec<PathBuf> = mounts().into_iter().filter(|m| !["/proc", "/sys", "/dev"].iter().any(|p| m.starts_with(p))).collect();
    m.sort();
    for m in m {
        v.push(m.join(format!(".Trash-{}", h.uid())));
        v.push(m.join(format!(".Trash/{}", h.uid())));
    }
    v.retain(|t| t.is_dir());
    v
}

fn trash(h: &dyn Host) -> Found {
    let t = trashes(h);
    let n: u64 = t
        .iter()
        // An empty Trash still has its own folders, which stay.
        .filter(|t| std::fs::read_dir(t.join("files")).is_ok_and(|mut d| d.next().is_some()))
        .map(|t| total(&t.join("files")))
        .sum();
    let count: usize = t.iter().filter_map(|t| std::fs::read_dir(t.join("files")).ok()).map(|d| d.count()).sum();
    let names = if count == 0 { vec![] } else { vec![if count == 1 { "1 item".into() } else { format!("{count} items") }] };
    Ok((if count > 0 { n.max(1) } else { 0 }, names))
}

/// Do it, here and now, as whoever we are. Never cut short: half a package removal is
/// worse than a slow one.
pub fn perform(job: Job, h: &dyn Host) -> Result<(String, Out), String> {
    let c = job.command(h).ok_or("There's nothing to clean any more")?;
    let argv: Vec<&str> = c.iter().map(String::as_str).collect();
    let o = run_for(&argv, Duration::from_secs(6 * 3600)).map_err(|e| format!("{} {e}", c[0]))?;
    Ok((c.join(" "), o))
}

/// A line in the list of what was cleaned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub time: u64,
    pub uid: u32,
    pub job: Job,
    pub command: String,
    pub worked: bool,
    /// Measured before and after, so not a promise.
    pub freed: u64,
}

/// What a job has to free right now; 0 when it can't be told.
pub fn now(job: Job, h: &dyn Host) -> u64 {
    measure(h).into_iter().find(|i| i.job == job).and_then(|i| i.frees.ok()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use drive_health::host::Fake;

    fn frees(h: &Fake, j: Job) -> Result<u64, String> {
        measure(h).into_iter().find(|i| i.job == j).unwrap().frees
    }

    #[test]
    fn names_and_commands() {
        for j in JOBS {
            assert_eq!(Job::from_id(j.id()), Some(j));
            assert_eq!(serde_json::to_string(&j).unwrap(), format!("\"{}\"", j.id()));
        }
        assert_eq!(Job::from_id("format"), None);
        // Nothing of a person's is ever deleted as root.
        assert!(JOBS.iter().all(|j| !(j.needs_root() && j.risk() == Risk::Yours)));
    }

    #[test]
    fn the_log_goes_file_by_file() {
        const MB: u64 = 1 << 20;
        let f = |n: &str| format!("/var/log/journal/m1/{n}");
        let h = Fake::new()
            .owned(&f("system.journal"), 50 * MB, 0)
            .owned(&f("system@aa-0000000000000003-0000000000000300.journal"), 100 * MB, 0)
            .owned(&f("system@aa-0000000000000001-0000000000000100.journal"), 128 * MB, 0)
            .owned(&f("user-1000@bb-0000000000000001-0000000000000200.journal"), 8 * MB, 0);
        // 286 MB in all: the oldest closed file alone brings it below 200.
        assert_eq!(frees(&h, Job::TrimLog), Ok(128 * MB));
        assert_eq!(frees(&Fake::new().owned(&f("system.journal"), 500 * MB, 0), Job::TrimLog), Ok(0));
        assert_eq!(frees(&Fake::new(), Job::TrimLog), Ok(0));
    }

    #[test]
    fn two_kernels_and_the_running_one_stay() {
        let mut h = Fake::new().file("/proc/sys/kernel/osrelease", "6.12.0-9.el10.x86_64\n");
        for k in ["6.12.0-124.8.1.el10.x86_64", "6.12.0-99.el10.x86_64", "6.12.0-9.el10.x86_64", "6.12.0-55.el10.x86_64"] {
            h = h.file(&format!("/lib/modules/{k}/vmlinuz"), "");
        }
        assert_eq!(old_kernels(&h), ["6.12.0-55.el10.x86_64"]);
        assert!(frees(&h, Job::RemoveOldKernels).is_err(), "without rpm there is no size, and that isn't zero");
        let v = "6.12.0-55.el10.x86_64";
        let list = format!("kernel-core {v} 100\nkernel-modules-core {v} 20\nkernel-headers {v} 3\nkernel-tools {v} 4\nkernel-core 6.12.0-9.el10.x86_64 7\nkernel-core 6.12.0-99.el10.x86_64 7\n");
        let h =
            h.cmd("rpm -qa --qf %{NAME} %{VERSION}-%{RELEASE}.%{ARCH} %{SIZE}\\n kernel*", 0, &list).owned(&format!("/boot/initramfs-{v}.img"), 5, 0);
        assert_eq!(frees(&h, Job::RemoveOldKernels), Ok(125));
        // Only that kernel, by name. Never "whatever dnf thinks is old", never what exists once.
        assert_eq!(Job::RemoveOldKernels.line(&h), format!("sudo dnf remove --assumeyes --noautoremove kernel-core-{v} kernel-modules-core-{v}"));
    }

    #[test]
    fn flatpak_words() {
        let ask = "\n\n 1.\t   \torg.example.Old\t1\tr\n 2.\t   \torg.example.Two\t24.08\tr\n\nProceed with these changes to the system installation? [Y/n]: n\n";
        let list = "org.example.Old/x86_64/1\t3.1\u{a0}MB\norg.example.Two/x86_64/24.08\t1.2\u{a0}GB\norg.example.Two/x86_64/23.08\t9\u{a0}GB\n";
        let h = Fake::new().cmd("flatpak uninstall --unused", 1, ask).cmd("flatpak list --all --columns=ref,size", 0, list);
        let i = measure(&h).into_iter().find(|i| i.job == Job::RemoveUnusedRuntimes).unwrap();
        assert_eq!((i.frees, i.names), (Ok(1_203_100_000), vec!["org.example.Old 1".to_string(), "org.example.Two 24.08".into()]));
        assert_eq!(frees(&Fake::new().cmd("flatpak uninstall --unused", 0, "\nNothing unused to uninstall\n"), Job::RemoveUnusedRuntimes), Ok(0));
        assert!(frees(&Fake::new().cmd("flatpak uninstall --unused", 1, "error"), Job::RemoveUnusedRuntimes).is_err());
        assert_eq!(frees(&Fake::new(), Job::RemoveUnusedRuntimes), Ok(0));
    }

    #[test]
    fn dnf_leftovers() {
        let h = Fake::new().owned("/var/cache/dnf/a-1/packages/x.rpm", 40, 0).owned("/var/cache/dnf/b-1/packages/y.rpm", 2, 0).owned(
            "/var/cache/dnf/a.solv",
            9,
            0,
        );
        assert_eq!(frees(&h, Job::ClearPackageCache), Ok(42));
        assert!(frees(&Fake::new(), Job::ClearPackageCache).is_err());
    }

    #[test]
    fn trash_is_found_by_its_owner() {
        let d = std::env::temp_dir().join(format!("disk-trash-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Trash/files")).unwrap();
        let h = Fake::new().env("XDG_DATA_HOME", d.to_str().unwrap());
        let before = frees(&h, Job::EmptyTrash);
        std::fs::write(d.join("Trash/files/a"), vec![1; 100_000]).unwrap();
        assert_eq!(before, Ok(0));
        assert!(frees(&h, Job::EmptyTrash).unwrap() >= 100_000);
        std::fs::remove_dir_all(d).unwrap();
    }
}
