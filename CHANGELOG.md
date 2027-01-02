# Changelog

## 0.1.1 — 2027-01-01

- **Check for updates gives a real answer.** It could say "the newest" when nobody had been able to look: `dnf`, run by an ordinary account, leaves the signed Phosphor repository out and still ends as if all were well. It now asks the system's package service first (PackageKit, the one behind GNOME Software and KDE Discover) and `dnf` only where that can't be asked. It reads what they say, not only how they end, and says "couldn't check" when a software source couldn't be read. With an update waiting it opens Discover on KDE and GNOME Software elsewhere.

## 0.1.0 — 2026-12-29

First release.

- Every drive on one screen: health in plain English, temperature, age, data written, rated life used, what it's for, how full it is.
- Notes the numbers once a day and says when something has got worse. Can be switched off.
- Drives in trouble come first. A drive that can't be read is "can't tell", never "healthy".
- A map of what's using space, for your home folder, any drive or any folder. Click to go deeper, open in Phosphor Files.
- Five cleanups, each measured, explained and asked separately: downloaded packages, old logs, old kernels, unused Flatpak runtimes, the Trash.
- Your drive's rating in TB can be typed in.
- Everything in the terminal too, without GTK.
- Phosphor Link: Phosphor Local AI can read the drive list and the cleanup list. Off by default.
