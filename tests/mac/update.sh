#!/bin/bash
# Updates an older Breezetake to a newer one through its own button, as the person with the older one does, and tries
# everything that can go wrong on the way. For a throwaway GitHub Mac.
#   tests/mac/update.sh <older .dmg> <folder with the signed package, latest.json and wrong.sig> <test clips> <results>
#   tests/mac/update.sh live <.dmg> <results>     asks the real GitHub whether this version is the newest
# The app has no setting for where updates come from. So this Mac is made to believe that github.com is server.py here.
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
app="/Applications/Breezetake.app"; exe="$app/Contents/MacOS/breezetake"; bad=0
[ "$1" = live ] && { live=1; dmg=$2; results=$3; } || { live=0; dmg=$1; package=$(cd "$2" && pwd); clips=$(cd "$3" && pwd); results=$4; }
mkdir -p "$results"; out=$(cd "$results" && pwd)
pass() { echo "PASS  $*" | tee -a "$out/update.txt"; }
fail() { echo "FAIL  $*" | tee -a "$out/update.txt"; bad=1; }
note() { echo "      $*" | tee -a "$out/update.txt"; }
check() { local name=$1; shift; if "$@"; then pass "$name"; else fail "$name"; fi; }
work=$(mktemp -d)
swiftc -O -o "$work/hand" "$here/mouse.swift" || exit 1
version_of() { /usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$1/Contents/Info.plist"; }
running() { pgrep -f "^$exe" >/dev/null; }
quit() { pkill -f "Contents/MacOS/breezetake"; for _ in $(seq 30); do pgrep -f "Contents/MacOS/breezetake" >/dev/null || return 0; sleep 0.5; done; return 1; }
n=0
sees() { # <name of the picture> <text, or several with |> [seconds]
  local end=$((SECONDS + ${3:-15})); n=$((n + 1)); local shot; shot="$out/$(printf %02d $n)-$1.png"
  while :; do
    screencapture -x "$shot"; "$work/hand" read "$shot" > "$work/text"
    # A sentence can run over several lines.
    tr '\n' ' ' < "$work/text" | grep -qiE "$2" && return 0
    [ "$SECONDS" -lt "$end" ] || { note "on the screen instead of '$2': $(tr '\n' ' ' < "$work/text" | cut -c1-600)"; return 1; }
    sleep 1
  done
}
press() { "$work/hand" press "$1" | tee -a "$out/mouse.txt"; return "${PIPESTATUS[0]}"; }
footer() { press "Check for updates|Update to|Finish the update"; }
escape() { "$work/hand" key Breezetake 53 0 >/dev/null; sleep 1; }

mount=$(mktemp -d); hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$dmg" >/dev/null
ditto "$mount/Breezetake.app" "$app"
old=$(version_of "$app"); note "$(sw_vers -productVersion), starting with version $old"

if [ "$live" = 1 ]; then
  open "$app"; sleep 8
  footer; check "the real GitHub says that $old is the newest" sees live "$old is the newest version" 40
  quit; exit $bad
fi

new=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$package/latest.json")
same_app() { [ "$(version_of "$app")" = "$old" ] && codesign --verify --deep --strict "$app" && running; }
# What the person has: options of their own and the speech tools, in the usual place.
data="$HOME/Library/Application Support/local.breezetake.desktop"; finished="$HOME/Movies/Tested"
mkdir -p "$data" "$finished"
echo "{\"cuts\":\"tight\",\"look\":\"box\",\"check_words\":true,\"words\":[\"Zanzibar\"],\"folder\":\"$finished\"}" > "$data/settings.json"
open "$app"
for _ in $(seq 300); do [ -d "$data/engine/models" ] && ! pgrep -f "breezetake fetch-models" >/dev/null && break; sleep 2; done
sleep 3; check "the older version has its speech tools: $(du -sh "$data/engine/models" | cut -f1)" sees tools "Drop your"
quit
marks() { (cd "$data/engine/models" && find . -type f -exec shasum -a 256 {} + | sort); shasum -a 256 < "$data/settings.json"; }

# github.com is this Mac now.
site="$work/site"; mkdir "$site"; cp "$package"/* "$site/"; echo "$old" > "$site/old-version"; echo same > "$site/mode"; touch "$site/requests.log"
cat > "$work/cert.conf" <<'CONF'
[req]
distinguished_name = name
x509_extensions = site
prompt = no
[name]
CN = Breezetake test
[site]
subjectAltName = DNS:github.com
basicConstraints = critical,CA:TRUE
keyUsage = critical,digitalSignature,keyCertSign
extendedKeyUsage = serverAuth
CONF
openssl req -x509 -newkey rsa:2048 -nodes -days 30 -config "$work/cert.conf" -keyout "$work/key.pem" -out "$work/cert.pem" 2>/dev/null
sudo security authorizationdb write com.apple.trust-settings.admin allow 2>/dev/null
sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain "$work/cert.pem"
echo "127.0.0.1 github.com" | sudo tee -a /etc/hosts >/dev/null; sudo dscacheutil -flushcache; sudo killall -HUP mDNSResponder
serve() { sudo python3 "$here/server.py" "$site" 443 "$work/cert.pem" "$work/key.pem" 2>"$out/server.txt" & sleep 2; }
stop_serving() { sudo pkill -f server.py; sleep 1; }
mode() { echo "$1" > "$site/mode"; }
asked() { grep -c "^$1 .*tar.gz" "$site/requests.log"; }
serve
check "this Mac takes the test server for GitHub" bash -c "curl -fsS https://github.com/moizali-devs/breezetake/releases/latest/download/latest.json | grep -q '\"$old\"'"

open -n -a "$app" --args "$clips/face.mp4"; sleep 10
check "a video is open" sees video "Make my video"
footer; check "says so when there is nothing newer" sees up-to-date "$old is the newest version"; escape
stop_serving
footer; check "without internet it says so" sees offline "could not be reached"; escape
serve
for how in "tampered:one changed byte" "wrongkey:another key's signature" "newer:an old package under a higher number" "cut:a download that breaks off"; do
  mode "${how%%:*}"
  footer; sees "${how%%:*}-offer" "Update now" 20 || note "no offer"
  press "Update now"
  [ "${how%%:*}" = cut ] && says="could not be reached" || says="failed the safety check"
  if sees "${how%%:*}" "$says" 40 && [ "$(asked "${how%%:*}")" -ge 1 ] && same_app; then pass "${how#*:} is refused, and the app stays as it is"; else fail "${how#*:}"; fi
  escape
done

mode slow; before=$(asked slow)
press "Make my video"; sleep 3
footer; check "says that a video is being made" sees blocked "You can update when it is done" 20
press "Update now"; sleep 3
check "and does not update then" test "$(asked slow)" = "$before"
escape
check "the video comes to its words" sees words "Finish the video" 1200
footer; sees offer "Update now" 20; press "Update now"
check "shows how far the download is" sees downloading "of [0-9]+ MB" 10
check "asks before words are lost" sees asks "You are not done yet" 60
press "Keep going"; sleep 2
check "Keep going keeps the words and the app" bash -c "[ '$(version_of "$app")' = '$old' ]"
press "Finish the video"
for _ in $(seq 500); do [ "$(find "$finished" -name '*.mp4' | wc -l)" -ge 1 ] && break; sleep 2; done
sleep 3; check "the video is finished with the update waiting" test "$(find "$finished" -name '*.mp4' | wc -l)" -ge 1

# The real one.
was=$(pgrep -f "^$exe" | head -1); footer; sees ready "Ready to install" 10
# Now and not earlier: making a video may keep things of its own there.
marks > "$work/before"; note "$(wc -l < "$work/before" | tr -d ' ') files of the person"
press "Install"
for _ in $(seq 60); do now=$(pgrep -f "^$exe" | head -1); [ -n "$now" ] && [ "$now" != "$was" ] && break; sleep 0.5; done
sees opened-again "now version|Drop your" 30
note "process $was became ${now:-none}"
check "version $old became $new" test "$(version_of "$app")" = "$new"
check "it opened again by itself, once" test "$(pgrep -f "^$exe" | wc -l | tr -d ' ')" = 1
check "the new app's signature is whole" codesign --verify --deep --strict "$app"
check "nothing of the engine kept running" bash -c "! pgrep -f 'breezetake mcp'"
marks > "$work/after"
check "settings and speech tools are the same files" cmp "$work/before" "$work/after"
diff "$work/before" "$work/after" | while read -r line; do note "$line"; done
check "nothing was left beside the app" bash -c "! ls -A /Applications | grep -E 'breezetake-|tauri_'"
note "quarantine after the update: $(xattr -p com.apple.quarantine "$app" 2>&1 | tail -1)"
note "Gatekeeper's opinion, only asked for quarantined apps: $(spctl --assess --type execute -vv "$app" 2>&1 | tr '\n' ' ')"
check "the same program as in the disk image" bash -c "tar -xzOf '$package'/*.app.tar.gz Breezetake.app/Contents/MacOS/breezetake | cmp - '$exe'"
mode fine
footer; check "the new version says that it is the newest" sees newest "$new is the newest version"; escape
quit
open -n -a "$app" --args "$clips/talk.mov"; sleep 10; press "Make my video"
check "the new version knows the settings: it asks to check the words" sees new-words "Finish the video" 1200
press "Finish the video"
for _ in $(seq 500); do [ "$(find "$finished" -name '*.mp4' | wc -l)" -ge 2 ] && break; sleep 2; done
check "the new version makes a video" test "$(find "$finished" -name '*.mp4' | wc -l)" -ge 2
quit

# Places where an app cannot be replaced: the disk image itself, and a folder of somebody else.
open "$mount/Breezetake.app"; sleep 8
footer; check "from the disk image it asks to be moved first" sees disk-image "drag it onto Applications" 20
quit
sudo mkdir -p /opt/locked && sudo ditto "$mount/Breezetake.app" /opt/locked/Breezetake.app
open /opt/locked/Breezetake.app; sleep 8
footer; check "from a locked folder as well" sees locked "drag it onto Applications" 20
quit
check "neither was touched" test "$(version_of /opt/locked/Breezetake.app)" = "$old"
cp "$site/requests.log" "$out/requests.txt"
stop_serving; sudo sed -i '' '/127.0.0.1 github.com/d' /etc/hosts; sudo dscacheutil -flushcache
exit $bad
