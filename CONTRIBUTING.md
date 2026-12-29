# Contributing

Problems and ideas are welcome as issues. Please leave private videos out of them: say what the video is (length, size, frame rate, phone) instead.

## Where things go

- A decision about cuts, captions, the title, photos or music belongs in `crates/pipeline`, with a test. It needs no video and no engine.
- `ui/` only shows what the pipeline says and passes clicks on.
- The engine crates are Nuzky's. Change them only when there is no other way, so they stay easy to compare with upstream.
- `skills/` and `assets/` are built into the engine. The build fails without them.

## Checking a change

```sh
cargo fmt -p breezetake -p breezetake-pipeline
cargo test -p breezetake-pipeline
```

`node --check ui/app.js` finds mistakes in the page before the app is built.

`tests/mac/test.sh` tests a finished disk image on a throwaway Mac: it moves Homebrew away, opens the app, drags files onto it and clicks its buttons. The **Mac app** workflow runs it. `tests/mac/update.sh` lets an older version update itself to the new one, with a stand-in for GitHub. Do not run either on your own Mac.

## Publishing an update

1. `node scripts/version.mjs 0.6.0`, with the new number.
2. Write what is new in `CHANGELOG.md`, under `## 0.6.0, <date>`. People read these lines in the app before they update, so keep them short.
3. Commit and push to `main`.
4. Open Actions, choose **Mac app**, press **Run workflow**, tick **Publish** and start it. Or: `gh workflow run mac.yml -f publish=true`.

That builds the app, signs the update, tests it on two Macs and only then publishes it. From that moment every Breezetake from 0.5.0 on offers it. When a test fails, nothing is published. A run without **Publish** only builds and tests; give its number as `tested_run`, with **Publish**, to publish exactly what it built. That works as long as the workflow file has not changed since. `gh workflow run mac.yml -f only_live=true` only checks what people get now. `-f part=broll` tests only the B-roll, in a fraction of the time; such a run is never published.

The update is signed with the key in the `release` environment of this repository, which only `main` can use. Its public half is in `src-tauri/tauri.conf.json`. **Apps that are installed accept no other key, so without it they can never be updated again.** Never replace or publish it.

To take back a bad version, publish a higher one. Apps never go back to a lower number.

## Adding songs

The songs are files of a release of their own, `songs-1`, beside their list, `songs.json`. The app carries a copy of the list (`crates/pipeline/songs.json`) and looks for a newer one there, so new songs reach everybody without an update of the app.

> **The songs release must NEVER be marked as the latest release.** The updater reads the latest release. If that is the songs, no app finds an update any more. Always give `--latest=false`, and look afterwards: `gh release view --json tagName` must name an app version.

1. Take only music that may be used in any video, also a paid one, without naming anybody: CC0 or public domain. Keep the page that says so; it goes into `source`.
2. Make it an `.m4a` (AAC, 44.1 or 48 kHz, stereo) at -16 LUFS. All songs must be equally loud, because the app does not measure them.
3. Add it to `songs.json`: `id` (small letters, digits and dashes, never used again for another song), `title`, `artist`, `moods` (happy, sad, calm, hype, serious, funny, inspiring, dark), `seconds`, `file`, `url`, `bytes`, `sha256`, `license` and `source`.
4. Copy the list to `crates/pipeline/songs.json` and run `cargo test -p breezetake-pipeline`. One wrong entry and the app ignores the whole list.
5. Upload the songs first and the list last: `gh release upload songs-1 new.m4a`, then `gh release upload songs-1 songs.json --clobber`. The first time: `gh release create songs-1 --latest=false --title "Songs" files/*.m4a songs.json`.

Never replace a song file: a list with its old hash is in apps already. Give the better version a new file name. A song taken off the list stays in videos that have it.

## Working on Windows

The window can use a prebuilt Nuzky as its engine, which needs no C++ tools:

```sh
cargo build -p breezetake --no-default-features
export BREEZETAKE_ENGINE="path/to/nuzky-app.exe"
export BREEZETAKE_DATA="path/to/a/test/folder"       # speech files go in engine/models below it
export BREEZETAKE_ENGINE_HOME="path/to/a/fake/home"  # holds .nuzky/fonts with TikTok Sans
export BREEZETAKE_UPDATES="http://127.0.0.1:8765/latest.json"  # only if you try updates, with tests/mac/server.py
export BREEZETAKE_SONGS="http://127.0.0.1:8766"      # only if you try songs, with tests/mac/server.py
target/debug/breezetake.exe
```

`BREEZETAKE_UPDATES` and `BREEZETAKE_SONGS` exist only in this build without the engine. The app that people get has no setting for them.

The complete app needs Visual Studio Build Tools with C++, CMake, LLVM and the Vulkan SDK. Run `scripts/setup-windows-deps.ps1`, then `cargo build -p breezetake`.

`cargo run -p breezetake-pipeline --example make` makes one video without the window and keeps its project.

## Licence

Contributions are under GPL-3.0-or-later, like the rest.
