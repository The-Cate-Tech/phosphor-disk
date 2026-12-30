// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! What Phosphor Local AI may ask of Disk: two questions, no actions (D19). The model
//! can run on another computer, so serial numbers and account names stay out of the
//! answers, and folder names aren't offered at all.

use crate::settings::Settings;
use crate::view::{headline, level};
use crate::{runner, text::tame};
use drive_health::size;
use serde_json::{json, Value};

pub const OFF: &str = "Phosphor Link is switched off. Only the user can switch it on: in Disk under Settings, or with: phosphor-disk link on";

pub fn schema() -> Value {
    let tool = |name: &str, about: &str| {
        json!({ "type": "function", "function": { "name": name, "description": about,
            "parameters": { "type": "object", "properties": {}, "additionalProperties": false } } })
    };
    json!([
        tool("drives", "Every drive in this PC: health in plain English, temperature, age, data written, what it's for, and how full it is. Uses the last daily reading; changes nothing."),
        tool("cleanup", "What could be cleaned up on this PC, how much space each would free, the risk, and the command. Changes nothing: only the user can clean up, in Phosphor Disk."),
    ])
}

/// Attached drives have your account name in their path: /run/media/NAME/STICK
fn hide(t: &str) -> String {
    let t = tame(t);
    let mut p: Vec<&str> = t.split('/').collect();
    for (i, before) in [(4, "/run/media"), (2, "/home")] {
        if p.len() >= i && t.starts_with(&format!("{before}/")) {
            let at = before.matches('/').count() + 1;
            if at < p.len() {
                p[at] = "[user]";
            }
        }
    }
    p.join("/")
}

pub fn call(tool: &str) -> Result<Value, String> {
    if !Settings::load().link {
        return Err(OFF.into());
    }
    answer(tool)
}

pub fn answer(tool: &str) -> Result<Value, String> {
    let s = Settings::load();
    match tool {
        "drives" => {
            let c = runner::known()?;
            let list: Vec<Value> = c
                .iter()
                .map(|c| {
                    json!({
                        "drive": c.drive.name, "model": tame(&c.drive.title()), "kind": c.drive.sort(), "size": size(c.drive.size),
                        "health": level(c.verdict.level).1.to_lowercase(), "summary": tame(&c.verdict.line),
                        "notes": c.verdict.notes.iter().map(|n| json!({ "title": tame(&n.title), "meaning": n.what })).collect::<Vec<_>>(),
                        "facts": c.facts(&s).into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>(),
                        "used_for": c.drive.role().split(", ").map(hide).collect::<Vec<_>>().join(", "),
                        "space": c.drive.space().map(|(u, t)| format!("{} of {} used", size(u), size(t))),
                        "read": c.note(),
                    })
                })
                .collect();
            Ok(json!({ "summary": headline(&c), "drives": list }))
        }
        "cleanup" => Ok(json!({
            "items": runner::measure().iter().map(|i| json!({
                "title": i.job.title(), "what": i.job.what(), "risk": i.job.lasting(), "command": i.line,
                "frees": match &i.frees { Ok(0) => "nothing".into(), Ok(n) => size(*n), Err(e) => format!("unknown: {e}") },
            })).collect::<Vec<_>>(),
            "how": "The user opens Phosphor Disk and chooses Cleanup. You can't do this for them.",
        })),
        _ => Err("Disk has two tools: drives and cleanup".into()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_stay_home() {
        assert_eq!(super::hide("/run/media/dan/STICK"), "/run/media/[user]/STICK");
        assert_eq!(super::hide("/home/dan/x"), "/home/[user]/x");
        assert_eq!(super::hide("/mnt/games"), "/mnt/games");
        assert_eq!(super::hide("System"), "System");
    }
}
