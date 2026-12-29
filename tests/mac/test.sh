#!/bin/bash
# Tests the finished disk image like the person who gets it: on a Mac without Homebrew, through the app's own window.
# tests/mac/test.sh <folder with the .dmg and test clips> <folder for results>. Made for a throwaway GitHub Mac: it
# moves /opt/homebrew away and installs the app in /Applications. With PART=broll it tests only the B-roll.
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

work=$(mktemp -d)
swiftc -O -o "$work/hand" "$here/mouse.swift" || exit 1
swiftc -O -o "$work/sound" "$here/sound.swift" || exit 1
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

hand() { "$work/hand" "$1" "Breezetake" "${@:2}" 2>&1 | tee -a "$out/mouse.txt"; return "${PIPESTATUS[0]}"; }
sees() { # <name of the picture> <text, or several with |> [seconds]
  local end=$((SECONDS + ${3:-15}))
  while :; do
    screencapture -x "$out/$1.png"; "$work/hand" read "$out/$1.png" | tr '\n' ' ' > "$work/text"
    grep -qiE "$2" "$work/text" && return 0
    [ "$SECONDS" -lt "$end" ] || { note "on the screen instead of '$2': $(cut -c1-600 "$work/text")"; return 1; }
  done
}
press() { "$work/hand" press "$1" | tee -a "$out/mouse.txt"; return "${PIPESTATUS[0]}"; }
video_plays() { # the same spot in the middle of the window twice, a moment apart
  hand key 49 0; sleep 1; screencapture -x "$out/$1.png"; sleep 1; screencapture -x "$out/$1-later.png"; hand key 49 0
  ! cmp -s "$out/$1.png" "$out/$1-later.png"
}
under_the_voice() { # <what> <video with the song> <the same without>
  read -r under heard seconds end longer < <("$work/sound" under "$2" "$3"); note "$1: ${under:-nothing} dB under the voice, heard in ${heard:-0} of ${seconds:-0} seconds, $end dB quieter at the end, length differs by $longer ms"
  check "$1: 8 to 20 dB under the voice, fades out, same length" awk -v u="${under:-0}" -v e="${end:-0}" -v l="${longer:-99}" 'BEGIN { exit !(u >= 8 && u <= 20 && e >= 8 && l <= 1) }'
}
has_models() { [ -d "$work/$1/engine/models" ]; } # The speech recognition is downloaded once and goes from part to part.

if [ "${PART:-all}" = all ]; then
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
without=$(ls -t "$work"/drop/finished/face*.mp4 | head -1)
if hand drag 330 300 "$work/My song.aiff"; then pass "a sound file was dropped on the video"; else fail "dropping a song"; fi
sleep 8; shot 9-song-dropped
check "the app keeps its own copy of the song" bash -c "ls '$work'/drop/songs/own/*.m4a"
rm "$work/My song.aiff"
press "Make again"
check "a video with a photo shows its words again" sees 9-words-again "Finish the video" 1200
press "Finish the video"
if finished "$work/drop" $((before + 1)) 1200; then pass "the video was made again with the song, original deleted"; else fail "video with a song"; fi
sleep 2; shot 9-with-song
with=$(ls -t "$work"/drop/finished/*.mp4 | head -1); cp "$with" "$out/drop-with-own-song.mp4"
under_the_voice "a song of one's own, under a video with a photo" "$with" "$without"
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

fi

# B-roll, on one clip with and without it: the app suggests cards, one gets another design, and they are in the video.
mkdir -p "$work/broll/engine"; has_models drop && mv "$work/drop/engine/models" "$work/broll/engine/"
launch "$work/broll" "" "$in/broll.mp4"; sleep 10; shot 14-ready
press "Make my video"; check "a video without B-roll, to compare with" finished "$work/broll" 1 2400
plain=$(ls "$work"/broll/finished/*.mp4)
check "without B-roll there is no card in it" test -z "$("$work/hand" cards "$plain")"
sleep 2; press "Add B-roll"; sleep 1; shot 14-switched-on; press "Make again"
check "with B-roll it stops and shows what it suggests" sees 14-suggested "Swap" 1200
note "suggested: $(tr '\n' ' ' < "$work/text" | cut -c1-400)"
sleep 25; shot 14-stills
press "Swap"; sleep 12; shot 14-swapped
check "after Swap the list is still there" sees 14-swapped-list "Remove" 20
# A line of the list begins with when its card comes: 0:03 Crossed out.
listed=$("$work/hand" read "$out/14-swapped-list.png" | sed -nE 's/^0:([0-9][0-9]) [A-Z].*/\1/p' | tr '\n' ' '); note "cards are listed at: ${listed:-nowhere}"
press "Finish the video"; check "the video with B-roll is made" finished "$work/broll" 2 1200
sleep 2; shot 14-finished
with=$(ls -t "$work"/broll/finished/*.mp4 | head -1); cp "$with" "$out/with-broll.mp4"; cp "$plain" "$out/without-broll.mp4"
# Whatever its design, each card on the list is there when the video plays: the picture is another one than without
# B-roll in the second and a half after its time, and there is more to read on it. Where nothing is listed, nothing differs.
differs=$("$work/hand" differs "$with" "$plain"); note "the picture differs from the one without B-roll at: ${differs:-never}"
check "nothing differs in the first two seconds, before the first card" bash -c "! grep -qE '^(0|1)\.[05]( |$)' <<< '$differs'"
check "cards are listed" test "$(wc -w <<< "$listed")" -ge 2
for at in $listed; do
  at=$((10#$at)); last=$(tr ' ' '\n' <<< "$differs" | awk -v at="$at" '$1 != "" && $1 >= at && $1 <= at + 1.5 { t = $1 } END { print t }')
  if [ -z "$last" ]; then fail "the card at 0:$(printf %02d "$at") is in the video"; continue; fi
  "$work/hand" frame "$with" "$last" "$out/broll-card-$at.png"; "$work/hand" frame "$plain" "$last" "$out/broll-none-$at.png"
  more=$("$work/hand" read "$out/broll-card-$at.png" | tr '\n' ' '); less=$("$work/hand" read "$out/broll-none-$at.png" | tr '\n' ' ')
  note "at $last: $more| without B-roll: $less"
  check "the card at 0:$(printf %02d "$at") is in the video, with its words" test "$(wc -w <<< "$more")" -ge $(($(wc -w <<< "$less") + 3))
done
on=$("$work/hand" cards "$with"); note "cards that fill the screen at: ${on:-never}"
check "a card fills the screen for part of the video" test -n "$on"
# Somebody who drags along the video, or cuts it in another app, gets the picture of that second.
for made in "$plain" "$with"; do
  wrong=$("$work/hand" jumps "$made"); check "every second of $([ "$made" = "$with" ] && echo "the video with B-roll" || echo "the video without it") can be jumped to" test -z "$wrong"
  [ -z "$wrong" ] || note "jumping goes wrong at: $wrong"
done
check "the voice and the length stay the same" bash -c "'$work/sound' under '$with' '$plain' | awk '{ exit !(\$5 <= 1) }'"
check "no problem was reported" test ! -s "$work/broll/cache/jobs/problems.log"
pkill -f "$exe"; sleep 2
[ "${PART:-all}" = all ] || { rm -f "$out/engine-now.log"; exit $bad; }
mv "$work/broll/engine/models" "$work/drop/engine/"

# The list of songs. First from the real GitHub. Until the songs are there, the app shows the list it brought.
. "$here/github.sh"
# Refused songs are problems too; only new ones count for the next video.
make_it() { rm -f "$work/songs/cache/jobs/problems.log"; press "$1"; }
songs="$work/songs/songs"
arrives() { for _ in $(seq 40); do ls "$songs"/$1*.m4a >/dev/null 2>&1 && return 0; sleep 1; done; return 1; } # <how its name begins>
first=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["songs"][0]["title"])' "$here/../../crates/pipeline/songs.json")
mkdir -p "$work/songs/engine"; mv "$work/drop/engine/models" "$work/songs/engine/"
launch "$work/songs" "" "$in/face.mp4"; sleep 10
make_it "Make my video"; check "a video without music, to compare with" finished "$work/songs" 1 1200
without=$(ls "$work"/songs/finished/*.mp4)
sleep 2; press "Add song"; check "the list of songs opens" sees 11-list "$first" 20
if curl -fsL -o /dev/null https://github.com/moizali-devs/breezetake/releases/download/songs-1/songs.json; then
  press "$first"; check "a real song arrives from GitHub: $first" arrives; sleep 3; shot 11-real-song
  check "the web view plays the real song" "$work/sound" plays "$(find "$songs" -maxdepth 1 -name '*.m4a')"
  press "Done"
else
  note "songs-1 is not published: no real song was downloaded"
  press "$first"; check "a song that is not there is refused with a reason" sees 11-not-there "did not download" 40
  press "Done"
fi

# Then from the stand-in, with two songs of this test's own.
fake_github
cp "$in"/*-test-song.m4a "$site/"
python3 - "$site" <<'LIST'
import hashlib, json, pathlib, sys
site = pathlib.Path(sys.argv[1])
songs = []
for name, seconds in (('long', 40), ('short', 8)):
    file = f'{name}-test-song.m4a'
    data = (site / file).read_bytes()
    songs.append({'id': f'{name}-test-song', 'title': f'{name.capitalize()} test song', 'artist': 'Nobody', 'moods': ['calm'],
                  'seconds': seconds, 'file': file, 'url': f'https://github.com/moizali-devs/breezetake/releases/download/songs-1/{file}',
                  'bytes': len(data), 'sha256': hashlib.sha256(data).hexdigest(), 'license': 'CC0-1.0', 'source': 'made by the test'})
(site / 'songs.json').write_text(json.dumps({'version': 1, 'songs': songs}))
LIST
serve
sleep 1; press "Add song|Change"; check "the newest list is used" sees 12-new-list "Long test song" 30
for how in "tampered:a song with one changed byte" "cut:a song that breaks off"; do
  mode "${how%%:*}"; press "Long test song"; sleep 3
  if sees "12-${how%%:*}" "did not download" 40 && grep -q "^${how%%:*} .*/long-test-song.m4a" "$site/requests.log" && ! ls "$songs"/long* >/dev/null 2>&1; then pass "${how#*:} is refused, and nothing of it is kept"; else fail "${how#*:}"; fi
  press "Done"; sleep 1; press "Add song|Change"; sleep 2
done
press "Done"; stop_serving; sleep 1
press "Add song|Change"; check "without internet it says so" sees 12-offline "Connect to the internet" 40
mode fine; serve; sleep 12
# Where the video is and how long it is. It leaves its place when it plays, for which the free Macs need up to ten seconds.
clock() { screencapture -x "$out/12-plays.png"; "$work/hand" read "$out/12-plays.png" | grep -E '^0:[0-9][0-9]$' | tail -2 | tr '\n' ' '; }
plays_by_itself() {
  local now
  for _ in $(seq 20); do now=$(clock); [ "$now" != "$was" ] && [ "${now#* }" = "${was#* }" ] && return 0; sleep 1; done
  note "the clock stayed at $was, last seen $now"; return 1
}
was=$(clock); press "Long test song"; check "with internet again the song arrives" arrives long
check "it is the one on the list" cmp "$in/long-test-song.m4a" "$(find "$songs" -maxdepth 1 -name 'long*.m4a')"
check "it is chosen" sees 12-chosen "With .?Long test song" 15
check "the video plays by itself with the new song" plays_by_itself
check "the web view plays it" "$work/sound" plays "$in/long-test-song.m4a"
press "Done"; sleep 1; make_it "Make again"
check "the video is made again with the song" finished "$work/songs" 2 1200
with=$(ls -t "$work"/songs/finished/*.mp4 | head -1); cp "$with" "$out/with-a-song.mp4"; cp "$without" "$out/without-a-song.mp4"
under_the_voice "a longer song" "$with" "$without"
sleep 2; press "Change"; sleep 2; press "Short test song"; arrives short; sleep 2; press "Done"; sleep 1; make_it "Make again"
check "and with a song that is shorter than the video" finished "$work/songs" 3 1200
with=$(ls -t "$work"/songs/finished/*.mp4 | head -1); cp "$with" "$out/with-a-short-song.mp4"
under_the_voice "a shorter song" "$with" "$without"
check "it repeats: heard in every second" test "${heard:-0}" = "${seconds:-1}"
pkill -f "$exe"; sleep 3

# The next start has the song of the last video. Then its file is gone and GitHub out of reach: no video without music.
stop_serving
launch "$work/songs" "" "$in/talk.mov"; sleep 10
check "a new video starts with the last song" sees 13-remembered "Short test song.*song of your last video" 20
rm "$songs"/short*.m4a
make_it "Make my video"; check "a song that is gone stops the video and says so" sees 13-gone "without music" 40
check "nothing was made without it" test "$(find "$work/songs/finished" -name '*.mp4' | wc -l | tr -d ' ')" = 3
serve
make_it "Try again"; check "Try again gets the song and makes the video" finished "$work/songs" 4 1200
sleep 2; shot 13-finished
cp "$site/requests.log" "$out/requests.txt"; real_github; pkill -f "$exe"; sleep 2

# What a downloaded copy meets: the Mac should refuse it until Open Anyway.
xattr -w -r com.apple.quarantine "0083;$(printf %x "$(date +%s)");Safari;" "$app"
note "Gatekeeper: $(spctl --assess --type execute -vv "$app" 2>&1 | tr '\n' ' ')"
(open -a "$app" 2>&1 | head -2) & sleep 8; shot 10-downloaded-copy-blocked
rm -f "$out/engine-now.log"
exit $bad
