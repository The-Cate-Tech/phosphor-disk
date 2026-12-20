# Phosphor Disk: Test plan

Planned. Fill in the real checklist as features land.

## Every release

1. Clean containers: Rocky 10.3 (reference), Fedora (current), Debian stable, Arch.
2. `phosphor-disk --selftest` passes in each, including under `unshare -rn`.
3. Each package installs and launches: RPM, .deb, Arch, AppImage, Flatpak, tarball build.
4. On Petra for real: the v0.1 scope, item by item, with results written here.

## Safety checks

- Every change the app makes appears in the journal, and undo works where promised.
- With the bus on, a model can only propose; nothing changes without approval.
- Fence: never format, partition, or delete outside the cleanup list. Partitioning isn't in scope at all.
