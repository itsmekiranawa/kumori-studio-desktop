use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElementPos {
    pub x: f32,
    pub y: f32,
    pub scale: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutState {
    pub logo: ElementPos,
    pub title: ElementPos,
    pub tag: ElementPos,
    pub visualizer: ElementPos,
    pub progress: ElementPos,
    pub motif1: ElementPos,
    pub motif2: ElementPos,
    pub motif3: ElementPos,
    pub motif4: ElementPos,
}

impl Default for LayoutState {
    fn default() -> Self {
        Self {
            logo: ElementPos { x: 0.5, y: 0.25, scale: 0.95 },
            title: ElementPos { x: 0.5, y: 0.43, scale: 1.0 },
            tag: ElementPos { x: 0.5, y: 0.90, scale: 1.0 },
            visualizer: ElementPos { x: 0.5, y: 0.64, scale: 1.0 },
            progress: ElementPos { x: 0.5, y: 0.81, scale: 1.0 },
            motif1: ElementPos { x: 0.11, y: 0.20, scale: 1.0 },
            motif2: ElementPos { x: 0.10, y: 0.78, scale: 1.0 },
            motif3: ElementPos { x: 0.89, y: 0.24, scale: 1.0 },
            motif4: ElementPos { x: 0.90, y: 0.80, scale: 1.0 },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisibleState {
    pub logo: bool,
    pub title: bool,
    pub tag: bool,
    pub visualizer: bool,
    pub progress: bool,
    pub motif1: bool,
    pub motif2: bool,
    pub motif3: bool,
    pub motif4: bool,
}

impl Default for VisibleState {
    fn default() -> Self {
        Self {
            logo: true,
            title: true,
            tag: true,
            visualizer: true,
            progress: true,
            motif1: true,
            motif2: true,
            motif3: true,
            motif4: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CustomColors {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub tag: Option<String>,
    pub visualizer: Option<String>,
    pub progress: Option<String>,
    pub logo: Option<String>,
    pub motif1: Option<String>,
    pub motif2: Option<String>,
    pub motif3: Option<String>,
    pub motif4: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Preset {
    pub version: u32,
    pub style: String,          // "bars" | "wave" | "circle"
    pub ratio: String,          // "16:9" | "9:16" | "1:1"
    pub resolution: u32,        // 720 | 1080 | 2160
    pub fps: u32,               // 24 | 30 | 60
    pub video_bitrate: u64,
    pub audio_bitrate: u64,
    pub dark_canvas: bool,
    pub show_frame: bool,
    pub bg_color: String,
    pub bg_blur: u32,
    pub bg_dim: u32,
    pub sensitivity: f32,
    pub smoothing: f32,
    pub min_freq: u32,
    pub max_freq: u32,
    pub eq_bands: [f32; 5],
    pub wave_width: u32,
    pub wave_thickness: f32,
    pub song_title: String,
    pub artist_name: String,
    pub handle: String,
    pub font_family: String,
    pub text_bold: bool,
    pub text_italic: bool,
    pub text_stroke: bool,
    pub text_stroke_color: String,
    pub text_spacing: f32,
    pub fx_glow: bool,
    pub fx_shadow: bool,
    pub fx_power: u32,
    pub fx_glow_color: String,
    pub custom_colors: CustomColors,
    pub layout: LayoutState,
    pub visible: VisibleState,
    pub intro_enabled: bool,
    pub intro_duration: f32,
    pub outro_enabled: bool,
    pub outro_duration: f32,
    pub intro_outro_blur: u32,
    pub intro_outro_artist_text: String,
}

impl Default for Preset {
    fn default() -> Self {
        Self {
            version: 1,
            style: "bars".into(),
            ratio: "16:9".into(),
            resolution: 1080,
            fps: 30,
            video_bitrate: 8_000_000,
            audio_bitrate: 192_000,
            dark_canvas: false,
            show_frame: true,
            bg_color: "#F7F6F2".into(),
            bg_blur: 0,
            bg_dim: 30,
            sensitivity: 1.0,
            smoothing: 0.80,
            min_freq: 40,
            max_freq: 8000,
            eq_bands: [1.0; 5],
            wave_width: 64,
            wave_thickness: 1.0,
            song_title: "Afternoon Clouds / 午後のくもり".into(),
            artist_name: "Kumori / くもり".into(),
            handle: "@KumoriMusicWork".into(),
            font_family: "default".into(),
            text_bold: false,
            text_italic: false,
            text_stroke: false,
            text_stroke_color: "#14171C".into(),
            text_spacing: 0.0,
            fx_glow: false,
            fx_shadow: false,
            fx_power: 18,
            fx_glow_color: "#8DA2B5".into(),
            custom_colors: CustomColors::default(),
            layout: LayoutState::default(),
            visible: VisibleState::default(),
            intro_enabled: true,
            intro_duration: 3.0,
            outro_enabled: true,
            outro_duration: 3.5,
            intro_outro_blur: 18,
            intro_outro_artist_text: String::new(),
        }
    }
}

pub fn load_preset_json(json_str: &str) -> Result<Preset, serde_json::Error> {
    serde_json::from_str(json_str)
}

pub fn save_preset_json(preset: &Preset) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(preset)
}

pub fn pick_audio_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Audio", &["mp3", "wav", "flac", "ogg", "m4a"])
        .pick_file()
}

pub fn pick_image_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Image", &["png", "jpg", "jpeg", "webp"])
        .pick_file()
}

pub fn save_mp4_dialog(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("MP4 Video", &["mp4"])
        .set_file_name(default_name)
        .save_file()
}

pub fn pick_preset_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Kumori Preset", &["json"])
        .pick_file()
}

pub fn save_preset_dialog(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Kumori Preset", &["json"])
        .set_file_name(default_name)
        .save_file()
}

pub fn save_cover_dialog(default_name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("PNG Image", &["png"])
        .add_filter("JPEG Image", &["jpg", "jpeg"])
        .set_file_name(default_name)
        .save_file()
}