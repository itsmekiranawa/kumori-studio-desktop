#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use audio_engine::{
    decode_audio_file, extract_waveform_peaks, AudioPlayer, DecodedAudio, SpectrumAnalyzer,
};
use core_state::{
    load_preset_json, pick_audio_file, pick_image_file, pick_preset_file, save_cover_dialog,
    save_mp4_dialog, save_preset_dialog, save_preset_json, Preset,
};
use gpui::{
    div, img, point, prelude::*, px, relative, rgb, size, App, Application, Bounds, Context,
    FocusHandle, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, Rgba, ScrollHandle, ScrollWheelEvent, TitlebarOptions, Window,
    WindowBounds, WindowOptions,
};
use render_engine::{
    compute_intro_outro_alpha, export_cover_image, export_mp4_ffmpeg, load_bg_pixmap,
    load_logo_pixmap, render_frame_rgba, resolve_dimensions, RenderExtras, VisualizerStyle,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn fmt_time(sec: f32) -> String {
    let total = sec.max(0.0) as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn sanitize_filename(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else if c.is_whitespace() {
                '_'
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join("_");
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(48).collect()
    }
}

fn parse_rgb_hex(hex: &str, fallback: Rgba) -> Rgba {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return fallback;
    }
    u32::from_str_radix(h, 16).map(rgb).unwrap_or(fallback)
}

fn reveal_in_explorer(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open")
            .args(["-R", &path.to_string_lossy()])
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(parent) = path.parent() {
            let _ = std::process::Command::new("xdg-open").arg(parent).spawn();
        }
    }
}

fn last_preset_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)?;
    let dir = base.join("KumoriStudio");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join("last-preset.json"))
}

fn user_presets_dir() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)?;
    let dir = base.join("KumoriStudio").join("presets");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

fn list_user_presets() -> Vec<String> {
    let Some(dir) = user_presets_dir() else {
        return Vec::new();
    };
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("json") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    names.push(stem.to_string());
                }
            }
        }
    }
    names.sort();
    names
}

fn load_last_preset() -> Preset {
    last_preset_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| load_preset_json(&s).ok())
        .unwrap_or_default()
}

fn save_last_preset(preset: &Preset) {
    if let (Some(path), Ok(json)) = (last_preset_path(), save_preset_json(preset)) {
        let _ = std::fs::write(path, json);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveInput {
    None,
    Title,
    Artist,
    Handle,
    PresetName,
    CoverBadge,
    CoverWidth,
    CoverHeight,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CoverMockPlatform {
    YouTube,
    Shorts,
    Spotify,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AppTab {
    Visualizer,
    Cover,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum IoPreviewMode {
    Auto,
    Intro,
    Outro,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    None,
    Logo,
    Title,
    Tag,
    Visualizer,
    Progress,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragMode {
    None,
    Move,
    Resize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SliderId {
    None,
    BgBlur,
    BgDim,
    TextSpacing,
    FxPower,
    WaveWidth,
    WaveThickness,
    VisY,
    VisScale,
    ProgY,
    ProgScale,
    IntroDur,
    OutroDur,
    IoBlur,
    MinFreq,
    MaxFreq,
    Smoothing,
    Sensitivity,
    EqBand(usize),
    Seek,
    Volume,
}

fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
}

fn spring_pop(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        return 0.0;
    }
    (-t * 4.5).exp() * (t * std::f32::consts::PI * 2.2).sin()
}

fn has_installed_font_prefix(prefixes: &[&str]) -> bool {
    use std::sync::OnceLock;
    static INSTALLED: OnceLock<Vec<String>> = OnceLock::new();
    let files = INSTALLED.get_or_init(|| {
        let mut out = Vec::new();
        let mut dirs = vec![PathBuf::from(r"C:\Windows\Fonts")];
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            dirs.push(
                PathBuf::from(local)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Fonts"),
            );
        }
        for d in dirs {
            if let Ok(entries) = std::fs::read_dir(d) {
                for entry in entries.flatten() {
                    if let Some(name) = entry.file_name().to_str() {
                        out.push(name.to_ascii_lowercase());
                    }
                }
            }
        }
        out
    });
    files.iter().any(|f| {
        prefixes
            .iter()
            .any(|p| f.starts_with(&p.to_ascii_lowercase()))
    })
}

fn gpui_font_name(key: &str) -> &'static str {
    match key {
        "monograph" => {
            if has_installed_font_prefix(&["monograph"]) {
                "Monograph"
            } else if has_installed_font_prefix(&["cascadiamono", "cascadiacode"]) {
                "Cascadia Mono"
            } else {
                "Consolas"
            }
        }
        "jetbrains" => {
            if has_installed_font_prefix(&["jetbrainsmono"]) {
                "JetBrains Mono"
            } else {
                "Consolas"
            }
        }
        "iosevka" => {
            if has_installed_font_prefix(&["iosevka"]) {
                "Iosevka"
            } else {
                "Courier New"
            }
        }
        "shippori" => {
            if has_installed_font_prefix(&["shipporimincho"]) {
                "Shippori Mincho"
            } else {
                "Georgia"
            }
        }
        "zenmaru" => {
            if has_installed_font_prefix(&["zenmarugothic"]) {
                "Zen Maru Gothic"
            } else {
                "Trebuchet MS"
            }
        }
        _ => "Segoe UI",
    }
}

fn next_ui_scale(cur: f32) -> f32 {
    const SCALES: [f32; 6] = [0.75, 0.85, 0.90, 1.0, 1.10, 1.25];
    for (i, &s) in SCALES.iter().enumerate() {
        if (cur - s).abs() < 0.02 {
            return SCALES[(i + 1) % SCALES.len()];
        }
    }
    1.0
}

fn eq_curve_gain(bands: &[f32], t: f32) -> f32 {
    if bands.is_empty() {
        return 1.0;
    }
    let last = bands.len() - 1;
    let pos = t.clamp(0.0, 1.0) * last as f32;
    let i0 = (pos.floor() as usize).min(last);
    let i1 = (i0 + 1).min(last);
    let frac = pos - i0 as f32;
    let mu = (1.0 - (frac * std::f32::consts::PI).cos()) * 0.5;
    bands[i0] * (1.0 - mu) + bands[i1] * mu
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UiLang {
    Id,
    En,
    Jp,
}

impl UiLang {
    fn code(self) -> &'static str {
        match self {
            UiLang::Id => "ID",
            UiLang::En => "EN",
            UiLang::Jp => "JP",
        }
    }

    fn next(self) -> Self {
        match self {
            UiLang::Id => UiLang::En,
            UiLang::En => UiLang::Jp,
            UiLang::Jp => UiLang::Id,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy)]
struct UiPalette {
    page_bg: Rgba,
    card_bg: Rgba,
    inset_bg: Rgba,
    border: Rgba,
    ink: Rgba,
    muted: Rgba,
    pill_active_bg: Rgba,
    pill_active_fg: Rgba,
    pill_idle_bg: Rgba,
    danger_bg: Rgba,
    danger_fg: Rgba,
}

impl UiPalette {
    fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                page_bg: rgb(0x12151A),
                card_bg: rgb(0x1A1E26),
                inset_bg: rgb(0x151820),
                border: rgb(0x2A303C),
                ink: rgb(0xE8ECF2),
                muted: rgb(0x93A5B8),
                pill_active_bg: rgb(0xE8ECF2),
                pill_active_fg: rgb(0x12151A),
                pill_idle_bg: rgb(0x222733),
                danger_bg: rgb(0x3A2429),
                danger_fg: rgb(0xF5B5B5),
            }
        } else {
            Self {
                page_bg: rgb(0xF7F6F2),
                card_bg: rgb(0xF7F6F2),
                inset_bg: rgb(0xEFECE5),
                border: rgb(0xE5E9EC),
                ink: rgb(0x2B303A),
                muted: rgb(0x8DA2B5),
                pill_active_bg: rgb(0x2B303A),
                pill_active_fg: rgb(0xF7F6F2),
                pill_idle_bg: rgb(0xEFECE5),
                danger_bg: rgb(0xF7E6E8),
                danger_fg: rgb(0xB83B4B),
            }
        }
    }
}

#[derive(Clone, Default)]
struct RenderStatus {
    active: bool,
    progress: f32,
    message: String,
    finished_path: Option<PathBuf>,
}

struct KumoriStudioApp {
    focus_handle: FocusHandle,
    right_scroll_handle: ScrollHandle,
    scroll_target_y: f32,
    scroll_current_y: f32,
    scroll_animating: bool,
    bounce_tab_t: f32,
    bounce_play_t: f32,
    bounce_stage_t: f32,
    bounce_animating: bool,
    last_vp_logical: (f32, f32),
    last_win_size: (i32, i32),
    win_is_maximized: bool,
    pending_resize_repaints: u8,
    resize_sync_cooldown: u8,
    resize_sync_retries: u8,
    titlebar_press_pos: Option<(f32, f32)>,
    titlebar_drag_triggered: bool,
    last_titlebar_up: Option<(Instant, (f32, f32))>,
    active_input: ActiveInput,
    active_tab: AppTab,
    ui_dark: bool,
    ui_scale: f32,
    sidebar_width: f32,
    resizing_sidebar: bool,
    resize_start_x: f32,
    resize_orig_w: f32,
    font_family: String,
    lang: UiLang,
    preview_zoom: f32,
    vis_style: VisualizerStyle,
    show_logo: bool,
    logo_x: f32,
    logo_y: f32,
    logo_scale: f32,
    title_x: f32,
    title_y: f32,
    title_scale: f32,
    show_tag: bool,
    handle: String,
    tag_x: f32,
    tag_y: f32,
    tag_scale: f32,
    tag_color: Option<String>,
    show_motifs: bool,
    motif_scale: f32,
    text_bold: bool,
    text_italic: bool,
    text_stroke: bool,
    text_glow: bool,
    text_shadow: bool,
    text_spacing: f32,
    fx_power: f32,
    bg_blur: f32,
    bg_dim: f32,
    io_blur: f32,
    active_slider: SliderId,
    slider_start_mouse: (f32, f32),
    slider_start_frac: f32,
    slider_track_span: f32,
    slider_vertical: bool,
    intro_enabled: bool,
    intro_duration: f32,
    outro_enabled: bool,
    outro_duration: f32,
    io_preview: IoPreviewMode,
    selected_el: DragTarget,
    drag_mode: DragMode,
    drag_target: DragTarget,
    drag_start_mouse: (f32, f32),
    drag_orig_pos: (f32, f32),
    drag_orig_scale: f32,
    drag_snapped_x: bool,
    last_preview_size: (f32, f32),
    preset: Preset,
    audio_path: Option<PathBuf>,
    bg_image_path: Option<PathBuf>,
    logo_image_path: Option<PathBuf>,
    last_export_path: Option<PathBuf>,
    decoded_audio: Option<Arc<DecodedAudio>>,
    player: Option<AudioPlayer>,
    analyzer: SpectrumAnalyzer,
    is_playing: bool,
    playback_loaded: bool,
    loop_clip: bool,
    volume: f32,
    muted: bool,
    preset_name_input: String,
    user_presets: Vec<String>,
    preview_bars: Vec<f32>,
    preview_progress: f32,
    waveform_peaks: Vec<f32>,
    current_time_sec: f32,
    clip_start_sec: f32,
    clip_end_sec: Option<f32>,
    cover_width: u32,
    cover_height: u32,
    cover_width_input: String,
    cover_height_input: String,
    cover_vignette: bool,
    cover_badge: String,
    cover_mock: CoverMockPlatform,
    status: String,
    render_state: Arc<Mutex<RenderStatus>>,
    cancel_flag: Arc<AtomicBool>,
}

#[allow(dead_code)]
impl KumoriStudioApp {
    fn new(cx: &mut Context<Self>) -> Self {
        let mut app = Self {
            focus_handle: cx.focus_handle(),
            right_scroll_handle: ScrollHandle::new(),
            scroll_target_y: 0.0,
            scroll_current_y: 0.0,
            scroll_animating: false,
            bounce_tab_t: 1.0,
            bounce_play_t: 1.0,
            bounce_stage_t: 1.0,
            bounce_animating: false,
            last_vp_logical: (1440.0, 880.0),
            last_win_size: (0, 0),
            win_is_maximized: false,
            pending_resize_repaints: 0,
            resize_sync_cooldown: 0,
            resize_sync_retries: 0,
            titlebar_press_pos: None,
            titlebar_drag_triggered: false,
            last_titlebar_up: None,
            active_input: ActiveInput::None,
            active_tab: AppTab::Visualizer,
            ui_dark: true,
            ui_scale: 1.0,
            sidebar_width: 376.0,
            resizing_sidebar: false,
            resize_start_x: 0.0,
            resize_orig_w: 376.0,
            font_family: "default".into(),
            lang: UiLang::Id,
            preview_zoom: 1.0,
            vis_style: VisualizerStyle::Bars,
            show_logo: true,
            logo_x: 0.5,
            logo_y: 0.20,
            logo_scale: 1.0,
            title_x: 0.5,
            title_y: 0.36,
            title_scale: 1.0,
            show_tag: true,
            handle: "@KumoriMusicWork".into(),
            tag_x: 0.5,
            tag_y: 0.91,
            tag_scale: 1.0,
            tag_color: None,
            show_motifs: true,
            motif_scale: 1.0,
            text_bold: false,
            text_italic: false,
            text_stroke: false,
            text_glow: false,
            text_shadow: false,
            text_spacing: 0.0,
            fx_power: 18.0,
            bg_blur: 0.0,
            bg_dim: 30.0,
            io_blur: 18.0,
            active_slider: SliderId::None,
            slider_start_mouse: (0.0, 0.0),
            slider_start_frac: 0.0,
            slider_track_span: 200.0,
            slider_vertical: false,
            intro_enabled: true,
            intro_duration: 3.0,
            outro_enabled: true,
            outro_duration: 3.5,
            io_preview: IoPreviewMode::Auto,
            selected_el: DragTarget::None,
            drag_mode: DragMode::None,
            drag_target: DragTarget::None,
            drag_start_mouse: (0.0, 0.0),
            drag_orig_pos: (0.5, 0.5),
            drag_orig_scale: 1.0,
            drag_snapped_x: false,
            last_preview_size: (640.0, 360.0),
            preset: load_last_preset(),
            audio_path: None,
            bg_image_path: None,
            logo_image_path: None,
            last_export_path: None,
            decoded_audio: None,
            player: AudioPlayer::new().ok(),
            analyzer: SpectrumAnalyzer::new(),
            is_playing: false,
            playback_loaded: false,
            loop_clip: false,
            volume: 0.85,
            muted: false,
            preset_name_input: String::new(),
            user_presets: list_user_presets(),
            preview_bars: Vec::new(),
            preview_progress: 0.25,
            waveform_peaks: vec![0.18; 96],
            current_time_sec: 0.0,
            clip_start_sec: 0.0,
            clip_end_sec: None,
            cover_width: 1920,
            cover_height: 1080,
            cover_width_input: "1920".into(),
            cover_height_input: "1080".into(),
            cover_vignette: false,
            cover_badge: "SINGLE • 2026".into(),
            cover_mock: CoverMockPlatform::YouTube,
            status: "Siap — unggah file audio".into(),
            render_state: Arc::new(Mutex::new(RenderStatus::default())),
            cancel_flag: Arc::new(AtomicBool::new(false)),
        };
        app.refresh_preview_at(0.0);
        app.start_window_sync_loop(cx);
        app
    }

    fn tr(&self, id: &'static str, en: &'static str, jp: &'static str) -> &'static str {
        match self.lang {
            UiLang::Id => id,
            UiLang::En => en,
            UiLang::Jp => jp,
        }
    }

    fn current_extras(&self, io_alpha: f32) -> RenderExtras {
        RenderExtras {
            style: self.vis_style,
            show_logo: self.show_logo,
            logo_x: self.logo_x,
            logo_y: self.logo_y,
            logo_scale: self.logo_scale,
            title_x: self.title_x,
            title_y: self.title_y,
            title_scale: self.title_scale,
            show_tag: self.show_tag,
            tag_pill: self.active_tab == AppTab::Cover,
            show_vignette: self.active_tab == AppTab::Cover && self.cover_vignette,
            handle: if self.active_tab == AppTab::Cover {
                self.cover_badge.clone()
            } else {
                self.handle.clone()
            },
            tag_x: self.tag_x,
            tag_y: self.tag_y,
            tag_scale: self.tag_scale,
            tag_color: self.tag_color.clone(),
            show_motifs: self.show_motifs,
            motif_scale: self.motif_scale,
            font_family: self.font_family.clone(),
            text_bold: self.text_bold,
            text_italic: self.text_italic,
            text_stroke: self.text_stroke,
            text_glow: self.text_glow,
            text_shadow: self.text_shadow,
            text_spacing: self.text_spacing,
            fx_power: self.fx_power,
            bg_blur: self.bg_blur,
            bg_dim: self.bg_dim,
            io_blur: self.io_blur,
            intro_enabled: self.intro_enabled,
            intro_duration: self.intro_duration,
            outro_enabled: self.outro_enabled,
            outro_duration: self.outro_duration,
            io_alpha,
            phase: self.current_time_sec,
        }
    }

    fn start_window_sync_loop(&self, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;

                let keep_going = this
                    .update(cx, |app, cx| {
                        let Some((cw, ch, zoomed, iconic, dpi_scale)) =
                            query_native_window_metrics()
                        else {
                            return true;
                        };
                        if iconic || cw < 120 || ch < 120 {
                            return true;
                        }

                        let mut should_notify = false;

                        if app.last_win_size != (cw, ch) || app.win_is_maximized != zoomed {
                            app.last_win_size = (cw, ch);
                            app.win_is_maximized = zoomed;
                            app.pending_resize_repaints = 3;
                            app.resize_sync_retries = 0;
                            app.resize_sync_cooldown = 0;
                            let max_y = f32::from(app.right_scroll_handle.max_offset().height).max(0.0);
                            if app.scroll_target_y < -max_y {
                                app.scroll_target_y = -max_y;
                                app.scroll_current_y = -max_y;
                                app.right_scroll_handle
                                    .set_offset(point(px(0.0), px(app.scroll_current_y)));
                            }
                            force_native_repaint();
                            should_notify = true;
                        } else if app.pending_resize_repaints > 0 {
                            app.pending_resize_repaints -= 1;
                            force_native_repaint();
                            should_notify = true;
                        }

                        if app.resize_sync_cooldown > 0 {
                            app.resize_sync_cooldown -= 1;
                        } else if !app.resizing_sidebar
                            && app.titlebar_press_pos.is_none()
                            && !is_left_mouse_down()
                            && app.resize_sync_retries < 4
                        {
                            let expected_w = (app.last_vp_logical.0 * dpi_scale).round() as i32;
                            let expected_h = (app.last_vp_logical.1 * dpi_scale).round() as i32;
                            if (cw - expected_w).abs() > 10 || (ch - expected_h).abs() > 10 {
                                app.resize_sync_retries += 1;
                                app.resize_sync_cooldown = 4;
                                let kick_frame = app.resize_sync_retries >= 2;
                                sync_native_window_size(cw, ch, zoomed, kick_frame);
                                app.pending_resize_repaints = 2;
                                should_notify = true;
                            } else {
                                app.resize_sync_retries = 0;
                            }
                        }

                        if should_notify {
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);

                if !keep_going {
                    break;
                }
            }
        })
        .detach();

        #[cfg(not(target_os = "windows"))]
        let _ = cx;
    }

    fn ensure_bounce_loop(&mut self, cx: &mut Context<Self>) {
        if self.bounce_animating {
            return;
        }
        self.bounce_animating = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(14))
                    .await;

                let keep_going = this
                    .update(cx, |app, cx| {
                        let mut active = false;
                        if app.bounce_tab_t < 1.0 {
                            app.bounce_tab_t = (app.bounce_tab_t + 0.065).min(1.0);
                            active = true;
                        }
                        if app.bounce_play_t < 1.0 {
                            app.bounce_play_t = (app.bounce_play_t + 0.075).min(1.0);
                            active = true;
                        }
                        if app.bounce_stage_t < 1.0 {
                            app.bounce_stage_t = (app.bounce_stage_t + 0.07).min(1.0);
                            active = true;
                        }
                        if !active {
                            app.bounce_animating = false;
                        }
                        cx.notify();
                        active
                    })
                    .unwrap_or(false);

                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn trigger_tab_bounce(&mut self, cx: &mut Context<Self>) {
        self.bounce_tab_t = 0.0;
        self.bounce_stage_t = 0.0;
        self.ensure_bounce_loop(cx);
    }

    fn trigger_play_bounce(&mut self, cx: &mut Context<Self>) {
        self.bounce_play_t = 0.0;
        self.ensure_bounce_loop(cx);
    }

    fn trigger_stage_bounce(&mut self, cx: &mut Context<Self>) {
        self.bounce_stage_t = 0.0;
        self.ensure_bounce_loop(cx);
    }

    fn on_right_pane_scroll_wheel(
        &mut self,
        event: &ScrollWheelEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let dy = f32::from(event.delta.pixel_delta(px(34.0)).y) * 1.25;
        let max_y = f32::from(self.right_scroll_handle.max_offset().height).max(0.0);
        if !self.scroll_animating {
            let cur = f32::from(self.right_scroll_handle.offset().y);
            self.scroll_current_y = cur;
            self.scroll_target_y = cur;
        }
        self.scroll_target_y = (self.scroll_target_y + dy).clamp(-max_y, 0.0);

        if self.scroll_animating {
            return;
        }
        self.scroll_animating = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;

                let keep_going = this
                    .update(cx, |app, cx| {
                        let diff = app.scroll_target_y - app.scroll_current_y;
                        if diff.abs() < 0.35 {
                            app.scroll_current_y = app.scroll_target_y;
                            app.right_scroll_handle
                                .set_offset(point(px(0.0), px(app.scroll_current_y)));
                            app.scroll_animating = false;
                            cx.notify();
                            return false;
                        }
                        app.scroll_current_y += diff * 0.22;
                        app.right_scroll_handle
                            .set_offset(point(px(0.0), px(app.scroll_current_y)));
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);

                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn set_vis_style(&mut self, style: VisualizerStyle, label: &str, cx: &mut Context<Self>) {
        self.vis_style = style;
        self.status = format!("Gaya Visualizer: {label}");
        self.trigger_stage_bounce(cx);
        cx.notify();
    }

    fn adjust_intro_dur(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.intro_duration = (self.intro_duration + delta).clamp(1.0, 8.0);
        cx.notify();
    }

    fn adjust_outro_dur(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.outro_duration = (self.outro_duration + delta).clamp(1.0, 10.0);
        cx.notify();
    }

    fn apply_slider_frac(&mut self, id: SliderId, frac: f32) {
        let f = frac.clamp(0.0, 1.0);
        let mut refresh_audio = false;
        match id {
            SliderId::BgBlur => self.bg_blur = (f * 24.0).clamp(0.0, 24.0),
            SliderId::BgDim => self.bg_dim = (f * 80.0).clamp(0.0, 80.0),
            SliderId::TextSpacing => self.text_spacing = (-2.0 + f * 16.0).clamp(-2.0, 14.0),
            SliderId::FxPower => self.fx_power = (4.0 + f * 44.0).clamp(4.0, 48.0),
            SliderId::WaveWidth => self.preset.wave_width = (25.0 + f * 70.0).round() as u32,
            SliderId::WaveThickness => self.preset.wave_thickness = (0.4 + f * 2.1).clamp(0.4, 2.5),
            SliderId::VisY => self.preset.layout.visualizer.y = 0.20 + f * 0.65,
            SliderId::VisScale => self.preset.layout.visualizer.scale = (0.5 + f * 1.3).clamp(0.5, 1.8),
            SliderId::ProgY => self.preset.layout.progress.y = 0.20 + f * 0.72,
            SliderId::ProgScale => self.preset.layout.progress.scale = (0.5 + f * 1.3).clamp(0.5, 1.8),
            SliderId::IntroDur => self.intro_duration = (1.0 + f * 7.0).clamp(1.0, 8.0),
            SliderId::OutroDur => self.outro_duration = (1.0 + f * 9.0).clamp(1.0, 10.0),
            SliderId::IoBlur => self.io_blur = (4.0 + f * 28.0).clamp(4.0, 32.0),
            SliderId::MinFreq => {
                let next = (20.0 + f * 3980.0).round() as u32;
                let clamped = next.min(self.preset.max_freq.saturating_sub(100)).max(20);
                if clamped != self.preset.min_freq {
                    self.preset.min_freq = clamped;
                    refresh_audio = true;
                }
            }
            SliderId::MaxFreq => {
                let next = (500.0 + f * 19500.0).round() as u32;
                let clamped = next.max(self.preset.min_freq + 100).min(20000);
                if clamped != self.preset.max_freq {
                    self.preset.max_freq = clamped;
                    refresh_audio = true;
                }
            }
            SliderId::Smoothing => {
                self.preset.smoothing = (f * 0.95).clamp(0.0, 0.95);
                refresh_audio = true;
            }
            SliderId::Sensitivity => {
                self.preset.sensitivity = (0.2 + f * 2.8).clamp(0.2, 3.0);
                refresh_audio = true;
            }
            SliderId::EqBand(idx) => {
                if let Some(band) = self.preset.eq_bands.get_mut(idx) {
                    *band = (f * 2.5).clamp(0.0, 2.5);
                    refresh_audio = true;
                }
            }
            SliderId::Seek => {
                if let Some(audio) = &self.decoded_audio {
                    let target_sec = (f * audio.duration_sec).clamp(0.0, audio.duration_sec);
                    self.current_time_sec = target_sec;
                    self.preview_progress = f;
                }
            }
            SliderId::Volume => {
                self.volume = f;
                self.muted = f <= 0.005;
                // Jika AudioPlayer di audio-engine sudah punya set_volume, aktifkan:
                // if let Some(player) = &self.player { player.set_volume(self.volume); }
            }
            SliderId::None => {}
        }
        if refresh_audio {
            self.refresh_preview_at(self.current_time_sec);
        }
    }

    fn start_slider(
        &mut self,
        id: SliderId,
        frac: f32,
        span_px: f32,
        vertical: bool,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        self.active_slider = id;
        self.slider_start_mouse = (f32::from(event.position.x), f32::from(event.position.y));
        self.slider_start_frac = frac.clamp(0.0, 1.0);
        self.slider_track_span = span_px.max(24.0);
        self.slider_vertical = vertical;
        self.apply_slider_frac(id, self.slider_start_frac);
        cx.notify();
    }

    fn render_h_slider(
        &self,
        id_prefix: &'static str,
        slider_id: SliderId,
        label: &'static str,
        value_text: String,
        frac: f32,
        track_w: f32,
        ui: UiPalette,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let f = frac.clamp(0.0, 1.0);
        let thumb_left = (f * (track_w - 12.0)).clamp(0.0, (track_w - 12.0).max(0.0));
        let steps = 32usize;
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(div().text_color(ui.muted).child(label))
                    .child(value_text),
            )
            .child(
                div()
                    .relative()
                    .w(px(track_w))
                    .h(px(16.0))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    // Track + filled progress
                    .child(
                        div()
                            .w_full()
                            .h(px(4.0))
                            .rounded(px(99.0))
                            .bg(ui.border)
                            .overflow_hidden()
                            .child(div().h_full().w(relative(f)).bg(ui.ink)),
                    )
                    // Circular thumb
                    .child(
                        div()
                            .absolute()
                            .left(px(thumb_left))
                            .top(px(2.0))
                            .w(px(12.0))
                            .h(px(12.0))
                            .rounded(px(999.0))
                            .bg(ui.ink)
                            .border_2()
                            .border_color(ui.card_bg),
                    )
                    // Click-to-jump + drag hit overlay
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .flex_row()
                            .children((0..steps).map(move |i| {
                                let seg_frac = i as f32 / (steps - 1) as f32;
                                div()
                                    .id((id_prefix, i))
                                    .flex_1()
                                    .h_full()
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, ev, _, cx| {
                                            cx.stop_propagation();
                                            this.start_slider(
                                                slider_id, seg_frac, track_w, false, ev, cx,
                                            );
                                        }),
                                    )
                            })),
                    ),
            )
    }

    fn on_reset_layout(&mut self, cx: &mut Context<Self>) {
        self.show_logo = true;
        self.logo_x = 0.5;
        self.logo_y = 0.20;
        self.logo_scale = 1.0;
        self.title_x = 0.5;
        self.title_y = 0.36;
        self.title_scale = 1.0;
        self.show_tag = true;
        self.tag_x = 0.5;
        self.tag_y = 0.91;
        self.tag_scale = 1.0;
        self.show_motifs = true;
        self.motif_scale = 1.0;
        self.preset.layout.visualizer.x = 0.5;
        self.preset.layout.visualizer.y = 0.62;
        self.preset.layout.visualizer.scale = 1.0;
        self.preset.layout.progress.x = 0.5;
        self.preset.layout.progress.y = 0.82;
        self.preset.layout.progress.scale = 1.0;
        self.preset.wave_width = 64;
        self.preset.wave_thickness = 1.0;
        self.selected_el = DragTarget::None;
        self.persist_preset();
        self.status = "Tata letak direset ke default".into();
        cx.notify();
    }

    fn start_drag(
        &mut self,
        target: DragTarget,
        mode: DragMode,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let (orig, scale) = match target {
            DragTarget::Logo => ((self.logo_x, self.logo_y), self.logo_scale),
            DragTarget::Title => ((self.title_x, self.title_y), self.title_scale),
            DragTarget::Tag => ((self.tag_x, self.tag_y), self.tag_scale),
            DragTarget::Visualizer => (
                (
                    self.preset.layout.visualizer.x,
                    self.preset.layout.visualizer.y,
                ),
                self.preset.layout.visualizer.scale,
            ),
            DragTarget::Progress => (
                (
                    self.preset.layout.progress.x,
                    self.preset.layout.progress.y,
                ),
                self.preset.layout.progress.scale,
            ),
            DragTarget::None => return,
        };
        self.selected_el = target;
        self.drag_target = target;
        self.drag_mode = mode;
        self.drag_start_mouse = (f32::from(event.position.x), f32::from(event.position.y));
        self.drag_orig_pos = orig;
        self.drag_orig_scale = scale;
        self.drag_snapped_x = false;
        cx.notify();
    }

    fn on_titlebar_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let pos = (f32::from(event.position.x), f32::from(event.position.y));
        self.titlebar_drag_triggered = false;

        // Only treat as double-click if a previous click actually finished mouse_up
        // within 420ms and 6px — avoids stale GPUI click_count firing maximize on 1 click.
        if let Some((prev_t, prev_pos)) = self.last_titlebar_up.take() {
            if prev_t.elapsed() <= Duration::from_millis(420)
                && (pos.0 - prev_pos.0).abs() <= 6.0
                && (pos.1 - prev_pos.1).abs() <= 6.0
            {
                self.titlebar_press_pos = None;
                #[cfg(target_os = "windows")]
                if !toggle_native_window_maximize() {
                    window.zoom_window();
                }
                #[cfg(not(target_os = "windows"))]
                window.zoom_window();
                return;
            }
        }

        // First click: store anchor only; drag starts once pointer moves >= 4px.
        self.titlebar_press_pos = Some(pos);
        let _ = cx;
    }

    fn on_canvas_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(start_pos) = self.titlebar_press_pos {
            if event.pressed_button != Some(MouseButton::Left) {
                self.titlebar_press_pos = None;
                self.titlebar_drag_triggered = false;
                return;
            }
            let dx = f32::from(event.position.x) - start_pos.0;
            let dy = f32::from(event.position.y) - start_pos.1;
            if dx * dx + dy * dy >= 16.0 {
                self.titlebar_press_pos = None;
                self.last_titlebar_up = None;
                self.titlebar_drag_triggered = true;
                #[cfg(target_os = "windows")]
                start_native_window_drag();
            }
            return;
        }
        if self.resizing_sidebar {
            if event.pressed_button != Some(MouseButton::Left) {
                self.resizing_sidebar = false;
                cx.notify();
                return;
            }
            let dx = self.resize_start_x - f32::from(event.position.x);
            self.sidebar_width = (self.resize_orig_w + dx).clamp(300.0, 560.0);
            cx.notify();
            return;
        }
        if self.active_slider != SliderId::None {
            if event.pressed_button != Some(MouseButton::Left) {
                let finished = self.active_slider;
                self.active_slider = SliderId::None;
                if finished == SliderId::Seek {
                    self.on_seek_fraction(self.preview_progress, cx);
                } else {
                    self.persist_preset();
                }
                cx.notify();
                return;
            }
            let delta = if self.slider_vertical {
                -(f32::from(event.position.y) - self.slider_start_mouse.1) / self.slider_track_span
            } else {
                (f32::from(event.position.x) - self.slider_start_mouse.0) / self.slider_track_span
            };
            let next_frac = (self.slider_start_frac + delta).clamp(0.0, 1.0);
            self.apply_slider_frac(self.active_slider, next_frac);
            cx.notify();
            return;
        }
        if self.drag_target == DragTarget::None || self.drag_mode == DragMode::None {
            return;
        }
        let (pw, ph) = self.last_preview_size;
        let raw_dx = f32::from(event.position.x) - self.drag_start_mouse.0;
        let raw_dy = f32::from(event.position.y) - self.drag_start_mouse.1;

        if self.drag_mode == DragMode::Resize {
            let delta = (raw_dx + raw_dy) * 0.004;
            let next_scale = (self.drag_orig_scale + delta).clamp(0.4, 2.2);
            match self.drag_target {
                DragTarget::Logo => self.logo_scale = next_scale,
                DragTarget::Title => self.title_scale = next_scale,
                DragTarget::Tag => self.tag_scale = next_scale,
                DragTarget::Visualizer => self.preset.layout.visualizer.scale = next_scale,
                DragTarget::Progress => self.preset.layout.progress.scale = next_scale,
                DragTarget::None => {}
            }
            cx.notify();
            return;
        }

        let dx = raw_dx / pw.max(1.0);
        let dy = raw_dy / ph.max(1.0);

        let mut nx = (self.drag_orig_pos.0 + dx).clamp(0.08, 0.92);
        let ny = (self.drag_orig_pos.1 + dy).clamp(0.08, 0.92);

        if (nx - 0.5).abs() < 0.022 {
            nx = 0.5;
            self.drag_snapped_x = true;
        } else {
            self.drag_snapped_x = false;
        }

        match self.drag_target {
            DragTarget::Logo => {
                self.logo_x = nx;
                self.logo_y = ny;
            }
            DragTarget::Title => {
                self.title_x = nx;
                self.title_y = ny;
            }
            DragTarget::Tag => {
                self.tag_x = nx;
                self.tag_y = ny;
            }
            DragTarget::Visualizer => {
                self.preset.layout.visualizer.x = nx;
                self.preset.layout.visualizer.y = ny;
            }
            DragTarget::Progress => {
                self.preset.layout.progress.x = nx;
                self.preset.layout.progress.y = ny;
            }
            DragTarget::None => {}
        }
        cx.notify();
    }

    fn on_canvas_mouse_up(
        &mut self,
        _event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.titlebar_drag_triggered {
            self.titlebar_drag_triggered = false;
            self.titlebar_press_pos = None;
            self.last_titlebar_up = None;
        } else if let Some(start_pos) = self.titlebar_press_pos.take() {
            self.last_titlebar_up = Some((Instant::now(), start_pos));
        }
        if self.resizing_sidebar {
            self.resizing_sidebar = false;
            cx.notify();
        }
        if self.active_slider != SliderId::None {
            let finished = self.active_slider;
            self.active_slider = SliderId::None;
            if finished == SliderId::Seek {
                self.on_seek_fraction(self.preview_progress, cx);
            } else {
                self.persist_preset();
            }
            cx.notify();
        }
        if self.drag_target != DragTarget::None {
            self.drag_target = DragTarget::None;
            self.drag_mode = DragMode::None;
            self.drag_snapped_x = false;
            self.persist_preset();
            cx.notify();
        }
    }

    fn persist_preset(&self) {
        save_last_preset(&self.preset);
    }

    fn refresh_preview_at(&mut self, time_sec: f32) {
        if let Some(audio) = &self.decoded_audio {
            let t = time_sec.clamp(0.0, audio.duration_sec);
            self.current_time_sec = t;
            self.preview_bars = self.analyzer.analyze_bars(
                audio,
                t,
                34,
                self.preset.min_freq as f32,
                self.preset.max_freq as f32,
                self.preset.eq_bands,
                self.preset.smoothing,
                self.preset.sensitivity,
            );
            self.preview_progress = if audio.duration_sec > 0.0 {
                (t / audio.duration_sec).clamp(0.0, 1.0)
            } else {
                0.0
            };
        } else {
            self.current_time_sec = 0.0;
            self.preview_bars = (0..34)
                .map(|i| 0.15 + 0.35 * ((i as f32 * 0.35).sin().abs()))
                .collect();
            self.preview_progress = 0.25;
        }
    }

    fn on_upload_audio(&mut self, cx: &mut Context<Self>) {
        let slot: Arc<Mutex<Option<Option<(PathBuf, Result<(DecodedAudio, Vec<f32>), String>)>>>> =
            Arc::new(Mutex::new(None));
        let slot_bg = slot.clone();
        std::thread::spawn(move || {
            let res = pick_audio_file().map(|path| {
                let decoded = decode_audio_file(&path).map(|audio| {
                    let peaks = extract_waveform_peaks(&audio.mono, 96);
                    (audio, peaks)
                });
                (path, decoded)
            });
            if let Ok(mut guard) = slot_bg.lock() {
                *guard = Some(res);
            }
        });

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let done = slot.lock().ok().and_then(|mut g| g.take());
                if let Some(picked) = done {
                    if let Some((path, decoded)) = picked {
                        let _ = this.update(cx, |app, cx| {
                            if let Some(player) = &mut app.player {
                                player.stop();
                            }
                            app.is_playing = false;
                            app.playback_loaded = false;

                            match decoded {
                                Ok((audio, peaks)) => {
                                    let name = path
                                        .file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("audio")
                                        .to_string();
                                    let default_title = Preset::default().song_title;
                                    if app.preset.song_title.trim().is_empty()
                                        || app.preset.song_title == default_title
                                        || app.preset.song_title == "Afternoon Clouds / 午後のくもり"
                                    {
                                        if let Some(stem) =
                                            path.file_stem().and_then(|s| s.to_str())
                                        {
                                            app.preset.song_title = stem.to_string();
                                            app.persist_preset();
                                        }
                                    }
                                    app.status =
                                        format!("Dimuat: {} ({:.1}s)", name, audio.duration_sec);
                                    app.waveform_peaks = peaks;
                                    app.current_time_sec = 0.0;
                                    app.clip_start_sec = 0.0;
                                    app.clip_end_sec = None;
                                    app.audio_path = Some(path);
                                    app.decoded_audio = Some(Arc::new(audio));
                                    app.refresh_preview_at(0.0);
                                }
                                Err(e) => {
                                    app.status = format!("Error: {e}");
                                }
                            }
                            cx.notify();
                        });
                    }
                    break;
                }
            }
        })
        .detach();
    }

    fn on_use_filename_as_title(&mut self, cx: &mut Context<Self>) {
        let Some(path) = &self.audio_path else {
            self.status = "Unggah audio dulu".into();
            cx.notify();
            return;
        };
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            self.preset.song_title = stem.to_string();
            self.persist_preset();
            self.status = format!("Judul diisi: {stem}");
            cx.notify();
        }
    }

    fn on_pick_bg_image(&mut self, cx: &mut Context<Self>) {
        let slot: Arc<Mutex<Option<Option<PathBuf>>>> = Arc::new(Mutex::new(None));
        let slot_bg = slot.clone();
        std::thread::spawn(move || {
            let res = pick_image_file();
            if let Ok(mut guard) = slot_bg.lock() {
                *guard = Some(res);
            }
        });

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let done = slot.lock().ok().and_then(|mut g| g.take());
                if let Some(picked) = done {
                    if let Some(path) = picked {
                        let _ = this.update(cx, |app, cx| {
                            let name = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("background")
                                .to_string();
                            app.bg_image_path = Some(path);
                            app.status = format!("Background: {name}");
                            cx.notify();
                        });
                    }
                    break;
                }
            }
        })
        .detach();
    }

    fn on_clear_bg_image(&mut self, cx: &mut Context<Self>) {
        self.bg_image_path = None;
        self.status = "Background dihapus".into();
        cx.notify();
    }

    fn on_pick_logo_image(&mut self, cx: &mut Context<Self>) {
        let slot: Arc<Mutex<Option<Option<PathBuf>>>> = Arc::new(Mutex::new(None));
        let slot_bg = slot.clone();
        std::thread::spawn(move || {
            let res = pick_image_file();
            if let Ok(mut guard) = slot_bg.lock() {
                *guard = Some(res);
            }
        });

        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                let done = slot.lock().ok().and_then(|mut g| g.take());
                if let Some(picked) = done {
                    if let Some(path) = picked {
                        let _ = this.update(cx, |app, cx| {
                            let name = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("logo")
                                .to_string();
                            app.logo_image_path = Some(path);
                            app.status = format!("Logo: {name}");
                            cx.notify();
                        });
                    }
                    break;
                }
            }
        })
        .detach();
    }

    fn on_clear_logo_image(&mut self, cx: &mut Context<Self>) {
        self.logo_image_path = None;
        self.status = "Logo dihapus".into();
        cx.notify();
    }

    fn on_toggle_play(&mut self, cx: &mut Context<Self>) {
        let Some(audio_path) = self.audio_path.clone() else {
            self.status = "Unggah audio dulu".into();
            cx.notify();
            return;
        };
        let Some(player) = &mut self.player else {
            self.status = "Audio device tidak tersedia".into();
            cx.notify();
            return;
        };

        if !self.playback_loaded {
            match player.play_file(&audio_path) {
                Ok(()) => {
                    self.playback_loaded = true;
                    if self.loop_clip && self.clip_start_sec > 0.0 {
                        let _ = player.seek(self.clip_start_sec);
                    }
                    self.is_playing = true;
                    self.start_preview_loop(cx);
                }
                Err(e) => self.status = format!("Playback error: {e}"),
            }
        } else {
            self.is_playing = player.toggle_pause();
            if self.is_playing {
                self.start_preview_loop(cx);
            }
        }
        self.trigger_play_bounce(cx);
        cx.notify();
    }

    fn on_toggle_loop_clip(&mut self, cx: &mut Context<Self>) {
        self.loop_clip = !self.loop_clip;
        self.status = if self.loop_clip {
            "Loop: ON".into()
        } else {
            "Loop: OFF".into()
        };
        cx.notify();
    }

    fn on_seek_fraction(&mut self, frac: f32, cx: &mut Context<Self>) {
        let Some(audio) = &self.decoded_audio else {
            return;
        };
        let target_sec = (frac.clamp(0.0, 1.0) * audio.duration_sec).min(audio.duration_sec);

        if let Some(player) = &mut self.player {
            if !self.playback_loaded {
                if let Some(path) = &self.audio_path {
                    if player.play_file(path).is_ok() {
                        self.playback_loaded = true;
                        let _ = player.seek(target_sec);
                        let _ = player.toggle_pause();
                        self.is_playing = false;
                    }
                }
            } else {
                let _ = player.seek(target_sec);
            }
        }

        self.refresh_preview_at(target_sec);
        cx.notify();
    }

    fn on_seek_delta(&mut self, delta_sec: f32, cx: &mut Context<Self>) {
        let Some(audio) = &self.decoded_audio else {
            return;
        };
        if audio.duration_sec <= 0.0 {
            return;
        }
        let target = (self.current_time_sec + delta_sec).clamp(0.0, audio.duration_sec);
        self.on_seek_fraction(target / audio.duration_sec, cx);
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.active_input != ActiveInput::None {
            let is_numeric = matches!(
                self.active_input,
                ActiveInput::CoverWidth | ActiveInput::CoverHeight
            );
            let target = match self.active_input {
                ActiveInput::Title => &mut self.preset.song_title,
                ActiveInput::Artist => &mut self.preset.artist_name,
                ActiveInput::Handle => &mut self.handle,
                ActiveInput::PresetName => &mut self.preset_name_input,
                ActiveInput::CoverBadge => &mut self.cover_badge,
                ActiveInput::CoverWidth => &mut self.cover_width_input,
                ActiveInput::CoverHeight => &mut self.cover_height_input,
                ActiveInput::None => unreachable!(),
            };

            match event.keystroke.key.as_str() {
                "backspace" => {
                    target.pop();
                }
                "enter" | "escape" => {
                    if is_numeric {
                        let w = self.cover_width_input.parse::<u32>().unwrap_or(self.cover_width).clamp(500, 4096);
                        let h = self.cover_height_input.parse::<u32>().unwrap_or(self.cover_height).clamp(500, 4096);
                        self.cover_width = w & !1;
                        self.cover_height = h & !1;
                        self.cover_width_input = self.cover_width.to_string();
                        self.cover_height_input = self.cover_height.to_string();
                    }
                    self.active_input = ActiveInput::None;
                }
                "space" if !is_numeric => {
                    target.push(' ');
                }
                _ => {
                    if !event.keystroke.modifiers.control && !event.keystroke.modifiers.alt {
                        if let Some(ch) = &event.keystroke.key_char {
                            if is_numeric {
                                if ch.chars().all(|c| c.is_ascii_digit()) && target.len() < 4 {
                                    target.push_str(ch);
                                }
                            } else {
                                target.push_str(ch);
                            }
                        }
                    }
                }
            }
            if is_numeric {
                if let Ok(w) = self.cover_width_input.parse::<u32>() {
                    if (500..=4096).contains(&w) {
                        self.cover_width = w & !1;
                    }
                }
                if let Ok(h) = self.cover_height_input.parse::<u32>() {
                    if (500..=4096).contains(&h) {
                        self.cover_height = h & !1;
                    }
                }
            }
            self.persist_preset();
            cx.notify();
            return;
        }

        match event.keystroke.key.as_str() {
            "space" => self.on_toggle_play(cx),
            "left" => self.on_seek_delta(-5.0, cx),
            "right" => self.on_seek_delta(5.0, cx),
            "i" => self.on_set_clip_start(cx),
            "o" => self.on_set_clip_end(cx),
            "l" => self.on_toggle_loop_clip(cx),
            _ => {}
        }
    }

    fn on_toggle_frame(&mut self, cx: &mut Context<Self>) {
        self.preset.show_frame = !self.preset.show_frame;
        self.persist_preset();
        cx.notify();
    }

    fn on_toggle_visualizer(&mut self, cx: &mut Context<Self>) {
        self.preset.visible.visualizer = !self.preset.visible.visualizer;
        self.persist_preset();
        cx.notify();
    }

    fn on_toggle_progress(&mut self, cx: &mut Context<Self>) {
        self.preset.visible.progress = !self.preset.visible.progress;
        self.persist_preset();
        cx.notify();
    }

    fn set_canvas_bg_color(
        &mut self,
        hex: &str,
        dark: bool,
        label: &str,
        cx: &mut Context<Self>,
    ) {
        self.preset.bg_color = hex.into();
        self.preset.dark_canvas = dark;
        self.status = format!("Canvas: {label}");
        self.persist_preset();
        cx.notify();
    }

    fn apply_freq_preset(&mut self, min_f: u32, max_f: u32, label: &str, cx: &mut Context<Self>) {
        self.preset.min_freq = min_f;
        self.preset.max_freq = max_f;
        self.refresh_preview_at(self.current_time_sec);
        self.persist_preset();
        self.status = format!("Freq: {label}");
        cx.notify();
    }

    fn apply_eq_preset(&mut self, vals: [f32; 5], label: &str, cx: &mut Context<Self>) {
        for (i, band) in self.preset.eq_bands.iter_mut().enumerate() {
            if let Some(&v) = vals.get(i) {
                *band = v;
            }
        }
        self.refresh_preview_at(self.current_time_sec);
        self.persist_preset();
        self.status = format!("EQ: {label}");
        cx.notify();
    }

    fn apply_builtin_preset(&mut self, name: &str, cx: &mut Context<Self>) {
        match name {
            "classic" => {
                self.preset.dark_canvas = false;
                self.preset.bg_color = "#F7F6F2".into();
                self.preset.custom_colors.visualizer = None;
                self.preset.custom_colors.progress = None;
                self.preset.wave_width = 64;
                self.preset.wave_thickness = 1.0;
                self.preset.smoothing = 0.80;
                self.preset.sensitivity = 1.0;
                self.vis_style = VisualizerStyle::Bars;
                self.status = "Preset: Kumori Classic (Warm)".into();
            }
            "midnight" => {
                self.preset.dark_canvas = true;
                self.preset.bg_color = "#131722".into();
                self.preset.custom_colors.visualizer = Some("#7AA2F7".into());
                self.preset.custom_colors.progress = Some("#9ECE6A".into());
                self.preset.wave_width = 74;
                self.preset.wave_thickness = 1.2;
                self.preset.smoothing = 0.86;
                self.preset.sensitivity = 1.2;
                self.vis_style = VisualizerStyle::Wave;
                self.status = "Preset: Midnight Rain (Lo-Fi)".into();
            }
            "sakura" => {
                self.preset.dark_canvas = false;
                self.preset.bg_color = "#FAF0F2".into();
                self.preset.custom_colors.visualizer = Some("#D4768E".into());
                self.preset.custom_colors.progress = Some("#3A2630".into());
                self.preset.wave_width = 60;
                self.preset.wave_thickness = 1.0;
                self.preset.smoothing = 0.82;
                self.preset.sensitivity = 1.1;
                self.vis_style = VisualizerStyle::Circle;
                self.status = "Preset: Kyoto Sakura".into();
            }
            _ => {}
        }
        self.refresh_preview_at(self.current_time_sec);
        self.persist_preset();
        self.trigger_stage_bounce(cx);
        cx.notify();
    }

    fn adjust_eq_band(&mut self, idx: usize, delta: f32, cx: &mut Context<Self>) {
        if let Some(band) = self.preset.eq_bands.get_mut(idx) {
            *band = (*band + delta).clamp(0.2, 2.5);
            self.refresh_preview_at(self.current_time_sec);
            self.persist_preset();
            cx.notify();
        }
    }

    fn set_accent_color(&mut self, hex: Option<&str>, label: &str, cx: &mut Context<Self>) {
        self.preset.custom_colors.visualizer = hex.map(str::to_string);
        self.preset.custom_colors.progress = hex.map(str::to_string);
        self.status = format!("Warna Bar: {label}");
        self.persist_preset();
        cx.notify();
    }

    fn on_set_clip_start(&mut self, cx: &mut Context<Self>) {
        if self.decoded_audio.is_none() {
            return;
        }
        self.clip_start_sec = self.current_time_sec;
        if let Some(end) = self.clip_end_sec {
            if end <= self.clip_start_sec + 0.2 {
                self.clip_end_sec = None;
            }
        }
        self.status = format!("Clip Start: {}", fmt_time(self.clip_start_sec));
        cx.notify();
    }

    fn on_set_clip_end(&mut self, cx: &mut Context<Self>) {
        let Some(audio) = &self.decoded_audio else {
            return;
        };
        let end = self
            .current_time_sec
            .max(self.clip_start_sec + 0.5)
            .min(audio.duration_sec);
        self.clip_end_sec = Some(end);
        self.status = format!(
            "Clip: {} – {}",
            fmt_time(self.clip_start_sec),
            fmt_time(end)
        );
        cx.notify();
    }

    fn on_reset_clip(&mut self, cx: &mut Context<Self>) {
        self.clip_start_sec = 0.0;
        self.clip_end_sec = None;
        self.status = "Clip Trim direset (Full Audio)".into();
        cx.notify();
    }

    fn on_open_last_export(&self) {
        if let Some(path) = &self.last_export_path {
            reveal_in_explorer(path);
        }
    }

    fn start_preview_loop(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;

                let keep_going = this
                    .update(cx, |app, cx| {
                        let playing = app
                            .player
                            .as_ref()
                            .map(|p| p.is_playing())
                            .unwrap_or(false);
                        if !playing {
                            app.is_playing = false;
                            cx.notify();
                            return false;
                        }
                        let mut pos = app
                            .player
                            .as_ref()
                            .map(|p| p.position_sec())
                            .unwrap_or(0.0);

                        if app.loop_clip {
                            let clip_end = app.clip_end_sec.unwrap_or_else(|| {
                                app.decoded_audio
                                    .as_ref()
                                    .map(|a| a.duration_sec)
                                    .unwrap_or(0.0)
                            });
                            if clip_end > app.clip_start_sec + 0.2 && pos >= clip_end {
                                pos = app.clip_start_sec;
                                if let Some(player) = &mut app.player {
                                    let _ = player.seek(pos);
                                }
                            }
                        }

                        app.refresh_preview_at(pos);
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);

                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_toggle_dark_canvas(&mut self, cx: &mut Context<Self>) {
        self.preset.dark_canvas = !self.preset.dark_canvas;
        self.persist_preset();
        cx.notify();
    }

    fn set_cover_dimensions(&mut self, w: u32, h: u32, cx: &mut Context<Self>) {
        self.cover_width = w.clamp(500, 4096) & !1;
        self.cover_height = h.clamp(500, 4096) & !1;
        self.cover_width_input = self.cover_width.to_string();
        self.cover_height_input = self.cover_height.to_string();
        self.status = format!("Resolusi Cover: {} × {}", self.cover_width, self.cover_height);
        cx.notify();
    }

    fn on_export_cover(&mut self, cx: &mut Context<Self>) {
        self.on_export_cover_format("png", cx);
    }

    fn on_export_cover_format(&mut self, ext: &str, cx: &mut Context<Self>) {
        let base = sanitize_filename(&self.preset.song_title, "kumori-cover");
        let (w, h) = if self.active_tab == AppTab::Cover {
            (self.cover_width.clamp(500, 4096) & !1, self.cover_height.clamp(500, 4096) & !1)
        } else {
            resolve_dimensions(&self.preset.ratio, self.preset.resolution)
        };
        let default_name = format!("{base}_{w}x{h}_cover.{ext}");
        let Some(mut out_path) = save_cover_dialog(&default_name) else {
            return;
        };
        if out_path.extension().is_none() {
            out_path.set_extension(ext);
        }
        let bg_pixmap = match &self.bg_image_path {
            Some(p) => match load_bg_pixmap(p, w, h) {
                Ok(pm) => Some(pm),
                Err(e) => {
                    self.status = format!("Gagal muat background: {e}");
                    cx.notify();
                    return;
                }
            },
            None => None,
        };

        let logo_max = ((w.min(h) as f32) * 0.12).round() as u32;
        let logo_pixmap = match &self.logo_image_path {
            Some(p) => match load_logo_pixmap(p, logo_max) {
                Ok(pm) => Some(pm),
                Err(e) => {
                    self.status = format!("Gagal muat logo: {e}");
                    cx.notify();
                    return;
                }
            },
            None => None,
        };

        let mut cover_preset = self.preset.clone();
        if self.active_tab == AppTab::Cover {
            cover_preset.visible.visualizer = false;
            cover_preset.visible.progress = false;
        }

        let extras = self.current_extras(0.0);
        match render_frame_rgba(
            &cover_preset,
            &self.preview_bars,
            self.preview_progress,
            w,
            h,
            bg_pixmap.as_ref(),
            logo_pixmap.as_ref(),
            &extras,
        )
        .and_then(|rgba| export_cover_image(rgba, w, h, &out_path))
        {
            Ok(()) => {
                self.status = format!("Cover disimpan: {}", out_path.display());
                self.last_export_path = Some(out_path);
            }
            Err(e) => self.status = format!("Gagal export cover: {e}"),
        }
        cx.notify();
    }

    fn on_export_mp4(&mut self, cx: &mut Context<Self>) {
        let (Some(audio), Some(audio_path)) =
            (self.decoded_audio.clone(), self.audio_path.clone())
        else {
            self.status = "Unggah audio dulu sebelum export MP4".into();
            cx.notify();
            return;
        };

        let base = sanitize_filename(&self.preset.song_title, "kumori-visualizer");
        let ratio_tag = self.preset.ratio.replace(':', "x");
        let default_name = format!("{base}_{ratio_tag}_{}p.mp4", self.preset.resolution);
        let Some(out_path) = save_mp4_dialog(&default_name) else {
            return;
        };

        self.cancel_flag.store(false, Ordering::Relaxed);
        {
            let mut st = self.render_state.lock().unwrap();
            st.active = true;
            st.progress = 0.0;
            st.message = "Merender MP4...".into();
            st.finished_path = None;
        }
        self.status = "Merender MP4... 0%".into();
        cx.notify();

        let preset = self.preset.clone();
        let bg_path = self.bg_image_path.clone();
        let logo_path = self.logo_image_path.clone();
        let clip_start = self.clip_start_sec;
        let clip_end = self.clip_end_sec;
        let extras = self.current_extras(0.0);
        let cancel_flag = self.cancel_flag.clone();
        let render_state = self.render_state.clone();

        std::thread::spawn(move || {
            let state_cb = render_state.clone();
            let res = export_mp4_ffmpeg(
                &preset,
                &audio,
                &audio_path,
                bg_path.as_deref(),
                logo_path.as_deref(),
                &out_path,
                clip_start,
                clip_end,
                extras,
                &cancel_flag,
                move |progress, frame, total| {
                    if let Ok(mut st) = state_cb.lock() {
                        st.progress = progress;
                        st.message = format!(
                            "Frame {}/{} ({:.0}%)",
                            frame,
                            total,
                            progress * 100.0
                        );
                    }
                },
            );

            if let Ok(mut st) = render_state.lock() {
                st.active = false;
                match res {
                    Ok(()) => {
                        st.progress = 1.0;
                        st.message = format!("Selesai: {}", out_path.display());
                        st.finished_path = Some(out_path);
                    }
                    Err(e) => {
                        st.message = format!("Export gagal: {e}");
                    }
                }
            }
        });

        let poll_state = self.render_state.clone();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;

                let snapshot = poll_state.lock().unwrap().clone();
                let _ = this.update(cx, |app, cx| {
                    app.status = snapshot.message.clone();
                    if let Some(p) = &snapshot.finished_path {
                        app.last_export_path = Some(p.clone());
                    }
                    cx.notify();
                });

                if !snapshot.active {
                    break;
                }
            }
        })
        .detach();
    }

    fn on_cancel_export(&mut self, cx: &mut Context<Self>) {
        self.cancel_flag.store(true, Ordering::Relaxed);
        self.status = "Membatalkan render...".into();
        cx.notify();
    }

    fn set_ratio(&mut self, ratio: &str, cx: &mut Context<Self>) {
        self.preset.ratio = ratio.into();
        if self.active_tab == AppTab::Cover {
            let (w, h) = match ratio {
                "1:1" => (3000, 3000),
                "9:16" => (1080, 1920),
                _ => (1920, 1080),
            };
            self.cover_width = w;
            self.cover_height = h;
            self.cover_width_input = w.to_string();
            self.cover_height_input = h.to_string();
            self.status = format!("Cover: {ratio} ({w} × {h})");
        } else {
            self.status = format!(
                "Format: {} • {}p {} FPS",
                self.preset.ratio, self.preset.resolution, self.preset.fps
            );
        }
        self.persist_preset();
        cx.notify();
    }

    fn set_resolution(&mut self, res: u32, cx: &mut Context<Self>) {
        self.preset.resolution = res;
        self.status = format!(
            "Format: {} • {}p {} FPS",
            self.preset.ratio, self.preset.resolution, self.preset.fps
        );
        self.persist_preset();
        cx.notify();
    }

    fn set_fps(&mut self, fps: u32, cx: &mut Context<Self>) {
        self.preset.fps = fps;
        self.status = format!(
            "Format: {} • {}p {} FPS",
            self.preset.ratio, self.preset.resolution, self.preset.fps
        );
        self.persist_preset();
        cx.notify();
    }

    fn apply_platform_preset(
        &mut self,
        label: &str,
        ratio: &str,
        res: u32,
        fps: u32,
        vbr: u32,
        cx: &mut Context<Self>,
    ) {
        self.preset.ratio = ratio.into();
        self.preset.resolution = res;
        self.preset.fps = fps;
        self.preset.video_bitrate = vbr as _;
        self.status = format!("Platform: {label} ({ratio} • {res}p • {fps} FPS)");
        self.persist_preset();
        cx.notify();
    }

    fn set_video_bitrate(&mut self, bps: u32, cx: &mut Context<Self>) {
        self.preset.video_bitrate = bps as _;
        self.status = format!("Video Bitrate: {} Mbps", bps / 1_000_000);
        self.persist_preset();
        cx.notify();
    }

    fn set_audio_bitrate(&mut self, bps: u32, cx: &mut Context<Self>) {
        self.preset.audio_bitrate = bps as _;
        self.status = format!("Audio Bitrate: {} kbps", bps / 1_000);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_sensitivity(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.preset.sensitivity = (self.preset.sensitivity + delta).clamp(0.2, 3.0);
        self.refresh_preview_at(self.current_time_sec);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_smoothing(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.preset.smoothing = (self.preset.smoothing + delta).clamp(0.0, 0.95);
        self.refresh_preview_at(self.current_time_sec);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_min_freq(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = (self.preset.min_freq as i32 + delta)
            .clamp(20, (self.preset.max_freq as i32 - 100).max(20));
        self.preset.min_freq = next as u32;
        self.refresh_preview_at(self.current_time_sec);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_max_freq(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = (self.preset.max_freq as i32 + delta)
            .clamp(self.preset.min_freq as i32 + 100, 20000);
        self.preset.max_freq = next as u32;
        self.refresh_preview_at(self.current_time_sec);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_wave_width(&mut self, delta: i32, cx: &mut Context<Self>) {
        let next = (self.preset.wave_width as i32 + delta).clamp(25, 95);
        self.preset.wave_width = next as u32;
        self.persist_preset();
        cx.notify();
    }

    fn adjust_wave_thickness(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.preset.wave_thickness = (self.preset.wave_thickness + delta).clamp(0.4, 2.5);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_vis_y(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.preset.layout.visualizer.y = (self.preset.layout.visualizer.y + delta).clamp(0.20, 0.85);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_vis_scale(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.preset.layout.visualizer.scale =
            (self.preset.layout.visualizer.scale + delta).clamp(0.5, 1.8);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_prog_y(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.preset.layout.progress.y = (self.preset.layout.progress.y + delta).clamp(0.20, 0.92);
        self.persist_preset();
        cx.notify();
    }

    fn adjust_prog_scale(&mut self, delta: f32, cx: &mut Context<Self>) {
        self.preset.layout.progress.scale =
            (self.preset.layout.progress.scale + delta).clamp(0.5, 1.8);
        self.persist_preset();
        cx.notify();
    }

    fn on_toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.muted = !self.muted;
        // if let Some(player) = &self.player {
        //     player.set_volume(if self.muted { 0.0 } else { self.volume });
        // }
        cx.notify();
    }

    fn on_save_user_preset(&mut self, cx: &mut Context<Self>) {
        let raw_name = self.preset_name_input.trim();
        if raw_name.is_empty() {
            self.status = "Isi nama preset terlebih dahulu".into();
            self.active_input = ActiveInput::PresetName;
            cx.notify();
            return;
        }
        let safe = sanitize_filename(raw_name, "preset");
        if let Some(dir) = user_presets_dir() {
            let path = dir.join(format!("{safe}.json"));
            match save_preset_json(&self.preset)
                .map_err(|e| e.to_string())
                .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()))
            {
                Ok(()) => {
                    self.user_presets = list_user_presets();
                    self.preset_name_input.clear();
                    self.active_input = ActiveInput::None;
                    self.status = format!("Preset \"{safe}\" tersimpan");
                }
                Err(e) => self.status = format!("Gagal simpan preset: {e}"),
            }
        }
        cx.notify();
    }

    fn on_load_user_preset(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(dir) = user_presets_dir() {
            let path = dir.join(format!("{name}.json"));
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| load_preset_json(&s).map_err(|e| e.to_string()))
            {
                Ok(preset) => {
                    self.preset = preset;
                    self.persist_preset();
                    self.refresh_preview_at(self.current_time_sec);
                    self.status = format!("Preset diterapkan: {name}");
                }
                Err(e) => self.status = format!("Gagal muat preset: {e}"),
            }
        }
        cx.notify();
    }

    fn on_delete_user_preset(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(dir) = user_presets_dir() {
            let path = dir.join(format!("{name}.json"));
            let _ = std::fs::remove_file(path);
            self.user_presets = list_user_presets();
            self.status = format!("Preset \"{name}\" dihapus");
        }
        cx.notify();
    }

    fn on_save_preset(&mut self, cx: &mut Context<Self>) {
        let base = sanitize_filename(&self.preset.song_title, "kumori-preset");
        let default_name = format!("{base}_preset.json");
        if let Some(path) = save_preset_dialog(&default_name) {
            match save_preset_json(&self.preset)
                .map_err(|e| e.to_string())
                .and_then(|json| std::fs::write(&path, json).map_err(|e| e.to_string()))
            {
                Ok(()) => self.status = format!("Preset disimpan: {}", path.display()),
                Err(e) => self.status = format!("Gagal simpan preset: {e}"),
            }
            cx.notify();
        }
    }

    fn on_load_preset(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = pick_preset_file() {
            match std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| load_preset_json(&s).map_err(|e| e.to_string()))
            {
                Ok(preset) => {
                    self.preset = preset;
                    self.persist_preset();
                    self.refresh_preview_at(self.current_time_sec);
                    self.status = format!("Preset dimuat: {}", path.display());
                }
                Err(e) => self.status = format!("Gagal muat preset: {e}"),
            }
            cx.notify();
        }
    }

    fn on_reset_preset(&mut self, cx: &mut Context<Self>) {
        self.preset = Preset::default();
        self.persist_preset();
        self.refresh_preview_at(self.current_time_sec);
        self.status = "Preset direset ke default".into();
        cx.notify();
    }
}

impl Render for KumoriStudioApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = UiPalette::for_theme(self.ui_dark);
        let render_snap = self.render_state.lock().unwrap().clone();
        let is_cover_tab = self.active_tab == AppTab::Cover;

        let (default_bg, primary, accent, mist) = if self.preset.dark_canvas {
            (rgb(0x14171C), rgb(0xF7F6F2), rgb(0xB0C4D8), rgb(0x2D333E))
        } else {
            (rgb(0xF7F6F2), rgb(0x242933), rgb(0x7F95AA), rgb(0xDDE3E8))
        };
        let canvas_bg = parse_rgb_hex(&self.preset.bg_color, default_bg);

        let vis_primary = self
            .preset
            .custom_colors
            .visualizer
            .as_deref()
            .map(|c| parse_rgb_hex(c, primary))
            .unwrap_or(primary);
        let vis_accent = self
            .preset
            .custom_colors
            .visualizer
            .as_deref()
            .map(|c| parse_rgb_hex(c, accent))
            .unwrap_or(accent);
        let prog_color = self
            .preset
            .custom_colors
            .progress
            .as_deref()
            .map(|c| parse_rgb_hex(c, primary))
            .unwrap_or(primary);

        let duration = self
            .decoded_audio
            .as_ref()
            .map(|a| a.duration_sec)
            .unwrap_or(0.0);
        let has_trim = self.clip_start_sec > 0.0 || self.clip_end_sec.is_some();
        let trim_start_frac = if duration > 0.0 {
            (self.clip_start_sec / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let trim_end_frac = if duration > 0.0 {
            self.clip_end_sec
                .map(|e| (e / duration).clamp(0.0, 1.0))
                .unwrap_or(1.0)
        } else {
            1.0
        };

        // Susun bar simetris (kiri mirror + kanan)
        let mut sym_bars: Vec<(usize, f32)> = Vec::with_capacity(self.preview_bars.len() * 2);
        for (i, &v) in self.preview_bars.iter().enumerate().rev() {
            sym_bars.push((i, v));
        }
        for (i, &v) in self.preview_bars.iter().enumerate() {
            sym_bars.push((i, v));
        }

        // Hitung dimensi preview mengikuti Aspect Ratio & Zoom
        let vp = window.viewport_size();
        self.last_vp_logical = (f32::from(vp.width), f32::from(vp.height));
        let sidebar_w = self.sidebar_width;
        let bottom_reserve = if is_cover_tab { 268.0 } else { 235.0 };
        let avail_w = (f32::from(vp.width) - sidebar_w - 76.0).max(260.0);
        let avail_h = (f32::from(vp.height) - 48.0 - bottom_reserve).max(200.0);
        let target_aspect = if is_cover_tab {
            (self.cover_width as f32 / self.cover_height.max(1) as f32).clamp(0.4, 2.5)
        } else {
            match self.preset.ratio.as_str() {
                "9:16" => 9.0 / 16.0,
                "1:1" => 1.0,
                _ => 16.0 / 9.0,
            }
        };
        let (base_w, base_h) = if avail_w / avail_h > target_aspect {
            (avail_h * target_aspect, avail_h)
        } else {
            (avail_w, avail_w / target_aspect)
        };
        let stage_bounce = 1.0 + spring_pop(self.bounce_stage_t) * 0.032;
        let preview_w = base_w * self.preview_zoom * stage_bounce;
        let preview_h = base_h * self.preview_zoom * stage_bounce;
        let frame_pad = (preview_w.min(preview_h) * 0.04).max(12.0);
        let inner_w = (preview_w - frame_pad * 2.0).max(120.0);
        let inner_h = (preview_h - frame_pad * 2.0).max(100.0);
        self.last_preview_size = (inner_w, inner_h);

        let vis_layout = &self.preset.layout.visualizer;
        let prog_layout = &self.preset.layout.progress;

        let vis_w = preview_w * (self.preset.wave_width as f32 / 100.0) * vis_layout.scale;
        let step = vis_w / sym_bars.len().max(1) as f32;
        let bar_w = (step * 0.32 * self.preset.wave_thickness).clamp(1.5, (step - 0.5).max(1.5));
        let bar_gap = (step - bar_w).max(0.5);
        let max_bar_h = (preview_h * 0.22 * vis_layout.scale).max(32.0);
        let prog_w =
            preview_w * if self.preset.ratio == "9:16" { 0.66 } else { 0.48 } * prog_layout.scale;

        let mut frame_box = div().relative().size_full();
        if self.preset.show_frame {
            frame_box = frame_box.border_1().border_color(mist);
        }

        // Magnetic Center Snap Guide Line while dragging
        if self.drag_snapped_x {
            frame_box = frame_box.child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(inner_w * 0.5 - 0.5))
                    .w(px(1.5))
                    .bg(accent)
                    .opacity(0.75),
            );
        }

        // 4 Japanese Cloud-Line Motifs (merespons bass)
        if self.show_motifs {
            let bass = if !self.preview_bars.is_empty() {
                let n = self.preview_bars.len().min(4);
                self.preview_bars[..n].iter().sum::<f32>() / n as f32
            } else {
                0.0
            };
            let drift = (self.current_time_sec * 0.4).sin() * 6.0;
            let sway = bass * 6.0;
            let mw = (inner_w * 0.08 * self.motif_scale).clamp(28.0, 90.0);
            for (nx, ny, d_mul, s_mul, use_acc) in [
                (0.08_f32, 0.16_f32, 1.0_f32, -0.3_f32, true),
                (0.08, 0.78, -0.7, 0.3, false),
                (0.84, 0.20, -1.0, 0.3, false),
                (0.84, 0.80, 0.7, -0.3, true),
            ] {
                let col = if use_acc { accent } else { mist };
                let mx = (inner_w * nx + drift * d_mul).clamp(4.0, (inner_w - mw - 4.0).max(4.0));
                let my = (inner_h * ny + sway * s_mul).clamp(4.0, (inner_h - 18.0).max(4.0));
                frame_box = frame_box.child(
                    div()
                        .absolute()
                        .left(px(mx))
                        .top(px(my))
                        .w(px(mw))
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .opacity(0.65)
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(4.0))
                                .child(div().flex_1().h(px(1.5)).rounded(px(99.0)).bg(col))
                                .child(div().w(px(3.5)).h(px(3.5)).rounded(px(99.0)).bg(col)),
                        )
                        .child(
                            div()
                                .pl(px(mw * 0.22))
                                .child(div().w_full().h(px(1.5)).rounded(px(99.0)).bg(col).opacity(0.6)),
                        ),
                );
            }
        }

        // Central Logo (Custom PNG or Default Kumori Cloud-Note Emblem) — Draggable & Resizable
        if self.show_logo {
            let logo_size = (preview_w.min(preview_h)
                * if is_cover_tab { 0.19 } else { 0.13 }
                * self.logo_scale)
                .clamp(24.0, preview_w.min(preview_h) * 0.42);
            let logo_left =
                (inner_w * self.logo_x - logo_size * 0.5).clamp(0.0, (inner_w - logo_size).max(0.0));
            let logo_top =
                (inner_h * self.logo_y - logo_size * 0.5).clamp(0.0, (inner_h - logo_size).max(0.0));
            let logo_sel = self.selected_el == DragTarget::Logo;

            let logo_visual = if let Some(logo_p) = self.logo_image_path.clone() {
                div()
                    .size_full()
                    .child(img(logo_p).size_full().object_fit(ObjectFit::Contain))
            } else {
                // Default minimalist Kumori cloud-note emblem badge
                div()
                    .size_full()
                    .rounded(px(logo_size * 0.28))
                    .border_2()
                    .border_color(primary)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .text_color(primary)
                    .child("☁♪")
                    .child(div().w(px(logo_size * 0.38)).h(px(2.0)).rounded(px(99.0)).bg(accent))
            };

            frame_box = frame_box.child(
                div()
                    .id("drag-logo-el")
                    .absolute()
                    .left(px(logo_left))
                    .top(px(logo_top))
                    .w(px(logo_size))
                    .h(px(logo_size))
                    .rounded(px(8.0))
                    .when(logo_sel, |d| d.border_1().border_color(accent))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                        this.start_drag(DragTarget::Logo, DragMode::Move, ev, cx);
                    }))
                    .child(logo_visual)
                    .children(logo_sel.then(|| {
                        div()
                            .id("resize-logo-dot")
                            .absolute()
                            .right(px(-5.0))
                            .bottom(px(-5.0))
                            .w(px(10.0))
                            .h(px(10.0))
                            .rounded(px(999.0))
                            .bg(rgb(0xF7F6F2))
                            .border_2()
                            .border_color(rgb(0x2B303A))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                                cx.stop_propagation();
                                this.start_drag(DragTarget::Logo, DragMode::Resize, ev, cx);
                            }))
                    })),
            );
        }

        // Title + Minimalist Hairline Rule + Artist (Draggable & Resizable on Canvas)
        let title_box_w = (inner_w * 0.65 * self.title_scale).clamp(160.0, inner_w);
        let title_left = (inner_w * self.title_x - title_box_w * 0.5)
            .clamp(0.0, (inner_w - title_box_w).max(0.0));
        let title_top = if is_cover_tab {
            (inner_h * 0.56).max(24.0)
        } else {
            (inner_h * self.title_y - 24.0).clamp(0.0, (inner_h - 48.0).max(0.0))
        };
        let title_selected = self.selected_el == DragTarget::Title;
        let title_text_px = (17.0 * self.title_scale).clamp(11.0, 34.0);
        let artist_text_px = (13.0 * self.title_scale).clamp(9.0, 24.0);

        frame_box = frame_box.child(
            div()
                .id("drag-title-el")
                .absolute()
                .left(px(title_left))
                .top(px(title_top))
                .w(px(title_box_w))
                .py(px(6.0))
                .rounded(px(8.0))
                .when(title_selected, |d| d.border_1().border_color(accent))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                    this.start_drag(DragTarget::Title, DragMode::Move, ev, cx);
                }))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.0))
                .text_color(primary)
                .font_family(gpui_font_name(&self.font_family))
                .when(self.text_bold, |d| d.font_weight(FontWeight::BOLD))
                .when(self.text_italic, |d| d.italic())
                .child(
                    div()
                        .font_family(gpui_font_name(&self.font_family))
                        .text_size(px(title_text_px))
                        .child(self.preset.song_title.clone()),
                )
                .child(div().w(px(28.0 * self.title_scale)).h(px(1.5)).rounded(px(99.0)).bg(accent).opacity(0.55))
                .child(
                    div()
                        .font_family(gpui_font_name(&self.font_family))
                        .text_size(px(artist_text_px))
                        .text_color(accent)
                        .child(self.preset.artist_name.clone()),
                )
                .children(title_selected.then(|| {
                    div()
                        .id("resize-title-dot")
                        .absolute()
                        .right(px(-5.0))
                        .bottom(px(-5.0))
                        .w(px(10.0))
                        .h(px(10.0))
                        .rounded(px(999.0))
                        .bg(rgb(0xF7F6F2))
                        .border_2()
                        .border_color(rgb(0x2B303A))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                            cx.stop_propagation();
                            this.start_drag(DragTarget::Title, DragMode::Resize, ev, cx);
                        }))
                })),
        );

        // Tag / Handle (@KumoriMusicWork) or Cover Badge Pill (SINGLE • 2026) — Draggable & Resizable
        let active_tag_text = if is_cover_tab {
            &self.cover_badge
        } else {
            &self.handle
        };
        if self.show_tag && !active_tag_text.trim().is_empty() {
            let tag_w = (inner_w * 0.36 * self.tag_scale).clamp(116.0, inner_w * 0.8);
            let tag_left = (inner_w * self.tag_x - tag_w * 0.5).clamp(0.0, (inner_w - tag_w).max(0.0));
            let tag_y_norm = if is_cover_tab { self.tag_y.min(0.86) } else { self.tag_y };
            let tag_top = (inner_h * tag_y_norm - 12.0).clamp(0.0, (inner_h - 24.0).max(0.0));
            let tag_sel = self.selected_el == DragTarget::Tag;
            let tag_col = self
                .tag_color
                .as_deref()
                .map(|c| parse_rgb_hex(c, accent))
                .unwrap_or(accent);
            frame_box = frame_box.child(
                div()
                    .id("drag-tag-el")
                    .absolute()
                    .left(px(tag_left))
                    .top(px(tag_top))
                    .w(px(tag_w))
                    .py(px(if is_cover_tab { 4.0 } else { 3.0 }))
                    .rounded(px(if is_cover_tab { 999.0 } else { 6.0 }))
                    .when(is_cover_tab, |d| d.border_1().border_color(tag_col))
                    .when(!is_cover_tab && tag_sel, |d| d.border_1().border_color(accent))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                        this.start_drag(DragTarget::Tag, DragMode::Move, ev, cx);
                    }))
                    .flex()
                    .justify_center()
                    .text_size(px((12.0 * self.tag_scale).clamp(9.0, 22.0)))
                    .text_color(tag_col)
                    .font_family(gpui_font_name(&self.font_family))
                    .when(self.text_bold, |d| d.font_weight(FontWeight::BOLD))
                    .when(self.text_italic, |d| d.italic())
                    .child(active_tag_text.clone())
                    .children(tag_sel.then(|| {
                        div()
                            .id("resize-tag-dot")
                            .absolute()
                            .right(px(-5.0))
                            .bottom(px(-5.0))
                            .w(px(10.0))
                            .h(px(10.0))
                            .rounded(px(999.0))
                            .bg(rgb(0xF7F6F2))
                            .border_2()
                            .border_color(rgb(0x2B303A))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                                cx.stop_propagation();
                                this.start_drag(DragTarget::Tag, DragMode::Resize, ev, cx);
                            }))
                    })),
            );
        }

        // Visualizer Layer: Bars / Wave / Circle (Draggable on Canvas)
        if !is_cover_tab && self.preset.visible.visualizer {
            let vis_selected = self.selected_el == DragTarget::Visualizer;
            match self.vis_style {
                VisualizerStyle::Bars => {
                    let vis_box_h = max_bar_h + 18.0;
                    let vis_left = (inner_w * vis_layout.x - vis_w * 0.5).clamp(0.0, (inner_w - vis_w).max(0.0));
                    let vis_top = (inner_h * vis_layout.y - vis_box_h * 0.5).clamp(0.0, (inner_h - vis_box_h).max(0.0));
                    frame_box = frame_box.child(
                        div()
                            .id("drag-vis-bars")
                            .absolute()
                            .left(px(vis_left))
                            .top(px(vis_top))
                            .w(px(vis_w))
                            .h(px(vis_box_h))
                            .rounded(px(8.0))
                            .when(vis_selected, |d| d.border_1().border_color(accent))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                                this.start_drag(DragTarget::Visualizer, DragMode::Move, ev, cx);
                            }))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(px(bar_gap))
                            .children(sym_bars.into_iter().map(|(i, val)| {
                                let h = 6.0 + val.clamp(0.0, 1.5) * max_bar_h;
                                div()
                                    .w(px(bar_w))
                                    .h(px(h))
                                    .rounded(px(bar_w * 0.5))
                                    .bg(if i % 3 == 0 { vis_accent } else { vis_primary })
                            })),
                    );
                }
                VisualizerStyle::Wave => {
                    let wave_box_h = max_bar_h * 1.15 + 16.0;
                    let vis_left = (inner_w * vis_layout.x - vis_w * 0.5).clamp(0.0, (inner_w - vis_w).max(0.0));
                    let vis_top = (inner_h * vis_layout.y - wave_box_h * 0.5).clamp(0.0, (inner_h - wave_box_h).max(0.0));
                    let pts = 68usize;
                    let dot_w = (vis_w / pts as f32).max(2.0);
                    let thick = (3.0 * self.preset.wave_thickness).clamp(2.0, 9.0);
                    let phase = self.current_time_sec;
                    let bars_ref = &self.preview_bars;

                    let mut wave_box = div()
                        .id("drag-vis-wave")
                        .absolute()
                        .left(px(vis_left))
                        .top(px(vis_top))
                        .w(px(vis_w))
                        .h(px(wave_box_h))
                        .rounded(px(8.0))
                        .when(vis_selected, |d| d.border_1().border_color(accent))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                            this.start_drag(DragTarget::Visualizer, DragMode::Move, ev, cx);
                        }));

                    for i in 0..pts {
                        let t = i as f32 / (pts - 1) as f32;
                        let env = (t * std::f32::consts::PI).sin();
                        let sym = (t - 0.5).abs() * 2.0;
                        let b_idx = ((sym * bars_ref.len().saturating_sub(1) as f32).round() as usize)
                            .min(bars_ref.len().saturating_sub(1));
                        let energy = bars_ref.get(b_idx).copied().unwrap_or(0.2).clamp(0.0, 1.5);
                        let osc1 = (t * std::f32::consts::PI * 6.0 + phase * 3.0).sin();
                        let osc2 = (t * std::f32::consts::PI * 6.0 + phase * 3.0 + 1.35).sin();
                        let y1 = wave_box_h * 0.5 + osc1 * (4.0 + energy * max_bar_h * 0.48) * env;
                        let y2 = wave_box_h * 0.5 + osc2 * (3.0 + energy * max_bar_h * 0.34) * env;
                        let x = t * (vis_w - dot_w).max(1.0);

                        wave_box = wave_box
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px((y2 - thick * 0.4).clamp(0.0, wave_box_h - thick)))
                                    .w(px(dot_w + 1.5))
                                    .h(px((thick * 0.85).max(2.0)))
                                    .rounded(px(99.0))
                                    .bg(vis_accent)
                                    .opacity(0.75),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(x))
                                    .top(px((y1 - thick * 0.5).clamp(0.0, wave_box_h - thick)))
                                    .w(px(dot_w + 1.5))
                                    .h(px(thick))
                                    .rounded(px(99.0))
                                    .bg(vis_primary),
                            );
                    }
                    frame_box = frame_box.child(wave_box);
                }
                VisualizerStyle::Circle => {
                    let base_r = (preview_w.min(preview_h) * 0.16 * vis_layout.scale).max(34.0);
                    let max_spoke = (preview_w.min(preview_h) * 0.10 * vis_layout.scale).max(20.0);
                    let box_d = (base_r + max_spoke) * 2.0 + 12.0;
                    let c_left = (inner_w * vis_layout.x - box_d * 0.5).clamp(0.0, (inner_w - box_d).max(0.0));
                    let c_top = (inner_h * vis_layout.y - box_d * 0.5).clamp(0.0, (inner_h - box_d).max(0.0));
                    let center = box_d * 0.5;
                    let spokes = 48usize;
                    let dot_sz = (3.4 * self.preset.wave_thickness).clamp(2.2, 8.0);
                    let bars_ref = &self.preview_bars;

                    let mut circle_box = div()
                        .id("drag-vis-circle")
                        .absolute()
                        .left(px(c_left))
                        .top(px(c_top))
                        .w(px(box_d))
                        .h(px(box_d))
                        .rounded(px(999.0))
                        .when(vis_selected, |d| d.border_1().border_color(accent))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                            this.start_drag(DragTarget::Visualizer, DragMode::Move, ev, cx);
                        }))
                        // Inner mist ring
                        .child(
                            div()
                                .absolute()
                                .left(px(center - base_r))
                                .top(px(center - base_r))
                                .w(px(base_r * 2.0))
                                .h(px(base_r * 2.0))
                                .rounded(px(999.0))
                                .border_1()
                                .border_color(mist),
                        );

                    for i in 0..spokes {
                        let mirror_i = if i < spokes / 2 { i } else { spokes - 1 - i };
                        let b_idx = (mirror_i * bars_ref.len() / (spokes / 2)).min(bars_ref.len().saturating_sub(1));
                        let val = bars_ref.get(b_idx).copied().unwrap_or(0.2).clamp(0.0, 1.4);
                        let angle = (i as f32 / spokes as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                        let (sa, ca) = angle.sin_cos();
                        let r_tip = base_r + 5.0 + val * max_spoke;
                        let r_mid = base_r + (r_tip - base_r) * 0.5;
                        let col = if i % 2 == 0 { vis_primary } else { vis_accent };

                        circle_box = circle_box
                            .child(
                                div()
                                    .absolute()
                                    .left(px(center + ca * r_mid - dot_sz * 0.5))
                                    .top(px(center + sa * r_mid - dot_sz * 0.5))
                                    .w(px(dot_sz))
                                    .h(px(dot_sz))
                                    .rounded(px(99.0))
                                    .bg(col)
                                    .opacity(0.65),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px(center + ca * r_tip - dot_sz * 0.5))
                                    .top(px(center + sa * r_tip - dot_sz * 0.5))
                                    .w(px(dot_sz))
                                    .h(px(dot_sz))
                                    .rounded(px(99.0))
                                    .bg(col),
                            );
                    }
                    frame_box = frame_box.child(circle_box);
                }
            }
        }

        // Progress Bar (Draggable on Canvas)
        if !is_cover_tab && self.preset.visible.progress {
            let prog_selected = self.selected_el == DragTarget::Progress;
            let prog_left = (inner_w * prog_layout.x - prog_w * 0.5).clamp(0.0, (inner_w - prog_w).max(0.0));
            let prog_top = (inner_h * prog_layout.y - 10.0).clamp(0.0, (inner_h - 20.0).max(0.0));
            frame_box = frame_box.child(
                div()
                    .id("drag-prog-el")
                    .absolute()
                    .left(px(prog_left))
                    .top(px(prog_top))
                    .w(px(prog_w))
                    .h(px(20.0))
                    .rounded(px(6.0))
                    .when(prog_selected, |d| d.border_1().border_color(accent))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                        this.start_drag(DragTarget::Progress, DragMode::Move, ev, cx);
                    }))
                    .child(
                        div()
                            .w_full()
                            .h(px((3.0 * prog_layout.scale.min(1.8)).max(2.0)))
                            .rounded(px(99.0))
                            .bg(mist)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(self.preview_progress))
                                    .bg(prog_color),
                            ),
                    )
                    .children(prog_selected.then(|| {
                        div()
                            .id("resize-prog-dot")
                            .absolute()
                            .right(px(-5.0))
                            .bottom(px(-5.0))
                            .w(px(10.0))
                            .h(px(10.0))
                            .rounded(px(999.0))
                            .bg(rgb(0xF7F6F2))
                            .border_2()
                            .border_color(rgb(0x2B303A))
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev, _, cx| {
                                cx.stop_propagation();
                                this.start_drag(DragTarget::Progress, DragMode::Resize, ev, cx);
                            }))
                    })),
            );
        }

        // Intro & Outro Live Preview Overlay
        if !is_cover_tab {
            let io_alpha = match self.io_preview {
                IoPreviewMode::Intro | IoPreviewMode::Outro => 1.0,
                IoPreviewMode::Auto => {
                    if self.decoded_audio.is_some() {
                        compute_intro_outro_alpha(
                            self.current_time_sec,
                            duration,
                            self.intro_enabled,
                            self.intro_duration,
                            self.outro_enabled,
                            self.outro_duration,
                        )
                    } else {
                        0.0
                    }
                }
            };
            if io_alpha > 0.01 {
                let veil_bg = if self.preset.dark_canvas {
                    rgb(0x0C0F14)
                } else {
                    rgb(0xF7F6F2)
                };
                frame_box = frame_box.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(veil_bg)
                        .opacity(io_alpha * 0.82)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(10.0))
                        .children(self.logo_image_path.clone().map(|p| {
                            div()
                                .w(px((preview_w.min(preview_h) * 0.20).max(36.0)))
                                .h(px((preview_w.min(preview_h) * 0.20).max(36.0)))
                                .child(img(p).size_full().object_fit(ObjectFit::Contain))
                        }))
                        .child(div().w(px(36.0)).h(px(2.0)).rounded(px(99.0)).bg(accent))
                        .child(div().text_color(primary).child(self.preset.artist_name.clone())),
                );
            }
        }

        let audio_label = self
            .audio_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| self.tr("Belum ada file", "No file loaded", "ファイル未選択").into());

        let (dim_w, dim_h) = if is_cover_tab {
            (self.cover_width, self.cover_height)
        } else {
            resolve_dimensions(&self.preset.ratio, self.preset.resolution)
        };

        // Build Collapsible Right Studio Pane (Tauri Island Cards style)
        let mut right_pane = div()
            .id("right-studio-pane")
            .w(px(sidebar_w))
            .flex_shrink_0()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.right_scroll_handle)
            .on_scroll_wheel(cx.listener(Self::on_right_pane_scroll_wheel))
            .flex()
            .flex_col()
            .gap(px(12.0));

        // Card 1: 1. Audio & Logo
        let mut card1 = div()
            .rounded(px(16.0))
            .bg(ui.card_bg)
            .border_1()
            .border_color(ui.border)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .id("hdr-card-1")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div().text_color(ui.muted).child(self.tr("1. AUDIO & LOGO", "1. AUDIO & LOGO", "1. オーディオ & ロゴ")),
                    )
                    .child(div().text_color(ui.muted).child(audio_label)),
            );
        {
            if !is_cover_tab {
                card1 = card1.child(
                    div()
                        .id("dropzone-upload-audio")
                        .rounded(px(12.0))
                        .bg(ui.inset_bg)
                        .border_1()
                        .border_color(ui.muted)
                        .py(px(14.0))
                        .px(px(12.0))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.0))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| this.on_upload_audio(cx)))
                        .child(self.tr(
                            "Klik untuk unggah file audio",
                            "Click to upload an audio file",
                            "クリックして音声ファイルを選択",
                        ))
                        .child(div().text_color(ui.muted).child("MP3, WAV, FLAC, OGG, M4A")),
                );
            }
            card1 = card1.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("pick-logo-btn")
                            .flex_1()
                            .py(px(7.0))
                            .px(px(10.0))
                            .rounded(px(12.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .flex()
                            .justify_center()
                            .cursor_pointer()
                            .child(self.tr(
                                "Unggah Logo PNG (Opsional)",
                                "Upload PNG Logo (Optional)",
                                "PNGロゴをアップロード (任意)",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| this.on_pick_logo_image(cx))),
                    )
                    .children(self.logo_image_path.is_some().then(|| {
                        div()
                            .id("clear-logo-btn")
                            .px(px(12.0))
                            .py(px(7.0))
                            .rounded(px(12.0))
                            .bg(ui.danger_bg)
                            .text_color(ui.danger_fg)
                            .cursor_pointer()
                            .child("Reset")
                            .on_click(cx.listener(|this, _, _, cx| this.on_clear_logo_image(cx)))
                    })),
            );
        }
        right_pane = right_pane.child(card1);

        // Card 2: 2. Background & Tema
        let mut card2 = div()
            .rounded(px(16.0))
            .bg(ui.card_bg)
            .border_1()
            .border_color(ui.border)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .id("hdr-card-2")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div().text_color(ui.muted).child(self.tr("2. BACKGROUND & TEMA", "2. BACKGROUND & THEME", "2. 背景 & テーマ")),
                    ),
            );
        {
            card2 = card2
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("toggle-frame-btn")
                                .flex_1()
                                .py(px(6.0))
                                .rounded(px(10.0))
                                .border_1()
                                .border_color(if self.preset.show_frame {
                                    ui.pill_active_bg
                                } else {
                                    ui.border
                                })
                                .bg(if self.preset.show_frame {
                                    ui.pill_active_bg
                                } else {
                                    ui.inset_bg
                                })
                                .text_color(if self.preset.show_frame {
                                    ui.pill_active_fg
                                } else {
                                    ui.ink
                                })
                                .flex()
                                .justify_center()
                                .cursor_pointer()
                                .child(self.tr("Bingkai Editorial", "Editorial Frame", "エディトリアル枠"))
                                .on_click(cx.listener(|this, _, _, cx| this.on_toggle_frame(cx))),
                        )
                        .child(
                            div()
                                .id("toggle-ink-btn")
                                .flex_1()
                                .py(px(6.0))
                                .rounded(px(10.0))
                                .border_1()
                                .border_color(ui.border)
                                .bg(ui.inset_bg)
                                .flex()
                                .justify_center()
                                .cursor_pointer()
                                .child(if self.preset.dark_canvas {
                                    self.tr("Teks: Terang", "Ink: Light", "文字: ライト")
                                } else {
                                    self.tr("Teks: Gelap", "Ink: Dark", "文字: ダーク")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.on_toggle_dark_canvas(cx);
                                })),
                        ),
                )
                .children(is_cover_tab.then(|| {
                    div()
                        .id("toggle-cover-vignette")
                        .py(px(6.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if self.cover_vignette {
                            ui.pill_active_bg
                        } else {
                            ui.border
                        })
                        .bg(if self.cover_vignette {
                            ui.pill_active_bg
                        } else {
                            ui.inset_bg
                        })
                        .text_color(if self.cover_vignette {
                            ui.pill_active_fg
                        } else {
                            ui.ink
                        })
                        .flex()
                        .justify_center()
                        .cursor_pointer()
                        .child(self.tr("Vignette Halus", "Subtle Vignette", "ビネット効果"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cover_vignette = !this.cover_vignette;
                            cx.notify();
                        }))
                }))
                .child(
                    div()
                        .rounded(px(12.0))
                        .bg(ui.inset_bg)
                        .border_1()
                        .border_color(ui.border)
                        .p(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(self.tr("Background Kanvas", "Canvas Background", "キャンバス背景"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_row()
                                        .gap(px(6.0))
                                        .children(
                                            [
                                                ("#F7F6F2", false, "Warm", rgb(0xF7F6F2), "bg-warm"),
                                                ("#E5E9EC", false, "Mist", rgb(0xE5E9EC), "bg-mist"),
                                                ("#8DA2B5", true, "Slate", rgb(0x8DA2B5), "bg-slate"),
                                                ("#2B303A", true, "Charcoal", rgb(0x2B303A), "bg-charcoal"),
                                                ("#14171C", true, "Midnight", rgb(0x14171C), "bg-dark"),
                                                ("#1E1B24", true, "Plum", rgb(0x1E1B24), "bg-plum"),
                                            ]
                                            .into_iter()
                                            .map(|(hex, dark, label, swatch, id)| {
                                                let active =
                                                    self.preset.bg_color.eq_ignore_ascii_case(hex);
                                                div()
                                                    .id(id)
                                                    .w(px(20.0))
                                                    .h(px(20.0))
                                                    .rounded(px(999.0))
                                                    .bg(swatch)
                                                    .border_1()
                                                    .border_color(if active {
                                                        ui.ink
                                                    } else {
                                                        ui.muted
                                                    })
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.set_canvas_bg_color(hex, dark, label, cx);
                                                    }))
                                            }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id("pick-bg-btn")
                                        .flex_1()
                                        .py(px(6.0))
                                        .rounded(px(10.0))
                                        .bg(ui.card_bg)
                                        .border_1()
                                        .border_color(ui.border)
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child(self.tr(
                                            "Unggah Gambar Background",
                                            "Upload Background Image",
                                            "背景画像をアップロード",
                                        ))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.on_pick_bg_image(cx);
                                        })),
                                )
                                .children(self.bg_image_path.is_some().then(|| {
                                    div()
                                        .id("clear-bg-btn")
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(10.0))
                                        .bg(ui.danger_bg)
                                        .text_color(ui.danger_fg)
                                        .cursor_pointer()
                                        .child(self.tr("Hapus", "Clear", "削除"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.on_clear_bg_image(cx);
                                        }))
                                })),
                        )
                        .children(self.bg_image_path.is_some().then(|| {
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(12.0))
                                .pt(px(4.0))
                                .child(self.render_h_slider(
                                    "sl-bg-blur",
                                    SliderId::BgBlur,
                                    self.tr("Blur Gambar", "Image Blur", "背景ぼかし"),
                                    format!("{:.0} px", self.bg_blur),
                                    self.bg_blur / 24.0,
                                    154.0,
                                    ui,
                                    cx,
                                ))
                                .child(self.render_h_slider(
                                    "sl-bg-dim",
                                    SliderId::BgDim,
                                    self.tr("Redupkan", "Dim Overlay", "暗さ"),
                                    format!("{:.0}%", self.bg_dim),
                                    self.bg_dim / 80.0,
                                    154.0,
                                    ui,
                                    cx,
                                ))
                        })),
                );
        }
        right_pane = right_pane.child(card2);

        // Card 3: 3. Teks & Warna
        let mut card3 = div()
            .rounded(px(16.0))
            .bg(ui.card_bg)
            .border_1()
            .border_color(ui.border)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .id("hdr-card-3")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div().text_color(ui.muted).child(self.tr("3. TEKS & WARNA", "3. TEXT & COLORS", "3. テキスト & カラー")),
                    )
                    .children(self.audio_path.is_some().then(|| {
                        div()
                            .id("use-filename-btn")
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(8.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .text_color(ui.muted)
                            .cursor_pointer()
                            .child("Use Filename")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_use_filename_as_title(cx);
                            }))
                    })),
            );
        {
            card3 = card3
                .child(div().text_color(ui.muted).child(self.tr("Judul Lagu", "Song Title", "曲名")))
                .child(
                    div()
                        .id("input-song-title")
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(10.0))
                        .bg(ui.page_bg)
                        .border_1()
                        .border_color(if self.active_input == ActiveInput::Title {
                            ui.ink
                        } else {
                            ui.border
                        })
                        .cursor_pointer()
                        .child(if self.active_input == ActiveInput::Title {
                            format!("{}|", self.preset.song_title)
                        } else if self.preset.song_title.is_empty() {
                            "Klik untuk isi judul...".into()
                        } else {
                            self.preset.song_title.clone()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_input = ActiveInput::Title;
                            cx.notify();
                        })),
                )
                .child(div().text_color(ui.muted).child(self.tr("Channel / Artis", "Channel / Artist", "チャンネル / アーティスト")))
                .child(
                    div()
                        .id("input-artist-name")
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(10.0))
                        .bg(ui.page_bg)
                        .border_1()
                        .border_color(if self.active_input == ActiveInput::Artist {
                            ui.ink
                        } else {
                            ui.border
                        })
                        .cursor_pointer()
                        .child(if self.active_input == ActiveInput::Artist {
                            format!("{}|", self.preset.artist_name)
                        } else if self.preset.artist_name.is_empty() {
                            "Klik untuk isi artis...".into()
                        } else {
                            self.preset.artist_name.clone()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_input = ActiveInput::Artist;
                            cx.notify();
                        })),
                )
                .child(div().text_color(ui.muted).child(if is_cover_tab {
                    self.tr("Badge / Tag", "Badge / Tag", "バッジ / タグ")
                } else {
                    self.tr("Tag / Handle", "Tag / Handle", "タグ / ハンドル")
                }))
                .child(if is_cover_tab {
                    div()
                        .id("input-cover-badge")
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(10.0))
                        .bg(ui.page_bg)
                        .border_1()
                        .border_color(if self.active_input == ActiveInput::CoverBadge {
                            ui.ink
                        } else {
                            ui.border
                        })
                        .cursor_pointer()
                        .child(if self.active_input == ActiveInput::CoverBadge {
                            format!("{}|", self.cover_badge)
                        } else if self.cover_badge.is_empty() {
                            "SINGLE • 2026".into()
                        } else {
                            self.cover_badge.clone()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_input = ActiveInput::CoverBadge;
                            cx.notify();
                        }))
                } else {
                    div()
                        .id("input-handle")
                        .px(px(10.0))
                        .py(px(6.0))
                        .rounded(px(10.0))
                        .bg(ui.page_bg)
                        .border_1()
                        .border_color(if self.active_input == ActiveInput::Handle {
                            ui.ink
                        } else {
                            ui.border
                        })
                        .cursor_pointer()
                        .child(if self.active_input == ActiveInput::Handle {
                            format!("{}|", self.handle)
                        } else if self.handle.is_empty() {
                            "Klik untuk isi handle...".into()
                        } else {
                            self.handle.clone()
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.active_input = ActiveInput::Handle;
                            cx.notify();
                        }))
                })
                // Font Selector (Default, Monograph, JetBrains Mono, Iosevka, Shippori Mincho, Zen Maru Gothic)
                .child(div().text_color(ui.muted).child(self.tr("Font Teks", "Text Font", "テキストフォント")))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(4.0))
                                .children(
                                    [
                                        ("default", "Default", "fn-def"),
                                        ("monograph", "Monograph", "fn-mono"),
                                        ("jetbrains", "JetBrains", "fn-jb"),
                                    ]
                                    .into_iter()
                                    .map(|(key, lbl, id)| {
                                        let active = self.font_family == key;
                                        div()
                                            .id(id)
                                            .flex_1()
                                            .py(px(4.0))
                                            .rounded(px(8.0))
                                            .border_1()
                                            .border_color(if active { ui.pill_active_bg } else { ui.border })
                                            .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                            .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                            .font_family(gpui_font_name(key))
                                            .flex()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child(lbl)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.font_family = key.into();
                                                let resolved = gpui_font_name(key);
                                                this.status = format!("Font: {resolved}");
                                                cx.notify();
                                            }))
                                    }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(4.0))
                                .children(
                                    [
                                        ("iosevka", "Iosevka", "fn-ios"),
                                        ("shippori", "Shippori", "fn-ship"),
                                        ("zenmaru", "Zen Maru", "fn-zen"),
                                    ]
                                    .into_iter()
                                    .map(|(key, lbl, id)| {
                                        let active = self.font_family == key;
                                        div()
                                            .id(id)
                                            .flex_1()
                                            .py(px(4.0))
                                            .rounded(px(8.0))
                                            .border_1()
                                            .border_color(if active { ui.pill_active_bg } else { ui.border })
                                            .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                            .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                            .font_family(gpui_font_name(key))
                                            .flex()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child(lbl)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.font_family = key.into();
                                                let resolved = gpui_font_name(key);
                                                this.status = format!("Font: {resolved}");
                                                cx.notify();
                                            }))
                                    }),
                                ),
                        ),
                )
                // Gaya Teks & Efek Aset (B, I, Stroke, Glow, Shadow + Spacing + FX)
                .child(
                    div()
                        .rounded(px(12.0))
                        .bg(ui.inset_bg)
                        .border_1()
                        .border_color(ui.border)
                        .p(px(10.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(div().text_color(ui.muted).child(self.tr(
                            "Gaya Teks & Efek Aset",
                            "Text Style & Asset FX",
                            "文字スタイル & エフェクト",
                        )))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .id("fx-bold-btn")
                                        .flex_1()
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .border_1()
                                        .border_color(if self.text_bold { ui.pill_active_bg } else { ui.border })
                                        .bg(if self.text_bold { ui.pill_active_bg } else { ui.card_bg })
                                        .text_color(if self.text_bold { ui.pill_active_fg } else { ui.ink })
                                        .font_weight(FontWeight::BOLD)
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child("B")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.text_bold = !this.text_bold;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("fx-italic-btn")
                                        .flex_1()
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .border_1()
                                        .border_color(if self.text_italic { ui.pill_active_bg } else { ui.border })
                                        .bg(if self.text_italic { ui.pill_active_bg } else { ui.card_bg })
                                        .text_color(if self.text_italic { ui.pill_active_fg } else { ui.ink })
                                        .italic()
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child("I")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.text_italic = !this.text_italic;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("fx-stroke-btn")
                                        .flex_1()
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .border_1()
                                        .border_color(if self.text_stroke { ui.pill_active_bg } else { ui.border })
                                        .bg(if self.text_stroke { ui.pill_active_bg } else { ui.card_bg })
                                        .text_color(if self.text_stroke { ui.pill_active_fg } else { ui.ink })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child("Stroke")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.text_stroke = !this.text_stroke;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("fx-glow-btn")
                                        .flex_1()
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .border_1()
                                        .border_color(if self.text_glow { ui.pill_active_bg } else { ui.border })
                                        .bg(if self.text_glow { ui.pill_active_bg } else { ui.card_bg })
                                        .text_color(if self.text_glow { ui.pill_active_fg } else { ui.ink })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child("Glow")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.text_glow = !this.text_glow;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("fx-shadow-btn")
                                        .flex_1()
                                        .py(px(4.0))
                                        .rounded(px(8.0))
                                        .border_1()
                                        .border_color(if self.text_shadow { ui.pill_active_bg } else { ui.border })
                                        .bg(if self.text_shadow { ui.pill_active_bg } else { ui.card_bg })
                                        .text_color(if self.text_shadow { ui.pill_active_fg } else { ui.ink })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child("Shadow")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.text_shadow = !this.text_shadow;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(12.0))
                                .child(self.render_h_slider(
                                    "sl-spacing",
                                    SliderId::TextSpacing,
                                    self.tr("Spasi Teks", "Spacing", "文字間隔"),
                                    format!("{:.1} px", self.text_spacing),
                                    (self.text_spacing + 2.0) / 16.0,
                                    154.0,
                                    ui,
                                    cx,
                                ))
                                .child(self.render_h_slider(
                                    "sl-fxpower",
                                    SliderId::FxPower,
                                    self.tr("Intensitas FX", "FX Power", "効果の強さ"),
                                    format!("{:.0} px", self.fx_power),
                                    (self.fx_power - 4.0) / 44.0,
                                    154.0,
                                    ui,
                                    cx,
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("toggle-logo-vis-btn")
                                .flex_1()
                                .py(px(5.0))
                                .rounded(px(10.0))
                                .border_1()
                                .border_color(if self.show_logo { ui.pill_active_bg } else { ui.border })
                                .bg(if self.show_logo { ui.pill_active_bg } else { ui.inset_bg })
                                .text_color(if self.show_logo { ui.pill_active_fg } else { ui.ink })
                                .flex()
                                .justify_center()
                                .cursor_pointer()
                                .child("Logo")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_logo = !this.show_logo;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("toggle-tag-vis-btn")
                                .flex_1()
                                .py(px(5.0))
                                .rounded(px(10.0))
                                .border_1()
                                .border_color(if self.show_tag { ui.pill_active_bg } else { ui.border })
                                .bg(if self.show_tag { ui.pill_active_bg } else { ui.inset_bg })
                                .text_color(if self.show_tag { ui.pill_active_fg } else { ui.ink })
                                .flex()
                                .justify_center()
                                .cursor_pointer()
                                .child("Tag")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.show_tag = !this.show_tag;
                                    cx.notify();
                                })),
                        ),
                );
            if !is_cover_tab {
                card3 = card3
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("toggle-vis-btn")
                                    .flex_1()
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(if self.preset.visible.visualizer {
                                        ui.pill_active_bg
                                    } else {
                                        ui.border
                                    })
                                    .bg(if self.preset.visible.visualizer {
                                        ui.pill_active_bg
                                    } else {
                                        ui.inset_bg
                                    })
                                    .text_color(if self.preset.visible.visualizer {
                                        ui.pill_active_fg
                                    } else {
                                        ui.ink
                                    })
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child("Wave")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_toggle_visualizer(cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("toggle-prog-btn")
                                    .flex_1()
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(if self.preset.visible.progress {
                                        ui.pill_active_bg
                                    } else {
                                        ui.border
                                    })
                                    .bg(if self.preset.visible.progress {
                                        ui.pill_active_bg
                                    } else {
                                        ui.inset_bg
                                    })
                                    .text_color(if self.preset.visible.progress {
                                        ui.pill_active_fg
                                    } else {
                                        ui.ink
                                    })
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child("Progress Bar")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_toggle_progress(cx);
                                    })),
                            ),
                    )
                    .child(div().text_color(ui.muted).child(self.tr("Warna Wave & Bar", "Wave & Bar Color", "波形 & バーカラー")))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .children(
                                [
                                    (None, "Auto", rgb(0x363F4F), "col-auto"),
                                    (Some("#7F95AA"), "Mist", rgb(0x7F95AA), "col-mist"),
                                    (Some("#8AA399"), "Sage", rgb(0x8AA399), "col-sage"),
                                    (Some("#D4768E"), "Sakura", rgb(0xD4768E), "col-sakura"),
                                    (Some("#7AA2F7"), "Indigo", rgb(0x7AA2F7), "col-indigo"),
                                    (Some("#C9A96E"), "Gold", rgb(0xC9A96E), "col-gold"),
                                    (Some("#F7F6F2"), "Cloud", rgb(0xF7F6F2), "col-cloud"),
                                ]
                                .into_iter()
                                .map(|(hex, label, swatch, id)| {
                                    let active =
                                        self.preset.custom_colors.visualizer.as_deref() == hex;
                                    div()
                                        .id(id)
                                        .flex_1()
                                        .h(px(24.0))
                                        .rounded(px(8.0))
                                        .bg(swatch)
                                        .border_1()
                                        .border_color(if active { ui.ink } else { ui.border })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(if hex.is_none() {
                                            rgb(0xE8ECF2)
                                        } else {
                                            rgb(0x12151A)
                                        })
                                        .cursor_pointer()
                                        .child(if hex.is_none() { "A" } else { "" })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_accent_color(hex, label, cx);
                                        }))
                                }),
                            ),
                    );
            }
        }
        right_pane = right_pane.child(card3);

        // Visualizer-only Cards 4 & 5
        if !is_cover_tab {
            // Card 4: 4. Tata Letak & Ukuran
            let mut card4 = div()
                .rounded(px(16.0))
                .bg(ui.card_bg)
                .border_1()
                .border_color(ui.border)
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .id("hdr-card-4")
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div().text_color(ui.muted).child(self.tr("4. GAYA & TATA LETAK", "4. STYLE & LAYOUT", "4. スタイル & レイアウト")),
                        )
                        .child({
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .id("toggle-motifs-btn")
                                        .text_color(ui.muted)
                                        .cursor_pointer()
                                        .child(if self.show_motifs {
                                            "Hide Hiasan"
                                        } else {
                                            "Show Hiasan"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.show_motifs = !this.show_motifs;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id("reset-layout-btn")
                                        .text_color(ui.muted)
                                        .cursor_pointer()
                                        .child("Reset")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.on_reset_layout(cx);
                                        })),
                                )
                        }),
                );
            {
                card4 = card4
                    // Gaya Visualizer: Garis Spektrum | Gelombang | Lingkaran
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .children(
                                [
                                    (VisualizerStyle::Bars, self.tr("Spektrum", "Bars", "バー"), "st-bars"),
                                    (VisualizerStyle::Wave, self.tr("Gelombang", "Wave", "波形"), "st-wave"),
                                    (VisualizerStyle::Circle, self.tr("Lingkaran", "Circle", "サークル"), "st-circle"),
                                ]
                                .into_iter()
                                .map(|(st, lbl, id)| {
                                    let active = self.vis_style == st;
                                    div()
                                        .id(id)
                                        .flex_1()
                                        .py(px(6.0))
                                        .rounded(px(10.0))
                                        .border_1()
                                        .border_color(if active { ui.pill_active_bg } else { ui.border })
                                        .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                        .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child(lbl)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_vis_style(st, lbl, cx);
                                        }))
                                }),
                            ),
                    )
                    .child(
                        div()
                            .rounded(px(12.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(12.0))
                                    .child(self.render_h_slider(
                                        "sl-wave-w",
                                        SliderId::WaveWidth,
                                        self.tr("Lebar Wave", "Wave Width", "波形幅"),
                                        format!("{}%", self.preset.wave_width),
                                        (self.preset.wave_width as f32 - 25.0) / 70.0,
                                        154.0,
                                        ui,
                                        cx,
                                    ))
                                    .child(self.render_h_slider(
                                        "sl-wave-th",
                                        SliderId::WaveThickness,
                                        self.tr("Ketebalan", "Thickness", "線の太さ"),
                                        format!("{:.1}x", self.preset.wave_thickness),
                                        (self.preset.wave_thickness - 0.4) / 2.1,
                                        154.0,
                                        ui,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(12.0))
                                    .child(self.render_h_slider(
                                        "sl-vis-y",
                                        SliderId::VisY,
                                        "Bars Y",
                                        format!("{:.0}%", self.preset.layout.visualizer.y * 100.0),
                                        (self.preset.layout.visualizer.y - 0.20) / 0.65,
                                        154.0,
                                        ui,
                                        cx,
                                    ))
                                    .child(self.render_h_slider(
                                        "sl-vis-sc",
                                        SliderId::VisScale,
                                        "Bars Skala",
                                        format!("{:.2}x", self.preset.layout.visualizer.scale),
                                        (self.preset.layout.visualizer.scale - 0.5) / 1.3,
                                        154.0,
                                        ui,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(12.0))
                                    .child(self.render_h_slider(
                                        "sl-prog-y",
                                        SliderId::ProgY,
                                        "Bar Y",
                                        format!("{:.0}%", self.preset.layout.progress.y * 100.0),
                                        (self.preset.layout.progress.y - 0.20) / 0.72,
                                        154.0,
                                        ui,
                                        cx,
                                    ))
                                    .child(self.render_h_slider(
                                        "sl-prog-sc",
                                        SliderId::ProgScale,
                                        "Bar Skala",
                                        format!("{:.2}x", self.preset.layout.progress.scale),
                                        (self.preset.layout.progress.scale - 0.5) / 1.3,
                                        154.0,
                                        ui,
                                        cx,
                                    )),
                            ),
                    );
            }
            right_pane = right_pane.child(card4);
            // Card 4.5: Intro & Outro
            let mut card_io = div()
                .rounded(px(16.0))
                .bg(ui.card_bg)
                .border_1()
                .border_color(ui.border)
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .id("hdr-card-io")
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(div().text_color(ui.muted).child(self.tr("INTRO & OUTRO", "INTRO & OUTRO", "イントロ & アウトロ")))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(3.0))
                                .p(px(2.0))
                                .rounded(px(8.0))
                                .bg(ui.inset_bg)
                                .border_1()
                                .border_color(ui.border)
                                .children(
                                    [
                                        (IoPreviewMode::Auto, "Auto", "io-p-auto"),
                                        (IoPreviewMode::Intro, "Intro", "io-p-intro"),
                                        (IoPreviewMode::Outro, "Outro", "io-p-outro"),
                                    ]
                                    .into_iter()
                                    .map(|(m, lbl, id)| {
                                        let active = self.io_preview == m;
                                        div()
                                            .id(id)
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(6.0))
                                            .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                            .text_color(if active { ui.pill_active_fg } else { ui.muted })
                                            .cursor_pointer()
                                            .child(lbl)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.io_preview = m;
                                                cx.notify();
                                            }))
                                    }),
                                ),
                        ),
                );
            {
                card_io = card_io
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .rounded(px(12.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .p(px(9.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .id("io-intro-toggle")
                                                    .px(px(8.0))
                                                    .py(px(2.0))
                                                    .rounded(px(7.0))
                                                    .border_1()
                                                    .border_color(if self.intro_enabled {
                                                        ui.pill_active_bg
                                                    } else {
                                                        ui.border
                                                    })
                                                    .bg(if self.intro_enabled {
                                                        ui.pill_active_bg
                                                    } else {
                                                        ui.card_bg
                                                    })
                                                    .text_color(if self.intro_enabled {
                                                        ui.pill_active_fg
                                                    } else {
                                                        ui.ink
                                                    })
                                                    .cursor_pointer()
                                                    .child("Intro")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.intro_enabled = !this.intro_enabled;
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(format!("{:.1}s", self.intro_duration)),
                                    )
                                    .child(self.render_h_slider(
                                        "sl-intro-dur",
                                        SliderId::IntroDur,
                                        "",
                                        String::new(),
                                        (self.intro_duration - 1.0) / 7.0,
                                        146.0,
                                        ui,
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .rounded(px(12.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .p(px(9.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .id("io-outro-toggle")
                                                    .px(px(8.0))
                                                    .py(px(2.0))
                                                    .rounded(px(7.0))
                                                    .border_1()
                                                    .border_color(if self.outro_enabled {
                                                        ui.pill_active_bg
                                                    } else {
                                                        ui.border
                                                    })
                                                    .bg(if self.outro_enabled {
                                                        ui.pill_active_bg
                                                    } else {
                                                        ui.card_bg
                                                    })
                                                    .text_color(if self.outro_enabled {
                                                        ui.pill_active_fg
                                                    } else {
                                                        ui.ink
                                                    })
                                                    .cursor_pointer()
                                                    .child("Outro")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.outro_enabled = !this.outro_enabled;
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(format!("{:.1}s", self.outro_duration)),
                                    )
                                    .child(self.render_h_slider(
                                        "sl-outro-dur",
                                        SliderId::OutroDur,
                                        "",
                                        String::new(),
                                        (self.outro_duration - 1.0) / 9.0,
                                        146.0,
                                        ui,
                                        cx,
                                    )),
                            ),
                    )
                    .child(self.render_h_slider(
                        "sl-io-blur",
                        SliderId::IoBlur,
                        self.tr("Blur Video Utama", "Main Video Blur", "背景動画ブラー"),
                        format!("{:.0} px", self.io_blur),
                        (self.io_blur - 4.0) / 28.0,
                        342.0,
                        ui,
                        cx,
                    ));
            }
            right_pane = right_pane.child(card_io);


            // Card 5: 5. Frekuensi, EQ & Smoothing
            let mut card5 = div()
                .rounded(px(16.0))
                .bg(ui.card_bg)
                .border_1()
                .border_color(ui.border)
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .id("hdr-card-5")
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div().text_color(ui.muted).child(self.tr("5. FREKUENSI & SMOOTHING", "5. FREQUENCY & SMOOTHING", "5. 周波数 & スムージング")),
                        )
                        .child(
                            div()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(99.0))
                                .bg(ui.inset_bg)
                                .child(format!("{}–{} Hz", self.preset.min_freq, self.preset.max_freq)),
                        ),
                );
            {
                let eq_bands_snap = self.preset.eq_bands;
                let curve_cols = 64usize;
                let eq_slider_h = 76.0_f32;
                let eq_steps = 24usize;

                card5 = card5
                    // Quick Frequency Presets
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .children(
                                [
                                    (20_u32, 16000_u32, "Full", "fq-full"),
                                    (40, 8000, "Lo-Fi", "fq-lofi"),
                                    (20, 250, "Bass", "fq-bass"),
                                    (250, 4000, "Vokal", "fq-vocal"),
                                ]
                                .into_iter()
                                .map(|(mn, mx, lbl, id)| {
                                    let active =
                                        self.preset.min_freq == mn && self.preset.max_freq == mx;
                                    div()
                                        .id(id)
                                        .flex_1()
                                        .py(px(5.0))
                                        .rounded(px(10.0))
                                        .border_1()
                                        .border_color(if active {
                                            ui.pill_active_bg
                                        } else {
                                            ui.border
                                        })
                                        .bg(if active {
                                            ui.pill_active_bg
                                        } else {
                                            ui.inset_bg
                                        })
                                        .text_color(if active {
                                            ui.pill_active_fg
                                        } else {
                                            ui.ink
                                        })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child(lbl)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.apply_freq_preset(mn, mx, lbl, cx);
                                        }))
                                }),
                            ),
                    )
                    // Min & Max Frequency Draggable Sliders
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(12.0))
                            .child(self.render_h_slider(
                                "sl-min-freq",
                                SliderId::MinFreq,
                                self.tr("Min Frekuensi", "Min Freq", "最小周波数"),
                                format!("{} Hz", self.preset.min_freq),
                                (self.preset.min_freq as f32 - 20.0) / 3980.0,
                                165.0,
                                ui,
                                cx,
                            ))
                            .child(self.render_h_slider(
                                "sl-max-freq",
                                SliderId::MaxFreq,
                                self.tr("Max Frekuensi", "Max Freq", "最大周波数"),
                                if self.preset.max_freq >= 1000 {
                                    format!("{:.1} kHz", self.preset.max_freq as f32 / 1000.0)
                                } else {
                                    format!("{} Hz", self.preset.max_freq)
                                },
                                (self.preset.max_freq as f32 - 500.0) / 19500.0,
                                165.0,
                                ui,
                                cx,
                            )),
                    )
                    // 5-Band Vertical Graphic EQ + EQ Curve Mini Visualizer
                    .child(
                        div()
                            .rounded(px(12.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(self.tr(
                                        "Equalizer Waveform (5-Band EQ)",
                                        "Waveform Equalizer (5-Band EQ)",
                                        "波形イコライザー (5-Band EQ)",
                                    ))
                                    .child(
                                        div()
                                            .id("eq-flat-link")
                                            .text_color(ui.muted)
                                            .cursor_pointer()
                                            .child("Flat (Reset)")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.apply_eq_preset(
                                                    [1.0, 1.0, 1.0, 1.0, 1.0],
                                                    "Flat",
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                            // EQ Curve Mini Visualizer
                            .child(
                                div()
                                    .relative()
                                    .w_full()
                                    .h(px(44.0))
                                    .rounded(px(8.0))
                                    .bg(ui.card_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .overflow_hidden()
                                    // 1.0x reference line (y = 44 - (1.0/2.5)*40 = ~28)
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .right_0()
                                            .top(px(26.0))
                                            .h(px(1.0))
                                            .bg(ui.muted)
                                            .opacity(0.30),
                                    )
                                    .child(
                                        div()
                                            .size_full()
                                            .px(px(6.0))
                                            .flex()
                                            .flex_row()
                                            .items_end()
                                            .children((0..curve_cols).map(|i| {
                                                let t = i as f32 / (curve_cols - 1) as f32;
                                                let g = eq_curve_gain(&eq_bands_snap, t)
                                                    .clamp(0.0, 2.5);
                                                let h_px = (3.0 + (g / 2.5) * 36.0).clamp(3.0, 40.0);
                                                div()
                                                    .flex_1()
                                                    .h(px(h_px))
                                                    .flex()
                                                    .flex_col()
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .h(px(2.5))
                                                            .rounded(px(99.0))
                                                            .bg(ui.ink),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .w_full()
                                                            .bg(ui.muted)
                                                            .opacity(0.18),
                                                    )
                                            })),
                                    ),
                            )
                            // 5 Vertical EQ Sliders (60Hz, 250Hz, 1kHz, 4kHz, 12kHz)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .justify_between()
                                    .gap(px(4.0))
                                    .children(
                                        eq_bands_snap.iter().copied().enumerate().map(|(idx, val)| {
                                            let freq_lbl = match idx {
                                                0 => "60Hz",
                                                1 => "250Hz",
                                                2 => "1kHz",
                                                3 => "4kHz",
                                                _ => "12kHz",
                                            };
                                            let frac = (val / 2.5).clamp(0.0, 1.0);
                                            let thumb_bottom =
                                                (frac * (eq_slider_h - 12.0)).clamp(0.0, eq_slider_h - 12.0);
                                            div()
                                                .flex_1()
                                                .flex()
                                                .flex_col()
                                                .items_center()
                                                .gap(px(4.0))
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .child(format!("{val:.1}x")),
                                                )
                                                .child(
                                                    div()
                                                        .relative()
                                                        .w(px(28.0))
                                                        .h(px(eq_slider_h))
                                                        .flex()
                                                        .justify_center()
                                                        .cursor_pointer()
                                                        // Vertical track
                                                        .child(
                                                            div()
                                                                .w(px(4.0))
                                                                .h_full()
                                                                .rounded(px(99.0))
                                                                .bg(ui.border)
                                                                .flex()
                                                                .flex_col()
                                                                .justify_end()
                                                                .overflow_hidden()
                                                                .child(
                                                                    div()
                                                                        .w_full()
                                                                        .h(relative(frac))
                                                                        .bg(ui.ink),
                                                                ),
                                                        )
                                                        // Circular thumb
                                                        .child(
                                                            div()
                                                                .absolute()
                                                                .left(px(8.0))
                                                                .bottom(px(thumb_bottom))
                                                                .w(px(12.0))
                                                                .h(px(12.0))
                                                                .rounded(px(999.0))
                                                                .bg(ui.ink)
                                                                .border_2()
                                                                .border_color(ui.card_bg),
                                                        )
                                                        // Vertical hit segments (top = 1.0, bottom = 0.0)
                                                        .child(
                                                            div()
                                                                .absolute()
                                                                .inset_0()
                                                                .flex()
                                                                .flex_col()
                                                                .children((0..eq_steps).map(
                                                                    |s| {
                                                                        let seg_f = 1.0
                                                                            - (s as f32
                                                                                / (eq_steps - 1)
                                                                                    as f32);
                                                                        div()
                                                                            .id((
                                                                                "eqv",
                                                                                idx * 32 + s,
                                                                            ))
                                                                            .flex_1()
                                                                            .w_full()
                                                                            .cursor_pointer()
                                                                            .on_mouse_down(
                                                                                MouseButton::Left,
                                                                                cx.listener(
                                                                                    move |this,
                                                                                          ev,
                                                                                          _,
                                                                                          cx| {
                                                                                        cx.stop_propagation();
                                                                                        this.start_slider(
                                                                                            SliderId::EqBand(idx),
                                                                                            seg_f,
                                                                                            eq_slider_h,
                                                                                            true,
                                                                                            ev,
                                                                                            cx,
                                                                                        );
                                                                                    },
                                                                                ),
                                                                            )
                                                                    },
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.0))
                                                        .text_color(ui.muted)
                                                        .child(freq_lbl),
                                                )
                                        }),
                                    ),
                            )
                            // Quick EQ Presets
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(4.0))
                                    .children(
                                        [
                                            ([1.0, 1.0, 1.0, 1.0, 1.0], "Flat", "eqp-flat"),
                                            ([1.6, 1.2, 0.75, 1.2, 1.6], "V-Shape", "eqp-v"),
                                            ([1.7, 1.4, 0.9, 0.7, 0.5], "Bass+", "eqp-bass"),
                                            ([0.6, 0.9, 1.5, 1.4, 0.9], "Vokal", "eqp-vocal"),
                                        ]
                                        .into_iter()
                                        .map(|(vals, lbl, id)| {
                                            div()
                                                .id(id)
                                                .flex_1()
                                                .py(px(4.0))
                                                .rounded(px(8.0))
                                                .bg(ui.card_bg)
                                                .border_1()
                                                .border_color(ui.border)
                                                .flex()
                                                .justify_center()
                                                .cursor_pointer()
                                                .child(lbl)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.apply_eq_preset(vals, lbl, cx);
                                                }))
                                        }),
                                    ),
                            ),
                    )
                    // Smoothing & Sensitivity Draggable Sliders
                    .child(self.render_h_slider(
                        "sl-smoothing",
                        SliderId::Smoothing,
                        self.tr("Smoothing (Kehalusan)", "Smoothing", "スムージング"),
                        format!("{:.2}", self.preset.smoothing),
                        self.preset.smoothing / 0.95,
                        342.0,
                        ui,
                        cx,
                    ))
                    .child(self.render_h_slider(
                        "sl-sensitivity",
                        SliderId::Sensitivity,
                        self.tr("Sensitivitas (Gain)", "Sensitivity (Gain)", "感度 (ゲイン)"),
                        format!("{:.1}x", self.preset.sensitivity),
                        (self.preset.sensitivity - 0.2) / 2.8,
                        342.0,
                        ui,
                        cx,
                    ));
            }
            right_pane = right_pane.child(card5);
        }

        // Card 6: 6. Render & Export MP4 / Cover Art
        let mut card6 = div()
            .rounded(px(16.0))
            .bg(ui.card_bg)
            .border_1()
            .border_color(ui.border)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .id("hdr-card-6")
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div().text_color(ui.muted).child(if is_cover_tab {
                                self.tr("4. FORMAT & EXPORT", "4. FORMAT & EXPORT", "4. フォーマット & 書出")
                            } else {
                                self.tr("6. RENDER & EXPORT MP4", "6. RENDER & EXPORT MP4", "6. MP4レンダリング")
                            }),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(99.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .child(format!("{dim_w} × {dim_h}")),
                    ),
            );
        {
            if !is_cover_tab {
                card6 = card6.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .children(
                            [
                                ("YouTube", "16:9", 1080_u32, 60_u32, 16_000_000_u32, "plat-yt"),
                                ("Shorts", "9:16", 1080, 60, 16_000_000, "plat-shorts"),
                                ("Square", "1:1", 1080, 30, 8_000_000, "plat-sq"),
                            ]
                            .into_iter()
                            .map(|(label, ratio, res, fps, vbr, id)| {
                                let active = self.preset.ratio == ratio
                                    && self.preset.resolution == res
                                    && self.preset.fps == fps;
                                div()
                                    .id(id)
                                    .flex_1()
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(if active { ui.pill_active_bg } else { ui.border })
                                    .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                    .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_platform_preset(label, ratio, res, fps, vbr, cx);
                                    }))
                            }),
                        ),
                );
            }

            card6 = card6
                // Aspect Ratio
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .children(
                            [
                                ("16:9", "16:9 YT", "ratio-16-9"),
                                ("9:16", "9:16 Shorts", "ratio-9-16"),
                                ("1:1", "1:1 Square", "ratio-1-1"),
                            ]
                            .into_iter()
                            .map(|(r, lbl, id)| {
                                let active = self.preset.ratio == r;
                                div()
                                    .id(id)
                                    .flex_1()
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(if active { ui.pill_active_bg } else { ui.border })
                                    .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                    .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(lbl)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_ratio(r, cx);
                                    }))
                            }),
                        ),
                )
                // Resolution
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .children(
                            [
                                (720_u32, "720p HD", "res-720"),
                                (1080, "1080p FHD", "res-1080"),
                                (2160, "4K UHD", "res-2160"),
                            ]
                            .into_iter()
                            .map(|(res, label, id)| {
                                let active = self.preset.resolution == res;
                                div()
                                    .id(id)
                                    .flex_1()
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(if active { ui.pill_active_bg } else { ui.border })
                                    .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                    .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_resolution(res, cx);
                                    }))
                            }),
                        ),
                );

            if !is_cover_tab {
                card6 = card6
                    // FPS
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .children(
                                [
                                    (24_u32, "24 FPS", "fps-24"),
                                    (30, "30 FPS", "fps-30"),
                                    (60, "60 FPS", "fps-60"),
                                ]
                                .into_iter()
                                .map(|(fps, label, id)| {
                                    let active = self.preset.fps == fps;
                                    div()
                                        .id(id)
                                        .flex_1()
                                        .py(px(5.0))
                                        .rounded(px(10.0))
                                        .border_1()
                                        .border_color(if active { ui.pill_active_bg } else { ui.border })
                                        .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                        .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child(label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_fps(fps, cx);
                                        }))
                                }),
                            ),
                    )
                    // Video Bitrate
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .children(
                                [
                                    (8_000_000_u32, "8 Mbps", "vbr-8"),
                                    (16_000_000, "16 Mbps", "vbr-16"),
                                    (25_000_000, "25 Mbps", "vbr-25"),
                                ]
                                .into_iter()
                                .map(|(bps, label, id)| {
                                    let active = self.preset.video_bitrate as u64 == bps as u64;
                                    div()
                                        .id(id)
                                        .flex_1()
                                        .py(px(5.0))
                                        .rounded(px(10.0))
                                        .border_1()
                                        .border_color(if active { ui.pill_active_bg } else { ui.border })
                                        .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                        .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child(label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_video_bitrate(bps, cx);
                                        }))
                                }),
                            ),
                    )
                    // Audio Bitrate
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .children(
                                [
                                    (192_000_u32, "192k AAC", "abr-192"),
                                    (256_000, "256k AAC", "abr-256"),
                                    (320_000, "320k AAC", "abr-320"),
                                ]
                                .into_iter()
                                .map(|(bps, label, id)| {
                                    let active = self.preset.audio_bitrate as u64 == bps as u64;
                                    div()
                                        .id(id)
                                        .flex_1()
                                        .py(px(5.0))
                                        .rounded(px(10.0))
                                        .border_1()
                                        .border_color(if active { ui.pill_active_bg } else { ui.border })
                                        .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                        .text_color(if active { ui.pill_active_fg } else { ui.ink })
                                        .flex()
                                        .justify_center()
                                        .cursor_pointer()
                                        .child(label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_audio_bitrate(bps, cx);
                                        }))
                                }),
                            ),
                    )
                    // Rentang Render (Clip Trim)
                    .child(
                        div()
                            .rounded(px(12.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(self.tr("Rentang Render (I / O)", "Render Range (I / O)", "レンダリング範囲 (I / O)"))
                                    .child(div().text_color(ui.muted).child(format!(
                                        "{} – {}",
                                        fmt_time(self.clip_start_sec),
                                        self.clip_end_sec
                                            .map(fmt_time)
                                            .unwrap_or_else(|| "Full".into())
                                    ))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .id("set-start-btn")
                                            .flex_1()
                                            .py(px(5.0))
                                            .rounded(px(9.0))
                                            .bg(ui.card_bg)
                                            .border_1()
                                            .border_color(ui.border)
                                            .flex()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child("Set Start")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.on_set_clip_start(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("set-end-btn")
                                            .flex_1()
                                            .py(px(5.0))
                                            .rounded(px(9.0))
                                            .bg(ui.card_bg)
                                            .border_1()
                                            .border_color(ui.border)
                                            .flex()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child("Set End")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.on_set_clip_end(cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("reset-clip-btn")
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .rounded(px(9.0))
                                            .bg(ui.card_bg)
                                            .border_1()
                                            .border_color(ui.border)
                                            .cursor_pointer()
                                            .child("Reset")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.on_reset_clip(cx);
                                            })),
                                    ),
                            ),
                    )
                    // Primary CTA: Render & Export MP4
                    .child(if render_snap.active {
                        div()
                            .id("cancel-export-btn")
                            .py(px(10.0))
                            .px(px(14.0))
                            .rounded(px(12.0))
                            .bg(rgb(0x9E3B3B))
                            .text_color(rgb(0xFFFFFF))
                            .flex()
                            .justify_center()
                            .cursor_pointer()
                            .child(format!(
                                "Batalkan Render ({:.0}%)",
                                render_snap.progress * 100.0
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_cancel_export(cx);
                            }))
                    } else {
                        div()
                            .id("export-mp4-btn")
                            .py(px(10.0))
                            .px(px(14.0))
                            .rounded(px(12.0))
                            .bg(ui.pill_active_bg)
                            .text_color(ui.pill_active_fg)
                            .flex()
                            .justify_center()
                            .cursor_pointer()
                            .child(self.tr(
                                "Render & Export MP4",
                                "Render & Export MP4",
                                "MP4をレンダリング & 書き出し",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.on_export_mp4(cx);
                            }))
                    });
            }

            if is_cover_tab {
                // Custom Resolution W x H + Quick 3000x3000
                card6 = card6
                    .child(
                        div()
                            .rounded(px(12.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .p(px(10.0))
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(self.tr("Resolusi / Kualitas", "Resolution / Quality", "解像度 / 品質"))
                                    .child(
                                        div()
                                            .id("cover-res-3k-btn")
                                            .px(px(8.0))
                                            .py(px(2.0))
                                            .rounded(px(7.0))
                                            .bg(ui.card_bg)
                                            .border_1()
                                            .border_color(ui.border)
                                            .text_color(ui.muted)
                                            .cursor_pointer()
                                            .child("3000×3000")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preset.ratio = "1:1".into();
                                                this.set_cover_dimensions(3000, 3000, cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .id("input-cover-w")
                                            .flex_1()
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .rounded(px(9.0))
                                            .bg(ui.card_bg)
                                            .border_1()
                                            .border_color(if self.active_input == ActiveInput::CoverWidth {
                                                ui.ink
                                            } else {
                                                ui.border
                                            })
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .child(div().text_color(ui.muted).child("W"))
                                            .child(if self.active_input == ActiveInput::CoverWidth {
                                                format!("{}|", self.cover_width_input)
                                            } else {
                                                self.cover_width_input.clone()
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.active_input = ActiveInput::CoverWidth;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("input-cover-h")
                                            .flex_1()
                                            .px(px(10.0))
                                            .py(px(5.0))
                                            .rounded(px(9.0))
                                            .bg(ui.card_bg)
                                            .border_1()
                                            .border_color(if self.active_input == ActiveInput::CoverHeight {
                                                ui.ink
                                            } else {
                                                ui.border
                                            })
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .cursor_pointer()
                                            .child(div().text_color(ui.muted).child("H"))
                                            .child(if self.active_input == ActiveInput::CoverHeight {
                                                format!("{}|", self.cover_height_input)
                                            } else {
                                                self.cover_height_input.clone()
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.active_input = ActiveInput::CoverHeight;
                                                cx.notify();
                                            })),
                                    ),
                            ),
                    )
                    // Separate Export PNG & Export JPG buttons
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("cover-export-png-btn")
                                    .flex_1()
                                    .py(px(10.0))
                                    .px(px(12.0))
                                    .rounded(px(12.0))
                                    .bg(ui.pill_active_bg)
                                    .text_color(ui.pill_active_fg)
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(self.tr("Export PNG", "Export PNG", "PNG書出"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_export_cover_format("png", cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("cover-export-jpg-btn")
                                    .flex_1()
                                    .py(px(10.0))
                                    .px(px(12.0))
                                    .rounded(px(12.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .text_color(ui.ink)
                                    .flex()
                                    .justify_center()
                                    .cursor_pointer()
                                    .child(self.tr("Export JPG", "Export JPG", "JPG書出"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_export_cover_format("jpg", cx);
                                    })),
                            ),
                    );
            } else {
                // Export Cover Art button on Visualizer tab
                card6 = card6.child(
                    div()
                        .id("export-cover-btn")
                        .py(px(9.0))
                        .px(px(14.0))
                        .rounded(px(12.0))
                        .bg(ui.inset_bg)
                        .border_1()
                        .border_color(ui.border)
                        .text_color(ui.ink)
                        .flex()
                        .justify_center()
                        .cursor_pointer()
                        .child(self.tr(
                            "Export Cover Art (PNG / JPG)",
                            "Export Cover Art (PNG / JPG)",
                            "カバーアートを書き出し (PNG / JPG)",
                        ))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.on_export_cover(cx);
                        })),
                );
            }
        }
        right_pane = right_pane.child(card6);

        // Left Studio Pane (Canvas Stage + Playback Bar + Template/Preset Island)
        let mut left_pane = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.0))
            // 1. Canvas Preview Stage
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .rounded(px(16.0))
                    .bg(ui.inset_bg)
                    .border_1()
                    .border_color(ui.border)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    // Preview Viewport
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .relative()
                                    .flex_shrink_0()
                                    .overflow_hidden()
                                    .w(px(preview_w))
                                    .h(px(preview_h))
                                    .rounded(px(12.0))
                                    .border_1()
                                    .border_color(ui.border)
                                    .bg(canvas_bg)
                                    .p(px(frame_pad))
                                    .flex()
                                    .flex_col()
                                    .children(self.bg_image_path.clone().map(|p| {
                                        img(p)
                                            .absolute()
                                            .inset_0()
                                            .size_full()
                                            .object_fit(ObjectFit::Cover)
                                    }))
                                    .children((self.bg_image_path.is_some() && self.bg_dim > 0.5).then(|| {
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .bg(if self.preset.dark_canvas {
                                                rgb(0x14171C)
                                            } else {
                                                rgb(0xF7F6F2)
                                            })
                                            .opacity(self.bg_dim / 100.0)
                                    }))
                                    .children((is_cover_tab && self.cover_vignette).then(|| {
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .rounded(px(12.0))
                                            .border_color(if self.preset.dark_canvas {
                                                rgb(0x000000)
                                            } else {
                                                rgb(0x2B303A)
                                            })
                                            .border(px((preview_w.min(preview_h) * 0.06).clamp(10.0, 28.0)))
                                            .opacity(if self.preset.dark_canvas { 0.32 } else { 0.12 })
                                    }))
                                    .child(frame_box),
                            ),
                    )
                    // Slim Utility Footer Bar (Hint + Zoom 1x / 1.5x / 2x)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .px(px(4.0))
                            .child(div().text_color(ui.muted).child(if is_cover_tab {
                                self.tr(
                                    "Cover Art Studio • Resolusi sesuai panel kanan",
                                    "Cover Art Studio • Resolution set in right panel",
                                    "Cover Art Studio • 右パネルで解像度を設定",
                                )
                            } else {
                                self.tr(
                                    "Klik & geser elemen di kanvas • Space Play • ←/→ 5s • I/O Trim",
                                    "Klik & geser elemen di kanvas • Space Play • ←/→ 5s • I/O Trim",
                                    "Space 再生/停止 • ←/→ 5秒移動 • I/O 範囲 • L ループ",
                                )
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(4.0))
                                    .p(px(3.0))
                                    .rounded(px(10.0))
                                    .bg(ui.card_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .children(
                                        [
                                            (1.0_f32, "1x", "zoom-1"),
                                            (1.25, "1.25x", "zoom-125"),
                                            (1.5, "1.5x", "zoom-15"),
                                        ]
                                        .into_iter()
                                        .map(|(z, lbl, id)| {
                                            let active = (self.preview_zoom - z).abs() < 0.01;
                                            div()
                                                .id(id)
                                                .px(px(8.0))
                                                .py(px(2.0))
                                                .rounded(px(7.0))
                                                .bg(if active {
                                                    ui.pill_active_bg
                                                } else {
                                                    ui.card_bg
                                                })
                                                .text_color(if active {
                                                    ui.pill_active_fg
                                                } else {
                                                    ui.ink
                                                })
                                                .cursor_pointer()
                                                .child(lbl)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.preview_zoom = z;
                                                    cx.notify();
                                                }))
                                        }),
                                    ),
                            ),
                    )
                    // Offline Render Progress Modal Overlay (Tauri #renderOverlay style)
                    .children(render_snap.active.then(|| {
                        div()
                            .absolute()
                            .inset_0()
                            .bg(rgb(0x12151A))
                            .opacity(0.92)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .w(px(340.0))
                                    .rounded(px(16.0))
                                    .bg(ui.card_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .p(px(20.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(12.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_color(ui.muted).child("MERENDER VIDEO MP4"))
                                            .child(format!("{:.0}%", render_snap.progress * 100.0)),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(8.0))
                                            .rounded(px(99.0))
                                            .bg(ui.border)
                                            .overflow_hidden()
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(relative(render_snap.progress.clamp(0.0, 1.0)))
                                                    .bg(ui.pill_active_bg),
                                            ),
                                    )
                                    .child(div().text_color(ui.muted).child(render_snap.message.clone()))
                                    .child(
                                        div()
                                            .id("overlay-cancel-render")
                                            .py(px(7.0))
                                            .px(px(14.0))
                                            .rounded(px(10.0))
                                            .border_1()
                                            .border_color(ui.border)
                                            .bg(ui.inset_bg)
                                            .flex()
                                            .justify_center()
                                            .cursor_pointer()
                                            .child("Batalkan Render")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.on_cancel_export(cx);
                                            })),
                                    ),
                            )
                    })),
            );

        if !is_cover_tab {
            // 2. Playback Bar Card (SoundCloud-style split waveform + circular Play button)
            left_pane = left_pane.child(
                div()
                    .h(px(66.0))
                    .flex_shrink_0()
                    .rounded(px(16.0))
                    .bg(ui.card_bg)
                    .border_1()
                    .border_color(ui.border)
                    .px(px(14.0))
                    .py(px(10.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    // Circular Play / Pause Button (with bouncy spring pop)
                    .child({
                        let play_sz = 38.0 + spring_pop(self.bounce_play_t) * 5.5;
                        div()
                            .id("wf-play-btn")
                            .w(px(play_sz))
                            .h(px(play_sz))
                            .flex_shrink_0()
                            .rounded(px(999.0))
                            .bg(ui.pill_active_bg)
                            .text_color(ui.pill_active_fg)
                            .hover(|s| s.opacity(0.88))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(if self.is_playing { "❚❚" } else { "▶" })
                            .on_click(cx.listener(|this, _, _, cx| this.on_toggle_play(cx)))
                    })
                    // Current Time
                    .child(
                        div()
                            .w(px(42.0))
                            .text_color(ui.muted)
                            .child(fmt_time(self.current_time_sec)),
                    )
                    // SoundCloud-Style Split Waveform Seek Bar
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .children(self.waveform_peaks.iter().enumerate().map(|(i, &peak)| {
                                let total = self.waveform_peaks.len().max(1) as f32;
                                let frac = (i as f32 + 0.5) / total;
                                let played = frac <= self.preview_progress;
                                let in_trim = frac >= trim_start_frac && frac <= trim_end_frac;
                                let top_h = (4.0 + peak * 24.0).clamp(4.0, 28.0);
                                let bot_h = (2.0 + peak * 9.0).clamp(2.0, 11.0);
                                let bar_color = if has_trim {
                                    if !in_trim {
                                        ui.border
                                    } else if played {
                                        rgb(0x52B788)
                                    } else {
                                        rgb(0x3B6E5C)
                                    }
                                } else if played {
                                    ui.ink
                                } else {
                                    ui.border
                                };
                                div()
                                    .id(("wf-bar", i))
                                    .flex_1()
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .justify_center()
                                    .gap(px(1.5))
                                    .cursor_pointer()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, ev, _, cx| {
                                            cx.stop_propagation();
                                            let wf_w = (this.last_preview_size.0 - 220.0).max(180.0);
                                            this.start_slider(
                                                SliderId::Seek,
                                                frac,
                                                wf_w,
                                                false,
                                                ev,
                                                cx,
                                            );
                                        }),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(top_h))
                                            .rounded(px(2.0))
                                            .bg(bar_color),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(bot_h))
                                            .rounded(px(2.0))
                                            .bg(bar_color)
                                            .opacity(0.35),
                                    )
                            })),
                    )
                    // Total Time
                    .child(
                        div()
                            .w(px(42.0))
                            .text_color(ui.muted)
                            .child(fmt_time(duration)),
                    )
                    // Volume Control (Mute Toggle + Draggable Slider)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("wf-mute-btn")
                                    .px(px(6.0))
                                    .py(px(4.0))
                                    .rounded(px(8.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .text_color(ui.muted)
                                    .cursor_pointer()
                                    .child(if self.muted || self.volume <= 0.01 {
                                        "🔇"
                                    } else {
                                        "🔊"
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_toggle_mute(cx);
                                    })),
                            )
                            .child({
                                let vol_w = 72.0_f32;
                                let eff_vol = if self.muted { 0.0 } else { self.volume };
                                let thumb_l = (eff_vol * (vol_w - 10.0)).clamp(0.0, vol_w - 10.0);
                                let v_steps = 16usize;
                                div()
                                    .relative()
                                    .w(px(vol_w))
                                    .h(px(16.0))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w_full()
                                            .h(px(4.0))
                                            .rounded(px(99.0))
                                            .bg(ui.border)
                                            .overflow_hidden()
                                            .child(div().h_full().w(relative(eff_vol)).bg(ui.ink)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(px(thumb_l))
                                            .top(px(3.0))
                                            .w(px(10.0))
                                            .h(px(10.0))
                                            .rounded(px(999.0))
                                            .bg(ui.ink),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .flex()
                                            .flex_row()
                                            .children((0..v_steps).map(|i| {
                                                let seg_f = i as f32 / (v_steps - 1) as f32;
                                                div()
                                                    .id(("vol-seg", i))
                                                    .flex_1()
                                                    .h_full()
                                                    .cursor_pointer()
                                                    .on_mouse_down(
                                                        MouseButton::Left,
                                                        cx.listener(move |this, ev, _, cx| {
                                                            cx.stop_propagation();
                                                            this.start_slider(
                                                                SliderId::Volume,
                                                                seg_f,
                                                                vol_w,
                                                                false,
                                                                ev,
                                                                cx,
                                                            );
                                                        }),
                                                    )
                                            })),
                                    )
                            }),
                    )
                    // Quick Seek + Loop Pill
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.0))
                            .child(
                                div()
                                    .id("wf-back-5s")
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .cursor_pointer()
                                    .child("-5s")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_seek_delta(-5.0, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("wf-fwd-5s")
                                    .px(px(8.0))
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .cursor_pointer()
                                    .child("+5s")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_seek_delta(5.0, cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("wf-loop-btn")
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(10.0))
                                    .border_1()
                                    .border_color(if self.loop_clip {
                                        ui.pill_active_bg
                                    } else {
                                        ui.border
                                    })
                                    .bg(if self.loop_clip {
                                        ui.pill_active_bg
                                    } else {
                                        ui.inset_bg
                                    })
                                    .text_color(if self.loop_clip {
                                        ui.pill_active_fg
                                    } else {
                                        ui.ink
                                    })
                                    .cursor_pointer()
                                    .child("Loop")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.on_toggle_loop_clip(cx);
                                    })),
                            ),
                    ),
            );

            // 3. Template / Preset Picker Island (Under Playback Bar — Tauri #presetIslandCard)
            let mut preset_card = div()
                .flex_shrink_0()
                .rounded(px(16.0))
                .bg(ui.card_bg)
                .border_1()
                .border_color(ui.border)
                .px(px(14.0))
                .py(px(10.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .id("hdr-preset-island")
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(div().text_color(ui.muted).child(self.tr("TEMPLATE / PRESET", "TEMPLATE / PRESET", "テンプレート / プリセット")))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .id("save-preset-btn")
                                        .text_color(ui.muted)
                                        .cursor_pointer()
                                        .child("Export JSON")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.on_save_preset(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("load-preset-btn")
                                        .text_color(ui.muted)
                                        .cursor_pointer()
                                        .child("Import JSON")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.on_load_preset(cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id("reset-preset-btn")
                                        .text_color(ui.danger_fg)
                                        .cursor_pointer()
                                        .child("Default")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.on_reset_preset(cx);
                                        })),
                                ),
                        ),
                );
            {
                preset_card = preset_card.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.0))
                        .children(
                            [
                                ("classic", "Kumori Classic (Warm)", rgb(0xF7F6F2), "pre-classic"),
                                ("midnight", "Midnight Rain (Lo-Fi)", rgb(0x131722), "pre-midnight"),
                                ("sakura", "Kyoto Sakura", rgb(0xFAF0F2), "pre-sakura"),
                            ]
                            .into_iter()
                            .map(|(key, lbl, dot, id)| {
                                div()
                                    .id(id)
                                    .flex_1()
                                    .py(px(6.0))
                                    .px(px(10.0))
                                    .rounded(px(10.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .w(px(10.0))
                                            .h(px(10.0))
                                            .rounded(px(999.0))
                                            .bg(dot)
                                            .border_1()
                                            .border_color(ui.muted),
                                    )
                                    .child(lbl)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_builtin_preset(key, cx);
                                    }))
                            }),
                        ),
                )
                // Save New User Preset Row
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("input-preset-name")
                                .flex_1()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(10.0))
                                .bg(ui.page_bg)
                                .border_1()
                                .border_color(if self.active_input == ActiveInput::PresetName {
                                    ui.ink
                                } else {
                                    ui.border
                                })
                                .text_color(if self.preset_name_input.is_empty()
                                    && self.active_input != ActiveInput::PresetName
                                {
                                    ui.muted
                                } else {
                                    ui.ink
                                })
                                .cursor_pointer()
                                .child(if self.active_input == ActiveInput::PresetName {
                                    format!("{}|", self.preset_name_input)
                                } else if self.preset_name_input.is_empty() {
                                    self.tr(
                                        "Nama preset baru (mis. Lo-Fi Dark)...",
                                        "New preset name (e.g. Lo-Fi Dark)...",
                                        "新しいプリセット名...",
                                    )
                                    .into()
                                } else {
                                    self.preset_name_input.clone()
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.active_input = ActiveInput::PresetName;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("save-user-preset-btn")
                                .px(px(14.0))
                                .py(px(5.0))
                                .rounded(px(10.0))
                                .bg(ui.pill_active_bg)
                                .text_color(ui.pill_active_fg)
                                .cursor_pointer()
                                .child(self.tr("Simpan", "Save", "保存"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.on_save_user_preset(cx);
                                })),
                        ),
                )
                // Saved User Presets List (direct Load & Delete)
                .children((!self.user_presets.is_empty()).then(|| {
                    let names = self.user_presets.clone();
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(6.0))
                        .children(names.into_iter().enumerate().map(|(i, name)| {
                            let load_name = name.clone();
                            let del_name = name.clone();
                            div()
                                .rounded(px(9.0))
                                .bg(ui.inset_bg)
                                .border_1()
                                .border_color(ui.border)
                                .px(px(8.0))
                                .py(px(4.0))
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(("upre-load", i))
                                        .cursor_pointer()
                                        .child(name)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.on_load_user_preset(&load_name, cx);
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("upre-del", i))
                                        .text_color(ui.danger_fg)
                                        .cursor_pointer()
                                        .child("×")
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.on_delete_user_preset(&del_name, cx);
                                        })),
                                )
                        }))
                }));
            }
            left_pane = left_pane.child(preset_card);
        } else {
            // Platform Context Preview Bar (YouTube / Shorts / Spotify)
            let mock_meta = match self.cover_mock {
                CoverMockPlatform::YouTube => "YouTube Feed • 16:9",
                CoverMockPlatform::Shorts => "YouTube Shorts • 9:16",
                CoverMockPlatform::Spotify => "Spotify Cover • 1:1",
            };
            let mock_title = if self.preset.song_title.trim().is_empty() {
                "Untitled".to_string()
            } else {
                self.preset.song_title.clone()
            };
            let mock_artist = if self.preset.artist_name.trim().is_empty() {
                "Kumori / くもり".to_string()
            } else {
                self.preset.artist_name.clone()
            };
            let mock_handle = self.handle.clone();
            let mock_badge = self.cover_badge.clone();

            let mini_thumb = |w_px: f32, h_px: f32, show_text: bool| {
                div()
                    .relative()
                    .overflow_hidden()
                    .w(px(w_px))
                    .h(px(h_px))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(ui.border)
                    .bg(canvas_bg)
                    .children(self.bg_image_path.clone().map(|p| {
                        img(p)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                    }))
                    .children((self.bg_image_path.is_some() && self.bg_dim > 0.5).then(|| {
                        div()
                            .absolute()
                            .inset_0()
                            .bg(if self.preset.dark_canvas {
                                rgb(0x14171C)
                            } else {
                                rgb(0xF7F6F2)
                            })
                            .opacity(self.bg_dim / 100.0)
                    }))
                    .child(
                        div()
                            .relative()
                            .size_full()
                            .p(px(6.0))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(2.0))
                            .when(show_text, |d| {
                                d.child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(primary)
                                        .child(mock_title.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(8.5))
                                        .text_color(accent)
                                        .child(mock_artist.clone()),
                                )
                                .children((self.show_tag && !mock_badge.is_empty()).then(|| {
                                    div()
                                        .mt(px(2.0))
                                        .px(px(6.0))
                                        .py(px(1.0))
                                        .rounded(px(999.0))
                                        .border_1()
                                        .border_color(accent)
                                        .text_size(px(7.5))
                                        .text_color(accent)
                                        .child(mock_badge.clone())
                                }))
                            }),
                    )
            };

            let mock_body = match self.cover_mock {
                CoverMockPlatform::YouTube => div()
                    .w(px(260.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(mini_thumb(260.0, 118.0, true))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .w(px(26.0))
                                    .h(px(26.0))
                                    .flex_shrink_0()
                                    .rounded(px(999.0))
                                    .bg(ui.inset_bg)
                                    .border_1()
                                    .border_color(ui.border)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child("K"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::BOLD)
                                            .child(mock_title.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(ui.muted)
                                            .child(format!("{mock_artist} • {mock_handle}")),
                                    ),
                            ),
                    ),
                CoverMockPlatform::Shorts => div()
                    .relative()
                    .w(px(96.0))
                    .h(px(154.0))
                    .rounded(px(14.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(ui.border)
                    .child(mini_thumb(96.0, 154.0, false))
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .p(px(6.0))
                            .bg(rgb(0x12151A))
                            .opacity(0.82)
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(9.5))
                                    .text_color(rgb(0xFFFFFF))
                                    .font_weight(FontWeight::BOLD)
                                    .child(mock_title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(8.5))
                                    .text_color(rgb(0xB0C4D8))
                                    .child(mock_artist.clone()),
                            ),
                    ),
                CoverMockPlatform::Spotify => div()
                    .w(px(300.0))
                    .p(px(10.0))
                    .rounded(px(12.0))
                    .bg(ui.card_bg)
                    .border_1()
                    .border_color(ui.border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(mini_thumb(74.0, 74.0, true))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child(mock_title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(ui.muted)
                                    .child(mock_artist.clone()),
                            )
                            .child(
                                div()
                                    .mt(px(4.0))
                                    .w_full()
                                    .h(px(4.0))
                                    .rounded(px(99.0))
                                    .bg(ui.border)
                                    .overflow_hidden()
                                    .child(div().h_full().w(relative(0.42)).bg(ui.ink)),
                            ),
                    ),
            };

            let mock_card = div()
                .flex_shrink_0()
                .rounded(px(16.0))
                .bg(ui.card_bg)
                .border_1()
                .border_color(ui.border)
                .px(px(14.0))
                .py(px(10.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().text_color(ui.muted).child(self.tr(
                                    "PREVIEW PLATFORM",
                                    "PLATFORM PREVIEW",
                                    "プラットフォームプレビュー",
                                )))
                                .child(div().text_size(px(11.0)).text_color(ui.muted).child(mock_meta)),
                        )
                        .child(
                            div()
                                .p(px(2.0))
                                .rounded(px(9.0))
                                .bg(ui.inset_bg)
                                .border_1()
                                .border_color(ui.border)
                                .flex()
                                .flex_row()
                                .gap(px(2.0))
                                .children(
                                    [
                                        (CoverMockPlatform::YouTube, "YouTube", "cmock-yt"),
                                        (CoverMockPlatform::Shorts, "Shorts", "cmock-sh"),
                                        (CoverMockPlatform::Spotify, "Spotify", "cmock-sp"),
                                    ]
                                    .into_iter()
                                    .map(|(m, lbl, id)| {
                                        let active = self.cover_mock == m;
                                        div()
                                            .id(id)
                                            .px(px(9.0))
                                            .py(px(2.0))
                                            .rounded(px(7.0))
                                            .bg(if active { ui.pill_active_bg } else { ui.inset_bg })
                                            .text_color(if active { ui.pill_active_fg } else { ui.muted })
                                            .cursor_pointer()
                                            .child(lbl)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cover_mock = m;
                                                cx.notify();
                                            }))
                                    }),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(164.0))
                        .rounded(px(12.0))
                        .bg(ui.inset_bg)
                        .border_1()
                        .border_color(ui.border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(mock_body),
                );

            left_pane = left_pane.child(mock_card);
        }

        // Root Container
        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(cx.listener(Self::on_canvas_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_canvas_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_canvas_mouse_up))
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(ui.page_bg)
            .text_color(ui.ink)
            .text_size(px(14.0 * self.ui_scale))
            // ==================== CUSTOM FRAMELESS TITLEBAR + TOP HEADER ====================
            .child({
                let tab_pop = spring_pop(self.bounce_tab_t);
                let active_tab_px = 12.0 + tab_pop * 3.0;
                #[cfg(target_os = "windows")]
                let is_max = self.win_is_maximized || window.is_maximized();
                #[cfg(not(target_os = "windows"))]
                let is_max = window.is_maximized();
                div()
                    .h(px(46.0))
                    .flex_shrink_0()
                    .pl(px(16.0))
                    .pr(px(8.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .bg(ui.card_bg)
                    .border_b_1()
                    .border_color(ui.border)
                    // Left: Title & Handle (Async Native Window Drag + Double-Click Maximize)
                    .child(
                        div()
                            .id("titlebar-drag-left")
                            .flex_1()
                            .h_full()
                            .overflow_hidden()
                            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_titlebar_mouse_down))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child("Kumori Studio Desktop")
                            .child(div().text_color(ui.muted).child("/ くもり"))
                            .child(div().text_color(ui.muted).opacity(0.75).child("@KumoriMusicWork")),
                    )
                    // Center: App Tab Bar (Visualizer Studio | Cover Art Studio) with Bouncy Pop
                    .child(
                        div()
                            .flex_shrink_0()
                            .p(px(3.0))
                            .rounded(px(10.0))
                            .bg(ui.inset_bg)
                            .border_1()
                            .border_color(ui.border)
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .id("tab-visualizer")
                                    .px(px(if !is_cover_tab { active_tab_px } else { 12.0 }))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(if !is_cover_tab {
                                        ui.pill_active_bg
                                    } else {
                                        ui.inset_bg
                                    })
                                    .text_color(if !is_cover_tab {
                                        ui.pill_active_fg
                                    } else {
                                        ui.muted
                                    })
                                    .hover(|s| s.opacity(0.88))
                                    .cursor_pointer()
                                    .child("Visualizer Studio")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.active_tab != AppTab::Visualizer {
                                            this.active_tab = AppTab::Visualizer;
                                            this.trigger_tab_bounce(cx);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .id("tab-cover")
                                    .px(px(if is_cover_tab { active_tab_px } else { 12.0 }))
                                    .py(px(4.0))
                                    .rounded(px(7.0))
                                    .bg(if is_cover_tab {
                                        ui.pill_active_bg
                                    } else {
                                        ui.inset_bg
                                    })
                                    .text_color(if is_cover_tab {
                                        ui.pill_active_fg
                                    } else {
                                        ui.muted
                                    })
                                    .hover(|s| s.opacity(0.88))
                                    .cursor_pointer()
                                    .child("Cover Art Studio")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.active_tab != AppTab::Cover {
                                            this.active_tab = AppTab::Cover;
                                            this.trigger_tab_bounce(cx);
                                            cx.notify();
                                        }
                                    })),
                            ),
                    )
                    // Right: Draggable Spacer + Status Pill + Open Folder + Lang + UI Scale + Theme + Windows Controls (_, □, ×)
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_end()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("titlebar-drag-right")
                                    .flex_1()
                                    .h_full()
                                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_titlebar_mouse_down)),
                            )
                            .child(
                                div()
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(ui.inset_bg)
                                    .overflow_hidden()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .w(px(6.0))
                                            .h(px(6.0))
                                            .rounded(px(999.0))
                                            .bg(if render_snap.active {
                                                rgb(0x52B788)
                                            } else {
                                                ui.muted
                                            }),
                                    )
                                    .child(self.status.clone()),
                            )
                            .children(self.last_export_path.is_some().then(|| {
                                div()
                                    .id("open-export-folder-btn")
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(ui.pill_active_bg)
                                    .text_color(ui.pill_active_fg)
                                    .hover(|s| s.opacity(0.88))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .child("Open Folder")
                                    .on_click(cx.listener(|this, _, _, _| {
                                        this.on_open_last_export();
                                    }))
                            }))
                            .child(
                                div()
                                    .id("lang-cycle-btn")
                                    .flex_shrink_0()
                                    .h(px(28.0))
                                    .px(px(9.0))
                                    .rounded(px(8.0))
                                    .bg(ui.inset_bg)
                                    .hover(|s| s.bg(ui.border))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .child(self.lang.code())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lang = this.lang.next();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("ui-scale-cycle-btn")
                                    .flex_shrink_0()
                                    .h(px(28.0))
                                    .px(px(9.0))
                                    .rounded(px(8.0))
                                    .bg(ui.inset_bg)
                                    .hover(|s| s.bg(ui.border))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .child(format!("UI {:.0}%", self.ui_scale * 100.0))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ui_scale = next_ui_scale(this.ui_scale);
                                        this.status = format!("UI Scale: {:.0}%", this.ui_scale * 100.0);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("ui-theme-toggle-btn")
                                    .flex_shrink_0()
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(8.0))
                                    .bg(ui.inset_bg)
                                    .hover(|s| s.bg(ui.border))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .child(if self.ui_dark {
                                        self.tr("Light Menu", "Light Menu", "ライトUI")
                                    } else {
                                        self.tr("Dark Menu", "Dark Menu", "ダークUI")
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.ui_dark = !this.ui_dark;
                                        this.trigger_stage_bounce(cx);
                                        cx.notify();
                                    })),
                            )
                            // Separator before Windows Caption Controls
                            .child(div().w(px(1.0)).h(px(18.0)).mx(px(2.0)).flex_shrink_0().bg(ui.border))
                            // Custom Windows Caption Buttons (_, □, ×) via async PostMessageW
                            .child(
                                div()
                                    .id("win-ctrl-min")
                                    .w(px(32.0))
                                    .h(px(28.0))
                                    .flex_shrink_0()
                                    .rounded(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(ui.muted)
                                    .hover(|s| s.bg(ui.inset_bg).text_color(ui.ink))
                                    .cursor_pointer()
                                    .child("─")
                                    .on_click(|_, window, _| {
                                        #[cfg(target_os = "windows")]
                                        if !minimize_native_window() {
                                            window.minimize_window();
                                        }
                                        #[cfg(not(target_os = "windows"))]
                                        window.minimize_window();
                                    }),
                            )
                            .child(
                                div()
                                    .id("win-ctrl-max")
                                    .w(px(32.0))
                                    .h(px(28.0))
                                    .flex_shrink_0()
                                    .rounded(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(ui.muted)
                                    .hover(|s| s.bg(ui.inset_bg).text_color(ui.ink))
                                    .cursor_pointer()
                                    .child(if is_max { "❐" } else { "□" })
                                    .on_click(|_, window, _| {
                                        #[cfg(target_os = "windows")]
                                        if !toggle_native_window_maximize() {
                                            window.zoom_window();
                                        }
                                        #[cfg(not(target_os = "windows"))]
                                        window.zoom_window();
                                    }),
                            )
                            .child(
                                div()
                                    .id("win-ctrl-close")
                                    .w(px(32.0))
                                    .h(px(28.0))
                                    .flex_shrink_0()
                                    .rounded(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_color(ui.muted)
                                    .hover(|s| s.bg(rgb(0xC42B1C)).text_color(rgb(0xFFFFFF)))
                                    .cursor_pointer()
                                    .child("×")
                                    .on_click(|_, window, _| {
                                        #[cfg(target_os = "windows")]
                                        if !close_native_window() {
                                            window.remove_window();
                                        }
                                        #[cfg(not(target_os = "windows"))]
                                        window.remove_window();
                                    }),
                            ),
                    )
            })
            // ==================== MAIN STUDIO WORKSPACE ====================
            .child({
                let tab_slide_y = (1.0 - ease_out_back(self.bounce_tab_t)) * 10.0;
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .gap(px(4.0))
                    .pt(px((14.0 + tab_slide_y).max(6.0)))
                    .px(px(14.0))
                    .pb(px(14.0))
                    .child(left_pane)
                    // Resizable Vertical Splitter (drag to resize right panel, right-click to reset)
                    .child(
                        div()
                            .id("pane-resizer-v")
                            .w(px(10.0))
                            .flex_shrink_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.resizing_sidebar = true;
                                this.resize_start_x = f32::from(ev.position.x);
                                this.resize_orig_w = this.sidebar_width;
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| {
                                this.sidebar_width = 376.0;
                                this.status = "Lebar panel direset ke default".into();
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(if self.resizing_sidebar { 4.0 } else { 3.0 }))
                                    .h(px(if self.resizing_sidebar { 76.0 } else { 48.0 }))
                                    .rounded(px(99.0))
                                    .bg(if self.resizing_sidebar { ui.muted } else { ui.border }),
                            ),
                    )
                    .child(right_pane)
            })
    }
}

#[cfg(target_os = "windows")]
static APP_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

#[cfg(target_os = "windows")]
fn resolve_app_hwnd() -> *mut std::ffi::c_void {
    use std::ffi::c_void;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumThreadWindows(
            dw_thread_id: u32,
            lpfn: unsafe extern "system" fn(*mut c_void, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetParent(h_wnd: *mut c_void) -> *mut c_void;
        fn IsWindow(h_wnd: *mut c_void) -> i32;
        fn IsWindowVisible(h_wnd: *mut c_void) -> i32;
    }

    let cached = APP_HWND.load(Ordering::Relaxed);
    if cached != 0 {
        let h = cached as *mut c_void;
        unsafe {
            if IsWindow(h) != 0 && IsWindowVisible(h) != 0 {
                return h;
            }
        }
        APP_HWND.store(0, Ordering::Relaxed);
    }

    unsafe extern "system" fn find_cb(hwnd: *mut c_void, l_param: isize) -> i32 {
        unsafe {
            if GetParent(hwnd).is_null() {
                let slot = &mut *(l_param as *mut isize);
                if *slot == 0 || IsWindowVisible(hwnd) != 0 {
                    *slot = hwnd as isize;
                    if IsWindowVisible(hwnd) != 0 {
                        return 0;
                    }
                }
            }
        }
        1
    }

    let mut found: isize = 0;
    unsafe {
        EnumThreadWindows(GetCurrentThreadId(), find_cb, &mut found as *mut isize as isize);
    }
    if found != 0 {
        APP_HWND.store(found, Ordering::Relaxed);
    }
    found as *mut c_void
}

#[cfg(target_os = "windows")]
fn is_left_mouse_down() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(v_key: i32) -> i16;
    }
    const VK_LBUTTON: i32 = 0x01;
    unsafe { (GetAsyncKeyState(VK_LBUTTON) as u16 & 0x8000) != 0 }
}

#[cfg(target_os = "windows")]
fn start_native_window_drag() {
    use std::ffi::c_void;
    use std::ptr::null_mut;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(lp_point: *mut Point) -> i32;
        fn GetWindowRect(h_wnd: *mut c_void, lp_rect: *mut Rect) -> i32;
        fn IsZoomed(h_wnd: *mut c_void) -> i32;
        fn ShowWindow(h_wnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn SetWindowPos(
            h_wnd: *mut c_void,
            h_wnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
        fn ReleaseCapture() -> i32;
        fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
    }

    // SC_MOVE (0xF010) | HTCAPTION (0x0002): enters native drag + Aero Snap directly
    // without touching the non-client double-click maximize/restore state machine.
    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_MOVE_CAPTION: usize = 0xF012;
    const SW_RESTORE: i32 = 9;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOZORDER: u32 = 0x0004;

    let hwnd = resolve_app_hwnd();
    if hwnd.is_null() {
        return;
    }

    unsafe {
        let mut pt = Point { x: 0, y: 0 };
        let has_pt = GetCursorPos(&mut pt) != 0;

        // Windows ignores SC_MOVE on a maximized window, so restore & anchor under cursor first.
        if IsZoomed(hwnd) != 0 {
            let mut max_r = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let had_max = GetWindowRect(hwnd, &mut max_r) != 0;
            let grab_frac = if has_pt && had_max && max_r.right > max_r.left {
                ((pt.x - max_r.left) as f32 / (max_r.right - max_r.left) as f32).clamp(0.15, 0.85)
            } else {
                0.5
            };
            ShowWindow(hwnd, SW_RESTORE);
            let mut res_r = Rect {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if has_pt && GetWindowRect(hwnd, &mut res_r) != 0 {
                let rw = (res_r.right - res_r.left).max(1);
                let new_x = pt.x - (rw as f32 * grab_frac).round() as i32;
                let new_y = if had_max {
                    (pt.y - 20).max(max_r.top)
                } else {
                    pt.y - 20
                };
                SetWindowPos(hwnd, null_mut(), new_x, new_y, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
            }
        }

        let lparam = if has_pt {
            (((pt.y as i16) as u16 as isize) << 16) | ((pt.x as i16) as u16 as isize)
        } else {
            0
        };
        ReleaseCapture();
        PostMessageW(hwnd, WM_SYSCOMMAND, SC_MOVE_CAPTION, lparam);
    }
}

#[cfg(target_os = "windows")]
fn toggle_native_window_maximize() -> bool {
    use std::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn IsZoomed(h_wnd: *mut c_void) -> i32;
        fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
    }

    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_MAXIMIZE: usize = 0xF030;
    const SC_RESTORE: usize = 0xF120;

    let hwnd = resolve_app_hwnd();
    if hwnd.is_null() {
        return false;
    }
    unsafe {
        let cmd = if IsZoomed(hwnd) != 0 {
            SC_RESTORE
        } else {
            SC_MAXIMIZE
        };
        PostMessageW(hwnd, WM_SYSCOMMAND, cmd, 0) != 0
    }
}

#[cfg(target_os = "windows")]
fn minimize_native_window() -> bool {
    use std::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
    }

    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_MINIMIZE: usize = 0xF020;

    let hwnd = resolve_app_hwnd();
    if hwnd.is_null() {
        return false;
    }
    unsafe { PostMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE, 0) != 0 }
}

#[cfg(target_os = "windows")]
fn close_native_window() -> bool {
    use std::ffi::c_void;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
    }

    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_CLOSE: usize = 0xF060;

    let hwnd = resolve_app_hwnd();
    if hwnd.is_null() {
        return false;
    }
    unsafe { PostMessageW(hwnd, WM_SYSCOMMAND, SC_CLOSE, 0) != 0 }
}

#[cfg(target_os = "windows")]
fn query_native_window_metrics() -> Option<(i32, i32, bool, bool, f32)> {
    use std::ffi::c_void;

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetClientRect(h_wnd: *mut c_void, lp_rect: *mut Rect) -> i32;
        fn IsZoomed(h_wnd: *mut c_void) -> i32;
        fn IsIconic(h_wnd: *mut c_void) -> i32;
        fn GetDpiForWindow(h_wnd: *mut c_void) -> u32;
    }

    let hwnd = resolve_app_hwnd();
    if hwnd.is_null() {
        return None;
    }

    unsafe {
        let mut r = Rect {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(hwnd, &mut r) == 0 {
            return None;
        }
        let dpi = GetDpiForWindow(hwnd);
        let dpi_scale = if dpi >= 48 { dpi as f32 / 96.0 } else { 1.0 };
        Some((
            (r.right - r.left).max(0),
            (r.bottom - r.top).max(0),
            IsZoomed(hwnd) != 0,
            IsIconic(hwnd) != 0,
            dpi_scale,
        ))
    }
}

#[cfg(target_os = "windows")]
fn force_native_repaint() {
    use std::ffi::c_void;
    use std::ptr::null;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn InvalidateRect(h_wnd: *mut c_void, lp_rect: *const c_void, b_erase: i32) -> i32;
    }

    let hwnd = resolve_app_hwnd();
    if !hwnd.is_null() {
        unsafe {
            InvalidateRect(hwnd, null(), 0);
        }
    }
}

#[cfg(target_os = "windows")]
fn sync_native_window_size(cw: i32, ch: i32, zoomed: bool, kick_frame: bool) {
    use std::ffi::c_void;
    use std::ptr::null;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
        fn InvalidateRect(h_wnd: *mut c_void, lp_rect: *const c_void, b_erase: i32) -> i32;
        fn SetWindowPos(
            h_wnd: *mut c_void,
            h_wnd_insert_after: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
    }

    const WM_SIZE: u32 = 0x0005;
    const SIZE_RESTORED: usize = 0;
    const SIZE_MAXIMIZED: usize = 2;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOZORDER: u32 = 0x0004;
    const SWP_NOACTIVATE: u32 = 0x0010;
    const SWP_FRAMECHANGED: u32 = 0x0020;

    let hwnd = resolve_app_hwnd();
    if hwnd.is_null() || cw <= 0 || ch <= 0 {
        return;
    }

    let size_type = if zoomed { SIZE_MAXIMIZED } else { SIZE_RESTORED };
    let lparam = (((ch as u16) as isize) << 16) | ((cw as u16) as isize);

    unsafe {
        if kick_frame {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
        PostMessageW(hwnd, WM_SIZE, size_type, lparam);
        InvalidateRect(hwnd, null(), 0);
    }
}

#[cfg(target_os = "windows")]
fn apply_windows_app_icon() {
    use std::ffi::c_void;
    use std::ptr::null;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadId() -> u32;
        fn GetModuleHandleW(lp_module_name: *const u16) -> *mut c_void;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn LoadImageW(
            h_inst: *mut c_void,
            name: *const u16,
            r#type: u32,
            cx: i32,
            cy: i32,
            fu_load: u32,
        ) -> *mut c_void;
        fn EnumThreadWindows(
            dw_thread_id: u32,
            lpfn: unsafe extern "system" fn(*mut c_void, isize) -> i32,
            l_param: isize,
        ) -> i32;
        fn GetParent(h_wnd: *mut c_void) -> *mut c_void;
        fn IsWindowVisible(h_wnd: *mut c_void) -> i32;
        fn SendMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> isize;
    }

    struct Icons {
        big: isize,
        small: isize,
    }

    unsafe extern "system" fn enum_cb(hwnd: *mut c_void, l_param: isize) -> i32 {
        const WM_SETICON: u32 = 0x0080;
        const ICON_SMALL: usize = 0;
        const ICON_BIG: usize = 1;
        unsafe {
            if GetParent(hwnd).is_null()
                && IsWindowVisible(hwnd) != 0
                && APP_HWND.load(Ordering::Relaxed) == 0
            {
                APP_HWND.store(hwnd as isize, Ordering::Relaxed);
            }
            let icons = &*(l_param as *const Icons);
            if icons.big != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_BIG, icons.big);
            }
            if icons.small != 0 {
                SendMessageW(hwnd, WM_SETICON, ICON_SMALL, icons.small);
            }
        }
        1
    }

    const IMAGE_ICON: u32 = 1;
    const LR_DEFAULTSIZE: u32 = 0x0040;
    const LR_SHARED: u32 = 0x8000;

    unsafe {
        let hinst = GetModuleHandleW(null());
        let big = LoadImageW(
            hinst,
            1 as *const u16,
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        ) as isize;
        let small = LoadImageW(hinst, 1 as *const u16, IMAGE_ICON, 16, 16, LR_SHARED) as isize;
        if big != 0 || small != 0 {
            let icons = Icons { big, small };
            EnumThreadWindows(GetCurrentThreadId(), enum_cb, &icons as *const Icons as isize);
        }
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1440.0), px(880.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Kumori Studio Desktop".into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| KumoriStudioApp::new(cx));
                view.read(cx).focus_handle.focus(window);
                view
            },
        )
        .unwrap();

        #[cfg(target_os = "windows")]
        apply_windows_app_icon();
    });
}
