# Phosphor Disk: Decisions

Numbered, never renumbered. A changed decision gets a new entry that says which one it replaces and why. D1–D9 are suite-wide and identical in every Phosphor repo.

### D1. Licence: GPL-3.0-or-later

Copyright held by Dennis Walter Godowsky personally, not the LLC. Names and icons are trademarks (see TRADEMARKS.md); forks rename. Matches every Phosphor app.

### D2. Docs before code

This repo starts as plans only, so the goals, paths and decisions are written down before development and don't get lost.

### D3. Zero telemetry, offline by default

No crash reporters, no analytics, no network code unless a feature needs it. Network features are off by default and announced first. CI proves it with `--selftest` under `unshare -rn`.

### D4. Main target: RHEL/Rocky 10+

It must work first and best there. Fedora, Debian and Arch are tested too.

### D5. Packages

AppImage, RPM (el10, `rpmbuild -ta` on clean Rocky, the reference build), .deb (Debian stable), Arch PKGBUILD, Flatpak (Flathub-shaped, not submitted yet), source tarball with vendored deps, SHA256SUMS.

### D6. Propose, preview, apply, journal, undo

Phosphor and local models only ever propose. A person approves every change in a preview. Applied changes are journaled and undoable where the job allows. There is no auto-apply switch.

### D7. Facts from code, words from the model

A deterministic engine computes, reads and checks. A model only explains, names, summarises and drafts, and its output is always labelled as AI. The app works fully with no model loaded.

### D8. Never run the GUI as root

Privileged steps go through a small helper with narrow polkit actions, one action per job.

### D9. Phosphor Modern look

Dark theme, thin white structure lines, phosphor green for meaning. Tokens copied from Phosphor Mic. Word icon per the suite design guide (https://github.com/The-Cate-Tech/phosphor-suite/blob/main/DESIGN-GUIDE.md).

### D10. Stack

Rust + GTK4/libadwaita. UDisks2 over D-Bus, smartctl and nvme-cli as separate programs.

### D11. A command-line front end

`phosphor-disk` has a plain-text CLI on the same engine as the window, for scripting, SSH and headless use.

### D12. NAS drive health lives in Phosphor Vault, not Disk (2026-12-20)

Disk and Vault share one SMART engine, so the readings and the plain-English wording match.

### D13. RPM only for 0.1 (2026-12-29)

Replaces D5 for now. The suite's rule since 2026-12-23 is that an app is released when it installs from the Phosphor repository on Rocky/RHEL 10. Doctor, Notes, Scan and Rewind started the same way. The other packages can come later.

### D14. Health is noted once a day by a system timer (2026-12-29)

Answers the open question. Dennis agreed to daily logging, on by default, with a switch in Settings. It's a system timer and not one per user, because reading SMART data needs root and shouldn't need a password every day. The RPM switches it on at the first install only, so a person's "off" survives updates.

### D15. Two programs

The terminal program links no GTK, so Disk works on a server and when the desktop doesn't start. The window's libraries are only recommended by the RPM.

### D16. The root helper takes a word and nothing else

No drive names, file names or options, so there is nothing to smuggle in. The commands are built in `disk-core`, and the window, the terminal and the helper all use the same ones: what you read is what runs.

### D17. Reading health needs no password for the person at the PC

Otherwise the app would open with a password question every time. It only reads, takes no input, and UDisks already gives the same person these numbers.

### D18. `smartctl` and `lsblk`, not UDisks2 or nvme-cli

Replaces part of D10. One tool answers for SATA, NVMe and most USB cases, in the same JSON, and it works without a desktop. smartmontools is in BaseOS.

### D19. The connector only answers questions

Local AI can read the drive list and the cleanup list. The planned `space` tool is left out: folder names are private, and the model may run on another computer. Serial numbers and account names are left out for the same reason. It uses the last daily reading, so a model can never bring up a password question. No socket is needed for that, so the planned bus is dropped; the contract is the one in phosphor-doctor's `docs/CONNECTOR.md`.

### D20. History is a text file, ratings are in the settings

Replaces the planned `smart.sqlite` and `ratings.toml`. Ten drives make about a megabyte a year as JSON lines, which anyone can read and no library is needed for. Three years are kept.

### D21. Growing is worse than old

A few replaced spots that stay the same are "keep an eye on it". The same number growing within 90 days is "back up now". Cable errors only count when they grow. This is why D14 matters.

### D22. One unreadable spot on an SSD isn't an alarm

Some SSDs (Crucial's MX500 is known for it) report one pending sector for a moment and take it back. On an SSD that is "keep an eye on it", on a hard drive "back up now".

### D23. "Can't tell" is never "healthy"

A drive that's asleep, hidden behind a USB case, or without a verdict of its own is shown as unknown, with the reason.

### D24. No "clean all", nothing ticked beforehand, no `--yes`

Each cleanup is its own question. The Trash is marked as your own files, isn't counted in the total, and has a red button. In the terminal it wants the word "delete".

### D25. No maker's ratings built in

The rated terabytes aren't in the drive, and there is no list with a clear licence. You can type yours in. Where the drive says itself how much life is used, that comes first.

### D26. Duplicates stay in Phosphor Files

The planned cleanup entry "duplicates (through Fi's engine)" is left out of 0.1. Files has it, and choosing between two copies of a personal file is a different job from clearing a cache.

### D27. Old kernels are removed by name

`dnf remove --oldinstallonly --setopt=installonly_limit=2` looks like it keeps two. It doesn't: in dnf 4.20 the limit is ignored there, and only the newest and the running kernel stay. On a PC that runs its newest kernel, that leaves one, with nothing to fall back on. Found on the test machine, where Disk promised to remove one kernel and dnf removed two. Disk now works out which kernels are old, names their packages, and shows that command. Only packages that exist once per kernel are ever named, so kernel-headers and kernel-tools are safe.

### D28. Check for updates asks PackageKit first (2026-12-30)

The suite's rule since 2026-12-30; the evidence and the options that were turned down are in SOFTWARE-MANAGERS.md in The-Cate-Tech/phosphor-packages. Found with Phosphor Mic on Rocky 10.3: `dnf check-update` run by an ordinary account skips a signed repository (the key isn't in that account's dnf cache and `--assumeno` declines it) and still exits with 0, so the button said "the newest" with an update waiting. PackageKit, the service behind GNOME Software and KDE Discover, holds the key and answers correctly for any account, whichever repository the package came from. So: `pkcon -p get-updates` first; dnf only where that can't be asked, and a repository dnf skipped is reported as "couldn't check". Never `-y`, never a key accepted, nothing installed, no forced refresh (it can ask for a password). The answer is as fresh as PackageKit's cache. To install, the button opens Discover on KDE and GNOME Software elsewhere. Known gap: Fedora Workstation 44 and later, where GNOME Software no longer uses PackageKit; nothing was tested on Fedora.

### D29. Check for updates reads the words, not the exit code (2027-01-01)

The suite's rule as first written believed PackageKit's exit code. Phosphor Local AI 0.21.0 measured both programs on Rocky 10.3 and Fedora 45: `pkcon` ends with 0 when its service is gone, and with 5 both for "no updates" and for a repository it couldn't read; `dnf -q` doesn't print "Ignoring repositories"; dnf 5 marks trouble with `>>>` and names no repository. So the words are read too, `-q` is gone, and anything that isn't a clear answer is "couldn't check". The recorded answers are in the tests.
