<p align="center">
  <img src="docs/images/banner.png" alt="Breezetake. Drop a talking video, type a title, get back one that is ready to post." width="100%">
</p>

<p align="center">
  <img alt="macOS 15 or newer" src="https://img.shields.io/badge/macOS-15%20or%20newer-0b5e5a">
  <img alt="Apple Silicon" src="https://img.shields.io/badge/Apple%20Silicon-M1%20or%20newer-0b5e5a">
  <img alt="Runs offline after the first start" src="https://img.shields.io/badge/runs-on%20your%20Mac-0b5e5a">
  <a href="LICENSE"><img alt="GPL 3.0 or later" src="https://img.shields.io/badge/licence-GPL--3.0--or--later-ffcd5c"></a>
</p>

Breezetake edits talking videos for TikTok and Reels. It takes out the pauses, writes the captions, puts your title at the top, pops up your photos on the words you choose, puts a song under your voice and, if you want, adds B-roll that fits what you say. The new video keeps the size and frame rate of the original (up to 60 fps). Made by Moiz for a creator friend who wanted his videos edited without learning an editor.

> **Built on [Nuzky](https://github.com/nuzkyapp/nuzky).** The video engine that does the decoding, speech recognition, cutting, drawing and export is Nuzky's work, by Tomáš Mach and contributors, under the GPL. Breezetake adds a one-button app around it. [Who made what](#who-made-what) has the details. The Nuzky project does not make or support this app.

<p align="center">
  <img src="docs/images/before-after.gif" alt="The same moment before and after: the finished video has a title, captions and a photo that fades in on the word friends" width="600">
  <br><sub>Clip by Dianne Glavaš, <a href="https://creativecommons.org/licenses/by/3.0/">CC BY 3.0</a>, edited. <a href="#who-made-what">Full credit</a></sub>
</p>

## What it does

| | |
|---|---|
| **Cuts the quiet parts** | *Natural* leaves a short breath, *Tight* leaves almost none. |
| **Writes the captions** | English speech, in TikTok Sans, centred, low on the picture but above the app's own text and clear of its buttons. Three looks: Classic, Quiet and Box. |
| **Places the title** | Centred near the top, broken into even lines, and moved up when it would cover a face. It stays on or fades after 5 seconds. |
| **Pops up photos** | Drop photos on a video, then click the word where each one appears. Drag them to another place or pull a corner to resize them, or leave that to the app. JPG, PNG with transparency, HEIC and WebP. |
| **Adds music** | Pick a song by mood, or use your own. It plays quietly under the voice, in the preview too, repeats when the video is longer and fades out at the end. |
| **Adds B-roll** | Switch it on and the app suggests cards and small drawings from what you say: steps, lists that build up, numbers, quotes with the key words marked. Each comes and goes on a spoken word. Swap or remove any of them, or put in your own picture or clip. Made on your computer, without the internet. |
| **Keeps the quality** | Same width, height and frame rate, encoded at the engine's highest quality setting. |
| **Shows it first** | The preview plays your video with the title, captions and photos where they will be, and skips the pauses once they are found. Change something after it is done and you see that too. |
| **Lets you fix words** | Click a word to correct it or hide it. A list of names gets spelled your way. Corrections stay when you make the video again. |
| **Takes several at once** | Drop a whole batch. Each video has its own title, and one that fails does not stop the others. |

It never changes your original videos and photos.

## How it looks

<p align="center"><img src="docs/images/window.png" alt="The window: a list of two videos, the video with its title over it and its sound below, and the options beside it" width="900"><br><sub>Type the title and see it on the video</sub></p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/place-photos.png" alt="What was said, beside the video. One photo sits on a word and shows in the video, the next waits for its word"></td>
    <td width="50%"><img src="docs/images/done.png" alt="A finished video, with a switch between Before and After"></td>
  </tr>
  <tr>
    <td align="center">Click the word where a photo appears, and drag the photo where you want it</td>
    <td align="center">Compare before and after</td>
  </tr>
</table>

## Using it

1. Drop one or more videos on the window.
2. Type a title for each, or leave it empty. The preview shows it as you type.
3. Press **Make my video**. When it is done, **Show in Finder** opens the folder.

**With photos,** drop them on the video before or after step 2. Once the pauses are cut, what you said shows beside the video. Click a word for each photo and see it there, choose how long it stays (3 seconds unless you change it), drag it on the video if you want it somewhere else, then press **Finish the video**. A video without photos never stops for this.

**With B-roll,** switch it on before step 3. The app stops once and shows its suggestions in a list beside the video. Click one to see it, **Swap** it for another design, **Change words** to move it, or **Remove** it. **Add picture or clip** puts in your own file on the words you click. Then press **Finish the video**.

**With music,** press **Add song** and click one. It downloads once and plays with your video; click another to compare. **Use my own song** takes a sound file or a video, and so does dropping a sound file on the window. Every video has its own song. A new one starts with the last song you used, and says so; after the small x it starts without.

On a Mac: `⌘O` adds videos, `⇧⌘O` adds photos, `⌘↩` makes the video, `⇧⌘R` shows it in Finder, `⌘⌫` takes a video off the list, with Undo, and the space bar plays. With a photo on the video chosen, the arrows move it, `+` and `-` resize it and `0` puts it back.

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

<details>
<summary><b>The rules for B-roll</b></summary>

- A visual belongs to spoken words, as a photo does. It starts with the first and leaves with the last.
- One shows at a time. Photos you placed come first, then the B-roll you placed yourself, then what the app suggested. The list says when one is left out for that.
- A card over the video goes above your head, or between your chin and the captions when your head is high in the picture. It does not cover your face, the captions or the buttons on the right. Without room for it, and for some designs always, the card fills the screen on a dark ground.
- Cards that fill the screen take turns with cards that leave you in the picture. What only fills a gap is left out before you would be hidden for more than half of the video.
- The same words are not suggested twice.
- Your own picture or clip fills the screen, or with **Swap** is shown whole and smaller. The sound of a clip is not used.
- The suggestions come from fixed rules, not from an AI, so a short or very plain talk gets few of them.
- Your own files are not copied, so leave them where they are until the video is made.

</details>

<details>
<summary><b>The rules for music</b></summary>

- The song is set about 14 dB below your voice, however loud the recording is, and comes up a little where you do not speak. There is no volume to set.
- It starts with the video, begins again when it ends, and fades out over the last 2.5 seconds. It never changes how long the video is.
- Changing the song of a finished video needs **Make again**, as a new photo does.
- Downloaded songs work without internet. The app keeps its own copy of your songs, so moving the original changes nothing.
- A video is never made without its song silently. When the song cannot be had, the app stops and asks.
- The songs on the list are free for any use. For your own songs, that is up to you.

</details>

## Install it on a Mac

You need a Mac with an Apple chip (M1 or newer), **macOS 15 or newer** and about 3 GB of free space. Intel Macs do not work.

1. Download the `.dmg` from [Releases](../../releases/latest), open it and drag **Breezetake** onto Applications.
2. Open it. The Mac says it cannot check the app. Click **Done**.
3. Open **System Settings, Privacy & Security**, scroll down to Security and click **Open Anyway** next to Breezetake.

You do this once. The Mac asks because the app is signed without a paid Apple developer account and is not notarized by Apple. If you would rather not trust a download, [build it yourself](#build-it).

The first start downloads about 1.3 GB of speech recognition files. After that the app works offline, except for songs you have not used yet.

## Updates

Click **Check for updates** at the bottom of the window, or in the Breezetake menu on a Mac. If there is a new version you see what is new; **Update now** downloads it, puts it in place of the old one and opens it again. Your settings and the speech files stay. It waits while a video is being made, and asks before words or photos you placed would be lost.

An update is only installed when it carries the signature of this project for exactly that version. Versions before 0.5.0 have no such button: install the newest `.dmg` over them once.

## How it works

```mermaid
flowchart LR
  A[Your video] --> B[Recognise<br>the speech]
  B --> C[Cut the<br>pauses]
  C --> I[Find<br>the face]
  I --> D{Photos, or<br>check first?}
  D -- yes --> E[You click<br>the words]
  D -- no --> F
  E --> F[Lay out<br>the text]
  F --> G[Draw and<br>export]
  G --> H[New video,<br>same size]
```

The window decides nothing about video. It starts the engine as a separate process for each step and talks to it over a pipe, so Stop works at once and a crash in a video codec never takes the window down.

| Folder | What is in it |
|---|---|
| `ui/` | The window: plain HTML, CSS and JavaScript, no framework |
| `src-tauri/` | The app itself: window commands, drag and drop, and the engine process |
| `crates/pipeline/` | Every decision: cuts, captions, title, photos, names, errors. Pure Rust, tested without a video |
| `crates/engine`, `analysis`, `vision`, `session`, `mcp`, `interchange` | Nuzky's engine |
| `assets/`, `skills/` | Fonts, sounds, stickers and texts that the engine builds in |
| `tests/mac/` | The tests of the finished disk image and of an update, with a real mouse |

## Tested

What was measured for version 0.7.0, on real phone clips and on made-up ones. Rows that name an older version were measured then and not again:

| | |
|---|---|
| **Length** | Three talking clips of 48, 70 and 82 seconds became 40, 52 and 66 seconds, with no words lost (0.3.1) |
| **Size and rate** | 1080 × 1920 at 30 fps and 2160 × 3840 at 60 fps came out exactly as they went in (0.3.1) |
| **Sound and picture** | Sound offset 0 ms, picture within one frame, checked at 21 cuts (0.1.0) |
| **Speed** | The three clips, 200 seconds of video, took 141 seconds on a Windows PC with a graphics card (0.2.0) |
| **Same as before** | (0.4.0; since then the engine only changed where a player can jump into a video, in 0.7.0) Two exports with five photos that nobody dragged match 0.3.1 byte for byte. Five without photos, with all three looks and both cut styles, matched 0.2.0 and 0.3.0 (0.3.1) |
| **Music** | Under one 37 second clip the songs were 14 dB (two test tones and a real song) and 16 dB (a very soft song) below the voice. Length and picture stayed exactly the same. Without a song, exports of two clips match 0.5.0 byte for byte. Checked in the window on Windows: changing songs while others still download, two videos with different songs, own songs from MP3 with a cover, WAV, FLAC, OGG, AIFF, M4A and a video, no internet, damaged and missing files. Not yet tried on a Mac (0.6.0) |
| **B-roll** | Switched off, four exports of three clips match 0.6.0 byte for byte, with and without a song, made with the engine of 0.6.0. With this version's engine, which writes other jump points, sound, length and number of frames are identical and no frame differs by more than compression does (PSNR 46 dB or more). Checked in the window on Windows with upright and landscape clips: suggestions, swap, remove, put back, a new card, own picture, own clip and a damaged file, together with a title, a photo and a song. 69 tests of its rules and of the rest of the pipeline. On a virtual Mac with macOS 15, with real clicks: suggestions, a swap, and a finished video with a card that fills the screen (0.7.0) |
| **Dragged photos** | (0.4.0) Tall, wide and see-through photos, dragged and resized with the mouse on an upright and a landscape video: in the export every edge was within 1 pixel of its planned place, and within 3 of what the window showed, on a 1080p picture |
| **Preview** | Once the pauses are cut, title and captions sit within 4 pixels of the export on a 1080 wide picture: the three clips in all three looks, four moments each (0.3.1) |
| **Motion** | 60 frames a second, none dropped, while the window changes to the word page, on the same PC (0.3.1) |
| **Your work stays** | Corrected words and a placed, dragged photo were kept through Stop, other cuts, Make again and Undo of a removed video (0.4.0) |
| **Updates** | On a GitHub Mac, a copy built as version 0.0.1 updated itself to the finished 0.5.0 through its own button and opened again. Its signature was whole, settings and speech files were the same, and it made a video before and after. GitHub was a stand-in on that Mac. Refused, with the old version untouched: a changed package, another key's signature, an old package under a higher number, a download that breaks off. It did not update without internet, while a video was made, or from the disk image or a locked folder |
| **Stop** | Work ends in under half a second, and no half-made file is left behind (0.3.1) |
| **Photos** | Landscape, portrait, very tall, very wide, 108 megapixels, transparent, turned by EXIF and HEIC; on the first word, the last word and two words in a row (0.2.0) |
| **Bad files** | Damaged videos and photos, silent videos and a crash of the engine each get a plain message, and the rest of the batch goes on (0.3.1) |
| **On a Mac** | The finished disk image, on a GitHub Mac (macOS 15.8) without Homebrew: first download and two videos in about 18 minutes on a small virtual M1, whose graphics are very slow at speech recognition (about two minutes on a virtual M2 Pro, 0.4.0), then videos and an iPhone-style HEIC dragged in, placed, dragged, resized and finished with real mouse events, in light and dark. In the finished video the photo was where the window had shown it. An HEVC original and a finished video play in the window. Quitting in the middle asks, and the keys for Close, Quit and Remove do what they should, also while typing |

Not tested: a physical Mac, macOS 26 or newer, an update that needs the password of an administrator, and whether a Mac asks again for access to folders such as Desktop after an update.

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

## Limits

- Captions are for English speech.
- Apple Silicon and macOS 15 only. There is no Windows or Linux installer.
- The app is not notarized, so the Mac asks once before opening it.
- Videos above 60 fps come out at 60.
- Speech recognition makes mistakes, mostly with names. Turn on **Check the words first** when it matters.
- Where TikTok and Instagram put their buttons is measured, not promised. They can move them.

## Privacy

Videos and photos stay on your computer. There is no account, no tracking and no upload. The app goes online for three things:

- **The speech recognition files**, downloaded from Hugging Face and GitHub at the first start.
- **Updates.** Each time it opens, and when you click **Check for updates**, it reads [one small file](https://github.com/moizali-devs/breezetake/releases/latest/download/latest.json) on GitHub that names the newest version. As with any website, GitHub sees your internet address. The app sends no version, name, number or anything about your videos. It downloads the update only after you click **Update now**.
- **Songs.** When you open the list of songs it reads [the newest list](https://github.com/moizali-devs/breezetake/releases/download/songs-1/songs.json) on GitHub, and it downloads a song when you click it. GitHub sees which file is asked for, and your internet address. Your own songs never leave your computer.

Without internet everything else works.

## Who made what

**From [Nuzky](https://github.com/nuzkyapp/nuzky) 0.1.21-alpha** ([commit 7473e70](https://github.com/nuzkyapp/nuzky/commit/7473e70)), by Tomáš Mach and contributors: the engine crates listed above with their tests, and everything in `assets/` and `skills/`. That is most of the code here.

**Added or changed in Breezetake:** the window (`ui/`), the app shell (`src-tauri/`), the pipeline (`crates/pipeline/`), the Mac build and its tests. In the engine, four small changes: finished videos can be jumped into anywhere, HEIC photos stored as one picture are read as photos, a more accurate speech model is on its list, and more weights of TikTok Sans are built in. Nuzky's editor, accounts, AI panel, phone app and updater were taken out. [CHANGELOG.md](CHANGELOG.md) has the dates, and the first commit is Nuzky unchanged, so `git diff` shows every difference.

**Also inside:** FFmpeg with x264 and x265, whisper.cpp, ONNX Runtime, Tauri, and [TikTok Sans](https://github.com/tiktok/TikTokSans) under the SIL Open Font License. [docs/third-party.md](docs/third-party.md) lists them with their licences.

**The person in the pictures** is Dianne Glavaš, in "[Stop Performing and Unlock Confidence, Creativity & Calm (Solo Table Theory)](https://www.youtube.com/watch?v=SfmKRW_bSHI)", licensed under [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). The clip was shortened, cropped to a phone's shape and edited with Breezetake. She has nothing to do with this app and does not endorse it.

TikTok and Instagram are trademarks of their owners, who have nothing to do with this app either.

## Licence

[GPL-3.0-or-later](LICENSE), like Nuzky, with no warranty. You may use, share and change it. Whoever passes the app on must also pass on its source and that of the GPL libraries inside it; [docs/third-party.md](docs/third-party.md#passing-the-app-on) says how.
