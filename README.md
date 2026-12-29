<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="Kumori Studio Desktop" width="160" />

  <h1>Kumori Studio Desktop</h1>

  <p><strong>Audio visualizer and cover art studio</strong></p>
  <p>Direct offline MP4 rendering and cover art editor built with HTML5 Canvas, WebCodecs, and Tauri</p>
</div>

---

## What it is

Kumori Studio Desktop is a minimalist desktop application for creating music visualizers and cover art. It renders audio-reactive visuals frame-by-frame offline directly to `.mp4` with audio, and includes a built-in cover art editor with platform previews.

---

## Features

### Visualizer Studio
* **Offline MP4 Rendering:** Frame-by-frame H.264 + AAC export via WebCodecs up to 4K UHD and 60 FPS, with configurable bitrates and custom start/end render ranges.
* **Audio & Spectrum Controls:** Spectrum Bars, Waveform, and Circular styles, adjustable frequency range (Hz), 5-band visual EQ, smoothing, and gain sensitivity.
* **Intro & Outro:** Blurred video backdrop with floating logo and artist text transitions.
* **Interactive Canvas:** Drag, snap, resize, hide/show elements, customize fonts, text styles (Bold, Italic, Stroke), and asset effects (Glow, Shadow).
* **Presets:** Save and load templates locally, or export and import as `.json`.

### Cover Art Studio
* **Multi-Format:** 16:9 Thumbnail, 1:1 Album (3000×3000), 9:16 Vertical, or custom resolution.
* **Platform Preview:** Live mockup preview for YouTube Feed, YouTube Shorts, and Spotify.
* **Export:** High-resolution PNG and JPG output.

### Interface
* Dark and Light UI themes with collapsible control panels.
* Multi-language support: Indonesian (ID), English (EN), and Japanese (JP).

---

## Prerequisites

Before running or building from source, make sure you have the following installed:

* **Node.js** (v18+ / LTS) — [nodejs.org](https://nodejs.org/)
* **Rust & Cargo** (stable toolchain) — [rustup.rs](https://rustup.rs/)
* **System WebView & Build Tools:**
  * **Windows:** Microsoft C++ Build Tools (Desktop development with C++) & Edge WebView2 (pre-installed on Windows 11).
  * **macOS:** Xcode Command Line Tools (`xcode-select --install`).
  * **Linux:** `libwebkit2gtk-4.1-dev`, `build-essential`, `curl`, `wget`, `file`, `libxdo-dev`, `libssl-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`.

---

## Installation & Setup

1. **Clone the repository:**
   ```bash
   git clone https://github.com/itsmekiranawa/kumori-studio-visualizer.git
   cd kumori-studio-visualizer
   ```

2. **Install dependencies:**
   ```bash
   npm install
   ```

3. **Run in development mode:**
   ```bash
   npm run dev
   ```

---

## Building for Production

Compile the native executable and installer bundle:

```bash
npm run build
```

Build outputs will be generated in:
* **Executable:** `src-tauri/target/release/`
* **Installers / Bundles:** `src-tauri/target/release/bundle/`

---

## Quick Usage Guide

### Visualizer Studio
1. **Load Audio:** Drag and drop an audio file (`MP3`, `WAV`, `FLAC`, `OGG`, `M4A`) into the **Audio & Logo** panel.
2. **Customize Visuals:** Adjust background color/image, text, fonts, visualizer style, colors, and intro/outro settings.
3. **Edit Layout:** Click any element directly on the canvas to drag (with magnetic center snap) or pull the corner dot to resize.
4. **Tune Audio Response:** Use the frequency range sliders, 5-band EQ, smoothing, and gain controls while previewing playback.
5. **Render MP4:** Choose aspect ratio, resolution (up to 4K), FPS (up to 60), bitrates, and optional start/end range, then click **Render & Export MP4**.

### Cover Art Studio
1. Switch to the **Cover Art Studio** tab from the top bar.
2. Pick a format (`16:9`, `1:1`, `9:16`) or enter a custom width/height.
3. Customize background, logo, typography, effects, and element placement.
4. Check the **Platform Preview** (YouTube, Shorts, Spotify) and export as **PNG** or **JPG**.
