// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Which drives there are, what they say about themselves, and what that means.
//! Everything here only reads. Phosphor Vault is meant to use the same crate, so both
//! apps say the same thing about the same drive (D12).

pub mod history;
pub mod host;
pub mod inventory;
pub mod judge;
pub mod smart;

pub use history::Log;
pub use host::{Host, Real};
pub use inventory::{drives, Drive, Volume};
pub use judge::{judge, Level, Note, Verdict};
pub use smart::{Answer, Kind, Reading};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// `1.8 TB`, counted in thousands like the label on the box.
pub fn size(b: u64) -> String {
    const U: [&str; 6] = ["bytes", "KB", "MB", "GB", "TB", "PB"];
    let (mut v, mut u) = (b as f64, 0);
    while v >= 999.5 && u < 5 {
        v /= 1000.0;
        u += 1;
    }
    match u {
        0 if b == 1 => "1 byte".into(),
        0 => format!("{b} bytes"),
        _ if v < 9.95 => format!("{} {}", format!("{v:.1}").trim_end_matches(".0"), U[u]),
        _ => format!("{v:.0} {}", U[u]),
    }
}

/// `21,666`
pub fn count(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `2 years 3 months` of being switched on.
pub fn hours(h: u64) -> String {
    let s = |n: u64, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    let days = h / 24;
    let (y, m) = (days / 365, days % 365 / 30);
    match (y, m) {
        (0, 0) if days == 0 => s(h, "hour"),
        (0, 0) => s(days, "day"),
        (0, m) if m < 12 => s(m, "month"),
        (y, 0) => s(y, "year"),
        (y, m) if m < 12 => format!("{} {}", s(y, "year"), s(m, "month")),
        (y, _) => s(y + 1, "year"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        assert_eq!([0, 999, 1000, 1234567].map(count), ["0", "999", "1,000", "1,234,567"]);
        assert_eq!(
            [0, 1, 999, 1000, 1_840_000_000_000, 2_000_398_934_016, 999_600].map(size),
            ["0 bytes", "1 byte", "999 bytes", "1 KB", "1.8 TB", "2 TB", "1 MB"]
        );
        assert_eq!([1, 30, 24 * 45, 24 * 365, 24 * 830, 24 * 364].map(hours), ["1 hour", "1 day", "1 month", "1 year", "2 years 3 months", "1 year"]);
    }
}
