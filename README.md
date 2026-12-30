# Kumori Studio Desktop / くもり

A minimalist native desktop audio visualizer and album cover art studio built with pure Rust and [`gpui`](https://www.gpui.rs/) (`v0.2.0`). Originally built with Tauri, HTML, and JavaScript, Kumori Studio Desktop now runs as a unified native Rust application with an offscreen `tiny-skia` + `fontdue` renderer and direct FFmpeg MP4 piping.

> **Handle:** `@KumoriMusicWork` · **Repository:** [`itsmekiranawa/kumori-studio-desktop`](https://github.com/itsmekiranawa/kumori-studio-desktop)

---

## Features

### Visualizer Studio
- **3 Visualizer Styles** — Switch between `Bars` (`Spektrum`), `Wave` (`Gelombang`), and `Circle` (`Lingkaran`) with adjustable wave width (`25%–95%`), thickness (`0.4x–2.5x`), vertical position, and scale.
- **Interactive Canvas** — Drag to reposition the logo, title/artist block, handle/tag, visualizer, and progress bar directly on the preview. Includes a magnetic center snap guide, corner resize handle on selected elements, and viewport zoom (`1x`, `1.25x`, `1.5x`).
- **SoundCloud-Style Playback Bar** — Decodes `MP3`, `WAV`, `FLAC`, `OGG`, and `M4A` with a split waveform seek bar, `-5s` / `+5s` skip buttons, clip loop toggle, and `I` / `O` render range trimming.
- **Frequency Filter & 5-Band EQ** — Adjust min/max frequency (`20 Hz – 20 kHz`) with quick presets (`Full`, `Lo-Fi`, `Bass`, `Vokal`), a 5-band vertical graphic equalizer (`60Hz`, `250Hz`, `1kHz`, `4kHz`, `12kHz`) with curve preview and presets (`Flat`, `V-Shape`, `Bass+`, `Vokal`), plus smoothing and sensitivity sliders.
- **Intro & Outro Overlays** — Toggleable intro (`1.0–8.0s`) and outro (`1.0–10.0s`) fade overlays with floating logo and artist text, plus live preview modes (`Auto`, `Intro`, `Outro`).
- **Background, Motifs & Text Styling** — 6 canvas swatches (`Warm`, `Mist`, `Slate`, `Charcoal`, `Midnight`, `Plum`), custom background image with dim overlay, optional PNG logo (falls back to the built-in vector cloud-note emblem), editorial frame toggle, 4 bass-reactive Japanese *kasumi* cloud-line corner motifs, 7 wave/bar accent colors (`Auto`, `Mist`, `Sage`, `Sakura`, `Indigo`, `Gold`, `Cloud`), "Use Filename" title autofill, and text FX (`Bold`, `Italic` preview, `Stroke`, `Glow`, `Shadow`, letter spacing, FX intensity).
- **Direct MP4 Export via FFmpeg** — Platform presets (`YouTube`, `Shorts`, `Square`), aspect ratios (`16:9`, `9:16`, `1:1`), resolutions (`720p HD`, `1080p FHD`, `4K UHD`), FPS (`24`, `30`, `60`), video bitrate (`8`, `16`, `25 Mbps`), and audio bitrate (`192k`, `256k`, `320k AAC`). Encodes H.264 (`yuv420p`) + AAC with `+faststart`, shows a cancelable render progress overlay, and suppresses console popups on Windows (`CREATE_NO_WINDOW`).

### Cover Art Studio
- **Dedicated Layout** — Clean preview without visualizer or progress bar overlays.
- **Live Platform Mockups** — Preview artwork inside `YouTube` (16:9 feed), `Shorts` (9:16), and `Spotify` (1:1 card) contexts.
- **Custom Resolution (`W × H`)** — Set dimensions between `500` and `4096 px` (even-aligned) with a one-click `3000×3000` preset.
- **Vignette & Release Badge** — Toggle a subtle radial vignette and drag/resize a rounded pill badge (default `SINGLE • 2026`).
- **Separate Image Export** — Export directly to `PNG` or `JPG` at the configured dimensions.

### Desktop UX & Shell
- **Custom Frameless Windows Titlebar** — Custom `─`, `□` / `❐`, and `×` window controls with native drag, double-click maximize/restore, Aero Snap, and native Windows 11 rounded corners.
- **Trilingual UI** — Instant switcher between Indonesian (`ID`), English (`EN`), and Japanese (`JP`).
- **UI Theme & Scaling** — Toggle `Dark Menu` / `Light Menu` independently from the canvas theme, and cycle UI scale (`75%`, `85%`, `90%`, `100%`, `110%`, `125%`).
- **Ergonomic Panel Layout** — Resizable right control panel (`300–560 px`; right-click the divider to reset to `376 px`), smooth scroll inertia, bouncy spring transitions, and always-open static control cards.
- **Preset Manager** — 3 built-in templates (`Kumori Classic (Warm)`, `Midnight Rain (Lo-Fi)`, `Kyoto Sakura`), direct save/load/delete for custom presets, JSON import/export, and automatic last-session persistence.

---

## Keyboard Shortcuts

Press these keys when no text input is focused:

| Key | Action |
| :--- | :--- |
| `Space` | Play / Pause audio |
| `←` / `→` | Seek backward / forward 5 seconds |
| `I` | Set clip trim start point |
| `O` | Set clip trim end point |
| `L` | Toggle clip loop |

---

## Fonts

Available font presets in **3. Text & Colors**:

- `Default` (`Segoe UI`)
- `Monograph`
- `JetBrains Mono`
- `Iosevka`
- `Shippori Mincho`
- `Zen Maru Gothic`

For MP4 and cover exports, `render-engine` looks for matching font files in:
1. `./assets/fonts/`
2. `<executable_dir>/fonts/`
3. `%LOCALAPPDATA%\Microsoft\Windows\Fonts\`
4. `C:\Windows\Fonts\`

CJK characters fall back automatically to system CJK fonts (`Yu Gothic`, `Meiryo`, `MS Gothic`, `Hiragino Sans GB`, or `Noto Sans CJK`). If a custom font is not installed locally, the app automatically falls back to visually distinct system fonts (`Cascadia Mono` / `Consolas`, `Courier New`, `Georgia`, or `Trebuchet MS`).

---

## Workspace Structure

```text
kumori-studio-rust/
├── crates/
│   ├── gpui-app/        # Native GPUI UI, titlebar, canvas interactions, preset manager (bin: KumoriStudio)
│   ├── render-engine/   # Offscreen tiny-skia + fontdue renderer, PNG/JPG export, FFmpeg MP4 pipe
│   ├── audio-engine/    # Audio decoding, playback, waveform peaks, FFT spectrum analysis
│   └── core-state/      # Preset schema, JSON serialization, native file dialogs
└── package-release.ps1  # Windows release build script -> dist/KumoriStudio.exe
```

---

## Requirements & Build

### Prerequisites
- **OS:** Windows 11 (primary target; uses Win32 APIs for custom titlebar drag/snap sync and app icon)
- **Rust:** Stable toolchain supporting Rust 2024 edition
- **FFmpeg:** Required for MP4 video export — install via WinGet/PATH or place `ffmpeg.exe` inside `dist/`

```powershell
winget install Gyan.FFmpeg
```

### Clone & Build (Release)

```powershell
git clone https://github.com/itsmekiranawa/kumori-studio-desktop.git
cd kumori-studio-desktop

# Build release binary and copy to dist\KumoriStudio.exe
powershell -ExecutionPolicy Bypass -File .\package-release.ps1

# Run
.\dist\KumoriStudio.exe
```

### Development Run

```powershell
cargo run -p gpui-app --bin KumoriStudio
```

---

## Preset Storage

Presets are saved locally as JSON:
- **Last session:** `%APPDATA%\KumoriStudio\last-preset.json` (or `$HOME/KumoriStudio/last-preset.json`)
- **Saved custom presets:** `%APPDATA%\KumoriStudio\presets\<name>.json`

---

## Current Notes (`v0.2.0`)

- The playback bar volume slider/mute toggle UI is ready, while live `AudioPlayer::set_volume` hookup is still pending in `gpui-app`.
- `bg_blur`, `io_blur`, and `text_italic` currently have UI state/preview support only; offscreen export blur passes and faux-italic skew are not yet implemented in `render-engine`.

---

## License

Licensed under the **MIT License**.
