// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Words on a line: dates, wrapping, and a safe way to show what a log said.

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// `Dec 28, 5:12 PM`; the year only when it's another one.
pub fn when(t: u64) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let local = |t: u64| unsafe {
        let (mut tm, t) = (std::mem::zeroed::<libc::tm>(), t as libc::time_t);
        libc::localtime_r(&t, &mut tm);
        tm
    };
    let d = local(t);
    let year = if d.tm_year == local(now()).tm_year { String::new() } else { format!(", {}", d.tm_year + 1900) };
    let h = d.tm_hour % 12;
    format!(
        "{} {}{year}, {}:{:02} {}",
        M[d.tm_mon.clamp(0, 11) as usize],
        d.tm_mday,
        if h == 0 { 12 } else { h },
        d.tm_min,
        if d.tm_hour < 12 { "AM" } else { "PM" }
    )
}

pub fn wrap(text: &str, width: usize, indent: &str) -> String {
    let mut out = String::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for w in para.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > width.saturating_sub(indent.len()) {
                out.push_str(&format!("{indent}{line}\n"));
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(w);
        }
        out.push_str(&format!("{indent}{line}\n"));
    }
    out
}

/// A log can hold codes that move the cursor or retitle the terminal. Show them, don't obey them.
pub fn tame(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c == '\t' {
                ' '
            } else if c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c) || ('\u{2066}'..='\u{2069}').contains(&c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(wrap("one two three", 9, "  "), "  one two\n  three\n");
        assert_eq!(tame("a\x1b[2Jb\u{202e}"), "a\u{fffd}[2Jb\u{fffd}");
    }
}
