# Third-party software

What is inside Breezetake besides its own code, and what to hand over with the app. Much of this page comes from Nuzky's own building guide.

## Libraries in the Mac app

`Breezetake-<version>-build-info.txt`, made by every build, lists each bundled library with its exact version, licence, source address and checksum. The main ones:

| Library | Licence | For |
|---|---|---|
| [FFmpeg](https://ffmpeg.org) with x264 and x265 | GPL-3.0-or-later as built by Homebrew; x264 and x265 GPL-2.0-or-later | reading and writing video |
| [whisper.cpp and ggml](https://github.com/ggml-org/whisper.cpp) | MIT | speech recognition |
| [ONNX Runtime](https://github.com/microsoft/onnxruntime) | MIT, © Microsoft | finding faces |
| [Tauri](https://tauri.app) | MIT or Apache-2.0 | the window |
| Rust crates | see `Cargo.lock`; `cargo deny check licenses` allows only those in `deny.toml` | |

The licence texts are in the app, in `Contents/Resources/licenses`.

## Fonts, sounds, stickers and the sample video

These are Nuzky's and are built into the engine, also where Breezetake does not use them.

- **Fonts** (`assets/fonts/`): each under the SIL Open Font License 1.1, with its `OFL.txt` beside it. The app writes in TikTok Sans. `ui/fonts/` holds the same font for the window.
- **Sounds** (`assets/sounds/`): CC0 1.0. `manifest.json` names each author and source.
- **Emoji and stickers** (`assets/stickers/`): Noto Emoji under Apache-2.0, flags in the public domain, names from Unicode, Nuzky's own stickers under CC0. `catalog.json` names the sources.
- **Sample video** (`assets/sample/`): CC BY 3.0, by Dianne Glavaš. `ATTRIBUTION.txt` has the full line. The pictures in the README and the test clips come from it.
- The mountain, jar and circle pictures in `tests/mac/photos/` were drawn for this repository and are under its licence.

## Songs

The music on the app's list is not in the app or in this repository. It is downloaded from the release [`songs-1`](https://github.com/moizali-devs/breezetake/releases/tag/songs-1) when somebody picks a song, and used only when its size and SHA-256 match the list. `crates/pipeline/songs.json` names the title, artist, licence and source page of each. All are CC0 1.0 or in the public domain, so they need no credit. They were converted to AAC and set to one loudness.

## Downloaded models

Models are not bundled. At the first start the app downloads four files, about 1.3 GB, which `crates/pipeline/src/models.rs` names:

- [Whisper large-v3](https://github.com/openai/whisper) by OpenAI, MIT, in ggml's format at 5 bits, for the words;
- [wav2vec2-base-960h](https://huggingface.co/facebook/wav2vec2-base-960h) by Facebook, Apache-2.0, for the exact time of each word;
- [Silero VAD](https://github.com/snakers4/silero-vad), MIT, in ggml's format, for telling speech from quiet;
- YuNet from the table below, for faces.

The table lists all picture models the engine knows, also those Breezetake never asks for. The engine downloads them when it needs them from pinned commits or releases, and a file is used only when its size and SHA-256 match (`crates/vision/src/models.rs`). They can be redistributed under these licences:

| File | Model | Licence | Source |
|---|---|---|---|
| `yunet-2026may.onnx` | YuNet face detector, 2026may export | MIT, © Shiqi Yu | [opencv_zoo @ 26cc381](https://github.com/opencv/opencv_zoo/tree/26cc381e4d2594bb9f47a26eb8fd96c94a13660d/models/face_detection_yunet) |
| `face-landmarks-v2.onnx` | MediaPipe Face Mesh V2 | Apache-2.0, © Google | converted from `face_landmarker.task` float16/1 by `scripts/models/convert-mediapipe.py`, published with the licence and a NOTICE of the changes at [tomasmach/nuzky-models @ a4f7e3c](https://github.com/tomasmach/nuzky-models/tree/a4f7e3c99e0b1b971d69595a1c3efb64fbc18730) |
| `face-blendshapes-v2.onnx` | MediaPipe Blendshape V2 | Apache-2.0, © Google | as above |
| `selfie-segmenter.onnx` | MediaPipe Selfie Segmenter, 256×256 | Apache-2.0, © Google | as above, from `selfie_segmenter.tflite` float16/1 |
| `rvm-mobilenetv3.onnx` | Robust Video Matting, MobileNetV3, fp32; cuts the person out of every frame for clip backgrounds | GPL-3.0, Shanchuan Lin et al., ByteDance | the authors' own ONNX export, `rvm_mobilenetv3_fp32.onnx` of [PeterL1n/RobustVideoMatting release v1.0.0](https://github.com/PeterL1n/RobustVideoMatting/releases/tag/v1.0.0), source at [53d74c6](https://github.com/PeterL1n/RobustVideoMatting/tree/53d74c6826735f01f4406b5ca9075eee27bec094) |
| `birefnet-lite.onnx` | BiRefNet_lite with native `DeformConv` | MIT, © ZhengPeng | exported from [ZhengPeng7/BiRefNet_lite @ aa62cd8](https://huggingface.co/ZhengPeng7/BiRefNet_lite/tree/aa62cd87eafb9cc43056d08ef3615a14628b831d) by `scripts/models/convert-birefnet.py`, published with the licence and NOTICE as the release asset [nuzky-models `birefnet-lite-1`](https://github.com/tomasmach/nuzky-models/releases/tag/birefnet-lite-1) |
| `florence-2-base-ft-*-int8.onnx`, `florence-2-base-ft-tokenizer.json` | Florence-2 base, fine-tuned: picture encoder, token embeddings, text encoder and merged decoder quantised to 8 bits, and its tokenizer; describes a clip and finds what words name | MIT, © Microsoft | the ONNX export of [microsoft/Florence-2-base-ft](https://huggingface.co/microsoft/Florence-2-base-ft) at [onnx-community/Florence-2-base-ft @ e88a44e](https://huggingface.co/onnx-community/Florence-2-base-ft/tree/e88a44eaf3791a35eae0c5a47b3dbcd36e67eb6f) |

The model cards state the MediaPipe licences: [Face Mesh V2](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Face%20Mesh%20V2.pdf), [Blendshape V2](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20Blendshape%20V2.pdf), [Selfie Segmentation](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Selfie%20Segmentation.pdf). Models under non-commercial, research-only or AGPL terms are not used, among them RMBG-1.4 and RMBG-2.0, SCRFD and the other InsightFace models, dlib's 68-point predictor and the pyiqa quality models.

## Patched libraries

The root `Cargo.toml` takes two libraries from Nuzky's forks, pinned by commit.

**whisper-rs.** It takes whisper-rs and whisper-rs-sys from the branch `nuzky-0.15.0` of [nuzkyapp/whisper-rs](https://github.com/nuzkyapp/whisper-rs), pinned by commit, instead of crates.io. That branch is whisper-rs's commit `7558e1b`, from which whisper-rs 0.16.0 and whisper-rs-sys 0.15.0 with whisper.cpp 1.8.3 were published, plus the feature `dynamic-backends`. In whisper-rs-sys it builds whisper.cpp and ggml as shared libraries, every backend with `GGML_BACKEND_DL` and on x86 every CPU variant, installs them into one directory and names it as `DEP_WHISPER_LIB_DIR`; 0.15.0 builds ggml statically with `BUILD_SHARED_LIBS=OFF`, which `GGML_BACKEND_DL` does not allow. In whisper-rs it leaves out `SystemInfo` and the `vulkan` module, which call the CPU and Vulkan backends directly: MSVC refuses to link a program whose code names functions of a library it does not link, even when nothing calls them. Nuzky enables the feature on Linux and Windows (`crates/analysis/Cargo.toml`). When a whisper-rs release has it, move to that release and delete the patch.

**wgpu.** It takes wgpu and its crates from the branch `nuzky-30.0.1` of [nuzkyapp/wgpu](https://github.com/nuzkyapp/wgpu), pinned by commit, instead of crates.io. That branch is wgpu's tag `v30.0.1` plus one commit, wgpu's own fix [gfx-rs/wgpu#10124](https://github.com/gfx-rs/wgpu/pull/10124). Every crate from the wgpu repository is patched, because patching wgpu-hal alone brings in a second naga and wgpu-types.

wgpu-core creates an empty bind group layout for every device, and wgpu-hal 30.0.1 gives it a Vulkan descriptor pool with no pool sizes, which Vulkan allows only since 1.3.215. Intel's older Vulkan driver for Core graphics crashes on it: in a user's crash dumps, `igvk64.dll` 31.0.101.2112 with a Pentium G4560 (HD Graphics 610) closed Nuzky a few seconds after every start, before the preview showed anything ([gfx-rs/wgpu#9845](https://github.com/gfx-rs/wgpu/issues/9845)). [gfx-rs/wgpu#10985](https://github.com/gfx-rs/wgpu/pull/10985) asks for the fix in wgpu 30. When a wgpu release has it, move to that release and delete the naga and wgpu entries from `[patch.crates-io]`, keeping whisper-rs's.

## Passing the app on

The app contains GPL software, so whoever gives somebody the app must also give them:

1. **Breezetake's complete source**, changes included: `Breezetake-<version>-source.tar.gz` from the same build, or the tag's source archive.
2. **The source of the libraries inside it**, in exactly the versions the build info lists, with patches and build recipes. A list or a link to the latest version is not enough. The build keeps Homebrew's recipes in `homebrew-recipes`, and `brew fetch --build-from-source <formula>` downloads the archives while Homebrew still offers that version. ONNX Runtime's source is at the commit the build info names.

Keep the licence texts in the app. Patent permissions, for example for H.264, are a separate matter from copyright licences.
