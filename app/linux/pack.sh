#!/bin/bash
# pack.sh path/to/aphelion version   Makes dist/Aphelion-Linux-x64.deb, or -arm64.deb on such a computer.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); exe=$1; version=$2; root=$(mktemp -d); id=com.aphelionbrowser.Aphelion
arch=$(dpkg --print-architecture); case $arch in amd64) name=x64;; arm64) name=arm64;; *) echo "Not made for $arch"; exit 1;; esac
install -Dm755 "$exe" "$root/usr/bin/aphelion"
strip --strip-unneeded "$root/usr/bin/aphelion"
install -Dm644 "$here/$id.desktop" "$root/usr/share/applications/$id.desktop"
install -Dm644 "$here/$id.metainfo.xml" "$root/usr/share/metainfo/$id.metainfo.xml"
install -Dm644 "$here/com.aphelionbrowser.unlock.policy" "$root/usr/share/polkit-1/actions/com.aphelionbrowser.unlock.policy"
install -Dm644 "$here/apparmor" "$root/etc/apparmor.d/aphelion"
install -Dm644 "$here/../aphelion.png" "$root/usr/share/icons/hicolor/256x256/apps/$id.png"
install -Dm644 "$here/../../design/icon.svg" "$root/usr/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 "$here/../../LICENSE" "$root/usr/share/doc/aphelion/copyright"
# What it can't start without, read from the program itself.
tmp=$(mktemp -d); mkdir -p "$tmp/debian"; printf 'Source: aphelion\n\nPackage: aphelion\nArchitecture: any\n' > "$tmp/debian/control"
needs=$(cd "$tmp" && dpkg-shlibdeps -O "$root/usr/bin/aphelion" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')
# 2.50 is the oldest one that has everything Aphelion uses. Ubuntu 24.04 gets a newer one with its updates.
needs=$(echo "$needs" | sed -E 's/libwebkitgtk-6\.0-4( \([^)]*\))?/libwebkitgtk-6.0-4 (>= 2.50)/')
mkdir -p "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: aphelion
Version: $version
Architecture: $arch
Maintainer: Aphelion <254904372+wavy-dev12@users.noreply.github.com>
Homepage: https://aphelionbrowser.com
Section: web
Priority: optional
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: $needs, xdg-utils, polkitd | policykit-1
Recommends: gstreamer1.0-plugins-good, gstreamer1.0-libav, gstreamer1.0-pulseaudio | gstreamer1.0-pipewire, webp-pixbuf-loader, librsvg2-common, gnome-keyring | kwalletmanager | keepassxc, speech-dispatcher
Provides: www-browser, gnome-www-browser
Description: A fast, quiet browser
 Aphelion stops ads and trackers, keeps private windows apart from
 everything else, and has Tor built in. This is a beta for Linux.
CONTROL
echo /etc/apparmor.d/aphelion > "$root/DEBIAN/conffiles"
cat > "$root/DEBIAN/postinst" <<'AFTER'
#!/bin/sh
set -e
if [ "$1" = configure ]; then
  # Without this Ubuntu doesn't let Aphelion build the sandbox around its pages. Older systems don't know the file, and don't need it.
  if command -v apparmor_parser >/dev/null 2>&1 && [ -d /sys/kernel/security/apparmor ]; then apparmor_parser -r -T -W /etc/apparmor.d/aphelion >/dev/null 2>&1 || true; fi
  update-alternatives --install /usr/bin/x-www-browser x-www-browser /usr/bin/aphelion 40 || true
  update-alternatives --install /usr/bin/gnome-www-browser gnome-www-browser /usr/bin/aphelion 40 || true
fi
AFTER
cat > "$root/DEBIAN/prerm" <<'BEFORE'
#!/bin/sh
set -e
if [ "$1" = remove ] || [ "$1" = deconfigure ]; then
  update-alternatives --remove x-www-browser /usr/bin/aphelion || true
  update-alternatives --remove gnome-www-browser /usr/bin/aphelion || true
  if command -v apparmor_parser >/dev/null 2>&1 && [ -d /sys/kernel/security/apparmor ]; then apparmor_parser -R /etc/apparmor.d/aphelion >/dev/null 2>&1 || true; fi
fi
BEFORE
chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/prerm"
mkdir -p dist; dpkg-deb --root-owner-group --build "$root" "dist/Aphelion-Linux-$name.deb"
rm -rf "$root" "$tmp"
dpkg-deb --info "dist/Aphelion-Linux-$name.deb"
