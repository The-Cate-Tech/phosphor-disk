# Phosphor Disk

<img src="data/icons/hicolor/128x128/apps/io.github.the_cate_tech.PhosphorDisk.png" align="right" alt="">

**How are your drives doing, and what's filling them?** Disk asks each drive, tells you in plain English, and notices when something gets worse, while there's still time to back up. Then it shows what's using the space and what can safely go.

For Rocky and RHEL 10. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Dennis Godowsky, a.k.a. Cate-Tech.

![Every drive, the one in trouble first](docs/screenshots/drives.png)

## Install

Add the Phosphor repository once. After that, Disk installs and updates like everything else:

```bash
sudo dnf install https://the-cate-tech.github.io/phosphor-packages/phosphor-repo.rpm
sudo dnf install phosphor-disk
```

On a server without a desktop, leave the window's libraries out:

```bash
sudo dnf install --setopt=install_weak_deps=False phosphor-disk
```

## What it does

**Drives.** Health, temperature, age, data written, what each one is for, how full it is. Once a day it notes the numbers, because one reading says little: three replaced spots that never change are usually fine, and three that were zero last month mean back up now. You can switch the daily note off in Settings.

**Space.** A map where every folder is as large as what's in it. Click to go deeper.

![The space map](docs/screenshots/space.png)

**Cleanup.** Downloaded packages, old logs, old kernels, unused Flatpak runtimes and the Trash. You see how much each frees, what you lose, and the exact command. Each is asked separately.

![The cleanup list](docs/screenshots/cleanup.png)

## What it doesn't do

- Delete anything without asking, or anything outside that list.
- Format, partition or repair a drive.
- Call a drive healthy when it couldn't read it.
- Predict every failure. Drives can die without a warning, so keep a backup.

## In the terminal

```bash
phosphor-disk drives
phosphor-disk drive sda
phosphor-disk space /home
phosphor-disk cleanup
```

`phosphor-disk --help` lists the rest.

## AI assistance

The code, documents and icon of 0.1.0 were written with Claude Opus 5.6 (Anthropic), to Dennis Godowsky's design and decisions. The tests in [TESTING.md](TESTING.md) were run by Claude in containers and a virtual machine. The app itself contains no AI.

The policy for the whole suite: [AI-POLICY.md](AI-POLICY.md).

## More

[DECISIONS.md](DECISIONS.md) · [ARCHITECTURE.md](ARCHITECTURE.md) · [ROADMAP.md](ROADMAP.md) · [PRIVACY.md](PRIVACY.md) · [SECURITY.md](SECURITY.md) · [TESTING.md](TESTING.md) · [LICENSING.md](LICENSING.md) · [CHANGELOG.md](CHANGELOG.md) · [TRADEMARKS.md](TRADEMARKS.md)

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky.
