# Contributing

Problems and ideas are welcome as issues. Please leave private videos out of them: say what the video is (length, size, frame rate, phone) instead.

## Where things go

- A decision about cuts, captions, the title or photos belongs in `crates/pipeline`, with a test. It needs no video and no engine.
- `ui/` only shows what the pipeline says and passes clicks on.
- The engine crates are Nuzky's. Change them only when there is no other way, so they stay easy to compare with upstream.
- `skills/` and `assets/` are built into the engine. The build fails without them.

## Checking a change

```sh
cargo fmt -p talking-cut -p talking-cut-pipeline
cargo test -p talking-cut-pipeline
```

`tests/mac/test.sh` tests a finished disk image on a throwaway Mac: it moves Homebrew away, opens the app, drags files onto it and clicks its buttons. The **Mac app** workflow runs it. Do not run it on your own Mac.

## Working on Windows

The window can use a prebuilt Nuzky as its engine, which needs no C++ tools:

```sh
cargo build -p talking-cut --no-default-features
export TALKING_CUT_ENGINE="path/to/nuzky-app.exe"
export TALKING_CUT_DATA="path/to/a/test/folder"       # speech files go in engine/models below it
export TALKING_CUT_ENGINE_HOME="path/to/a/fake/home"  # holds .nuzky/fonts with TikTok Sans
target/debug/talking-cut.exe
```

The complete app needs Visual Studio Build Tools with C++, CMake, LLVM and the Vulkan SDK. Run `scripts/setup-windows-deps.ps1`, then `cargo build -p talking-cut`.

`cargo run -p talking-cut-pipeline --example make` makes one video without the window and keeps its project.

## Licence

Contributions are under GPL-3.0-or-later, like the rest.
