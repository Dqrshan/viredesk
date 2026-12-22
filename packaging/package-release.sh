#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 4 || ! $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Usage: $0 VERSION LINUX_X64_BINARY WINDOWS_X64_EXE OUTPUT_DIRECTORY" >&2
    exit 2
fi

root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
version=$1
linux=$(realpath -e -- "$2")
windows=$(realpath -e -- "$3")
mkdir -p -- "$4"
output=$(realpath -e -- "$4")
appimagetool=$(command -v "${APPIMAGETOOL:-appimagetool}")
wixl=$(command -v "${WIXL:-wixl}")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

linux_root="$work/linux"
install -Dm755 "$linux" "$linux_root/usr/bin/viredesk"
install -Dm644 "$root/packaging/viredesk.desktop" "$linux_root/usr/share/applications/viredesk.desktop"
install -Dm644 "$root/packaging/viredesk.metainfo.xml" "$linux_root/usr/share/metainfo/viredesk.metainfo.xml"
install -Dm644 "$root/packaging/viredesk.svg" "$linux_root/usr/share/icons/hicolor/scalable/apps/viredesk.svg"

deb_root="$work/deb"
cp -a "$linux_root" "$deb_root"
install -Dm644 "$root/LICENSE" "$deb_root/usr/share/doc/viredesk/copyright"
mkdir -p "$deb_root/DEBIAN"
installed_size=$(du -sk "$deb_root/usr" | cut -f1)
cat > "$deb_root/DEBIAN/control" <<CONTROL
Package: viredesk
Version: $version
Section: net
Priority: optional
Architecture: amd64
Maintainer: VireDesk contributors <77528189+Dqrshan@users.noreply.github.com>
Homepage: https://github.com/Dqrshan/viredesk
Installed-Size: $installed_size
Depends: libc6 (>= 2.35), libgcc-s1, libpipewire-0.3-0 (>= 0.3.65) | libpipewire-0.3-0t64 (>= 0.3.65), libegl1, libgl1, libxkbcommon0
Recommends: xdg-desktop-portal
Description: Remote desktop for attended support
 Share your screen or control a remote desktop with the host's approval.
CONTROL
dpkg-deb --root-owner-group --build "$deb_root" "$output/viredesk_${version}_amd64.deb"

rpm_top="$work/rpmbuild"
mkdir -p "$rpm_top/SOURCES"
install -Dm644 "$root/LICENSE" "$linux_root/usr/share/licenses/viredesk/LICENSE"
tar -czf "$rpm_top/SOURCES/viredesk-linux-root.tar.gz" -C "$linux_root" .
rpmbuild -bb --target x86_64 --define "_topdir $rpm_top" --define "app_version $version" "$root/packaging/viredesk.spec"
cp "$rpm_top/RPMS/x86_64/viredesk-$version-1.x86_64.rpm" "$output/"

appdir="$work/VireDesk.AppDir"
cp -a "$linux_root" "$appdir"
install -m755 "$root/packaging/AppRun" "$appdir/AppRun"
ln -s usr/share/applications/viredesk.desktop "$appdir/viredesk.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/viredesk.svg "$appdir/viredesk.svg"
ln -s viredesk.svg "$appdir/.DirIcon"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$appimagetool" "$appdir" "$output/VireDesk-$version-x86_64.AppImage"

flatpak_dir="$work/flatpak"
app_id=io.github.dqrshan.viredesk
runtime_branch=25.08
flatpak build-init --arch=x86_64 "$flatpak_dir" "$app_id" \
    org.freedesktop.Sdk org.freedesktop.Platform "$runtime_branch"
cp -a "$linux_root/usr/." "$flatpak_dir/files/"
mv "$flatpak_dir/files/share/applications/viredesk.desktop" \
    "$flatpak_dir/files/share/applications/$app_id.desktop"
mv "$flatpak_dir/files/share/icons/hicolor/scalable/apps/viredesk.svg" \
    "$flatpak_dir/files/share/icons/hicolor/scalable/apps/$app_id.svg"
sed -i "s/^Icon=viredesk$/Icon=$app_id/" "$flatpak_dir/files/share/applications/$app_id.desktop"
sed "s/>viredesk.desktop</>$app_id.desktop</" "$root/packaging/viredesk.metainfo.xml" \
    > "$flatpak_dir/files/share/metainfo/$app_id.metainfo.xml"
rm "$flatpak_dir/files/share/metainfo/viredesk.metainfo.xml"
flatpak build-finish --command=viredesk --no-inherit-permissions \
    --share=network --share=ipc --socket=wayland --socket=fallback-x11 --device=dri "$flatpak_dir"
flatpak build-export --arch=x86_64 "$work/ostree" "$flatpak_dir" stable
flatpak build-bundle --arch=x86_64 --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$work/ostree" "$output/VireDesk-$version-x86_64.flatpak" "$app_id" stable

windows_dir="$work/windows"
mkdir "$windows_dir"
install -m755 "$windows" "$windows_dir/viredesk.exe"
install -m644 "$root/LICENSE" "$windows_dir/LICENSE"
cp "$root/packaging/viredesk.wxs" "$windows_dir/"
(
    cd "$windows_dir"
    "$wixl" -a x64 -D "Version=$version" -o "$output/VireDesk-$version-x64.msi" viredesk.wxs
)
install -m755 "$windows" "$output/viredesk-windows-x64.exe"

cp "$root/README.md" "$windows_dir/"
cp -r "$root/docs" "$windows_dir/"
(cd "$windows_dir" && zip -q -r "$output/viredesk-windows-x64.zip" viredesk.exe LICENSE README.md docs)

linux_archive="$work/archive"
mkdir "$linux_archive"
install -m755 "$linux" "$linux_archive/viredesk"
cp "$root/LICENSE" "$root/README.md" "$linux_archive/"
cp -r "$root/docs" "$linux_archive/"
tar -czf "$output/viredesk-linux-x64.tar.gz" -C "$linux_archive" viredesk LICENSE README.md docs

(
    cd "$output"
    sha256sum "viredesk_${version}_amd64.deb" "viredesk-$version-1.x86_64.rpm" \
        "VireDesk-$version-x86_64.AppImage" "VireDesk-$version-x86_64.flatpak" "VireDesk-$version-x64.msi" \
        viredesk-windows-x64.exe viredesk-linux-x64.tar.gz viredesk-windows-x64.zip > SHA256SUMS.txt
)
