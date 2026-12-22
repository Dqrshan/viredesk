Name: viredesk
Version: %{app_version}
Release: 1
Summary: Remote desktop for attended support
License: MIT
URL: https://github.com/Dqrshan/viredesk
Source0: viredesk-linux-root.tar.gz
ExclusiveArch: x86_64
Requires: libEGL.so.1()(64bit), libGL.so.1()(64bit), libxkbcommon.so.0()(64bit)

# Keep the release executable identical across package formats.
%global debug_package %{nil}
%global __os_install_post %{nil}
%global source_date_epoch_from_changelog 0

%description
Share a desktop or connect to a remote screen on Linux with VireDesk.
Each session uses an invite and requires the host's approval.

%install
mkdir -p "%{buildroot}"
tar -xzf "%{SOURCE0}" -C "%{buildroot}"

%files
%{_bindir}/viredesk
%{_datadir}/applications/viredesk.desktop
%{_datadir}/metainfo/viredesk.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/viredesk.svg
%dir %{_datadir}/licenses/viredesk
%license %{_datadir}/licenses/viredesk/LICENSE
