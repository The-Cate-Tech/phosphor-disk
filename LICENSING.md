# Phosphor Disk: Licensing

## This project

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. The names "Phosphor" and "Phosphor Disk" and the icon are trademarks; see [TRADEMARKS.md](TRADEMARKS.md).

## Rules every Phosphor app follows

- Third-party tools are called as separate programs where possible, never linked unless their licence is compatible and recorded here.
- GPL-2.0-only tools are only ever called as separate programs.
- Nothing proprietary is bundled or redistributed. Where a proprietary component is needed, the app points to the vendor or distro source and shows its licence before install.
- Model weights are never bundled; users load their own.

## Dependencies and notes (from planning; verify each before use)

- smartmontools is GPL-2.0-or-later. nvme-cli is GPL-2.0-only, so call it as a separate program and never link it. UDisks2 is used over D-Bus.
- Drive rating data (TBW per model): only from the user or vendor spec sheets they enter. No scraped database.

## To verify before code

- [ ] Every item above checked against its current upstream licence file, with the date checked.
- [ ] Every Rust crate or Python package added gets a row here: name, licence, how it's used.
- [ ] Bundled fonts: Inter (OFL) and any others, with their licence files.
