> Kept as written when the repo was created. Later changes go in DECISIONS.md, not here.

# Phosphor Disk — Handoff

Drive health in plain English, a map of what's using space, and cleanup that only proposes.

- Repo The-Cate-Tech/phosphor-disk. App ID io.github.the_cate_tech.PhosphorDisk. Command `phosphor-disk`.
- Icon: a black 2.5" SSD with a white label outline and a white health bar, "Disk" in green.
- Stack: Rust + GTK4/libadwaita. UDisks2 over D-Bus, smartctl and nvme-cli as separate programs.

## What sets it apart

- Lifespan forecast: logs SMART data daily, then says "at your pace this SSD reaches its rated writes in about X years". It's built from your own trend, not one reading.
- Plain SMART: "3 reallocated sectors, up from 0 last month — back this up now" instead of a raw table. Links to Rewind's backup.
- Multi-drive overview: made for PCs with many drives (8, for example). One screen with every drive, its role (boot, Resolve LVM, static storage), health, temperature and space.
- Cleanup proposals with exact sizes, nothing auto-deleted:
  - dnf cache
  - old journals (vacuum)
  - unused Flatpak runtimes
  - Trash
  - old kernels beyond the last N
  - duplicates (through Fi's engine)

## v0.1 scope

- Drive list with health status, temperature, hours, and written TB vs rating.
- A space map (sunburst or treemap) per mount, with "Open in Fi".
- The cleanup list. Each item shows its command, size and risk, and runs through polkit with a journal entry.

## Later

- Trend graphs, alerts (notification on a health change), the lifespan forecast.
- A read-only surface scan for HDDs.

## Phosphor and local models

- The model answers "why is my disk full?" from the space map data and explains SMART attributes. Every number comes from code.
- Bus tools: `drives`, `health`, `space`, `propose_cleanup`. Doctor calls Disk for the full-disk rules.
- Fence: never format, partition, or delete outside the cleanup list. Partitioning isn't in scope at all.

## Licensing notes

- smartmontools is GPL-2.0-or-later. nvme-cli is GPL-2.0-only, so call it as a separate program and never link it. UDisks2 is used over D-Bus.
- Drive rating data (TBW per model): only from the user or vendor spec sheets they enter. No scraped database.

## Decisions (2026-12-20)

1. NAS drive health lives in Phosphor Vault, not Disk. Disk and Vault share one SMART engine, so the readings and the plain-English wording match.

## Open questions for Dennis

1. Should SMART logging run as a user timer, or only while the app is open?
