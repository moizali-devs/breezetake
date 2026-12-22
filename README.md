# Talking Cut

Drop talking videos, type a title, press one button. Talking Cut takes out the pauses, writes the captions in TikTok Sans, puts the title at the top and saves a new video in the same resolution and frame rate (up to 60 fps). Everything runs on the computer; the original is never changed.

It is a changed version of [Nuzky](https://github.com/nuzkyapp/nuzky) 0.1.21-alpha (commit 7473e70) with the editor, accounts, AI panel, phone app and updater taken out. The Nuzky project does not make or support it. "Talking Cut" is a working name.

## Using it

1. Drop one or more videos on the window, or click to choose them.
2. Type a title for each, or leave it empty.
3. Press **Make my video**. When it is done, **Show in Finder** opens the folder (Movies, Talking Cut, unless you pick another).

Options, remembered for next time: **Quiet parts** Natural or Tight; **Captions** Classic, Quiet or Box; **Title** stays or fades after 5 seconds; **Check the words first** shows the transcript so you can click a word and fix it before the video is made; **Names and words I use** spells names your way.

Captions are for English speech. The first start downloads about 1.3 GB of speech files once.

## Opening it on a Mac the first time

Needs Apple Silicon and macOS 15 or newer. The app is not signed with a paid Apple account, so the Mac blocks it once. `scripts/first-open.txt`, which is also inside the disk image, has the steps: drag it to Applications, open it, click Done, then System Settings, Privacy & Security, **Open Anyway**.

## Building the Mac app

**On GitHub, without a Mac.** Put this repository on GitHub, open Actions, choose "Mac app", press **Run workflow**. The download `talking-cut-mac` holds the disk image, the source and the build info. The workflow never runs by itself. Mac minutes on a private repository count tenfold against the free allowance.

**On an Apple Silicon Mac.**

```sh
xcode-select --install
brew install node rustup ffmpeg pkg-config cmake
rustup default stable
export PATH="$(brew --prefix rustup)/bin:$PATH"
export PKG_CONFIG_PATH="$(brew --prefix ffmpeg)/lib/pkgconfig"
npm ci
node scripts/build-mac.mjs
```

The results land in `target/release/bundle/dmg`. Libraries come from Homebrew, so the app needs at least the macOS version of the Mac that built it. For the oldest supported system, build on macOS 15 or use the workflow.

## Working on it in Windows

- `ui/`: the window, plain HTML, CSS and JavaScript.
- `src-tauri/`: the app. It starts itself again as a child process for the heavy work, so a crash or Stop never takes the window down.
- `crates/pipeline/`: every decision about cuts, captions, title, names and errors. No native libraries.
- The other crates are Nuzky's engine.

`cargo test -p talking-cut-pipeline` needs only Rust.

`skills/` holds texts the engine crates embed; the build fails without them.

The window can run with a prebuilt Nuzky as its engine, which needs no C++ tools:

```sh
cargo build -p talking-cut --no-default-features
export TALKING_CUT_ENGINE="path/to/nuzky-app.exe"
export TALKING_CUT_DATA="path/to/a/test/folder"      # speech files go in engine/models below it
export TALKING_CUT_ENGINE_HOME="path/to/a/fake/home"  # holds .nuzky/fonts with TikTok Sans
target/debug/talking-cut.exe
```

The complete app needs Visual Studio Build Tools with C++ (administrator rights), CMake, LLVM and the Vulkan SDK. Run `scripts/setup-windows-deps.ps1`, then `cargo build -p talking-cut`. There is no Windows installer script.

`cargo run -p talking-cut-pipeline --example make` makes one video without the window and keeps its project.

## Licence

GPL-3.0-or-later, like Nuzky; see `LICENSE`. Whoever gives somebody the app must also give them:

- this program's complete source, changes included: `Talking-Cut-<version>-source.tar.gz` from the same build;
- the source of the GPL libraries inside it (FFmpeg, x264, x265 and others). `Talking-Cut-<version>-build-info.txt` lists each library's version and source address. A list alone is not enough: `brew fetch --build-from-source <formula>` downloads the archives to hand over with the app. `docs/upstream/BUILDING.md`, Redistribution, has the details.

Keep the licence texts in the app (`Contents/Resources/licenses`). TikTok Sans is under the SIL Open Font License 1.1 (`assets/fonts/tiktoksans/OFL.txt`). Upstream's own documents are in `docs/upstream/`.
