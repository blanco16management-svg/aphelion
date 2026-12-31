#!/bin/bash
# run.sh path/to/aphelion name…   Runs the test scripts with the test build, and keeps what they print and photograph in shots/.
# The scripts are the ones for Windows and the Mac, unless there is one with the same name here. It wants a screen of its own:
# xvfb-run or Xvfb, never the one somebody works on, because the mouse and the keyboard are the real ones there.
here=$(cd "$(dirname "$0")" && pwd); exe=$(realpath "$1"); shift; out=$PWD/shots; tmp=${RUNNER_TEMP:-$(mktemp -d)}; mkdir -p "$out"
[[ -n ${DISPLAY:-} ]] || { echo "There is no screen."; exit 1; }
openbox --sm-disable >/dev/null 2>&1 & wm=$!
picom --backend xrender --no-fading-openclose >/dev/null 2>&1 & comp=$!
# A pretend app for links that start with aphtest: it writes down every link it gets.
links=$tmp/links.txt; apps=${XDG_DATA_HOME:-$HOME/.local/share}/applications; mkdir -p "$apps"
printf '#!/bin/sh\necho "$1" >> %s\n' "$links" > "$tmp/links.sh"; chmod +x "$tmp/links.sh"
printf '[Desktop Entry]\nType=Application\nName=Links\nExec=%s %%u\nMimeType=x-scheme-handler/aphtest;\nNoDisplay=true\n' "$tmp/links.sh" > "$apps/aphtest.desktop"
xdg-mime default aphtest.desktop x-scheme-handler/aphtest; update-desktop-database "$apps" 2>/dev/null
python3 "$here/../server.py" & server=$!
# It makes itself a certificate first, and that takes a slow computer a while.
for i in {1..60}; do curl -s -o /dev/null http://127.0.0.1:8931/white && break; sleep .5; done; echo "=== the test server answers after $((i / 2)) s"
# Aphelion's own server, with a database in memory.
if [[ " $* " == *" you"* || " $* " == *" place "* ]]; then node "$here/../../server/test.mjs" serve 8933 >/dev/null & names=$!; export APHELION_SERVER=http://127.0.0.1:8933; fi
# The other side of the chat: a server and an owner who answers. It says the key that chats are locked for.
if [[ " $* " == *" chat "* ]]; then node "$here/../chat.mjs" 8936 > "$out/owner.txt" & owner=$!; for i in {1..40}; do [[ -s $out/owner.txt ]] && break; sleep .25; done; export APHELION_CHAT=http://127.0.0.1:8936; APHELION_OWNER=$(head -1 "$out/owner.txt"); export APHELION_OWNER; fi
export APHELION_NO_KEYRING=1
# A crash leaves behind where it was.
ulimit -c unlimited; echo "$tmp/core.%p" | sudo -n tee /proc/sys/kernel/core_pattern >/dev/null 2>&1
where() { gdb -batch -ex 'set print frame-arguments none' -ex 'bt 45' "$exe" "$1" 2>/dev/null | grep '^#' | cut -c1-260; }
# The first start on a computer prepares the block lists, and pages wait for that. A slow computer needs longer than a test waits.
{ echo 'new http://127.0.0.1:8931/white'; for i in {1..14}; do printf 'wait 3\ndump\n'; done; echo "js document.body.innerText.trim().slice(0,200)"; echo quit; } > "$tmp/warm.txt"
echo "=== first start, a look every 3 seconds"
(cd "$tmp"; APHELION_DATA=$tmp/data-warm APHELION_DRIVE=$tmp/warm.txt timeout -k 5 100 "$exe" > "$out/warm.log" 2> "$out/warm.err"); echo "exit $?"
grep "white\|^js\|after" "$out/warm.log" | cut -c1-300 | uniq; head -40 "$out/warm.err"
for c in "$tmp"/core.*; do [[ -f $c ]] && { echo "=== crashed at"; where "$c"; rm -f "$c"; }; done
bad=0
export APHELION_READY=1
for n in "$@"; do
  s=$here/../win/$n.txt; w=$here/../win/$n.want
  for d in "$here/../mac" "$here"; do [[ -f $d/$n.txt ]] && s=$d/$n.txt; [[ -f $d/$n.want ]] && w=$d/$n.want; done
  if [[ $n =~ ^stress([0-9]+)$ ]]; then python3 "$here/../stress.py" "${BASH_REMATCH[1]}" > "$tmp/$n.txt"; s=$tmp/$n.txt; fi
  rm -f "$links"; log=$out/$n.log
  # "again-x" opens what "x" left behind. What the blocker made of its lists goes along, so not every test makes them again.
  data=$tmp/data-${n#again-}; if [[ ! -d $data && $n != start && $n != first ]]; then mkdir -p "$data"; cp -r "$tmp/data-warm/rules" "$data/" 2>/dev/null; fi
  export APHELION_DATA=$data APHELION_DRIVE=$s
  unset APHELION_SIGN APHELION_TODAY APHELION_NEWS APHELION_PRETOR APHELION_MOVES APHELION_SOUND
  if [[ $n == locked ]]; then export APHELION_SIGN="ada lovelace"; fi
  # Another day: the first of January in the morning, and the last minute before it.
  case $n in *newyear) APHELION_TODAY=$(date -d '2027-01-01 10:00:00' +%s); export APHELION_TODAY;; midnight) APHELION_TODAY=$(date -d '2026-12-31 23:59:30' +%s); export APHELION_TODAY;; esac
  if [[ $n == again-tour ]]; then export APHELION_NEWS=1; fi
  # The leaderboard reads the key by itself. It gets a vault of its own.
  if [[ $n == you-fall ]]; then export APHELION_VAULT=$tmp/$n.vault; else unset APHELION_VAULT; fi
  # Everything a Tor window does, without Tor: every site is the test server.
  if [[ $n == cloak* ]]; then export APHELION_PRETOR=1; fi
  if [[ $n == moves || $n == glide ]]; then export APHELION_MOVES=1; fi
  if [[ $n == beat || $n == feel ]]; then export APHELION_SOUND=1; fi
  # Pulls the plug, and puts it back in after a while.
  unset APHELION_UNPLUGGED
  if [[ $n == offline ]]; then export APHELION_UNPLUGGED=$tmp/unplugged; touch "$APHELION_UNPLUGGED"; (sleep 46; rm -f "$tmp/unplugged") & fi
  (cd "$out"; exec "$exe" > "$log" 2> "$out/$n.err") & p=$!
  for i in {1..130}; do kill -0 $p 2>/dev/null || break; sleep 1; done
  if kill -0 $p 2>/dev/null; then sudo -n gdb -batch -ex 'bt 45' -p $p 2>/dev/null | grep '^#' | cut -c1-260 > "$out/$n.stuck"; import -window root "$out/$n-stuck.png"; kill -9 $p; echo STUCK >> "$log"; fi
  wait $p; code=$?; echo "exit $code" >> "$log"
  # These two have to stop by themselves.
  if [[ $n == panic || $n == fault ]]; then (( code )) || bad=1; else (( code )) && bad=1; fi
  if [[ $n == signin ]]; then sleep 3; [[ -f $links ]] && sed 's/^/app got /' "$links" >> "$log"; fi
  # In this order: every line of the list has to be in there, after the one before it.
  if [[ -f $w ]]; then python3 - "$log" "$w" >> "$log" <<'PY' || bad=1
import sys
log=open(sys.argv[1],encoding='utf8',errors='replace').read().split('\n');at=0
for w in open(sys.argv[2],encoding='utf8').read().split('\n'):
    if not w: continue
    while at<len(log) and w not in log[at]: at+=1
    if at>=len(log): print('WRONG, missing:',w); sys.exit(1)
    at+=1
PY
  fi
  # One of Aphelion's own pages that stops halfway is always wrong.
  grep -q "js error by itself" "$log" && bad=1
  [[ $n == you* || $n == offline ]] && grep -q "WRONG\|js error\|STUCK" "$log" && bad=1
  echo "=== $n"; cat "$log"; sort "$out/$n.err" | uniq -c | sort -rn | head -40; [[ -f $out/$n.stuck ]] && cat "$out/$n.stuck"
  for c in "$tmp"/core.*; do [[ -f $c ]] && { echo "=== crashed at"; where "$c"; rm -f "$c"; }; done
done
kill $server $wm $comp ${owner:-} ${names:-} 2>/dev/null
exit $bad
