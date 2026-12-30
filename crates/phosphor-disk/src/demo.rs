// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! A made-up PC, for pictures and for trying the window: PHOSPHOR_DISK_DEMO=1 phosphor-disk

use crate::text::now;
use crate::view::{self, Card};
use disk_core::cleanup::{Item, Job, JOBS};
use disk_core::space::{Node, Space, What};
use drive_health::{Answer, Drive, Kind, Log, Reading, Volume};

pub fn on() -> bool {
    std::env::var_os("PHOSPHOR_DISK_DEMO").is_some_and(|v| !v.is_empty())
}

const GB: u64 = 1_000_000_000;

pub fn cards() -> Vec<Card> {
    let vol = |name: &str, at: &str, used: u64, room: u64, with: &[&str]| Volume {
        name: name.into(),
        fs: "xfs".into(),
        at: vec![at.into()],
        size: room * GB,
        used: Some(used * GB),
        room: Some(room * GB),
        with: with.iter().map(|w| w.to_string()).collect(),
        ..Default::default()
    };
    let drive = |name: &str, model: &str, size: u64, link: &str, spins: bool, volumes: Vec<Volume>| Drive {
        name: name.into(),
        path: format!("/dev/{name}"),
        model: model.into(),
        serial: format!("DEMO-{name}"),
        size: size * GB,
        link: link.into(),
        spins,
        volumes,
    };
    let t = now();
    let base =
        |d: &Drive, kind| Reading { time: t, model: d.model.clone(), serial: d.serial.clone(), kind, passed: Some(true), ..Default::default() };
    let ata = |d: &Drive, kind, temp, hours, written: u64, used: Option<u64>| Reading {
        temp: Some(temp),
        hours: Some(hours),
        starts: Some(412),
        written: Some(written * GB),
        used,
        replaced: Some(0),
        unreadable: Some(0),
        lost: Some(0),
        cable: Some(0),
        ..base(d, kind)
    };
    let sys = drive("nvme0n1", "Northwind N5 2TB", 2000, "nvme", false, vec![vol("nvme0n1p3", "/", 612, 1998, &[])]);
    let games = drive("nvme1n1", "Northwind N3 1TB", 1000, "nvme", false, vec![vol("nvme1n1p1", "/mnt/games", 731, 999, &[])]);
    let a = drive("sda", "Larkspur S200 1TB", 1000, "sata", false, vec![vol("video-projects", "/mnt/projects", 1240, 1999, &["sdb"])]);
    let b = drive("sdb", "Larkspur S200 1TB", 1000, "sata", false, vec![vol("video-projects", "/mnt/projects", 1240, 1999, &["sda"])]);
    let big = drive("sdc", "Harbor Archive 8TB", 8001, "sata", true, vec![vol("sdc1", "/mnt/library", 5320, 8000, &[])]);
    let nv = |d: &Drive, temp, hours, written: u64, used| Reading {
        temp: Some(temp),
        hours: Some(hours),
        starts: Some(388),
        written: Some(written * GB),
        used: Some(used),
        spare: Some(100),
        spare_min: Some(10),
        reported: Some(0),
        ..base(d, Kind::Nvme)
    };
    let now_big = Reading { replaced: Some(3), ..ata(&big, Kind::Hdd, 36, 21_400, 9_800, None) };
    let log = Log(vec![Reading { time: t - 30 * 86_400, replaced: Some(0), ..now_big.clone() }]);
    let all = [
        nv(&sys, 41, 6_900, 48_000, 4),
        nv(&games, 38, 4_100, 21_000, 3),
        ata(&a, Kind::Ssd, 29, 9_300, 71_000, Some(19)),
        ata(&b, Kind::Ssd, 30, 9_300, 70_400, Some(19)),
        now_big,
    ];
    let ds = vec![sys, games, a, b, big];
    let answers = ds.iter().zip(all).map(|(d, r)| (d.name.clone(), Answer::Read(r))).collect();
    view::cards(ds, &Ok(answers), &log)
}

pub fn items() -> Vec<Item> {
    JOBS.into_iter()
        .map(|job| {
            let (n, names): (u64, &[&str]) = match job {
                Job::ClearPackageCache => (1_840_000_000, &[]),
                Job::TrimLog => (2_310_000_000, &[]),
                Job::RemoveOldKernels => (412_000_000, &["6.12.0-124.8.1.el10_1.x86_64"]),
                Job::RemoveUnusedRuntimes => (0, &[]),
                Job::EmptyTrash => (6_420_000_000, &["23 items"]),
            };
            Item {
                job,
                frees: Ok(n),
                names: names.iter().map(|s| s.to_string()).collect(),
                line: match job {
                    Job::RemoveOldKernels => format!("sudo dnf remove --assumeyes --noautoremove kernel-core-{0} kernel-modules-core-{0}", names[0]),
                    j => j.line(&drive_health::Real),
                },
            }
        })
        .collect()
}

pub fn space(root: &std::path::Path) -> Space {
    fn dir(name: &str, children: Vec<Node>) -> Node {
        let mut children = children;
        children.sort_by_key(|c| std::cmp::Reverse(c.size));
        Node {
            name: name.into(),
            size: children.iter().map(|c| c.size).sum(),
            files: children.iter().map(|c| c.files).sum(),
            kind: What::Folder,
            children,
        }
    }
    let f = |name: &str, gb: f64| Node { name: name.into(), size: (gb * 1e9) as u64, files: 1, kind: What::File, children: vec![] };
    let small = |n: u64, gb: f64| Node {
        name: format!("{} small files", drive_health::count(n)),
        size: (gb * 1e9) as u64,
        files: n,
        kind: What::Small,
        children: vec![],
    };
    let tree = dir(
        &root.to_string_lossy(),
        vec![
            dir(
                "Videos",
                vec![
                    dir("Holiday 2025", vec![f("day 1.mov", 38.0), f("day 2.mov", 31.0), f("day 3.mov", 22.0)]),
                    dir("Concert", vec![f("camera A.mov", 41.0), f("camera B.mov", 36.0)]),
                    f("birthday.mp4", 9.0),
                ],
            ),
            dir("Games", vec![f("space sim.pak", 64.0), f("racing.pak", 47.0), small(8_211, 12.0)]),
            dir("Pictures", vec![dir("2025", vec![small(4_120, 34.0)]), dir("2024", vec![small(3_310, 21.0)]), dir("Scans", vec![small(420, 6.0)])]),
            dir("Music", vec![dir("Live", vec![small(610, 14.0)]), dir("Albums", vec![small(2_900, 26.0)])]),
            dir("Downloads", vec![f("linux-install.iso", 10.6), f("old backup.tar", 18.0), small(212, 1.4)]),
            dir("Documents", vec![small(1_840, 4.2)]),
            small(33, 0.2),
        ],
    );
    Space { root: root.into(), tree, closed: 0 }
}
