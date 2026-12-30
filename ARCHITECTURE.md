# Phosphor Disk: Architecture

| Part | What it is |
|---|---|
| `crates/drive-health` | The drive list (`lsblk`), what a drive says (`smartctl --json`), the rules that turn numbers into words, and the daily log. Meant to be shared with Phosphor Vault |
| `crates/disk-core` | Measuring folders, the map's layout, and the five cleanups with their fixed commands |
| `crates/phosphor-disk` | `phosphor-disk` (terminal, no GTK) and `phosphor-disk-window` (GTK 4, libadwaita), on the same library |
| `crates/phosphor-disk-helper` | The only part that runs as root. Started by polkit or the timer |
| `data/phosphor-disk-log.*` | The daily timer |

## How a drive gets its verdict

1. The helper lists the drives and asks each one with `smartctl -i -H -A` (SATA also `-l devstat`), leaving sleeping drives alone.
2. `smart.rs` turns the JSON into a `Reading`. What a drive doesn't say stays unknown.
3. `history.rs` finds the oldest reading of the last 90 days to compare with.
4. `judge.rs` applies fixed rules and gives a level, a line, and a note for each thing found.

## Files

| What | Where |
|---|---|
| Daily readings | `/var/lib/phosphor-disk/health.jsonl` |
| Cleanups made as administrator | `/var/lib/phosphor-disk/cleaned.jsonl` |
| Cleanups made as you | `~/.local/share/phosphor-disk/cleaned.jsonl` |
| Settings and ratings | `~/.config/phosphor-disk/settings.json` |
| polkit actions | `/usr/share/polkit-1/actions/io.github.the_cate_tech.PhosphorDisk.policy` |
| For Phosphor Local AI | `/usr/share/phosphor/tools/phosphor-disk.json` |

## Suite connections

- Phosphor Rewind: a "Back up" button when a drive is in trouble and Rewind is installed
- Phosphor Files: opens a folder from the map
- Phosphor Local AI: `phosphor-disk call drives` and `call cleanup`
- Phosphor Vault: looks after drives in a NAS, planned on the same `drive-health`

`PHOSPHOR_DISK_DEMO=1 phosphor-disk` shows a made-up PC, for pictures.
