// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What a drive says about itself, through `smartctl --json`. Only reads, starts no
//! test, and never wakes a drive that is asleep.

use crate::host::Host;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Nvme,
    Ssd,
    #[default]
    Hdd,
}

fn none(n: &u64) -> bool {
    *n == 0
}

/// One look at one drive. `None` means the drive doesn't say, which isn't the same as 0.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    pub time: u64,
    pub model: String,
    pub serial: String,
    pub kind: Kind,
    /// The drive's own overall yes or no.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hours: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts: Option<u64>,
    /// Bytes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<u64>,
    /// How much of its rated life is used, in percent. Can pass 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spare: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spare_min: Option<u64>,
    /// Spots replaced by spare ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaced: Option<u64>,
    /// Spots that can't be read right now.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<u64>,
    /// Spots found unreadable by the drive's own check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost: Option<u64>,
    /// Errors the drive couldn't correct and had to tell the PC about.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reported: Option<u64>,
    /// Data damaged between the drive and the PC: the cable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cable: Option<u64>,
    /// NVMe's warning lights, one bit each.
    #[serde(skip_serializing_if = "none")]
    pub warning: u64,
    /// Values that have dropped below the maker's own limit.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub below: Vec<String>,
}

impl Reading {
    /// The same drive in another port keeps its history.
    pub fn key(&self) -> String {
        format!("{} {}", self.model, self.serial)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(clippy::large_enum_variant)]
pub enum Answer {
    Read(Reading),
    Asleep,
    No(String),
}

/// Ask one drive. Needs administrator rights.
pub fn ask(h: &dyn Host, path: &str, now: u64) -> Answer {
    let run = |more: &[&str]| {
        let mut v = vec!["smartctl", "--json", "-i", "-H", "-A"];
        if !path.starts_with("/dev/nvme") {
            v.extend(["-l", "devstat", "-n", "standby"]);
        }
        v.extend(more);
        v.push(path);
        h.run(&v)
    };
    let first = match run(&[]) {
        Ok(o) => o,
        Err(e) => return Answer::No(format!("smartctl {e}")),
    };
    // A USB case that smartctl doesn't know by name usually still speaks the common language.
    if first.out.contains("Unknown USB bridge") {
        if let Ok(o) = run(&["-d", "sat"]) {
            match parse(&o.out, now) {
                a @ Answer::Read(_) => return a,
                // A plain stick answers "asleep" to a question it doesn't understand. A real
                // drive can still say its name, which it does without starting to spin.
                Answer::Asleep if h.run(&["smartctl", "--json", "-i", "-d", "sat", path]).is_ok_and(|o| o.out.contains("\"model_name\"")) => {
                    return Answer::Asleep
                }
                _ => {}
            }
        }
        return Answer::No("Its USB case doesn't pass health information on".into());
    }
    parse(&first.out, now)
}

/// The number a raw value starts with: `34 (Min/Max 20/45)`, `1234h+05m`.
fn lead(s: &str) -> Option<u64> {
    let d: String = s.trim().chars().take_while(char::is_ascii_digit).collect();
    d.parse().ok()
}

struct Attr {
    id: u64,
    name: String,
    value: u64,
    raw: Option<u64>,
}

const LIFE_LEFT: [&str; 7] = [
    "SSD_Life_Left",
    "Percent_Lifetime_Remain",
    "Remaining_Lifetime_Perc",
    "Media_Wearout_Indicator",
    "Wear_Leveling_Count",
    "Drive_Life_Remaining%",
    "Remain_Life",
];

pub fn parse(json: &str, now: u64) -> Answer {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Answer::No("smartctl gave no answer that can be read".into()) };
    let said: Vec<&str> = v["smartctl"]["messages"].as_array().into_iter().flatten().filter_map(|m| m["string"].as_str()).collect();
    if said.iter().any(|m| m.contains("STANDBY mode") || m.contains("SLEEP mode")) {
        return Answer::Asleep;
    }
    if v["smart_support"]["available"] == false {
        return Answer::No("This drive doesn't offer health information".into());
    }
    if v["smart_support"]["enabled"] == false {
        return Answer::No("Health information is switched off in this drive".into());
    }
    let nvme = &v["nvme_smart_health_information_log"];
    let table = v["ata_smart_attributes"]["table"].as_array();
    let n = |x: &Value| x.as_u64();
    let mut r = Reading {
        time: now,
        model: v["model_name"].as_str().unwrap_or("").trim().into(),
        serial: v["serial_number"].as_str().unwrap_or("").trim().into(),
        kind: if nvme.is_object() || v["device"]["type"] == "nvme" {
            Kind::Nvme
        } else if n(&v["rotation_rate"]) == Some(0) {
            Kind::Ssd
        } else {
            Kind::Hdd
        },
        passed: v["smart_status"]["passed"].as_bool(),
        temp: v["temperature"]["current"].as_i64().filter(|t| (1..150).contains(t)),
        hours: n(&v["power_on_time"]["hours"]),
        starts: n(&v["power_cycle_count"]),
        ..Default::default()
    };
    if nvme.is_object() {
        r.written = n(&nvme["data_units_written"]).map(|u| u.saturating_mul(512_000));
        r.used = n(&nvme["percentage_used"]);
        r.spare = n(&nvme["available_spare"]);
        r.spare_min = n(&nvme["available_spare_threshold"]);
        r.reported = n(&nvme["media_errors"]);
        r.warning = n(&nvme["critical_warning"]).unwrap_or(0);
        r.hours = r.hours.or(n(&nvme["power_on_hours"]));
        return Answer::Read(r);
    }
    if table.is_none() && r.passed.is_none() {
        return Answer::No(match said.first() {
            Some(m) if m.contains("Permission denied") => "Reading it needs an administrator's permission".into(),
            Some(m) if m.contains("Unable to detect device type") => "This kind of drive doesn't offer health information".into(),
            Some(m) => m.chars().take(200).collect(),
            None => "This drive doesn't offer health information".into(),
        });
    }
    let attrs: Vec<Attr> = table
        .into_iter()
        .flatten()
        .map(|a| Attr {
            id: n(&a["id"]).unwrap_or(0),
            name: a["name"].as_str().unwrap_or("").into(),
            value: n(&a["value"]).unwrap_or(0),
            raw: a["raw"]["string"].as_str().and_then(lead).or(n(&a["raw"]["value"])),
        })
        .collect();
    let raw = |id: u64| attrs.iter().find(|a| a.id == id).and_then(|a| a.raw);
    // Numbers this large are several counters packed into one, not a count.
    let count = |id: u64| raw(id).filter(|c| *c < 1 << 32);
    (r.replaced, r.reported, r.unreadable, r.lost, r.cable) = (count(5), count(187), count(197), count(198), count(199));
    r.below = table.into_iter().flatten().filter(|a| a["when_failed"] == "now").filter_map(|a| Some(a["name"].as_str()?.replace('_', " "))).collect();
    let block = n(&v["logical_block_size"]).unwrap_or(512);
    let stat = |name: &str| {
        let pages = v["ata_device_statistics"]["pages"].as_array()?;
        let e = pages.iter().filter_map(|p| p["table"].as_array()).flatten().find(|e| e["name"] == name)?;
        n(&e["value"]).filter(|_| e["flags"]["valid"] != false)
    };
    let mib = 1u64 << 20;
    r.written = stat("Logical Sectors Written").filter(|s| *s > 0).map(|s| s.saturating_mul(block)).or_else(|| {
        attrs.iter().find_map(|a| {
            let unit = match a.name.as_str() {
                "Total_LBAs_Written" | "Total_Host_Sector_Write" | "Host_Sector_Writes" => block,
                "Host_Writes_32MiB" => 32 * mib,
                "Host_Writes_MiB" => mib,
                "Host_Writes_GiB" | "Total_Writes_GiB" | "Lifetime_Writes_GiB" | "Total_Host_Writes_GiB" => 1024 * mib,
                _ => return None,
            };
            a.raw.filter(|n| *n > 0)?.checked_mul(unit)
        })
    });
    if r.kind == Kind::Ssd {
        r.used = n(&v["endurance_used"]["current_percent"]).or_else(|| stat("Percentage Used Endurance Indicator")).or_else(|| {
            LIFE_LEFT.iter().find_map(|w| attrs.iter().find(|a| a.name == *w)).filter(|a| (1..=100).contains(&a.value)).map(|a| 100 - a.value)
        });
    }
    Answer::Read(r)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::host::Fake;
    use serde_json::json;

    pub fn sata(attrs: &[(u64, &str, u64, &str)], rpm: u64) -> Value {
        let t: Vec<Value> = attrs
            .iter()
            .map(|(id, n, v, r)| json!({"id": id, "name": n, "value": v, "worst": v, "thresh": 10, "when_failed": "", "raw": {"value": 99999999999u64, "string": r}}))
            .collect();
        json!({"smartctl": {"exit_status": 0}, "device": {"type": "sat"}, "model_name": "Example 1", "serial_number": "A1", "rotation_rate": rpm,
               "logical_block_size": 512, "smart_support": {"available": true, "enabled": true}, "smart_status": {"passed": true},
               "ata_smart_attributes": {"table": t}, "power_on_time": {"hours": 100}, "temperature": {"current": 31}})
    }
    fn read(v: &Value) -> Reading {
        match parse(&v.to_string(), 5) {
            Answer::Read(r) => r,
            a => panic!("{a:?}"),
        }
    }

    #[test]
    fn a_hard_drive() {
        let r = read(&sata(
            &[
                (5, "Reallocated_Sector_Ct", 100, "3"),
                (197, "Current_Pending_Sector", 100, "0"),
                (194, "Temperature_Celsius", 60, "40 (Min/Max 20/45)"),
            ],
            7200,
        ));
        assert_eq!((r.kind, r.replaced, r.unreadable, r.lost, r.temp, r.used), (Kind::Hdd, Some(3), Some(0), None, Some(31), None));
    }

    #[test]
    fn writes_and_wear_of_an_ssd() {
        let mut v = sata(&[(241, "Host_Writes_32MiB", 100, "1000"), (202, "Percent_Lifetime_Remain", 93, "7")], 0);
        let r = read(&v);
        assert_eq!((r.kind, r.written, r.used), (Kind::Ssd, Some((1000 * 32) << 20), Some(7)));
        v["ata_device_statistics"] = json!({"pages": [{"number": 1, "table": [{"name": "Logical Sectors Written", "value": 2000, "flags": {"valid": true}}]},
            {"number": 7, "table": [{"name": "Percentage Used Endurance Indicator", "value": 9, "flags": {"valid": true}}]}]});
        let r = read(&v);
        assert_eq!((r.written, r.used), (Some(1_024_000), Some(9)));
    }

    #[test]
    fn nvme() {
        let r = read(
            &json!({"device": {"type": "nvme"}, "model_name": "N", "serial_number": "S", "smart_status": {"passed": true}, "nvme_smart_health_information_log":
            {"critical_warning": 1, "available_spare": 4, "available_spare_threshold": 10, "percentage_used": 101, "data_units_written": 2_000_000, "media_errors": 2, "power_on_hours": 7}}),
        );
        assert_eq!(
            (r.kind, r.written, r.used, r.spare, r.reported, r.warning, r.hours),
            (Kind::Nvme, Some(1_024_000_000_000), Some(101), Some(4), Some(2), 1, Some(7))
        );
        // History written by one version is read by the next, and what's unknown stays unknown.
        assert_eq!(serde_json::from_str::<Reading>(&serde_json::to_string(&r).unwrap()).unwrap(), r);
        assert_eq!(serde_json::from_str::<Reading>(r#"{"time":1,"new_thing":2}"#).unwrap().replaced, None);
    }

    #[test]
    fn no_answer_is_never_good_news() {
        let m = |s: &str| json!({"smartctl": {"messages": [{"string": s, "severity": "error"}]}}).to_string();
        assert_eq!(parse(&m("Device is in STANDBY mode, exit(2)"), 0), Answer::Asleep);
        for s in [
            "",
            "{}",
            &m("/dev/vda: Unable to detect device type"),
            &m("Smartctl open device: /dev/sda failed: Permission denied"),
            r#"{"smart_support":{"available":false}}"#,
        ] {
            assert!(matches!(parse(s, 0), Answer::No(_)), "{s}");
        }
    }

    #[test]
    fn an_unknown_usb_case_gets_a_second_try() {
        let line = "smartctl --json -i -H -A -l devstat -n standby";
        let unknown = json!({"smartctl": {"messages": [{"string": "/dev/sdb: Unknown USB bridge [0x1234:0x5678 (0x100)]"}]}}).to_string();
        let h = Fake::new().cmd(&format!("{line} /dev/sdb"), 1, &unknown);
        assert!(matches!(ask(&h, "/dev/sdb", 0), Answer::No(w) if w.contains("USB case")));
        let h = h.cmd(&format!("{line} -d sat /dev/sdb"), 0, &sata(&[], 0).to_string());
        assert!(matches!(ask(&h, "/dev/sdb", 0), Answer::Read(_)));
        let sleep = r#"{"smartctl":{"messages":[{"string":"Device is in SLEEP mode, exit(2)"}]}}"#;
        let h = h.cmd(&format!("{line} -d sat /dev/sdb"), 2, sleep);
        assert!(matches!(ask(&h, "/dev/sdb", 0), Answer::No(_)), "a stick that can't answer isn't asleep");
        let h = h.cmd("smartctl --json -i -d sat /dev/sdb", 0, r#"{"model_name":"M"}"#);
        assert_eq!(ask(&h, "/dev/sdb", 0), Answer::Asleep);
    }
}
