# Phosphor Disk: Roadmap

## End goal

Every drive in the PC is explained in plain English: is it healthy, how long will it last at your pace, what's filling it, and what can be safely cleaned, with nothing deleted unless you approve.

## Milestones

| Version | Meaning |
|---|---|
| 0.0 (now) | Planning repo. Docs only. Open questions answered here first. |
| 0.1 | First usable release: the scope below, all packages, tested on Rocky 10 first. |
| 0.2+ | The "Later" list, one item at a time, each with its own decision entry. |
| 1.0 | Feature-complete for the end goal, tested on Petra and clean installs, docs current. |

## v0.1 scope

- Drive list with health status, temperature, hours, and written TB vs rating.
- A space map (sunburst or treemap) per mount, with "Open in Fi".
- The cleanup list. Each item shows its command, size and risk, and runs through polkit with a journal entry.

## Later

- Trend graphs, alerts (notification on a health change), the lifespan forecast.
- A read-only surface scan for HDDs.

## Before code starts

1. Answer [OPEN-QUESTIONS.md](OPEN-QUESTIONS.md) and move each answer into [DECISIONS.md](DECISIONS.md).
2. Verify and record every licence listed in [LICENSING.md](LICENSING.md).
3. Make the icon with `tools/make-icon.py` per [docs/ICON.md](docs/ICON.md).
4. Copy the design tokens from Phosphor Mic.
