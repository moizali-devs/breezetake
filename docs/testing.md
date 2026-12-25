# What was tested

What was measured for version 0.5.0, on real phone clips and on made-up ones. Rows that name an older version were measured then and not again:

| | |
|---|---|
| **Length** | Three talking clips of 48, 70 and 82 seconds became 40, 52 and 66 seconds, with no words lost (0.3.1) |
| **Size and rate** | 1080 × 1920 at 30 fps and 2160 × 3840 at 60 fps came out exactly as they went in (0.3.1) |
| **Sound and picture** | Sound offset 0 ms, picture within one frame, checked at 21 cuts (0.1.0) |
| **Speed** | The three clips, 200 seconds of video, took 141 seconds on a Windows PC with a graphics card (0.2.0) |
| **Same as before** | (0.4.0; the engine and the layout did not change since) Two exports with five photos that nobody dragged match 0.3.1 byte for byte. Five without photos, with all three looks and both cut styles, matched 0.2.0 and 0.3.0 (0.3.1) |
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
