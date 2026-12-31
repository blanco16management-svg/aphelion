#!/bin/bash
# package.sh Aphelion-Linux-x64.deb   Installs the package on this computer, starts it like everybody does, looks at it, and takes it away again.
# Only for computers that are thrown away afterwards.
set -uo pipefail
deb=$(realpath "$1"); here=$(cd "$(dirname "$0")" && pwd); out=$PWD/dist; bad=0
no() { echo "WRONG: $*"; bad=1; }
[[ $(cat /proc/sys/kernel/apparmor_restrict_unprivileged_userns 2>/dev/null) == 1 ]] || echo "This computer lets every program make a sandbox, so that part isn't tried."
sudo apt-get install -y -qq "$deb" xvfb xauth openbox imagemagick dbus-x11 desktop-file-utils appstream >/dev/null || no "it can't be installed"
sudo aa-status 2>/dev/null | grep -q aphelion && echo "The sandbox may be built." || no "the profile for the sandbox isn't there"
desktop-file-validate /usr/share/applications/com.aphelionbrowser.Aphelion.desktop || no "the file for the menu of programs"
appstreamcli validate --no-net /usr/share/metainfo/com.aphelionbrowser.Aphelion.metainfo.xml | tail -5
strings -a /usr/bin/aphelion | grep -m3 "/home/runner" && no "it says where it was built"
[[ $(ldd /usr/bin/aphelion | grep -c "not found") == 0 ]] || no "something it needs is missing"
python3 "$here/../server.py" & server=$!
for i in {1..60}; do curl -s -o /dev/null http://127.0.0.1:8931/white && break; sleep .5; done
cat > /tmp/look.sh <<'LOOK'
openbox --sm-disable >/dev/null 2>&1 &
aphelion http://127.0.0.1:8931/white > /tmp/aphelion.log 2>&1 & p=$!
for i in {1..12}; do sleep 5; import -window root "$1/package-$i.png"; kill -0 $p || { echo "it closed by itself"; break; }; done
echo "engines: $(pgrep -c WebKitWebProces) sandboxes: $(pgrep -c bwrap)"
ps -C aphelion,WebKitWebProcess,WebKitNetworkProcess -o rss=,comm=
# Started again while it runs: a new tab in the same one.
timeout 20 aphelion http://127.0.0.1:8931/news; sleep 3; import -window root "$1/package-again.png"; echo "programs: $(pgrep -xc aphelion)"
kill $p; sleep 3
LOOK
dbus-run-session -- xvfb-run -a -s "-screen 0 1440x960x24" bash /tmp/look.sh "$out" | tee /tmp/look.txt
sort /tmp/aphelion.log | uniq -c | sort -rn | head -30
grep -q "sandboxes: [1-9]" /tmp/look.txt || no "no page is in a sandbox"
grep -q "programs: 1$" /tmp/look.txt || no "it doesn't stay one program"
grep -q "closed by itself" /tmp/look.txt && no "it closed by itself"
kill $server
sudo apt-get remove -y -qq aphelion >/dev/null && [[ ! -e /usr/bin/aphelion ]] || no "it can't be removed"
rm -f "$out"/package-{1,2,3,4,5,6,7,8}.png
exit $bad
