# Phosphor Disk: Architecture

Planned design. Nothing here is built yet; update this file as code lands.

## Stack

Rust + GTK4/libadwaita. UDisks2 over D-Bus, smartctl and nvme-cli as separate programs.

## Parts

- **Window** (`phosphor-disk`): GTK4/libadwaita in the Phosphor Modern look.
- **CLI** (`phosphor-disk <command>`): plain text on the same engine. `--selftest`, `--tool-schema`, `--version` always exist.
- **Engine**: the deterministic core. Everything the app knows comes from here, never from a model.
- **Helper** (`phosphor-disk-helper`): the only part that runs as root, started by polkit for one narrow job at a time. Each job is journaled.
- **Bus** (off by default): JSON lines over `$XDG_RUNTIME_DIR/phosphor-disk.sock`. `phosphor-disk --tool-schema` prints OpenAI-style function definitions so Phosphor or any local model runner can find the tools.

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

## Phosphor and local models

- The model answers "why is my disk full?" from the space map data and explains SMART attributes. Every number comes from code.
- Bus tools: `drives`, `health`, `space`, `propose_cleanup`. Doctor calls Disk for the full-disk rules.
- Fence: never format, partition, or delete outside the cleanup list. Partitioning isn't in scope at all.

Planned bus tools: `drives`, `health`, `space`, `propose_cleanup`.

**Fence:** never format, partition, or delete outside the cleanup list. Partitioning isn't in scope at all.

The model transport is a loopback llama-server or a running Phosphor, both off by default. Models are user-loaded GGUFs and never bundled.

## Suite connections

- Vault (shares the SMART engine; NAS drives live there)
- Rewind (backup prompts)
- Fi (space map opens in Fi, duplicate finder)
- Doctor (full-disk rules)
