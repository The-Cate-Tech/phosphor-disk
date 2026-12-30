// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub look: String,
    /// Phosphor Link: let Phosphor Local AI read the drive list and the cleanup list.
    pub link: bool,
    /// Terabytes the maker rates a drive for, typed in by you, by `model serial`.
    pub rated: BTreeMap<String, f64>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { look: "modern".into(), link: false, rated: BTreeMap::new() }
    }
}

fn base(var: &str, home: &str) -> PathBuf {
    let set = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute());
    set.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_else(|| "/root".into())).join(home)).join("phosphor-disk")
}
pub fn data_dir() -> PathBuf {
    base("XDG_DATA_HOME", ".local/share")
}
fn file() -> PathBuf {
    base("XDG_CONFIG_HOME", ".config").join("settings.json")
}

impl Settings {
    pub fn load() -> Settings {
        std::fs::read_to_string(file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let f = file();
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        let _ = write(&f, &serde_json::to_string_pretty(self).unwrap_or_default());
    }
}

/// Whole or not at all, and only for you.
pub fn write(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut t = path.as_os_str().to_owned();
    t.push(format!(".{}.new", std::process::id()));
    let mut f = std::fs::OpenOptions::new().create(true).truncate(true).write(true).mode(0o600).open(&t)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    std::fs::rename(&t, path)
}
