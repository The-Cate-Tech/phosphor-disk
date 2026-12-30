# Security

## Reporting

Please report security problems privately: open the [Security tab](https://github.com/The-Cate-Tech/phosphor-disk/security) and choose **Report a vulnerability**. If that button isn't there, open an issue that only asks for a private contact, and leave the details out of it.

## What the root helper can and can't do

`/usr/libexec/phosphor-disk-helper` is the only part that runs as root.

- It knows eight words and takes nothing after them: no file, no drive, no command. Four read or schedule (`read-health`, `log`, `log-on`, `log-off`), three clean up (`clear-package-cache`, `trim-log`, `remove-old-kernels`), and `version` prints a number.
- Reading health needs no password for the person sitting at the PC. It only reads, and the desktop's own disk service (UDisks) already gives such numbers to that person. Over SSH it needs an administrator's password.
- Every change needs an administrator's password, each time.
- It drops the caller's environment, uses a fixed search path, and starts tools directly, without a shell.
- It never deletes a person's files. Emptying the Trash runs as you.
- It never formats, partitions, or starts a drive's self-test, and doesn't wake a sleeping drive.

The daily timer runs the same helper with the word `log`, without network access, with home folders hidden, and allowed to write only to `/var/lib/phosphor-disk`.

The window refuses to run as root.

## What a local AI can and can't do

Only after a person switches Phosphor Link on. It can ask two questions: how the drives are, and what could be cleaned up. There is no tool that changes anything.

## How this is checked

Unit tests check that every word has its own polkit action and that only reading is free. A weekly scan looks for leaked secrets (gitleaks) and dependencies with known vulnerabilities (OSV-Scanner). This app has had no outside security review.

## Supported versions

Only the newest release gets fixes.
