// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! No computer's own name in this repository (the Phosphor suite's rule of 2027-01-01).
//!
//! Text pasted from a terminal or a log carries account and computer names, home folders and
//! private addresses. This test can't know the real ones and must not name them, so it allows
//! the made-up ones below and stops at any other. Adding a name to a list says "I made this
//! one up". Never add one you read off a screen.
use std::{path::Path, process::Command};

const ACCOUNTS: &[&str] = &["alex", "dan", "me", "mia", "sam", "user", "x", "you"];
const COMPUTERS: &[&str] = &["bluebird", "desktop", "laptop", "this-computer", "workstation"];
const TAILNET_ADDRESSES: &[&str] = &["100.64.0.0", "100.101.102.103"];

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || "_.-".contains(c)
}

fn problems(text: &str) -> Vec<String> {
    let mut bad = vec![];
    for (i, _) in text.match_indices("/home/") {
        let rest = &text[i + 6..];
        let name = &rest[..rest.find(|c| !word(c)).unwrap_or(rest.len())];
        if !name.is_empty() && rest[name.len()..].starts_with('/') && !ACCOUNTS.contains(&name) {
            bad.push(format!("a home folder: /home/{name}/"));
        }
    }
    for (i, _) in text.match_indices('@') {
        let account = text[..i].rsplit(|c| !word(c)).next().unwrap_or("");
        let rest = &text[i + 1..];
        let computer = &rest[..rest.find(|c| !word(c)).unwrap_or(rest.len())];
        let after = &rest[computer.len()..];
        // the start of a web address (https://me:pw@host) is no prompt
        let before = text[..i - account.len()].chars().next_back();
        let prompt = !account.is_empty() && !computer.is_empty() && (after.starts_with(":~") || after.starts_with(":/"));
        if prompt && !matches!(before, Some(':' | '/')) && !(ACCOUNTS.contains(&account) && COMPUTERS.contains(&computer)) {
            bad.push(format!("a terminal prompt: {account}@{computer}"));
        }
    }
    for name in text.split(|c| !word(c)) {
        let name = name.trim_matches('.');
        if let Some(net) = name.strip_suffix(".ts.net") {
            if net.contains('.') && !net.ends_with(".tail1234") {
                bad.push(format!("a tailnet name: {name}"));
            }
        }
        let n: Vec<u8> = name.split('.').filter_map(|p| p.parse().ok()).collect();
        let address = n.len() == 4 && name.split('.').count() == 4;
        if address && n[0] == 100 && (64..128).contains(&n[1]) && !TAILNET_ADDRESSES.contains(&name) {
            bad.push(format!("a tailnet address: {name}"));
        }
    }
    bad
}

#[test]
fn every_file_names_only_made_up_computers_and_accounts() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    // a source archive has no .git: the files are checked where they are pushed from
    let Some(root) = here.ancestors().find(|p| p.join("Cargo.lock").exists() && p.join(".git").exists()) else {
        return;
    };
    let out = Command::new("git").args(["-c", "safe.directory=*", "ls-files", "-z"]).current_dir(root).output();
    let Ok(out) = out else { return };
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let mut found = vec![];
    for name in String::from_utf8_lossy(&out.stdout).split('\0').filter(|n| !n.is_empty()) {
        if name.ends_with("no_local_names.rs") {
            continue; // its own examples
        }
        let Ok(data) = std::fs::read(root.join(name)) else { continue };
        if data.iter().take(4000).any(|b| *b == 0) {
            continue; // a picture or a font
        }
        let text = String::from_utf8_lossy(&data);
        found.extend(problems(&text).into_iter().map(|p| format!("{name}: {p}")));
        if name.ends_with(".spec") && !text.contains("%global _buildhost localhost") {
            found.push(format!("{name}: the package would name the computer that builds it"));
        }
    }
    assert!(found.is_empty(), "{}\nUse a made-up name from this file, never one read off a screen.", found.join("\n"));
}

#[test]
fn a_pasted_name_is_told_from_a_made_up_one() {
    for (text, caught) in [
        ("ssh pc.tail9f3c21.ts.net", true),
        ("dana@greybox:~/Downloads$ ls", true),
        ("File \"/home/dana/x.rs\"", true),
        ("tailscale ip -> 100.87.12.4", true),
        ("ssh desktop.tail1234.ts.net; you@this-computer:~$ ls /home/you/x 100.101.102.103", false),
        ("https://me:pw@host.org/x root@192.168.122.50 version 1.2.3.4 someone@example.org", false),
    ] {
        assert_eq!(!problems(text).is_empty(), caught, "{text}: {:?}", problems(text));
    }
}
