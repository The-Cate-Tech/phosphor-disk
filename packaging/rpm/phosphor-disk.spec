# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Dennis Walter Godowsky
#
# RPM for RHEL 10 / Rocky 10 / AlmaLinux 10. Built offline from the vendored
# tarball, which carries this spec:
#   rpmbuild -ta phosphor-disk-0.1.1-vendored.tar.gz
# A package names the computer that built it; this says none.
%global _buildhost localhost
%global debug_package %{nil}
%global app_id io.github.the_cate_tech.PhosphorDisk
# The window's libraries are recommended, not required (D16): on a server without a
# desktop, or with a broken one, the terminal program must still install and run.
%global __requires_exclude_from ^%{_libexecdir}/phosphor-disk-window$

Name:           phosphor-disk
Version:        0.1.1
Release:        1%{?dist}
Summary:        Drive health in plain English, a space map, and cleanup that asks
# The programs also contain Rust crates under these licences; see THIRD-PARTY.md.
License:        GPL-3.0-or-later AND MIT AND (MIT OR Apache-2.0) AND (Unlicense OR MIT) AND Unicode-3.0
URL:            https://github.com/The-Cate-Tech/phosphor-disk
Source0:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendored.tar.gz

BuildRequires:  rust >= 1.92
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  pkgconfig(gtk4) >= 4.14
BuildRequires:  pkgconfig(libadwaita-1) >= 1.5
BuildRequires:  desktop-file-utils
BuildRequires:  libappstream-glib

BuildRequires:  systemd-rpm-macros

Requires:       hicolor-icon-theme
Requires:       polkit
Requires:       smartmontools
Requires:       util-linux
Requires:       dnf
Requires:       systemd
%{?systemd_requires}
Recommends:     gtk4 >= 4.14
Recommends:     libadwaita >= 1.5
# GTK stops at start without it and doesn't ask for it.
Recommends:     libglvnd-gles
# The Trash on other drives
Recommends:     gvfs

%description
Asks every drive how it is and says it in plain English, notices when something
gets worse over time, draws a map of what is using space, and lists what can be
cleaned up. Each cleanup is one command, shown first, and nothing is deleted
until you say yes. Never formats or partitions. Has a window and a terminal mode
that works without a desktop. No telemetry.

%prep
%autosetup

%build
make CARGO_FLAGS="--frozen --offline"

%install
%make_install PREFIX=%{_prefix}
install -dm755 %{buildroot}%{_sharedstatedir}/phosphor-disk

%check
cargo test --release --frozen --offline --workspace
%{buildroot}%{_bindir}/phosphor-disk --selftest
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstream-util validate-relax --nonet %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml

%post
%systemd_post phosphor-disk-log.timer
# Start it now too, not only after the next restart. Someone who switched it off
# keeps it off: updates don't come through here.
if [ $1 -eq 1 ] && [ -d /run/systemd/system ] && systemctl is-enabled --quiet phosphor-disk-log.timer 2>/dev/null; then
    systemctl daemon-reload || :
    systemctl start phosphor-disk-log.timer || :
    # The first note, so there is something to compare with from today on.
    systemctl start --no-block phosphor-disk-log.service || :
fi

%preun
%systemd_preun phosphor-disk-log.timer

%postun
%systemd_postun phosphor-disk-log.timer

%files
%license LICENSE THIRD-PARTY.md TRADEMARKS.md
%doc README.md CHANGELOG.md DECISIONS.md PRIVACY.md SECURITY.md
%{_bindir}/phosphor-disk
%{_libexecdir}/phosphor-disk-window
%{_libexecdir}/phosphor-disk-helper
%{_unitdir}/phosphor-disk-log.service
%{_unitdir}/phosphor-disk-log.timer
%{_presetdir}/80-phosphor-disk.preset
%{_datadir}/polkit-1/actions/%{app_id}.policy
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
# Tells Phosphor Local AI that Disk is here. The folder is shared by all Phosphor apps.
%dir %{_datadir}/phosphor
%dir %{_datadir}/phosphor/tools
%{_datadir}/phosphor/tools/phosphor-disk.json
%{_mandir}/man1/phosphor-disk.1*
%{_datadir}/icons/hicolor/*/apps/%{app_id}.*
%dir %{_sharedstatedir}/phosphor-disk
%ghost %{_sharedstatedir}/phosphor-disk/health.jsonl
%ghost %{_sharedstatedir}/phosphor-disk/cleaned.jsonl
%ghost %{_sharedstatedir}/phosphor-disk/health.lock
%ghost %{_sharedstatedir}/phosphor-disk/cleanup.lock

%changelog
* Fri Jan 01 2027 Dennis Walter Godowsky - 0.1.1-1
- Check for updates gives a real answer

* Tue Dec 29 2026 Dennis Walter Godowsky - 0.1.0-1
- First release
