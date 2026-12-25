<p align="center">
  <img src="docs/images/banner.png" alt="Breezetake. Drop a talking video, type a title, get back one that is ready to post." width="100%">
</p>

<p align="center">
  <a href="https://github.com/moizali-devs/breezetake/releases/latest"><img alt="Download for Mac" src="https://img.shields.io/badge/Download%20for%20Mac-0b5e5a?style=for-the-badge&logo=apple&logoColor=white" height="40"></a>
  <br><sub>Free. For Macs with an Apple chip (M1 or newer) and macOS 15 or newer. <a href="#install-it-on-a-mac">How to install it</a></sub>
</p>

<p align="center">
  <a href="https://github.com/moizali-devs/breezetake/releases/latest"><img alt="Newest version" src="https://img.shields.io/github/v/release/moizali-devs/breezetake?label=version&color=0b5e5a"></a>
  <a href="#privacy"><img alt="Videos stay on your Mac" src="https://img.shields.io/badge/videos-stay%20on%20your%20Mac-0b5e5a"></a>
  <a href="LICENSE"><img alt="GPL 3.0 or later" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-ffcd5c"></a>
</p>

Breezetake edits talking videos for TikTok and Reels. It takes out the pauses, writes the captions, puts your title at the top and pops up your photos on the words you choose. The new video keeps the size and frame rate of the original (up to 60 fps). Made by Moiz for a creator friend who wanted his videos edited without learning an editor.

<p align="center">
  <img src="docs/images/before-after.gif" alt="The same moment before and after: the finished video has a title, captions and a photo that fades in on the word friends" width="600">
  <br><sub>Clip by Dianne Glavaš, <a href="https://creativecommons.org/licenses/by/3.0/">CC BY 3.0</a>, edited. <a href="#who-made-what">Full credit</a></sub>
</p>

> **Built on [Nuzky](https://github.com/nuzkyapp/nuzky).** The video engine that does the decoding, speech recognition, cutting, drawing and export is Nuzky's work, by Tomáš Mach and contributors, under the GPL. Breezetake adds a one-button app around it. [Who made what](#who-made-what) has the details. The Nuzky project does not make or support this app.

## What it does

| | |
|---|---|
| **Cuts the quiet parts** | *Natural* leaves a short breath, *Tight* leaves almost none. |
| **Writes the captions** | English speech, in TikTok Sans, centred, low on the picture but above TikTok's own text and clear of its buttons. Three looks: Classic, Quiet and Box. |
| **Places the title** | Centred near the top, broken into even lines, and moved up when it would cover a face. It stays on or fades after 5 seconds. |
| **Pops up photos** | Drop photos on a video, then click the word where each one appears. Drag them to another place or pull a corner to resize them, or leave that to the app. JPG, PNG with transparency, HEIC and WebP. |
| **Keeps the quality** | Same width, height and frame rate, encoded at the engine's highest quality setting. |
| **Shows it first** | The preview plays your video with the title, captions and photos where they will be, and skips the pauses once they are found. Change something after it is done and you see that too. |
| **Lets you fix words** | Click a word to correct it or hide it. A list of names gets spelled your way. Corrections stay when you make the video again. |
| **Takes several at once** | Drop a whole batch. Each video has its own title, and one that fails does not stop the others. |

It never changes your original videos and photos.

## How it looks

<p align="center"><img src="docs/images/window.webp" alt="The window: a list of two videos, the video with its title over it and its sound below, and the options beside it" width="900"><br><sub>Type the title and see it on the video</sub></p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/place-photos.webp" alt="What was said, beside the video. One photo sits on a word and shows in the video, the next waits for its word"></td>
    <td width="50%"><img src="docs/images/done.webp" alt="A finished video, with a switch between Before and After"></td>
  </tr>
  <tr>
    <td align="center">Click the word where a photo appears, and drag the photo where you want it</td>
    <td align="center">Compare before and after</td>
  </tr>
</table>

## Install it on a Mac

You need a Mac with an Apple chip (M1 or newer), **macOS 15 or newer** and about 3 GB of free space. Intel Macs do not work.

1. Download the file ending in `.dmg` from [the newest release](https://github.com/moizali-devs/breezetake/releases/latest) (under **Assets**), open it and drag **Breezetake** onto Applications.
2. Open it. The Mac says it cannot check the app. Click **Done**.
3. Open **System Settings, Privacy & Security**, scroll down to Security and click **Open Anyway** next to Breezetake.

You do this once. The Mac asks because the app is signed without a paid Apple developer account and is not notarized by Apple. If you would rather not trust a download, [build it yourself](#build-it).

The first start downloads about 1.3 GB of speech recognition files. After that the app works offline.

## Using it

1. Drop one or more videos on the window.
2. Type a title for each, or leave it empty. The preview shows it as you type.
3. Press **Make my video**. When it is done, **Show in Finder** opens the folder.

**With photos,** drop them on the video before or after step 2. Once the pauses are cut, what you said shows beside the video. Click a word for each photo and see it there, choose how long it stays (3 seconds unless you change it), drag it on the video if you want it somewhere else, then press **Finish the video**. A video without photos never stops for this.

<details>
<summary><b>Keyboard shortcuts on a Mac</b></summary>

| Keys | What they do |
|---|---|
| `⌘O` | Add videos |
| `⇧⌘O` | Add photos |
| `⌘↩` | Make the video |
| `⇧⌘R` | Show it in Finder |
| `⌘⌫` | Take a video off the list, with Undo |
| Space | Play |
| Arrows | Move the chosen photo |
| `+` and `-` | Resize the chosen photo |
| `0` | Put the chosen photo back |

</details>

<details>
<summary><b>The rules for photos</b></summary>

- A photo belongs to a spoken word, not to a time, so it stays right when you correct words or make the video again with other cuts.
- Only one photo shows at a time. When two are close together, the first leaves as the next one comes. Each gets at least 1.2 seconds. For that, the second of two photos on neighbouring words waits a moment, and one on the very last word comes a little early.
- A photo is shown whole and in its own shape, in the middle, between the title and the captions. A tall photo gets smaller until it fits there. It may cover the speaker, as a cutaway does.
- One you drag or resize stays where you put it, also on another word and when you make the video again. It can cover anything, but it stays whole, inside the picture and large enough to see. **Reset photo** gives it back to the app.
- Where the app puts it, only a very long title, one that leaves less than a quarter of the picture free, can be partly covered. Captions and buttons never are.
- The app at most doubles the size of a tiny picture, so it does not turn blurry.
- The app works on its own copy, so moving or deleting the photo afterwards changes nothing.

</details>

## Updates

Click **Check for updates** at the bottom of the window, or in the Breezetake menu on a Mac. If there is a new version you see what is new; **Update now** downloads it, puts it in place of the old one and opens it again. Your settings and the speech files stay. It waits while a video is being made, and asks before words or photos you placed would be lost.

An update is only installed when it carries the signature of this project for exactly that version. Versions before 0.5.0 have no such button: install the newest `.dmg` over them once.

## Privacy

Videos and photos stay on your computer. There is no account, no tracking and no upload. The app goes online for two things:

- **The speech recognition files**, downloaded from Hugging Face and GitHub at the first start.
- **Updates.** Each time it opens, and when you click **Check for updates**, it reads [one small file](https://github.com/moizali-devs/breezetake/releases/latest/download/latest.json) on GitHub that names the newest version. As with any website, GitHub sees your internet address. The app sends no version, name, number or anything about your videos. It downloads the update only after you click **Update now**.

Without internet everything else works.

## Limits

- Captions are for English speech.
- Apple Silicon and macOS 15 or newer only. There is no Windows or Linux installer.
- The app is not notarized, so the Mac asks once before opening it.
- Videos above 60 fps come out at 60.
- Speech recognition makes mistakes, mostly with names. Turn on **Check the words first** when it matters.
- Where TikTok and Instagram put their buttons is measured, not promised. They can move them.

## Tested

- **The finished app, on a Mac.** It ran on GitHub's virtual Macs with macOS 15.8, from the disk image: first download, videos, photos dragged with real mouse events, light and dark.
- **The update button.** The app, built under the low number 0.0.1, updated itself to 0.5.0 with its own button and kept its settings and speech files. Changed, wrongly signed and broken-off downloads were refused, and the old version stayed.
- **The videos.** Three talking clips of 48, 70 and 82 seconds became 40, 52 and 66 seconds, with no words lost (version 0.3.1).

**Not tested:** a physical Mac, macOS 26 or newer, an update that needs the password of an administrator, and whether a Mac asks again for access to folders such as Desktop after an update.

[Everything that was measured](docs/testing.md), with the version it was measured on.

## How it works

The app finds the speech, cuts the pauses, looks for the face, lays out the text and exports a new video of the same size. [How it works](docs/how-it-works.md) has a diagram and says what is in each folder.

## Build it

**On an Apple Silicon Mac**

```sh
xcode-select --install
brew install node rustup ffmpeg pkg-config cmake
rustup default stable
export PATH="$(brew --prefix rustup)/bin:$PATH"
export PKG_CONFIG_PATH="$(brew --prefix ffmpeg)/lib/pkgconfig"
npm ci
node scripts/build-mac.mjs
```

The disk image, the source archive and a list of every bundled library land in `target/release/bundle/dmg`. The app needs at least the macOS version it was built on.

**On GitHub, without a Mac.** Open Actions, choose **Mac app** and press **Run workflow**. It builds the app and then tests it on a second Mac. It never runs by itself. [CONTRIBUTING.md](CONTRIBUTING.md#publishing-an-update) says how the same button publishes an update.

[CONTRIBUTING.md](CONTRIBUTING.md) covers working on the code, also on Windows. `cargo test -p breezetake-pipeline` needs only Rust.

## Questions and problems

[Open an issue](https://github.com/moizali-devs/breezetake/issues/new/choose) and say what happened. Issues are public, so please do not attach private videos. For a security problem, read [SECURITY.md](SECURITY.md).

## Who made what

**From [Nuzky](https://github.com/nuzkyapp/nuzky) 0.1.21-alpha** ([commit 7473e70](https://github.com/nuzkyapp/nuzky/commit/7473e70)), by Tomáš Mach and contributors: [the engine crates](docs/how-it-works.md) with their tests, and everything in `assets/` and `skills/`. That is most of the code here.

**Added or changed in Breezetake:** the window (`ui/`), the app shell (`src-tauri/`), the pipeline (`crates/pipeline/`), the Mac build and its tests. In the engine, three small changes: HEIC photos stored as one picture are read as photos, a more accurate speech model is on its list, and more weights of TikTok Sans are built in. Nuzky's editor, accounts, AI panel, phone app and updater were taken out. [CHANGELOG.md](CHANGELOG.md) has the dates, and the first commit is Nuzky unchanged, so `git diff` shows every difference.

**Also inside:** FFmpeg with x264 and x265, whisper.cpp, ONNX Runtime, Tauri, and [TikTok Sans](https://github.com/tiktok/TikTokSans) under the SIL Open Font License. [docs/third-party.md](docs/third-party.md) lists them with their licences.

**The person in the pictures** is Dianne Glavaš, in "[Stop Performing and Unlock Confidence, Creativity & Calm (Solo Table Theory)](https://www.youtube.com/watch?v=SfmKRW_bSHI)", licensed under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). The clip was shortened, cropped to a phone's shape and edited with Breezetake. She has nothing to do with this app and does not endorse it.

TikTok and Instagram are trademarks of their owners, who have nothing to do with this app either.

## Licence

[GPL-3.0-or-later](LICENSE), like Nuzky, with no warranty. You may use, share and change it. Whoever passes the app on must also pass on its source and that of the GPL libraries inside it; [docs/third-party.md](docs/third-party.md#passing-the-app-on) says how.
