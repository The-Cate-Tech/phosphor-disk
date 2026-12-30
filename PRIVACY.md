# Phosphor Disk: Privacy

- **Telemetry:** none. No analytics, no crash reporter, no account.
- **Network:** Disk makes no connections. Clicking the version number has `dnf` look for an update in the Phosphor repository.
- **What it reads:** what each drive says about itself (SMART), the list of drives, and names and sizes of files in a folder you measure. Never what's inside a file.
- **What it writes down:** once a day, each drive's model, serial number, temperature, age and wear, in `/var/lib/phosphor-disk/health.jsonl`. Every account on this PC can read that file, as they can already read drives' serial numbers from the system. Three years are kept. Switch it off in Settings or with `phosphor-disk log off`; delete the notes with `sudo rm /var/lib/phosphor-disk/health.jsonl`. Removing the RPM deletes them too.
- **Cleanups** are listed in the same folder (made as administrator) or in your home folder (made as you): what, when, how much. No file names.
- **The space map** is kept in memory only.
- **AI:** none inside Disk. Phosphor Link is off by default. When it's on, Phosphor Local AI can read the drive list and the cleanup list, without serial numbers or your account name. Names of attached drives and folders stay in, except for account names in the usual places (`/home`, `/run/media`).
- **Proof:** CI runs the self-test, a folder measurement and the cleanup list with networking removed (`unshare -rn`).
