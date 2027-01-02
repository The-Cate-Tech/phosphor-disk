# Phosphor Disk: Testing

Everything here was run by Claude on 2026-12-29, in containers and a virtual machine. **Nobody has tried 0.1.0 on real hardware yet.** The list at the end says what's open.

## Automatic

- 33 unit tests: `cargo test --workspace`. No warnings from `cargo clippy`.
- `phosphor-disk --selftest`, also inside the RPM build.
- GitHub runs both on every push, and runs the self-test, `space` and `cleanup` with networking removed.

## Rocky 10.3 virtual machine, SELinux enforcing, no desktop

Emulated drives: NVMe, SATA SSD, SATA hard drive, USB stick, two virtio. Real `smartctl`, systemd, polkit and passwords.

| What | Result |
|---|---|
| Install from the RPM without a desktop: no GTK is pulled in | works |
| The timer is on after installing, and the first note is written at once | works |
| The daily note in its closed-off service, no SELinux denials | works |
| NVMe, SSD and hard drive are read; virtual drives and the USB stick say "can't tell" and why | works |
| Reading over SSH asks for a password; a wrong password changes nothing | works |
| `log off` stays off after an update; `log on` turns it back on | works |
| Removing the RPM removes the timer and the notes | works |
| Trim the log: 470 MB promised, 470 MB freed, 184 MB left | works |
| Clear downloaded packages: 156 MB promised, 156 MB freed | works |
| Remove old kernels, four installed and the oldest running: the one it named is gone, the newest two and the running one stay | works |
| Answering "no" changes nothing | works |

## Rocky 10 container, the window on a virtual screen

| What | Result |
|---|---|
| All three pages, a drive's page, Settings, at 1060 and 380 pixels wide | looked at, works |
| Without permission to read, it says so and shows the last daily note | works |
| Space with a locked folder and a folder name containing `<b>&` | works |
| Trash: Cancel keeps it, "Delete for good" empties it (30 MB, a real file) | works |
| A real unused Flatpak runtime, removed from the terminal | works |

## Found and fixed while testing

- **Removing old kernels removed one too many.** dnf's own option for it ignores the number to keep (D27). Disk now names the packages.
- A USB stick that doesn't know the question was shown as "asleep".
- On a refused password, some messages said nothing was changed when nothing was going to be.
- The Space and Cleanup pages were too wide for a narrow window.

## Not tested

- Real drives of any kind: SATA, NVMe, USB cases, RAID cards
- A drive that's really failing. The rules are only tested with made-up numbers
- GNOME's own password window, and reading without a password in a real desktop session
- Trash on a second drive
- A folder with millions of files, or a hard drive of several TB
- A screen reader
- RHEL itself (only Rocky)

## By hand, on a real PC

1. Open Disk. No password question; every drive is listed with the right name and size.
2. Compare one drive with `sudo smartctl -a /dev/sda`: temperature, hours, data written, wear.
3. A drive pool (LVM) shows on both drives, each naming the other.
4. Space: choose the system drive, go into a folder, go back up, open one in Files.
5. Cleanup: clean one entry that shows an amount. The password window appears, and the freed amount fits.
6. Settings: switch the daily note off and on. Each asks for a password.
7. The next day: `phosphor-disk drives` over SSH, then `Ctrl+C` at the password. It shows yesterday's note with its time.

## 0.1.1: the update check (2027-01-01)

By Claude, in a Rocky 10.3 container. Dennis has not tested this version.

- Tested: all 37 unit tests and the lint on Rocky 10.3.
- The check is tested against what PackageKit and dnf really said on Rocky 10.3 and Fedora 45, recorded with Phosphor Local AI 0.21.0: an update waiting, nothing waiting, the service gone, the signing key missing, the repository out of reach.
- The RPM was built without internet, then tested on a clean Rocky 10.3 (2027-01-02): the public version installed from the live repository, updated to this one through PackageKit, started, and removed. The same check code, run there as an ordinary account, said newest, then named this version when it was offered, then newest again. With PackageKit missing it said it couldn't check.
- Not tested: the button clicked in Phosphor Disk's window, on GNOME or on KDE.
