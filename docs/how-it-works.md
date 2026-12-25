# How it works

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

[CONTRIBUTING.md](../CONTRIBUTING.md) says how to work on the code, and [What was tested](testing.md) has the measurements.
