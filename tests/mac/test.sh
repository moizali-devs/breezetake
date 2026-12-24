#!/bin/bash
# Tests the finished disk image like the person who gets it: on a Mac without Homebrew, through the app's own window.
# tests/mac/test.sh <folder with the .dmg and test clips> <folder for results>. Made for a throwaway GitHub Mac: it
# moves /opt/homebrew away and installs the app in /Applications.
set -uo pipefail
in=$(cd "$1" && pwd); mkdir -p "$2"; out=$(cd "$2" && pwd); here=$(cd "$(dirname "$0")" && pwd)
app="/Applications/Breezetake.app"; exe="$app/Contents/MacOS/breezetake"; bad=0
pass() { echo "PASS  $*" | tee -a "$out/results.txt"; }
fail() { echo "FAIL  $*" | tee -a "$out/results.txt"; bad=1; }
note() { echo "      $*" | tee -a "$out/results.txt"; }
check() { local name=$1; shift; if "$@"; then pass "$name"; else fail "$name"; fi; }
note "$(sw_vers -productVersion) $(uname -m) $(sysctl -n machdep.cpu.brand_string)"

[ -d /opt/homebrew ] && sudo mv /opt/homebrew /opt/homebrew-away
check "Homebrew and FFmpeg are gone" bash -c '! ls /opt/homebrew /usr/local/Cellar >/dev/null 2>&1 && ! PATH=/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin command -v ffmpeg'

mount=$(mktemp -d)
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$in"/*.dmg >/dev/null && ls -la "$mount"
ditto "$mount/Breezetake.app" "$app" && hdiutil detach "$mount" >/dev/null

plist() { /usr/libexec/PlistBuddy -c "Print :$1" "$app/Contents/Info.plist"; }
note "bundle $(plist CFBundleIdentifier), version $(plist CFBundleShortVersionString), minimum macOS $(plist LSMinimumSystemVersion)"
check "bundle identifier" test "$(plist CFBundleIdentifier)" = local.breezetake.desktop
check "minimum macOS is 15" test "$(plist LSMinimumSystemVersion)" = 15.0
check "codesign --verify --deep --strict" codesign --verify --deep --strict --verbose=2 "$app"
codesign -dv "$app" 2>&1 | grep -E 'Signature|Identifier' | while read -r line; do note "$line"; done
files=0; wrong=0
while IFS= read -r file; do
  file -b "$file" | grep -q Mach-O || continue
  files=$((files + 1))
  { echo "== ${file#"$app"/}"; otool -L "$file" | tail -n +2; } >> "$out/otool.txt"
  [ "$(lipo -archs "$file")" = arm64 ] || { note "not arm64: $file"; wrong=1; }
  otool -L "$file" | tail -n +2 | awk '{print $1}' | grep -vE '^(/System/Library/|/usr/lib/|@executable_path/|@loader_path/|@rpath/)' && wrong=1
  otool -l "$file" | awk '/LC_RPATH/{r=1} r&&/ path /{print $2; r=0}' | grep -E '^/(opt|usr/local|Users)' && { note "rpath in $file"; wrong=1; }
  # @rpath may only be a library's own name.
  while read -r dep; do
    case $dep in @loader_path/*|@executable_path/*) [ -f "$app/Contents/Frameworks/${dep##*/}" ] || { note "$file needs missing $dep"; wrong=1; };; esac
  done < <(otool -L "$file" | tail -n +2 | awk '{print $1}')
  min=$(otool -l "$file" | awk '/minos/{print $2; exit}')
  [ "${min%%.*}" -le 15 ] || { note "$file needs macOS $min"; wrong=1; }
done < <(find "$app/Contents" -type f)
check "$files binaries: arm64, macOS 15 or older, no outside library paths" test "$wrong" = 0

shot() { screencapture -x "$out/$1.png" || note "no screenshot: $1"; }
launch() { # <data folder> <title> <files...>
  local data=$1 title=$2; shift 2
  mkdir -p "$data/finished"; echo "{\"folder\":\"$data/finished\"}" > "$data/settings.json"
  open -n -a "$app" --env BREEZETAKE_DATA="$data" ${title:+--env BREEZETAKE_START="$title"} \
    --stdout "$data/app.out" --stderr "$data/app.err" ${1:+--args "$@"}
}
window_up() { pgrep -f "$exe" >/dev/null; }
finished() { # <data folder> <how many> <seconds>
  local end=$((SECONDS + $3))
  while [ "$SECONDS" -lt "$end" ]; do
    find "$1/cache/jobs" -name engine.log -exec cat {} + > "$out/engine-now.log" 2>/dev/null
    [ -s "$out/engine-now.log" ] && cp "$out/engine-now.log" "$out/engine-$(basename "$1").log"
    [ "$(find "$1/finished" -maxdepth 1 -name '*.mp4' | wc -l)" -ge "$2" ] && return 0
    [ -s "$1/cache/jobs/problems.log" ] && { sleep 5; return 1; }
    window_up || return 1
    sleep 2
  done
  return 1
}

work=$(mktemp -d)
# Nothing in it yet, light and then dark.
launch "$work/empty" ""; sleep 6; shot 0-empty-light; pkill -f "$exe"; sleep 2
begun=$SECONDS
# The photos go to the first video, spread over its words.
cp "$in"/*.heic "$in/cutout.png" "$work/"
launch "$work/first" "It works on a Mac" "$in/face.mp4" "$in/talk.mov" "$work/hills.heic" "$work/jar-turned.heic" "$work/cutout.png"
sleep 12; shot 1-first-launch
# What it looks like on the way, one picture every 20 seconds.
(n=0; while window_up; do n=$((n + 1)); mkdir -p "$out/on-the-way"; screencapture -x "$out/on-the-way/$(printf %02d $n).png"; sleep 20; done) &
check "the window's program stays up" window_up
if finished "$work/first" 2 2400; then pass "two videos, one with three photos, made after a first launch with download, $((SECONDS - begun)) s"; else fail "videos from the window"; fi
sleep 2; shot 2-finished
cp "$work"/first/finished/*.mp4 "$out"/ 2>/dev/null
cp "$work/first/cache/jobs/problems.log" "$out/problems.log" 2>/dev/null
cat "$work/first/app.err" 2>/dev/null | tail -40
pkill -f "$exe"; sleep 3
check "nothing keeps running after quitting" bash -c "! pgrep -f 'breezetake mcp'"

mkdir -p "$work/drop/engine"; [ -d "$work/first/engine/models" ] && mv "$work/first/engine/models" "$work/drop/engine/"
cp "$in/talk.mov" "$work/Dragged in.mov"
swiftc -O -o "$work/hand" "$here/mouse.swift" || exit 1
hand() { "$work/hand" "$1" "Breezetake" "${@:2}" 2>&1 | tee -a "$out/mouse.txt"; return "${PIPESTATUS[0]}"; }
video_plays() { # the same spot in the middle of the window twice, a moment apart
  hand key 49 0; sleep 1; screencapture -x "$out/$1.png"; sleep 1; screencapture -x "$out/$1-later.png"; hand key 49 0
  ! cmp -s "$out/$1.png" "$out/$1-later.png"
}
osascript -e 'tell application "System Events" to tell appearance preferences to set dark mode to true' || defaults write -g AppleInterfaceStyle Dark
# The places below are counted from the nearest corner of the window, which is as large as the screen allows.
launch "$work/drop" "" "$in/face.mp4"; sleep 8; shot 3-one-video-dark
if hand drag 330 300 "$work/Dragged in.mov"; then pass "a real drag was taken by the window"; else fail "real drag and drop"; fi
sleep 4; shot 3-video-dropped
hand drag 330 300 "$work/Dragged in.mov"; sleep 1; shot 3-dropped-twice
check "an HEVC original plays in the window" video_plays 3-playing
if hand drag 80 84 "$work/jar-turned.heic"; then pass "a photo was dropped on the first video in the list"; else fail "dropping a photo"; fi
sleep 5; shot 4-photo-dropped
check "the app keeps its own copy of the photo" bash -c "ls '$work'/drop/cache/jobs/*-photos/*.heic"
rm "$work/jar-turned.heic"
hand click -150 -37
sleep 3; shot 5-started
if finished "$work/drop" 1 1200; then pass "the video without photos was made without stopping: $(ls "$work/drop/finished")"; else fail "video from a drop"; fi
sleep 2; shot 6-waiting-for-the-photo
hand click -75 228; sleep 2; shot 7-placed
# The photo is dragged down to the right edge, then made smaller at its upper left corner. The one across stays there.
hand pull 424 200 504 300; sleep 1; shot 7-dragged
hand pull 367 234 447 334; sleep 1; shot 7-resized
hand click -75 290; sleep 2; shot 8-fixing-a-word
hand key 53 0; sleep 1
# Command and W, then Command and Q: both ask, and Return is the safe answer.
hand key 13 0 cmd; sleep 2; shot 8-closing-asks
hand key 36 0; sleep 1; hand key 12 0 cmd; sleep 2; hand key 36 0; sleep 2; shot 8-stayed
check "closing or quitting in the middle of the words asks, and Return stays" window_up
hand click -150 -37; sleep 2
if finished "$work/drop" 2 1200; then pass "the photo was placed on a word with real clicks and its video made, original deleted"; else fail "video with a placed photo"; fi
for made in "$work"/drop/finished/*.mp4; do cp "$made" "$out/drop-$(basename "$made")"; done
sleep 2; shot 9-drop-finished
check "the finished video plays in the window" video_plays 9-playing
# At 8.5 seconds the finished video shows the photo: its rose edge is where it was put, not where the app had it.
hand click 468 577; sleep 2; shot 9-dragged-photo
rose() { # <x> <y> on the screen
  local r g b; read -r r g b < <("$work/hand" look "$out/9-dragged-photo.png" "$1" "$2"); note "colour at $1 $2: $r $g $b"
  [[ "$r$g$b" =~ ^[0-9]+$ ]] && [ "$r" -gt 200 ] && [ "$g" -gt 110 ] && [ "$g" -lt 215 ] && [ $((r - g)) -gt 20 ] && [ $((g - b)) -gt -10 ]
}
if rose 497 392 && ! rose 381 312 && ! rose 420 383; then pass "the photo is in the video where it was dragged, and smaller"; else fail "the place of the dragged photo"; fi
# A song of one's own: a sound file dropped on the chosen video is under it from then on, and it can be made again.
say -o "$work/My song.aiff" "This stands in for a song. It only has to be longer than five seconds, so it goes on for a while, and then it ends."
before=$(ls "$work/drop/finished" | wc -l)
if hand drag 330 300 "$work/My song.aiff"; then pass "a sound file was dropped on the video"; else fail "dropping a song"; fi
sleep 8; shot 9-song-dropped
check "the app keeps its own copy of the song" bash -c "ls '$work'/drop/songs/own/*.m4a"
rm "$work/My song.aiff"
hand click -150 -37
if finished "$work/drop" $((before + 1)) 1200; then pass "the video was made again with the song, original deleted"; else fail "video with a song"; fi
sleep 2; shot 9-with-song
# Command and Backspace: in the title they delete the text; elsewhere they remove the video, whose photo goes 12 s later.
has_photo() { ls "$work"/drop/cache/jobs/*-photos/*.heic >/dev/null 2>&1; }
hand click -150 94; hand key 0 0; hand key 11 0; sleep 1; shot 9-title-typed
hand key 51 0 cmd; sleep 14; shot 9-title-deleted
check "Command and Backspace in the title leave the video in the list" has_photo
hand click 60 -60; hand key 51 0 cmd; sleep 2; shot 9-removed-with-undo; sleep 13
if has_photo; then fail "Command and Backspace remove the video"; else pass "Command and Backspace remove the video"; fi
hand key 13 0 cmd; sleep 5
if window_up; then fail "Command and W close the window when nothing is unfinished"; else pass "Command and W close the window when nothing is unfinished"; fi
pkill -f "$exe"; sleep 2

# What a downloaded copy meets: the Mac should refuse it until Open Anyway.
xattr -w -r com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;" "$app"
note "Gatekeeper: $(spctl --assess --type execute -vv "$app" 2>&1 | tr '\n' ' ')"
(open -a "$app" 2>&1 | head -2) & sleep 8; shot 10-downloaded-copy-blocked
rm -f "$out/engine-now.log"
exit $bad
