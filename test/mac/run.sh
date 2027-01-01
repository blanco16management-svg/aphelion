#!/bin/zsh
# run.sh path/to/aphelion name…   Runs the test scripts with the test build, and keeps what they print and photograph in shots/.
# The scripts are the ones for Windows, unless there is one with the same name here. No signing: this never leaves the computer that made it.
setopt null_glob
here=${0:A:h}; exe=${1:A}; shift; out=$PWD/shots; tmp=${RUNNER_TEMP:-$(mktemp -d)}; mkdir -p $out
app=$tmp/AphelionTest.app; mkdir -p $app/Contents/MacOS; cp $exe $app/Contents/MacOS/aphelion; chmod +x $app/Contents/MacOS/aphelion; cp $here/../../app/Info.plist $app/Contents/Info.plist
plutil -replace CFBundleIdentifier -string se.aphelion.test $app/Contents/Info.plist
plutil -insert NSAppTransportSecurity.NSAllowsLocalNetworking -bool true $app/Contents/Info.plist
codesign --force --sign - $app
# A pretend app for links that start with aphtest: it writes down every link it gets.
links=$tmp/links.txt; l=$tmp/Links.app
osacompile -o $l -e 'on open location u' -e "do shell script \"echo \" & quoted form of u & \" >> '$links'\"" -e 'end open location'
plutil -replace CFBundleIdentifier -string se.aphelion.test.links $l/Contents/Info.plist
plutil -insert CFBundleURLTypes -json '[{"CFBundleURLName":"Test links","CFBundleURLSchemes":["aphtest"]}]' $l/Contents/Info.plist
codesign --force --sign - $l
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f $l
# Windows finds these by itself. Only where nobody has to type a password for it.
grep -q login.localhost /etc/hosts || echo "127.0.0.1 login.localhost ads.localhost" | sudo -n tee -a /etc/hosts >/dev/null
python3 $here/../server.py & server=$!
# It makes itself a certificate first, and that takes a slow Mac a while.
for i in {1..60}; do curl -s -o /dev/null http://127.0.0.1:8931/white && break; sleep .5; done; echo "=== the test server answers after $((i / 2)) s"
# Aphelion's own server, with a database in memory. The key to an @handle goes into the Mac's keychain, so never run these on somebody's own Mac.
if [[ " $@ " == *" you"* ]]; then [[ -n ${GITHUB_ACTIONS:-} ]] || { echo "These write into the keychain. Only on GitHub."; exit 1; }; node $here/../../server/test.mjs serve 8933 >/dev/null & names=$!; export APHELION_SERVER=http://127.0.0.1:8933; fi
# The other side of the chat: a server and an owner who answers. It says the key that chats are locked for.
if [[ " $@ " == *" chat "* ]]; then node $here/../chat.mjs 8936 > $out/owner.txt & owner=$!; for i in {1..40}; do [[ -s $out/owner.txt ]] && break; sleep .25; done; export APHELION_CHAT=http://127.0.0.1:8936 APHELION_OWNER=$(head -1 $out/owner.txt); fi
# The first start on a computer prepares the block lists, and pages wait for that. A slow Mac needs longer than a test waits.
{ echo 'new http://127.0.0.1:8931/white'; for i in {1..12}; do printf 'wait 3\ndump\n'; done; echo "js document.body.innerText.trim().slice(0,200)"; echo quit } > $tmp/warm.txt
echo "=== first start, a look every 3 seconds"
(export APHELION_DATA=$tmp/data-warm APHELION_DRIVE=$tmp/warm.txt; exec $app/Contents/MacOS/aphelion 2>/dev/null) | grep "white\|^js" & p=$!
for i in {1..60}; do kill -0 $p 2>/dev/null || break; sleep 1; done; pkill -f AphelionTest.app || true
bad=0
export APHELION_READY=1
[[ " $@ " == *" spy"* ]] && export APHELION_SPY=1
for n in $@; do
  s=$here/../win/$n.txt; [[ -f $here/$n.txt ]] && s=$here/$n.txt; w=${s%.txt}.want; [[ -f $here/$n.want ]] && w=$here/$n.want
  rm -f $links; log=$out/$n.log
  # "again-x" opens what "x" left behind.
  export APHELION_DATA=$tmp/data-${n#again-} APHELION_DRIVE=$s
  # The pretend extension comes from the test server instead of the Chrome Web Store. The real ones come from there.
  if [[ $n == ext* ]]; then export APHELION_STORE=http://127.0.0.1:8931/; sed "s/%ID%/$(<$here/../ext/hello.id)/g" $s > $tmp/$n.txt; export APHELION_DRIVE=$tmp/$n.txt; else unset APHELION_STORE; fi
  if [[ $n == locked ]]; then export APHELION_SIGN="ada lovelace"; else unset APHELION_SIGN; fi
  # Another day: the first of January in the morning, and the last minute before it.
  # The first week of a year has a page of its own where the home screen would be. Only the tests about it want to meet it.
  case $n in *newyear) export APHELION_TODAY=$(date -j -f '%Y-%m-%d %H:%M:%S' '2027-01-01 10:00:00' +%s);; midnight) export APHELION_TODAY=$(date -j -f '%Y-%m-%d %H:%M:%S' '2026-12-31 23:59:30' +%s);; *) unset APHELION_TODAY; [[ $(date +%m%d) == 010[1-7] ]] && export APHELION_TODAY=$(date -j -f '%Y-%m-%d %H:%M:%S' "$(date +%Y)-01-08 10:00:00" +%s);; esac
  if [[ $n == again-tour ]]; then export APHELION_NEWS=1; else unset APHELION_NEWS; fi
  # Downloaded again: nothing is left but the key in the keychain, from the one before.
  if [[ $n == you-back ]]; then export APHELION_FIND=1; else unset APHELION_FIND; fi
  # The leaderboard reads the key by itself. It gets a vault of its own, so it doesn't find the name of the one before.
  if [[ $n == you-fall ]]; then export APHELION_VAULT=$tmp/$n.vault; else unset APHELION_VAULT; fi
  # Everything a Tor window does, without Tor: every site is the test server.
  if [[ $n == cloak* ]]; then export APHELION_PRETOR=1; else unset APHELION_PRETOR; fi
  # The only one where things move. Pictures of the screen, one after the other: many of them fall into the middle of a movement.
  if [[ $n == moves ]]; then export APHELION_MOVES=1; (cd $out; for i in {100..340}; do screencapture -x -t jpg moves-$i.jpg; [[ -f moves.end ]] && break; done) & else unset APHELION_MOVES; fi
  if [[ $n == (beat|feel) ]]; then export APHELION_SOUND=1; else unset APHELION_SOUND; fi
  # LOOK=quick: who is in front while that one runs, and pictures of the whole screen. For when a window loses its place and nobody knows to whom. Only on GitHub.
  if [[ -n ${GITHUB_ACTIONS:-} && ${LOOK:-} == $n ]]; then (cd $out; for i in {100..260}; do echo "$i $(lsappinfo info -only name $(lsappinfo front) | tr -d '\n') | $(tail -1 $log 2>/dev/null | cut -c1-60)" >> $n.front; screencapture -x -t jpg look-$i.jpg; [[ -f look.end ]] && break; sleep .3; done) & fi
  (cd $out; exec $app/Contents/MacOS/aphelion > $log 2> $out/$n.err) & p=$!
  for i in {1..130}; do kill -0 $p 2>/dev/null || break; sleep 1; done
  if kill -0 $p 2>/dev/null; then sample $p 1 -file $out/$n.sample >/dev/null 2>&1; kill -9 $p; echo STUCK >> $log; fi
  wait $p; code=$?; echo "exit $code" >> $log
  if [[ $n == moves ]]; then touch $out/moves.end; fi
  if [[ -f $out/$n.front ]]; then touch $out/look.end; fi
  # These two have to stop by themselves.
  if [[ $n == (panic|fault) ]]; then (( code )) || bad=1; else (( code )) && bad=1; fi
  if [[ $n == signin ]]; then sleep 3; [[ -f $links ]] && sed 's/^/app got /' $links >> $log; fi
  # In this order: every line of the list has to be in there, after the one before it.
  if [[ -f $w ]]; then python3 - $log $w >> $log <<'PY' || bad=1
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
  grep -q "js error by itself" $log && bad=1
  [[ $n == you* ]] && grep -q "WRONG\|js error\|STUCK" $log && bad=1
  echo "=== $n"; cat $log $out/$n.err; [[ -f $out/$n.front ]] && tail -40 $out/$n.front; [[ -f $out/$n.sample ]] && head -120 $out/$n.sample
done
kill $server ${owner:-} ${names:-}
echo "This Mac: $(sw_vers -productVersion), $(sysctl -n machdep.cpu.brand_string), $(sysctl -n machdep.cpu.features machdep.cpu.leaf7_features 2>/dev/null | tr '\n' ' ' | grep -oE 'SSE4\.[12]|AVX[0-9.]*' | tr '\n' ' ')"
# SHOW="a.png b.png": these in the log as well, small, for whoever can only read the log.
for i in ${=SHOW:-}; do [[ -f $out/$i ]] && sips -s format jpeg -s formatOptions 60 -Z 1100 $out/$i --out $tmp/show.jpg >/dev/null && echo "PICTURE $i $(base64 -i $tmp/show.jpg | tr -d '\n')"; done
for c in ~/Library/Logs/DiagnosticReports/aphelion*; do echo "=== $c"; head -c 9000 $c; done
exit $bad
