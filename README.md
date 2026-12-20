# Phosphor Disk

Drive health in plain English, a map of what's using space, and cleanup that only proposes.

> **Status: planning.** No code yet. This repo holds the goals, decisions and plans so the idea is fully written down before development starts. Part of the [Phosphor suite](https://github.com/The-Cate-Tech/phosphor-suite) by Cate-Tech.

## End goal

Every drive in the PC is explained in plain English: is it healthy, how long will it last at your pace, what's filling it, and what can be safely cleaned, with nothing deleted unless you approve.

## What it will do

- Lifespan forecast: logs SMART data daily, then says "at your pace this SSD reaches its rated writes in about X years". It's built from your own trend, not one reading.
- Plain SMART: "3 reallocated sectors, up from 0 last month — back this up now" instead of a raw table. Links to Rewind's backup.
- Multi-drive overview: made for machines like Petra (8 drives). One screen with every drive, its role (boot, Resolve LVM, static storage), health, temperature and space.
- Cleanup proposals with exact sizes, nothing auto-deleted:
  - dnf cache
  - old journals (vacuum)
  - unused Flatpak runtimes
  - Trash
  - old kernels beyond the last N
  - duplicates (through Fi's engine)

## First release (v0.1)

- Drive list with health status, temperature, hours, and written TB vs rating.
- A space map (sunburst or treemap) per mount, with "Open in Fi".
- The cleanup list. Each item shows its command, size and risk, and runs through polkit with a journal entry.

See [ROADMAP.md](ROADMAP.md) for what comes after.

## How it fits the suite

Group: **Everyday utilities**.

- Vault (shares the SMART engine; NAS drives live there)
- Rewind (backup prompts)
- Fi (space map opens in Fi, duplicate finder)
- Doctor (full-disk rules)

Every Phosphor app follows the same rules: zero telemetry, works fully without AI, a local model may only propose and a person approves, GPL-3.0-or-later, RHEL/Rocky 10+ first.

## Where things will live

| What | Where |
|---|---|
| Settings | `~/.config/phosphor-disk/` |
| App data and the change journal | `~/.local/share/phosphor-disk/journal.jsonl` |
| Cache (safe to delete) | `~/.cache/phosphor-disk/` |
| Phosphor bus socket (off by default) | `$XDG_RUNTIME_DIR/phosphor-disk.sock` (mode 0600) |
| polkit actions | `io.github.the_cate_tech.PhosphorDisk.<job>`, one per job, in `/usr/share/polkit-1/actions/io.github.the_cate_tech.PhosphorDisk.policy` |
| SMART history | `~/.local/share/phosphor-disk/smart.sqlite` |
| Drive ratings the user entered | `~/.config/phosphor-disk/ratings.toml` |

## Identity

- Command: `phosphor-disk`
- App ID: `io.github.the_cate_tech.PhosphorDisk`
- Repo: `The-Cate-Tech/phosphor-disk`

## Docs

| File | What's in it |
|---|---|
| [ROADMAP.md](ROADMAP.md) | v0.1 scope, what comes later, milestones |
| [DECISIONS.md](DECISIONS.md) | Every decision so far, numbered, with the reason |
| [ARCHITECTURE.md](ARCHITECTURE.md) | Stack, parts, paths, how Phosphor connects |
| [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) | What must be decided before code |
| [LICENSING.md](LICENSING.md) | Licence, every dependency and how it's used |
| [PRIVACY.md](PRIVACY.md) | Exactly what touches the network, and what never does |
| [TESTING.md](TESTING.md) | The manual and CI test plan |
| [docs/HANDOFF.md](docs/HANDOFF.md) | The original planning brief, kept as written |
| [docs/ICON.md](docs/ICON.md) | Icon spec |
| [CHANGELOG.md](CHANGELOG.md), [TRADEMARKS.md](TRADEMARKS.md) | History, name and icon rules |

## Licence

GPL-3.0-or-later. Copyright (C) 2026 Dennis Walter Godowsky. See [LICENSE](LICENSE) and [LICENSING.md](LICENSING.md).
