# Contributing

Problems and ideas are welcome as [issues](https://github.com/moizali-devs/breezetake/issues/new/choose), security problems [in private](SECURITY.md). Please leave private videos out of them: say what the video is (length, size, frame rate, phone) instead.

[How it works](docs/how-it-works.md) shows the steps and the folders.

## Where things go

- A decision about cuts, captions, the title or photos belongs in `crates/pipeline`, with a test. It needs no video and no engine.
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

That builds the app, signs the update, tests it on two Macs and only then publishes it. From that moment every Breezetake from 0.5.0 on offers it. When a test fails, nothing is published. A run without **Publish** only builds and tests; give its number as `tested_run`, with **Publish**, to publish exactly what it built. That works as long as the workflow file has not changed since. `gh workflow run mac.yml -f only_live=true` only checks what people get now.

The update is signed with the key in the `release` environment of this repository, which only `main` can use. Its public half is in `src-tauri/tauri.conf.json`. **Apps that are installed accept no other key, so without it they can never be updated again.** Never replace or publish it.

To take back a bad version, publish a higher one. Apps never go back to a lower number.

## Working on Windows

The window can use a prebuilt Nuzky as its engine, which needs no C++ tools:

```sh
cargo build -p breezetake --no-default-features
export BREEZETAKE_ENGINE="path/to/nuzky-app.exe"
export BREEZETAKE_DATA="path/to/a/test/folder"       # speech files go in engine/models below it
export BREEZETAKE_ENGINE_HOME="path/to/a/fake/home"  # holds .nuzky/fonts with TikTok Sans
export BREEZETAKE_UPDATES="http://127.0.0.1:8765/latest.json"  # only if you try updates, with tests/mac/server.py
target/debug/breezetake.exe
```

`BREEZETAKE_UPDATES` exists only in this build without the engine. The app that people get has no setting for it.

The complete app needs Visual Studio Build Tools with C++, CMake, LLVM and the Vulkan SDK. Run `scripts/setup-windows-deps.ps1`, then `cargo build -p breezetake`.

`cargo run -p breezetake-pipeline --example make` makes one video without the window and keeps its project.

## Licence

Contributions are under GPL-3.0-or-later, like the rest.
