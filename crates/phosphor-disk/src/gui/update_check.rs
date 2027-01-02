// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Dennis Walter Godowsky
//! Is a newer version waiting? The suite's rule (SOFTWARE-MANAGERS.md in
//! The-Cate-Tech/phosphor-packages): ask PackageKit, the service behind GNOME Software and
//! KDE Discover, then dnf where PackageKit can't be asked. Looking needs no password, accepts
//! no signing key and installs nothing. "Couldn't look" is never shown as "the newest".
//!
//! This file is the same in every Phosphor app written in Rust. Change it in all of them.
use std::process::{Command, Stdio};

const COULD_NOT: &str = "couldn\u{2019}t check. Your software app shows any update";

/// Exit code, output, messages.
type Said<'a> = (Option<i32>, &'a str, &'a str);

/// Was this app installed as a package?
pub fn installed(pkg: &str) -> bool {
    Command::new("rpm").args(["-q", pkg]).output().is_ok_and(|o| o.status.success())
}

/// The version that is waiting, `None` when this is the newest, or why nobody could say.
pub fn check(pkg: &str) -> Result<Option<String>, String> {
    if !installed(pkg) {
        return Err("not installed from the Phosphor repository".into());
    }
    if let Ok((code, out, err)) = run("90", &["pkcon", "-p", "get-updates"]) {
        if let Some(answer) = packagekit(pkg, (code, &out, &err)) {
            return Ok(answer);
        }
    }
    let ask = |only: &[&str]| {
        let mut a = vec!["dnf", "--assumeno", "check-update", "--refresh"];
        a.extend_from_slice(only);
        a.push(pkg);
        run("180", &a)
    };
    let (mut code, mut out, mut err) = ask(&["--disablerepo=*", "--enablerepo=phosphor"])?;
    if !matches!(code, Some(0 | 100)) {
        (code, out, err) = ask(&[])?;
    }
    dnf(pkg, (code, &out, &err))
}

/// Runs a command with English messages, no input, and a time limit in seconds.
fn run(limit: &str, argv: &[&str]) -> Result<(Option<i32>, String, String), String> {
    let o = Command::new("timeout")
        .arg(limit)
        .args(argv)
        .envs([("LC_ALL", "C"), ("LANG", "C"), ("LANGUAGE", "C")])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{COULD_NOT} ({e})"))?;
    Ok((o.status.code(), String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into()))
}

/// PackageKit's answer, or `None` when it isn't a clear one. Its exit code can't be believed
/// by itself: it is 0 when the service can't be reached, and 5 both for "no updates" and for a
/// repository it couldn't read. So its words are read too.
fn packagekit(pkg: &str, (code, out, err): Said) -> Option<Option<String>> {
    if let Some(v) = out.split_whitespace().find_map(|w| version(w.strip_prefix(pkg)?.strip_prefix('-')?)) {
        return Some(Some(v));
    }
    let said = format!("{out}\n{err}").to_lowercase();
    let failed = ["fatal error", "failed to contact", "failed to get", "error:", "not complete", "cannot", "could not"];
    let finished = out.lines().any(|l| l.strip_prefix("Status:").is_some_and(|s| s.trim() == "Finished"));
    (matches!(code, Some(0 | 5)) && finished && !failed.iter().any(|f| said.contains(f))).then_some(None)
}

/// dnf's answer. Run by an ordinary account it leaves out a signed repository whose key isn't
/// in that account's cache, or one it can't reach, and still ends with 0.
fn dnf(pkg: &str, (code, out, err): Said) -> Result<Option<String>, String> {
    if code == Some(100) {
        let ours = out.lines().find_map(|l| {
            let mut words = l.split_whitespace();
            let (name, _arch) = words.next()?.rsplit_once('.')?;
            (name == pkg).then(|| words.next().and_then(version)).flatten()
        });
        if ours.is_some() {
            return Ok(ours);
        }
    }
    if !matches!(code, Some(0 | 100)) || left_out(&format!("{out}\n{err}")) {
        return Err(COULD_NOT.into());
    }
    Ok(None)
}

/// Do dnf's messages say that it couldn't read a repository? dnf 4 names it, dnf 5 marks each
/// thing that went wrong with ">>>".
fn left_out(said: &str) -> bool {
    let low = said.to_lowercase();
    let signs = [
        "ignoring repositories",
        "failed to download metadata",
        "errors during downloading metadata",
        "importing gpg key",
        "importing openpgp key",
        "failed to retrieve gpg key",
        "signature verification",
        "signing key not found",
        "failed to synchronize",
        "cannot download repo",
        "usable url not found",
        "curl error",
    ];
    signs.iter().any(|s| low.contains(s)) || low.lines().any(|l| l.trim_start().starts_with(">>> "))
}

/// "1:0.2.0-1.el10.x86_64" gives "0.2.0"; `None` when it doesn't start with a number.
fn version(v: &str) -> Option<String> {
    let v = v.split_once(':').map_or(v, |(_epoch, v)| v);
    v.starts_with(|c: char| c.is_ascii_digit()).then(|| v.split('-').next().unwrap_or(v).to_string())
}

/// The software manager's updates page: Discover on KDE, GNOME Software elsewhere, whichever
/// of the two is installed.
pub fn open_software() -> bool {
    let gnome: (&str, &[&str]) = ("gnome-software", &["--mode=updates"]);
    let kde: (&str, &[&str]) = ("plasma-discover", &["--mode", "update"]);
    let on_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_uppercase().contains("KDE"));
    let order = if on_kde { [kde, gnome] } else { [gnome, kde] };
    order.iter().any(|(app, args)| Command::new(app).args(*args).spawn().is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    // What the real programs said on Rocky Linux 10.3 (PackageKit 1.2.8, dnf 4.20) and on
    // Fedora 45 (PackageKit 1.4.1, dnf5 5.4.10), recorded with Phosphor Local AI 0.21.0 as an
    // ordinary account against a signed test repository: 0.20.0 installed, 0.21.0 offered.
    const PKG: &str = "phosphor-local-ai";
    /// Rocky: pk-update
    const ROCKY_PK_UPDATE: Said = (Some(0), "Transaction:\tGetting updates\nStatus: \tWaiting in queue\nStatus: \tStarting\nStatus: \tQuerying\nStatus: \tLoading cache\nPercentage:\t100\nStatus: \tFinished\nResults:\nAvailable    phosphor-local-ai-0.21.0-1.el10.noarch (phosphor)\n", "");
    /// Rocky: pk-none
    const ROCKY_PK_NONE: Said = (Some(5), "Transaction:\tGetting updates\nStatus: \tWaiting in queue\nStatus: \tStarting\nStatus: \tQuerying\nStatus: \tLoading cache\nPercentage:\t100\nStatus: \tFinished\nResults:\nThere are no updates available at this time.\n", "");
    /// Rocky: pk-gone
    const ROCKY_PK_GONE: Said = (Some(0), "Failed to contact PackageKit: Error calling StartServiceByName for org.freedesktop.PackageKit: Cannot launch daemon, file not found or permissions invalid\n", "");
    /// Rocky: pk-fatal
    const ROCKY_PK_FATAL: Said = (Some(7), "Transaction:\tGetting updates\nStatus: \tWaiting in queue\nStatus: \tStarting\nStatus: \tQuerying\nStatus: \tLoading cache\nStatus: \tDownloading repository information\nStatus: \tFinished\nResults:\nFatal error: Failed to download gpg key for repo 'phosphor': Curl error (37): Could not read a file:// file for file:///etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor [Couldn't open file /etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor]\n", "");
    /// Rocky: dnf-none
    const ROCKY_DNF_NONE: Said = (Some(0), "Phosphor apps                                   1.5 MB/s | 1.5 kB     00:00    \n", "");
    /// Rocky: dnf-update
    const ROCKY_DNF_UPDATE: Said = (Some(100), "Phosphor apps                                   317 kB/s | 689  B     00:00    \n\nphosphor-local-ai.noarch                 0.21.0-1.el10                  phosphor\n", "");
    /// Rocky: dnf-skipped-key
    const ROCKY_DNF_SKIPPED_KEY: Said = (Some(0), "Phosphor apps                                   410 kB/s | 659  B     00:00    \nPhosphor apps                                   1.2 MB/s | 1.3 kB     00:00    \nPhosphor apps                                   513 kB/s | 659  B     00:00    \n", "Importing GPG key 0x10451C8C:\n Userid     : \"Test Repo <t@example.invalid>\"\n Fingerprint: CD45 9D41 590D 9982 7FB3 9CC5 7E51 BF06 1045 1C8C\n From       : /etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor\nError: Failed to download metadata for repo 'phosphor': repomd.xml GPG signature verification error: Signing key not found\nIgnoring repositories: phosphor\n");
    /// Rocky: dnf-unreachable
    const ROCKY_DNF_UNREACHABLE: Said = (Some(0), "Phosphor apps                                   0.0  B/s |   0  B     00:00    \n", "Errors during downloading metadata for repository 'phosphor':\n  - Curl error (7): Could not connect to server for http://127.0.0.1:8099/repodata/repomd.xml [Failed to connect to 127.0.0.1 port 8099 after 0 ms: Could not connect to server]\nError: Failed to download metadata for repo 'phosphor': Cannot download repomd.xml: Cannot download repodata/repomd.xml: All mirrors were tried\nIgnoring repositories: phosphor\n");
    /// Rocky: dnf-fatal
    const ROCKY_DNF_FATAL: Said = (Some(1), "Phosphor apps                                   0.0  B/s |   0  B     00:00    \nPhosphor apps                                   398 kB/s | 659  B     00:00    \nPhosphor apps                                   0.0  B/s |   0  B     00:00    \n", "Errors during downloading metadata for repository 'phosphor':\n  - Curl error (37): Could not read a file:// file for file:///etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor [Couldn't open file /etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor]\nError: Failed to retrieve GPG key for repo 'phosphor': Curl error (37): Could not read a file:// file for file:///etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor [Couldn't open file /etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor]\n");
    /// Fedora: pk-update
    const FEDORA_PK_UPDATE: Said = (Some(0), "Transaction:\tGetting updates\nStatus: \tWaiting in queue\nStatus: \tStarting\nStatus: \tFinished\nResults:\nAvailable    phosphor-local-ai-0.21.0-1.fc45.noarch (phosphor)\n", "");
    /// Fedora: pk-none
    const FEDORA_PK_NONE: Said = (Some(5), "Transaction:\tGetting updates\nStatus: \tWaiting in queue\nStatus: \tStarting\nStatus: \tFinished\nResults:\nThere are no updates available at this time.\n", "");
    /// Fedora: pk-gone
    const FEDORA_PK_GONE: Said = (Some(0), "Failed to contact PackageKit: Error calling StartServiceByName for org.freedesktop.PackageKit: Cannot launch daemon, file not found or permissions invalid\n", "");
    /// Fedora: dnf-none
    const FEDORA_DNF_NONE: Said = (Some(0), "", "Updating and loading repositories:\n Phosphor apps                          100% |   0.0   B/s |   1.5 KiB |  00m00s\nRepositories loaded.\n");
    /// Fedora: dnf-update
    const FEDORA_DNF_UPDATE: Said = (Some(100), "Upgrades\nphosphor-local-ai.noarch 0.21.0-1.fc45 phosphor\n", "Updating and loading repositories:\n Phosphor apps                          100% |   2.1 MiB/s |   2.2 KiB |  00m00s\nRepositories loaded.\n");
    /// Fedora: dnf-skipped-key
    const FEDORA_DNF_SKIPPED_KEY: Said = (Some(0), "", "Updating and loading repositories:\n Phosphor apps                          100% |   2.1 MiB/s |   2.2 KiB |  00m00s\n Phosphor apps                          100% |   0.0   B/s |   2.2 KiB |  00m00s\n>>> repomd.xml GPG signature verification error: Signing key not found\nRepositories loaded.\n");
    /// Fedora: dnf-unreachable
    const FEDORA_DNF_UNREACHABLE: Said = (Some(0), "", "Updating and loading repositories:\n Phosphor apps                          ???% |   0.0   B/s |  -1.0   B |  ?     \n>>> Curl error (7): Could not connect to server for http://127.0.0.1:8099/repodata/repomd.xml [Failed to connect to 127.0.0.1:8099 after 0 ms: Could not connect to server] - http://127.0.0.1:8099/repodata/repomd.xml\n>>> Curl error (7): Could not connect to server for http://127.0.0.1:8099/repodata/repomd.xml [Failed to connect to 127.0.0.1:8099 after 0 ms: Could not connect to server] - http://127.0.0.1:8099/repodata/repomd.xml\n>>> Curl error (7): Could not connect to server for http://127.0.0.1:8099/repodata/repomd.xml [Failed to connect to 127.0.0.1:8099 after 0 ms: Could not connect to server] - http://127.0.0.1:8099/repodata/repomd.xml\n>>> Curl error (7): Could not connect to server for http://127.0.0.1:8099/repodata/repomd.xml [Failed to connect to 127.0.0.1:8099 after 0 ms: Could not connect to server] - http://127.0.0.1:8099/repodata/repomd.xml\n>>> Usable URL not found\nRepositories loaded.\n");
    /// Fedora: dnf-fatal
    const FEDORA_DNF_FATAL: Said = (Some(1), "", "Updating and loading repositories:\n Phosphor apps                          100% | 539.1 KiB/s |   2.2 KiB |  00m00s\nFailed to read key from file:///etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor for repository \"phosphor\": cannot open file: (2) - No such file or directory [/etc/pki/rpm-gpg/RPM-GPG-KEY-phosphor]\n");

    fn new() -> Option<String> {
        Some("0.21.0".into())
    }

    #[test]
    fn a_waiting_update_is_found() {
        assert_eq!(packagekit(PKG, ROCKY_PK_UPDATE), Some(new()));
        assert_eq!(packagekit(PKG, FEDORA_PK_UPDATE), Some(new()));
        assert_eq!(dnf(PKG, ROCKY_DNF_UPDATE), Ok(new()));
        assert_eq!(dnf(PKG, FEDORA_DNF_UPDATE), Ok(new()));
    }

    #[test]
    fn the_newest_is_called_the_newest() {
        assert_eq!(packagekit(PKG, ROCKY_PK_NONE), Some(None));
        assert_eq!(packagekit(PKG, FEDORA_PK_NONE), Some(None));
        assert_eq!(dnf(PKG, ROCKY_DNF_NONE), Ok(None));
        assert_eq!(dnf(PKG, FEDORA_DNF_NONE), Ok(None));
    }

    #[test]
    fn nobody_could_look_is_never_the_newest() {
        // PackageKit ends with 0 here although its service is gone.
        for said in [ROCKY_PK_GONE, FEDORA_PK_GONE, ROCKY_PK_FATAL] {
            assert_eq!(packagekit(PKG, said), None);
        }
        assert_eq!(packagekit(PKG, (Some(5), "Status: \tFinished\n", "Error: Failed to download metadata")), None);
        assert_eq!(packagekit(PKG, (Some(127), "", "timeout: failed to run command 'pkcon'")), None);
        assert_eq!(packagekit(PKG, (Some(124), "Status: \tQuerying\n", "")), None);
        // dnf ends with 0 in most of these.
        for said in [ROCKY_DNF_SKIPPED_KEY, ROCKY_DNF_UNREACHABLE, ROCKY_DNF_FATAL, FEDORA_DNF_SKIPPED_KEY, FEDORA_DNF_UNREACHABLE, FEDORA_DNF_FATAL]
        {
            assert!(dnf(PKG, said).is_err(), "{said:?}");
        }
    }

    #[test]
    fn only_this_package_counts() {
        let others = "Status: \tFinished\nResults:\nSecurity bash-5.2-1.el10.x86_64 (baseos)\nAvailable phosphor-local-ai-extras-1.0-1.noarch (x)\n";
        assert_eq!(packagekit(PKG, (Some(0), others, "")), Some(None));
        assert_eq!(dnf(PKG, (Some(100), "phosphor-local-ai-extras.noarch 1.0-1 x\n", "")), Ok(None));
        assert_eq!(dnf(PKG, (Some(100), "phosphor-local-ai.x86_64  1:0.9.2-3.el10  phosphor\n", "")), Ok(Some("0.9.2".into())));
        assert_eq!(packagekit(PKG, (Some(0), "Available phosphor-local-ai-1:0.9.2-3.el10.x86_64 (phosphor)", "")), Some(Some("0.9.2".into())));
    }
}
