// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Which drives there are and what each one is for, from `lsblk`.

use crate::host::Host;
use serde::Serialize;
use serde_json::Value;

/// Something on a drive that can hold files, or a part that belongs to something bigger.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Volume {
    pub name: String,
    pub fs: String,
    pub label: String,
    /// Where it's attached. The shortest path first.
    pub at: Vec<String>,
    pub size: u64,
    pub used: Option<u64>,
    pub room: Option<u64>,
    /// The LVM group it's in.
    pub group: Option<String>,
    /// Other drives it's spread over too.
    pub with: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Drive {
    /// `sda`, `nvme0n1`
    pub name: String,
    pub path: String,
    pub model: String,
    pub serial: String,
    pub size: u64,
    /// `usb`, `sata`, `nvme`...
    pub link: String,
    pub spins: bool,
    pub volumes: Vec<Volume>,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}
/// lsblk writes some numbers as text, depending on its version.
fn n(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// `resolve_vg-projects` to its group. LVM writes a dash inside a name as two.
fn group(lv: &str) -> Option<String> {
    let b = lv.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'-' {
            if b.get(i + 1) == Some(&b'-') {
                i += 1;
            } else {
                return Some(lv[..i].replace("--", "-"));
            }
        }
        i += 1;
    }
    None
}

fn collect(v: &Value, out: &mut Vec<Volume>) {
    let kids = v["children"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let fs = s(&v["fstype"]);
    let mut at: Vec<String> = v["mountpoints"].as_array().into_iter().flatten().filter_map(|m| m.as_str()).map(String::from).collect();
    at.sort_by_key(String::len);
    // What's inside a container (LVM, RAID, encryption) counts, not the container. An empty container still says what it is.
    if kids.is_empty() && !(fs.is_empty() && at.is_empty()) || !at.is_empty() {
        let name = s(&v["name"]);
        out.push(Volume {
            group: (s(&v["type"]) == "lvm").then(|| group(&name)).flatten(),
            name,
            fs,
            label: s(&v["label"]),
            at,
            size: n(&v["size"]).unwrap_or(0),
            used: n(&v["fsused"]),
            room: n(&v["fssize"]),
            with: vec![],
        });
    }
    kids.iter().for_each(|k| collect(k, out));
}

pub fn drives(h: &dyn Host) -> Result<Vec<Drive>, String> {
    let argv = ["lsblk", "--json", "--bytes", "--output", "NAME,PATH,TYPE,SIZE,MODEL,SERIAL,TRAN,ROTA,FSTYPE,LABEL,MOUNTPOINTS,FSUSED,FSSIZE"];
    let o = h.run(&argv).map_err(|e| format!("lsblk {e}"))?;
    // It also reports an error when just one device can't be read; the rest is still good.
    let v: Value = serde_json::from_str(&o.out).map_err(|_| "The list of drives (lsblk) can't be read".to_string())?;
    let mut all: Vec<Drive> = v["blockdevices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d["type"] == "disk" && n(&d["size"]).unwrap_or(0) > 0)
        // Compressed memory and network blocks aren't drives.
        .filter(|d| !["zram", "nbd", "loop", "ram"].iter().any(|p| s(&d["name"]).starts_with(p)))
        .map(|d| {
            let mut volumes = vec![];
            collect(d, &mut volumes);
            Drive {
                name: s(&d["name"]),
                path: s(&d["path"]),
                model: s(&d["model"]),
                serial: s(&d["serial"]),
                size: n(&d["size"]).unwrap_or(0),
                link: s(&d["tran"]),
                spins: d["rota"] == true || d["rota"] == "1",
                volumes,
            }
        })
        .collect();
    // The same volume under two drives is one volume spread over both.
    let on: Vec<(String, String)> = all.iter().flat_map(|d| d.volumes.iter().map(|v| (v.name.clone(), d.name.clone()))).collect();
    for d in &mut all {
        for v in &mut d.volumes {
            let mut w: Vec<String> = on.iter().filter(|(n, o)| *n == v.name && *o != d.name).map(|x| x.1.clone()).collect();
            w.sort();
            w.dedup();
            v.with = w;
        }
    }
    Ok(all)
}

impl Drive {
    pub fn title(&self) -> String {
        if self.model.is_empty() {
            format!("Drive {}", self.name)
        } else {
            self.model.clone()
        }
    }

    pub fn sort(&self) -> &'static str {
        match (self.link.as_str(), self.spins) {
            ("nvme", _) => "NVMe SSD",
            ("usb", true) => "USB drive",
            ("usb", false) => "USB SSD or stick",
            ("virtio", _) => "Virtual drive",
            (_, true) => "Hard drive",
            _ => "SSD",
        }
    }

    pub fn system(&self) -> bool {
        self.volumes.iter().any(|v| v.at.iter().any(|a| a == "/"))
    }

    /// What it's for, in a few words.
    pub fn role(&self) -> String {
        let mut out = vec![];
        if self.system() {
            out.push("System".to_string());
        }
        for v in &self.volumes {
            let what = if let Some(m) = v.at.iter().find(|m| m.starts_with('/')) {
                if matches!(m.as_str(), "/" | "/boot" | "/boot/efi") {
                    continue;
                }
                m.clone()
            } else if v.at.iter().any(|m| m == "[SWAP]") || v.fs == "swap" {
                "swap".into()
            } else if let Some(g) = &v.group {
                format!("LVM group {g}, not attached")
            } else {
                match v.fs.as_str() {
                    "LVM2_member" => "part of an LVM group".into(),
                    "linux_raid_member" => "part of a RAID".into(),
                    "crypto_LUKS" => "locked (encrypted)".into(),
                    "ntfs" => "Windows files, not attached".into(),
                    _ if self.system() => continue,
                    _ if v.label.is_empty() => format!("{}, not attached", v.fs),
                    _ => format!("{}, not attached", v.label),
                }
            };
            if !out.contains(&what) {
                out.push(what);
            }
        }
        match out.len() {
            0 => "Empty".into(),
            1..=3 => out.join(", "),
            k => format!("{}, and {} more", out[..2].join(", "), k - 2),
        }
    }

    /// Used and total of everything on it that's attached.
    pub fn space(&self) -> Option<(u64, u64)> {
        let v: Vec<(u64, u64)> = self.volumes.iter().filter_map(|v| Some((v.used?, v.room.filter(|r| *r > 0)?))).collect();
        (!v.is_empty()).then(|| v.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1)))
    }

    /// Other drives that something on this one is spread over.
    pub fn shared(&self) -> Vec<String> {
        let mut w: Vec<String> = self.volumes.iter().flat_map(|v| v.with.clone()).collect();
        w.sort();
        w.dedup();
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Fake;

    const LSBLK: &str = "lsblk --json --bytes --output NAME,PATH,TYPE,SIZE,MODEL,SERIAL,TRAN,ROTA,FSTYPE,LABEL,MOUNTPOINTS,FSUSED,FSSIZE";
    const PC: &str = r#"{"blockdevices":[
     {"name":"zram0","path":"/dev/zram0","type":"disk","size":8589934592,"model":null,"mountpoints":["[SWAP]"]},
     {"name":"sda","path":"/dev/sda","type":"disk","size":1000204886016,"model":"One ","serial":"S1","tran":"sata","rota":false,"fstype":"LVM2_member","mountpoints":[null],
       "children":[{"name":"media--vg-files","path":"/dev/mapper/x","type":"lvm","size":2000400000000,"fstype":"xfs","mountpoints":["/srv/files"],"fsused":"500","fssize":"2000"}]},
     {"name":"sdb","path":"/dev/sdb","type":"disk","size":1000204886016,"model":"Two","serial":"S2","tran":"sata","rota":false,"fstype":"LVM2_member","mountpoints":[null],
       "children":[{"name":"media--vg-files","path":"/dev/mapper/x","type":"lvm","size":2000400000000,"fstype":"xfs","mountpoints":["/srv/files"],"fsused":"500","fssize":"2000"}]},
     {"name":"nvme0n1","path":"/dev/nvme0n1","type":"disk","size":2000398934016,"model":"Three","serial":"S3","tran":"nvme","rota":false,"fstype":null,"mountpoints":[null],
       "children":[{"name":"nvme0n1p1","type":"part","size":600,"fstype":"vfat","mountpoints":["/boot/efi"],"fsused":10,"fssize":600},
                   {"name":"nvme0n1p3","type":"part","size":600,"fstype":"xfs","mountpoints":["/var/home/x","/"],"fsused":90,"fssize":600}]},
     {"name":"sdc","path":"/dev/sdc","type":"disk","size":0,"model":"Card reader","mountpoints":[null]},
     {"name":"sr0","path":"/dev/sr0","type":"rom","size":1073741312,"model":"DVD","mountpoints":[null]},
     {"name":"sdd","path":"/dev/sdd","type":"disk","size":8001563222016,"model":"Four","serial":"S4","tran":"usb","rota":true,"fstype":null,"mountpoints":[null],"children":[{"name":"sdd1","type":"part","size":5,"fstype":null,"mountpoints":[null]}]}]}"#;

    #[test]
    fn a_pc_with_a_bit_of_everything() {
        let d = drives(&Fake::new().cmd(LSBLK, 0, PC)).unwrap();
        assert_eq!(d.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["sda", "sdb", "nvme0n1", "sdd"]);
        assert_eq!((d[0].title(), d[0].role(), d[0].shared()), ("One".into(), "/srv/files".into(), vec!["sdb".to_string()]));
        assert_eq!(d[0].volumes[0].group.as_deref(), Some("media-vg"));
        assert_eq!(
            (d[2].role(), d[2].space(), d[2].sort()),
            ("System, /var/home/x".to_string().replace(", /var/home/x", ""), Some((100, 1200)), "NVMe SSD")
        );
        assert_eq!((d[3].role(), d[3].space(), d[3].sort()), ("Empty".into(), None, "USB drive"));
        assert!(drives(&Fake::new()).is_err());
    }
}
