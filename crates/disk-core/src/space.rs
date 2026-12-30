// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! How much each folder takes. Reads names and sizes, never what's inside a file.

use std::collections::HashSet;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Files below this are counted together, so a drive with millions of them fits in memory.
const SMALL: u64 = 1 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub name: String,
    /// Space really taken on the drive, not the length of the file.
    pub size: u64,
    pub files: u64,
    pub kind: What,
    /// Largest first.
    pub children: Vec<Node>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum What {
    #[default]
    Folder,
    File,
    /// Many small files together.
    Small,
}

#[derive(Default)]
pub struct Progress {
    pub stop: AtomicBool,
    pub files: AtomicU64,
    pub bytes: AtomicU64,
}

#[derive(Clone, Debug, Default)]
pub struct Space {
    pub root: PathBuf,
    pub tree: Node,
    /// Folders this account may not look into.
    pub closed: u64,
}

struct Walk<'a> {
    /// Other drives and other views of this one, attached somewhere below.
    mounts: HashSet<PathBuf>,
    /// Files with several names count once.
    seen: HashSet<(u64, u64)>,
    closed: u64,
    p: &'a Progress,
}

/// `\040` in /proc/self/mountinfo is a space.
fn unescape(s: &str) -> PathBuf {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], b.get(i + 1..i + 4).and_then(|o| u8::from_str_radix(std::str::from_utf8(o).ok()?, 8).ok())) {
            (b'\\', Some(c)) => {
                out.push(c);
                i += 4;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    PathBuf::from(std::ffi::OsStr::from_bytes(&out))
}

pub fn mounts() -> HashSet<PathBuf> {
    let t = std::fs::read("/proc/self/mountinfo").unwrap_or_default();
    String::from_utf8_lossy(&t).lines().filter_map(|l| l.split(' ').nth(4)).map(unescape).collect()
}

/// Look through a folder, staying on its own drive. `None`: it was stopped.
pub fn scan(root: &Path, p: &Progress) -> Result<Option<Space>, String> {
    let root = root.canonicalize().map_err(|e| format!("{}: {}", root.display(), why(&e)))?;
    if let Err(e) = std::fs::read_dir(&root) {
        return Err(format!("{}: {}", root.display(), why(&e)));
    }
    let mut w = Walk { mounts: mounts(), seen: HashSet::new(), closed: 0, p };
    let mut tree = w.folder(&root);
    if p.stop.load(Ordering::Relaxed) {
        return Ok(None);
    }
    tree.name = root.to_string_lossy().into_owned();
    Ok(Some(Space { root, tree, closed: w.closed }))
}

fn why(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => "your account may not look in there".into(),
        std::io::ErrorKind::NotFound => "that folder doesn't exist".into(),
        std::io::ErrorKind::NotADirectory => "that's a file, not a folder".into(),
        _ => e.to_string(),
    }
}

impl Walk<'_> {
    fn folder(&mut self, at: &Path) -> Node {
        let mut n = Node::default();
        let Ok(dir) = std::fs::read_dir(at) else {
            self.closed += 1;
            return n;
        };
        let mut small = Node { kind: What::Small, ..Default::default() };
        for e in dir.flatten() {
            if self.p.stop.load(Ordering::Relaxed) {
                return n;
            }
            let Ok(m) = e.metadata() else { continue };
            let taken = m.blocks() * 512;
            if m.is_dir() {
                let path = e.path();
                if self.mounts.contains(&path) {
                    continue;
                }
                let mut d = self.folder(&path);
                d.size += taken;
                d.name = e.file_name().to_string_lossy().into_owned();
                n.size += d.size;
                n.files += d.files;
                n.children.push(d);
                continue;
            }
            if m.nlink() > 1 && !self.seen.insert((m.dev(), m.ino())) {
                continue;
            }
            self.p.files.fetch_add(1, Ordering::Relaxed);
            self.p.bytes.fetch_add(taken, Ordering::Relaxed);
            n.size += taken;
            n.files += 1;
            if taken < SMALL {
                small.size += taken;
                small.files += 1;
            } else {
                n.children.push(Node {
                    name: e.file_name().to_string_lossy().into_owned(),
                    size: taken,
                    files: 1,
                    kind: What::File,
                    children: vec![],
                });
            }
        }
        if small.files > 0 {
            small.name = if small.files == 1 { "1 small file".into() } else { format!("{} small files", drive_health::count(small.files)) };
            n.children.push(small);
        }
        n.children.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        n
    }
}

/// Everything under a folder, for the cleanup list. 0 if it isn't there.
pub fn total(at: &Path) -> u64 {
    if !at.is_dir() {
        return 0;
    }
    scan(at, &Progress::default()).ok().flatten().map_or(0, |s| s.tree.size)
}

/// Used, free for you, and all of the drive that holds a folder, in bytes.
pub fn drive(at: &Path) -> Option<(u64, u64, u64)> {
    let c = std::ffi::CString::new(at.as_os_str().as_bytes()).ok()?;
    let mut s = unsafe { std::mem::zeroed::<libc::statvfs>() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut s) } != 0 {
        return None;
    }
    let b = s.f_frsize;
    Some(((s.f_blocks - s.f_bfree) * b, s.f_bavail * b, s.f_blocks * b))
}

impl Node {
    /// Follow a list of positions down the tree.
    pub fn down(&self, way: &[usize]) -> Option<&Node> {
        way.iter().try_fold(self, |n, i| n.children.get(*i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(n: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("disk-space-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    #[test]
    fn counts_once_and_follows_no_links() {
        let d = tmp("a");
        let p = |s: &str| d.0.join(s);
        std::fs::create_dir_all(p("big/inner")).unwrap();
        std::fs::write(p("big/inner/film"), vec![1u8; 5 << 20]).unwrap();
        std::fs::hard_link(p("big/inner/film"), p("again")).unwrap();
        std::fs::write(p("note"), "hello").unwrap();
        std::fs::write(p("note2"), "hello").unwrap();
        std::os::unix::fs::symlink("/usr", p("elsewhere")).unwrap();
        // A file that claims a lot but holds nothing takes nothing.
        std::fs::File::create(p("hollow")).unwrap().set_len(1 << 40).unwrap();
        let s = scan(&d.0, &Progress::default()).unwrap().unwrap();
        assert!((5 << 20..6 << 20).contains(&s.tree.size), "{}", s.tree.size);
        assert_eq!(s.tree.files, 5);
        assert!(s.tree.children.iter().any(|n| n.kind == What::Small));
        assert_eq!(s.tree.size, s.tree.children.iter().map(|c| c.size).sum::<u64>());
    }

    #[test]
    fn stops_when_told_and_says_what_it_cannot_open() {
        let p = Progress::default();
        p.stop.store(true, Ordering::Relaxed);
        assert!(scan(Path::new("/usr/bin"), &p).unwrap().is_none());
        assert!(scan(Path::new("/no/such/place"), &Progress::default()).unwrap_err().contains("doesn't exist"));
        assert_eq!(total(Path::new("/no/such/place")), 0);
    }

    #[test]
    fn mount_names() {
        assert_eq!(unescape(r"/run/media/a/My\040Disk\134"), PathBuf::from(r"/run/media/a/My Disk\"));
        assert!(mounts().contains(Path::new("/")));
    }
}
