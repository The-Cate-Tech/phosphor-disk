# Phosphor Disk: Licensing

## This project

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. The names "Phosphor" and "Phosphor Disk" and the icon are trademarks; see [TRADEMARKS.md](TRADEMARKS.md).

## Rules every Phosphor app follows

- Third-party tools are called as separate programs where possible, never linked unless their licence is compatible and recorded here.
- GPL-2.0-only tools are only ever called as separate programs.
- Nothing proprietary is bundled or redistributed. Where a proprietary component is needed, the app points to the vendor or distro source and shows its licence before install.
- Model weights are never bundled; users load their own.

## What it uses

Nothing below is bundled, except the Rust crates and the four letter outlines.

| What | Licence | How |
|---|---|---|
| smartmontools (`smartctl`) | GPL-2.0-or-later | separate program |
| util-linux (`lsblk`) | GPL-2.0-or-later and others | separate program |
| dnf, rpm, systemd (`journalctl`, `systemctl`), polkit (`pkexec`), Flatpak, GLib (`gio`) | GPL and LGPL | separate programs |
| GTK 4, libadwaita, Pango, Cairo | LGPL-2.1-or-later (Cairo: or MPL-1.1) | linked dynamically, window only |
| Rust crates | see [THIRD-PARTY.md](THIRD-PARTY.md); a script refuses any licence that wasn't reviewed | compiled in |
| Inter ExtraBold | OFL-1.1 | outlines of four letters in the icon |

The licences of the system programs are as listed by Rocky Linux 10's packages. The map's layout was written from the published description of squarified treemaps, not from anyone's code. No table of drive ratings is included (D25).
