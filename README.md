# Kumori Studio Desktop / くもり

Aplikasi desktop minimalis bergaya Jepang untuk produksi konten musik **Kumori (`@KumoriMusicWork`)**, dibangun menggunakan **HTML5 Canvas + WebCodecs** dan dibungkus menjadi aplikasi native Windows dengan **Rust + Tauri v2**.

---

## Fitur Utama

### 1. Visualizer Studio
* **Direct Offline MP4 Render:** Merender langsung per frame ke `.mp4` (H.264 + AAC) lengkap dengan audio via WebCodecs & `mp4-muxer`—tanpa screen recording real-time.
* **Resolusi & Frame Rate:** Mendukung rasio **16:9 (YouTube)**, **9:16 (Shorts)**, dan **1:1 (Square)** hingga **4K UHD** dan **60 FPS**, lengkap dengan pengaturan bitrate video/audio dan rentang render (*Start / Finish*).
* **Kontrol Audio & Spektrum:** 3 gaya visualizer (*Garis Spektrum*, *Gelombang*, *Lingkaran*), filter rentang frekuensi (Hz), **5-Band Visual EQ**, smoothing, dan sensitivitas.
* **Intro & Outro Otomatis:** Efek blur dari video utama dengan logo & teks artis mengambang di awal dan akhir lagu.
* **Tata Letak Interaktif:** Klik, geser (*magnetic center snap*), *resize*, atur warna, font, gaya teks (*Bold, Italic, Stroke*), serta efek aset (*Glow, Shadow*) langsung di kanvas.
* **Template / Preset:** Simpan preset ke *localStorage*, plus **Export / Import JSON**.

### 2. Cover Art Studio
* **Multi-Format:** Preset **16:9 Thumbnail**, **1:1 Album (3000×3000)**, **9:16 Vertikal**, atau resolusi kustom.
* **Platform Preview:** Simulasi tampilan langsung di **YouTube Feed**, **YouTube Shorts**, dan **Spotify**.
* **Export Instan:** Simpan hasil akhir ke **PNG** atau **JPG** berkualitas tinggi.

### 3. Antarmuka Desktop
* **Dark / Light Menu** dengan sudut *rounded* native Windows 11 dan *custom titlebar*.
* **Collapsible Panels:** Semua panel kontrol dapat di-*expand* dan di-*collapse* sesuai kebutuhan.
* **Multi-Bahasa:** Mendukung **Indonesia (ID)**, **English (EN)**, dan **日本語 (JP)**.

---

## Struktur Proyek

```text
kumori-studio-desktop/
├── ui/
│   └── index.html              # Frontend (Visualizer Studio & Cover Art Studio)
├── src-tauri/
│   ├── capabilities/
│   │   └── default.json        # Permission Tauri v2
│   ├── icons/                  # Ikon aplikasi (.ico, .png, .icns)
│   ├── src/
│   │   ├── main.rs
│   │   └── lib.rs              # Window controls & native Save As MP4 dialog
│   ├── build.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── package.json
├── .gitattributes
├── .gitignore
└── README.md
```

---

## Prasyarat

* [Node.js](https://nodejs.org/) (LTS)
* [Rust & Cargo](https://www.rust-lang.org/tools/install)
* Microsoft Edge WebView2 (sudah terpasang bawaan di Windows 11)

---

## Menjalankan & Build

1. **Install dependensi:**
   ```bash
   npm install
   ```

2. **Mode development:**
   ```bash
   npm run dev
   ```

3. **Build executable (`.exe` / installer):**
   ```bash
   npm run build
   ```
   Hasil build tersedia di `src-tauri/target/release/`.