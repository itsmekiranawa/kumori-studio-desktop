use audio_engine::{DecodedAudio, SpectrumAnalyzer};
use core_state::Preset;
use image::{DynamicImage, RgbaImage};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use tiny_skia::{Color, FillRule, GradientStop, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualizerStyle {
    Bars,
    Wave,
    Circle,
}

impl Default for VisualizerStyle {
    fn default() -> Self {
        Self::Bars
    }
}

#[derive(Clone, Debug)]
pub struct RenderExtras {
    pub style: VisualizerStyle,
    pub show_logo: bool,
    pub logo_x: f32,
    pub logo_y: f32,
    pub logo_scale: f32,
    pub title_x: f32,
    pub title_y: f32,
    pub title_scale: f32,
    pub show_tag: bool,
    pub tag_pill: bool,
    pub show_vignette: bool,
    pub handle: String,
    pub tag_x: f32,
    pub tag_y: f32,
    pub tag_scale: f32,
    pub tag_color: Option<String>,
    pub show_motifs: bool,
    pub motif_scale: f32,
    pub font_family: String,
    pub text_bold: bool,
    pub text_italic: bool,
    pub text_stroke: bool,
    pub text_glow: bool,
    pub text_shadow: bool,
    pub text_spacing: f32,
    pub fx_power: f32,
    pub bg_blur: f32,
    pub bg_dim: f32,
    pub io_blur: f32,
    pub intro_enabled: bool,
    pub intro_duration: f32,
    pub outro_enabled: bool,
    pub outro_duration: f32,
    pub io_alpha: f32,
    pub phase: f32,
}

impl Default for RenderExtras {
    fn default() -> Self {
        Self {
            style: VisualizerStyle::Bars,
            show_logo: true,
            logo_x: 0.5,
            logo_y: 0.22,
            logo_scale: 1.0,
            title_x: 0.5,
            title_y: 0.38,
            title_scale: 1.0,
            show_tag: true,
            tag_pill: false,
            show_vignette: false,
            handle: "@KumoriMusicWork".into(),
            tag_x: 0.5,
            tag_y: 0.91,
            tag_scale: 1.0,
            tag_color: None,
            show_motifs: true,
            motif_scale: 1.0,
            font_family: "default".into(),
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
            intro_enabled: false,
            intro_duration: 3.0,
            outro_enabled: false,
            outro_duration: 3.5,
            io_alpha: 0.0,
            phase: 0.0,
        }
    }
}

fn ease_in_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) * 0.5
    }
}

pub fn compute_intro_outro_alpha(
    time_sec: f32,
    duration_sec: f32,
    intro_enabled: bool,
    intro_duration: f32,
    outro_enabled: bool,
    outro_duration: f32,
) -> f32 {
    if intro_enabled && intro_duration > 0.05 && time_sec < intro_duration {
        let fade_in = (intro_duration * 0.28).min(0.65).max(0.05);
        let fade_out_start = (intro_duration - (intro_duration * 0.38).min(1.1)).max(fade_in);
        if time_sec < fade_in {
            return ease_in_out_cubic(time_sec / fade_in);
        } else if time_sec > fade_out_start {
            return 1.0
                - ease_in_out_cubic(
                    (time_sec - fade_out_start) / (intro_duration - fade_out_start).max(0.05),
                );
        }
        return 1.0;
    }

    if outro_enabled
        && outro_duration > 0.05
        && duration_sec > outro_duration
        && time_sec > duration_sec - outro_duration
    {
        let local_t = time_sec - (duration_sec - outro_duration);
        let fade_in = (outro_duration * 0.38).min(1.1).max(0.05);
        let fade_out_start = (outro_duration - (outro_duration * 0.28).min(0.85)).max(fade_in);
        if local_t < fade_in {
            return ease_in_out_cubic(local_t / fade_in);
        } else if local_t > fade_out_start {
            return 1.0
                - ease_in_out_cubic(
                    (local_t - fade_out_start) / (outro_duration - fade_out_start).max(0.05),
                );
        }
        return 1.0;
    }

    0.0
}

pub fn resolve_dimensions(ratio: &str, resolution: u32) -> (u32, u32) {
    let base = resolution.max(480);
    let (w, h) = match ratio {
        "9:16" => (base, ((base as f32 * 16.0) / 9.0).round() as u32),
        "1:1" => (base, base),
        _ => (((base as f32 * 16.0) / 9.0).round() as u32, base),
    };
    (w & !1, h & !1)
}

pub fn parse_hex_color(hex: &str, fallback: Color) -> Color {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return fallback;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok();
    let g = u8::from_str_radix(&h[2..4], 16).ok();
    let b = u8::from_str_radix(&h[4..6], 16).ok();
    match (r, g, b) {
        (Some(r), Some(g), Some(b)) => Color::from_rgba8(r, g, b, 255),
        _ => fallback,
    }
}

fn parse_hex_rgb(hex: &str, fallback: [u8; 3]) -> [u8; 3] {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return fallback;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok();
    let g = u8::from_str_radix(&h[2..4], 16).ok();
    let b = u8::from_str_radix(&h[4..6], 16).ok();
    match (r, g, b) {
        (Some(r), Some(g), Some(b)) => [r, g, b],
        _ => fallback,
    }
}

/// Load gambar background dan resize cover-fit (premultiplied RGBA) untuk tiny-skia.
pub fn load_bg_pixmap(path: &Path, width: u32, height: u32) -> Result<Pixmap, String> {
    let img = image::open(path)
        .map_err(|e| format!("Gagal buka background: {e}"))?
        .resize_to_fill(width, height, image::imageops::FilterType::Lanczos3)
        .to_rgba8();

    let mut data = img.into_raw();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u16;
        px[0] = ((px[0] as u16 * a) / 255) as u8;
        px[1] = ((px[1] as u16 * a) / 255) as u8;
        px[2] = ((px[2] as u16 * a) / 255) as u8;
    }

    let size = tiny_skia::IntSize::from_wh(width, height).ok_or("Dimensi tidak valid")?;
    Pixmap::from_vec(data, size).ok_or_else(|| "Gagal membuat Pixmap background".into())
}

/// Load gambar logo/watermark (PNG transparan) dengan menjaga rasio aspek (premultiplied RGBA).
pub fn load_logo_pixmap(path: &Path, max_dim: u32) -> Result<Pixmap, String> {
    let img = image::open(path)
        .map_err(|e| format!("Gagal buka logo: {e}"))?
        .resize(
            max_dim.max(24),
            max_dim.max(24),
            image::imageops::FilterType::Lanczos3,
        )
        .to_rgba8();

    let (w, h) = img.dimensions();
    let mut data = img.into_raw();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u16;
        px[0] = ((px[0] as u16 * a) / 255) as u8;
        px[1] = ((px[1] as u16 * a) / 255) as u8;
        px[2] = ((px[2] as u16 * a) / 255) as u8;
    }

    let size = tiny_skia::IntSize::from_wh(w, h).ok_or("Dimensi logo tidak valid")?;
    Pixmap::from_vec(data, size).ok_or_else(|| "Gagal membuat Pixmap logo".into())
}

struct FontPair {
    primary: fontdue::Font,
    cjk: Option<fontdue::Font>,
}

fn load_font_from_candidates(candidates: &[&str]) -> Option<fontdue::Font> {
    let local_fonts = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .map(|p| p.join("Microsoft").join("Windows").join("Fonts"));
    let exe_fonts = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("fonts")));

    for cand in candidates {
        let p = Path::new(cand);
        if p.is_absolute() {
            if let Ok(bytes) = std::fs::read(p) {
                if let Ok(f) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()) {
                    return Some(f);
                }
            }
        } else {
            // 1. Check ./assets/fonts and <exe>/fonts
            for base in [
                Some(std::path::PathBuf::from("assets").join("fonts")),
                exe_fonts.clone(),
                local_fonts.clone(),
                Some(std::path::PathBuf::from(r"C:\Windows\Fonts")),
            ]
            .into_iter()
            .flatten()
            {
                let fp = base.join(cand);
                if let Ok(bytes) = std::fs::read(&fp) {
                    if let Ok(f) =
                        fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
                    {
                        return Some(f);
                    }
                }
            }
        }
    }
    None
}

fn load_fonts_for(family: &str) -> Option<&'static FontPair> {
    use std::collections::HashMap;
    use std::sync::Mutex;

    static CACHE: OnceLock<Mutex<HashMap<String, &'static FontPair>>> = OnceLock::new();
    let key = family.to_ascii_lowercase();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(map) = cache.lock() {
        if let Some(&pair) = map.get(&key) {
            return Some(pair);
        }
    }

    let primary_candidates: &[&str] = match key.as_str() {
        "monograph" => &[
            "Monograph-Regular.ttf",
            "Monograph.ttf",
            "Monograph-Medium.ttf",
            "CascadiaMono.ttf",
            "consola.ttf",
            "segoeui.ttf",
        ],
        "jetbrains" => &[
            "JetBrainsMono-Regular.ttf",
            "JetBrainsMonoNL-Regular.ttf",
            "JetBrainsMono-Medium.ttf",
            "consola.ttf",
            "segoeui.ttf",
        ],
        "iosevka" => &[
            "Iosevka-Regular.ttf",
            "iosevka-regular.ttf",
            "IosevkaFixed-Regular.ttf",
            "cour.ttf",
            "consola.ttf",
            "segoeui.ttf",
        ],
        "shippori" => &[
            "ShipporiMincho-Regular.ttf",
            "ShipporiMincho-Medium.ttf",
            "georgia.ttf",
            "times.ttf",
            "yumin.ttf",
            "segoeui.ttf",
        ],
        "zenmaru" => &[
            "ZenMaruGothic-Regular.ttf",
            "ZenMaruGothic-Medium.ttf",
            "trebuc.ttf",
            "verdana.ttf",
            "meiryo.ttc",
            "segoeui.ttf",
        ],
        _ => &[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ],
    };

    let primary = load_font_from_candidates(primary_candidates).or_else(|| {
        load_font_from_candidates(&[
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            "/System/Library/Fonts/Helvetica.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ])
    })?;

    let cjk = load_font_from_candidates(&[
        r"C:\Windows\Fonts\YuGothR.ttc",
        r"C:\Windows\Fonts\meiryo.ttc",
        r"C:\Windows\Fonts\msgothic.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ]);

    let leaked: &'static FontPair = Box::leak(Box::new(FontPair { primary, cjk }));
    if let Ok(mut map) = cache.lock() {
        map.insert(key, leaked);
    }
    Some(leaked)
}

/// Gambar logo vektor awan + not musik bawaan Kumori (64x48 viewBox).
fn draw_vector_cloud_logo(
    pixmap: &mut Pixmap,
    cx: f32,
    cy: f32,
    scale: f32,
    primary: Color,
    accent: Color,
) {
    let tf = Transform::from_translate(-32.0, -24.0)
        .post_scale(scale, scale)
        .post_translate(cx, cy);

    let stroke_primary = Stroke {
        width: 3.2,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };

    // Cloud silhouette
    let mut cloud = PathBuilder::new();
    cloud.move_to(18.0, 38.0);
    cloud.line_to(44.0, 38.0);
    cloud.cubic_to(50.6274, 38.0, 56.0, 32.6274, 56.0, 26.0);
    cloud.cubic_to(56.0, 20.1, 51.7, 15.2, 46.0, 14.2);
    cloud.cubic_to(44.2, 8.9, 39.2, 5.0, 33.2, 5.0);
    cloud.cubic_to(25.9, 5.0, 20.0, 10.9, 20.0, 18.2);
    cloud.cubic_to(20.0, 18.7, 20.0, 19.2, 20.1, 19.7);
    cloud.cubic_to(14.4, 20.4, 10.0, 25.2, 10.0, 31.0);
    cloud.cubic_to(10.0, 34.9, 13.6, 38.0, 18.0, 38.0);
    cloud.close();
    if let Some(path) = cloud.finish() {
        let mut paint = Paint::default();
        paint.set_color(primary);
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke_primary, tf, None);
    }

    // Eighth note stem & flag
    let mut note = PathBuilder::new();
    note.move_to(36.0, 30.0);
    note.line_to(36.0, 11.0);
    note.line_to(46.0, 15.0);
    if let Some(path) = note.finish() {
        let mut paint = Paint::default();
        paint.set_color(primary);
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke_primary, tf, None);
    }

    // Note head circle
    if let Some(path) = PathBuilder::from_circle(32.5, 30.0, 4.0) {
        let mut paint = Paint::default();
        paint.set_color(primary);
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, tf, None);
    }

    // Subtle accent curve
    let mut curve = PathBuilder::new();
    curve.move_to(24.0, 38.0);
    curve.line_to(34.0, 38.0);
    curve.cubic_to(38.0, 38.0, 41.0, 35.5, 42.5, 32.5);
    if let Some(path) = curve.finish() {
        let mut paint = Paint::default();
        paint.set_color(accent);
        paint.anti_alias = true;
        pixmap.stroke_path(&path, &paint, &stroke_primary, tf, None);
    }
}

/// 4 hiasan sudut khas Jepang (kasumi cloud-line motifs) yang merespons bass.
fn draw_japanese_motifs(
    pixmap: &mut Pixmap,
    w: f32,
    h: f32,
    ratio: &str,
    accent: Color,
    mist: Color,
    bass: f32,
    phase: f32,
    res_scale: f32,
    motif_scale: f32,
) {
    let drift = (phase * 0.4).sin() * 14.0 * res_scale;
    let sway = bass * 10.0 * res_scale;
    let ratio_mul = if ratio == "9:16" { 0.72 } else { 1.0 };
    let m_scale = motif_scale * res_scale;

    let motifs = [
        (0.11_f32, 0.20_f32, 1.0_f32, 140.0_f32, 0.9_f32, -0.25_f32, true),
        (0.10, 0.78, 1.0, 110.0, -0.6, 0.30, false),
        (0.89, 0.24, -1.0, 120.0, -0.9, 0.25, false),
        (0.90, 0.80, -1.0, 145.0, 0.7, -0.30, true),
    ];

    for (nx, ny, dir, base_w, drift_mul, sway_mul, use_accent) in motifs {
        let width = base_w * ratio_mul * m_scale;
        let gap_y = 12.0 * m_scale;
        let cx = nx * w + drift * drift_mul;
        let cy = ny * h + sway * sway_mul;
        let x_start = cx - (width * 0.5) * dir;
        let x_end = cx + (width * 0.5) * dir;

        let col = if use_accent { accent } else { mist };
        let stroke = Stroke {
            width: (2.0 * m_scale).max(1.5),
            line_cap: LineCap::Round,
            ..Default::default()
        };

        let mut paint = Paint::default();
        paint.set_color(col);
        paint.anti_alias = true;

        // Main stroke
        let mut pb = PathBuilder::new();
        pb.move_to(x_start, cy - gap_y * 0.5);
        pb.line_to(x_end - dir * (16.0 * m_scale), cy - gap_y * 0.5);
        if let Some(path) = pb.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }

        // Tip dot
        if let Some(dot) = PathBuilder::from_circle(
            x_end - dir * (4.0 * m_scale),
            cy - gap_y * 0.5,
            (2.4 * m_scale).max(1.5),
        ) {
            pixmap.fill_path(&dot, &paint, FillRule::Winding, Transform::identity(), None);
        }

        // Secondary offset line
        let mut pb2 = PathBuilder::new();
        pb2.move_to(x_start + dir * (width * 0.24), cy + gap_y * 0.5);
        pb2.line_to(x_end, cy + gap_y * 0.5);
        if let Some(path) = pb2.finish() {
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}

fn blit_glyphs(
    pixmap: &mut Pixmap,
    glyphs: &[(fontdue::Metrics, Vec<u8>)],
    start_x: f32,
    base_y: f32,
    spacing: f32,
    color: [u8; 3],
    opacity: f32,
    dx: i32,
    dy: i32,
) {
    let pw = pixmap.width() as i32;
    let ph = pixmap.height() as i32;
    let data = pixmap.data_mut();
    let mut pen_x = start_x;

    for (metrics, bitmap) in glyphs {
        let gx = (pen_x + metrics.xmin as f32).round() as i32 + dx;
        let gy = (base_y - metrics.height as f32 - metrics.ymin as f32).round() as i32 + dy;

        for y in 0..metrics.height {
            let py = gy + y as i32;
            if py < 0 || py >= ph {
                continue;
            }
            for x in 0..metrics.width {
                let px = gx + x as i32;
                if px < 0 || px >= pw {
                    continue;
                }
                let alpha = (bitmap[y * metrics.width + x] as f32 / 255.0) * opacity;
                if alpha <= 0.0 {
                    continue;
                }
                let idx = ((py * pw + px) * 4) as usize;
                let inv = 1.0 - alpha;
                data[idx] = (color[0] as f32 * alpha + data[idx] as f32 * inv) as u8;
                data[idx + 1] = (color[1] as f32 * alpha + data[idx + 1] as f32 * inv) as u8;
                data[idx + 2] = (color[2] as f32 * alpha + data[idx + 2] as f32 * inv) as u8;
                data[idx + 3] = 255;
            }
        }
        pen_x += metrics.advance_width + spacing;
    }
}

fn draw_centered_text(
    pixmap: &mut Pixmap,
    fonts: &FontPair,
    text: &str,
    size: f32,
    cx: f32,
    cy: f32,
    color: [u8; 3],
    opacity: f32,
    extras: &RenderExtras,
    res_scale: f32,
) {
    if text.is_empty() || opacity <= 0.01 {
        return;
    }
    let spacing = extras.text_spacing * res_scale;
    let glyphs: Vec<_> = text
        .chars()
        .map(|ch| {
            let font = if fonts.primary.lookup_glyph_index(ch) != 0 {
                &fonts.primary
            } else {
                fonts.cjk.as_ref().unwrap_or(&fonts.primary)
            };
            font.rasterize(ch, size)
        })
        .collect();

    let total_w: f32 = glyphs.iter().map(|(m, _)| m.advance_width).sum::<f32>()
        + spacing * glyphs.len().saturating_sub(1) as f32;
    let start_x = cx - total_w * 0.5;
    let base_y = cy + size * 0.35;

    // Shadow pass
    if extras.text_shadow {
        let off = ((extras.fx_power * 0.18 * res_scale).round() as i32).max(2);
        blit_glyphs(pixmap, &glyphs, start_x, base_y, spacing, [10, 12, 16], opacity * 0.45, off, off);
    }

    // Glow pass
    if extras.text_glow {
        let r = ((extras.fx_power * 0.14 * res_scale).round() as i32).max(2);
        let glow_rgb = [141, 162, 181];
        for (ox, oy) in [(-r, 0), (r, 0), (0, -r), (0, r)] {
            blit_glyphs(pixmap, &glyphs, start_x, base_y, spacing, glow_rgb, opacity * 0.35, ox, oy);
        }
    }

    // Stroke pass
    if extras.text_stroke {
        let s = (1.5 * res_scale).round().max(1.0) as i32;
        for (ox, oy) in [(-s, 0), (s, 0), (0, -s), (0, s)] {
            blit_glyphs(pixmap, &glyphs, start_x, base_y, spacing, [20, 23, 28], opacity * 0.9, ox, oy);
        }
    }

    // Main glyph pass (+ faux-bold if enabled)
    blit_glyphs(pixmap, &glyphs, start_x, base_y, spacing, color, opacity, 0, 0);
    if extras.text_bold {
        blit_glyphs(pixmap, &glyphs, start_x, base_y, spacing, color, opacity * 0.85, 1, 0);
    }
}

/// Render 1 frame visualizer menjadi buffer RGBA (dipakai untuk live preview & export).
pub fn render_frame_rgba(
    preset: &Preset,
    bars: &[f32],
    progress: f32,
    width: u32,
    height: u32,
    bg_pixmap: Option<&Pixmap>,
    logo_pixmap: Option<&Pixmap>,
    extras: &RenderExtras,
) -> Result<Vec<u8>, String> {
    let mut pixmap = if let Some(bg) = bg_pixmap {
        bg.clone()
    } else {
        let mut p = Pixmap::new(width, height).ok_or("Gagal membuat Pixmap")?;
        let bg = parse_hex_color(&preset.bg_color, Color::from_rgba8(247, 246, 242, 255));
        p.fill(bg);
        p
    };
    let w = width as f32;
    let h = height as f32;

    if bg_pixmap.is_some() && extras.bg_dim > 0.5 {
        let dim_a = ((extras.bg_dim.clamp(0.0, 80.0) / 100.0) * 255.0).round() as u8;
        let dim_col = if preset.dark_canvas {
            Color::from_rgba8(20, 23, 28, dim_a)
        } else {
            Color::from_rgba8(247, 246, 242, dim_a)
        };
        if let Some(full_rect) = Rect::from_xywh(0.0, 0.0, w, h) {
            let mut pb = PathBuilder::new();
            pb.push_rect(full_rect);
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(dim_col);
                pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }
    let min_dim = w.min(h);
    let res_scale = min_dim / 1080.0;

    let primary = if preset.dark_canvas {
        Color::from_rgba8(247, 246, 242, 255)
    } else {
        Color::from_rgba8(36, 41, 51, 255)
    };
    let accent = if preset.dark_canvas {
        Color::from_rgba8(176, 196, 216, 255)
    } else {
        Color::from_rgba8(127, 149, 170, 255)
    };
    let mist = if preset.dark_canvas {
        Color::from_rgba8(247, 246, 242, 52)
    } else {
        Color::from_rgba8(221, 227, 232, 255)
    };

    // 1c. Subtle Vignette (Cover Art Studio)
    if extras.show_vignette {
        let edge_col = if preset.dark_canvas {
            Color::from_rgba8(0, 0, 0, 128)
        } else {
            Color::from_rgba8(43, 48, 58, 44)
        };
        let stops = vec![
            GradientStop::new(0.0, Color::from_rgba8(0, 0, 0, 0)),
            GradientStop::new(0.55, Color::from_rgba8(0, 0, 0, 0)),
            GradientStop::new(1.0, edge_col),
        ];
        let radius = w.max(h) * 0.72;
        if let (Some(shader), Some(full_rect)) = (
            RadialGradient::new(
                Point::from_xy(w * 0.5, h * 0.5),
                Point::from_xy(w * 0.5, h * 0.5),
                radius,
                stops,
                SpreadMode::Pad,
                Transform::identity(),
            ),
            Rect::from_xywh(0.0, 0.0, w, h),
        ) {
            let mut pb = PathBuilder::new();
            pb.push_rect(full_rect);
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.shader = shader;
                pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }

    // 2. Editorial Frame
    if preset.show_frame {
        let inset = (42.0 * res_scale).round();
        if let Some(rect) = Rect::from_xywh(inset, inset, w - inset * 2.0, h - inset * 2.0) {
            let mut pb = PathBuilder::new();
            pb.push_rect(rect);
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(mist);
                let stroke = Stroke {
                    width: (1.4 * res_scale).max(1.0),
                    ..Default::default()
                };
                pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        }
    }

    // 2b. 4 Japanese Cloud-Line Motifs (Hiasan Sudut)
    if extras.show_motifs {
        let bass = if !bars.is_empty() {
            let n = bars.len().min(4);
            bars[..n].iter().sum::<f32>() / n as f32
        } else {
            0.0
        };
        draw_japanese_motifs(
            &mut pixmap,
            w,
            h,
            &preset.ratio,
            accent,
            mist,
            bass,
            extras.phase,
            res_scale,
            extras.motif_scale,
        );
    }

    // 3. Visualizer Layer (Bars / Wave / Circle)
    if preset.visible.visualizer && !bars.is_empty() {
        let vis = &preset.layout.visualizer;
        let vis_cx = vis.x * w;
        let vis_cy = vis.y * h;

        let vis_primary = preset
            .custom_colors
            .visualizer
            .as_deref()
            .map(|c| parse_hex_color(c, primary))
            .unwrap_or(primary);
        let vis_accent = preset
            .custom_colors
            .visualizer
            .as_deref()
            .map(|c| parse_hex_color(c, accent))
            .unwrap_or(accent);

        match extras.style {
            VisualizerStyle::Bars => {
                let total_w = w * (preset.wave_width as f32 / 100.0) * vis.scale;
                let half_bars = bars.len();
                let step = total_w / (half_bars as f32 * 2.0);
                let bar_w = (step * 0.32 * preset.wave_thickness).max(2.0);
                let max_bar_h = min_dim * 0.145 * vis.scale;

                let stroke = Stroke {
                    width: bar_w,
                    line_cap: LineCap::Round,
                    ..Default::default()
                };

                for (i, &val) in bars.iter().enumerate() {
                    let bar_h = 5.0 * res_scale + val.clamp(0.0, 1.5) * max_bar_h;
                    let offset = (i as f32 + 0.5) * step;
                    let mut paint = Paint::default();
                    paint.set_color(if i % 3 == 0 { vis_accent } else { vis_primary });
                    paint.anti_alias = true;

                    for sign in [-1.0_f32, 1.0_f32] {
                        let x = vis_cx + sign * offset;
                        let mut pb = PathBuilder::new();
                        pb.move_to(x, vis_cy - bar_h * 0.5);
                        pb.line_to(x, vis_cy + bar_h * 0.5);
                        if let Some(path) = pb.finish() {
                            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                        }
                    }
                }
            }
            VisualizerStyle::Wave => {
                let wave_w = w * (preset.wave_width as f32 / 100.0) * vis.scale;
                let start_x = vis_cx - wave_w * 0.5;
                let amp = min_dim * 0.11 * vis.scale;
                let points = 96usize;

                let draw_wave = |pixmap: &mut Pixmap, color: Color, line_w: f32, phase_shift: f32, scale_amp: f32| {
                    let mut pb = PathBuilder::new();
                    for i in 0..=points {
                        let t = i as f32 / points as f32;
                        let x = start_x + t * wave_w;
                        let env = (t * std::f32::consts::PI).sin();
                        let sym = (t - 0.5).abs() * 2.0;
                        let b_idx = ((sym * (bars.len().saturating_sub(1)) as f32).round() as usize)
                            .min(bars.len().saturating_sub(1));
                        let energy = bars[b_idx].clamp(0.0, 1.5);
                        let osc = (t * std::f32::consts::PI * 6.0 + extras.phase * 3.0 + phase_shift).sin();
                        let y = vis_cy + osc * (6.0 * res_scale + energy * amp * scale_amp) * env;
                        if i == 0 {
                            pb.move_to(x, y);
                        } else {
                            pb.line_to(x, y);
                        }
                    }
                    if let Some(path) = pb.finish() {
                        let mut paint = Paint::default();
                        paint.set_color(color);
                        paint.anti_alias = true;
                        let stroke = Stroke {
                            width: (line_w * res_scale * preset.wave_thickness).max(1.5),
                            line_cap: LineCap::Round,
                            line_join: LineJoin::Round,
                            ..Default::default()
                        };
                        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                };

                draw_wave(&mut pixmap, vis_accent, 2.8, 1.35, 0.72);
                draw_wave(&mut pixmap, vis_primary, 3.8, 0.0, 1.0);
            }
            VisualizerStyle::Circle => {
                let base_r = min_dim * if preset.ratio == "9:16" { 0.16 } else { 0.18 } * vis.scale;
                let max_bar_len = min_dim * 0.11 * vis.scale;
                let bars_count = 64usize;

                if let Some(ring_path) = PathBuilder::from_circle(vis_cx, vis_cy, (base_r - 8.0 * res_scale).max(8.0)) {
                    let mut ring_paint = Paint::default();
                    ring_paint.set_color(mist);
                    ring_paint.anti_alias = true;
                    let ring_stroke = Stroke {
                        width: (2.0 * res_scale * preset.wave_thickness).max(1.5),
                        ..Default::default()
                    };
                    pixmap.stroke_path(&ring_path, &ring_paint, &ring_stroke, Transform::identity(), None);
                }

                let stroke = Stroke {
                    width: (3.6 * res_scale * preset.wave_thickness).max(2.0),
                    line_cap: LineCap::Round,
                    ..Default::default()
                };

                for i in 0..bars_count {
                    let mirror_idx = if i < bars_count / 2 {
                        i
                    } else {
                        bars_count - 1 - i
                    };
                    let b_idx = (mirror_idx * bars.len() / (bars_count / 2)).min(bars.len() - 1);
                    let val = bars[b_idx].clamp(0.0, 1.4);
                    let angle = (i as f32 / bars_count as f32) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let len = 6.0 * res_scale + val * max_bar_len;
                    let (sa, ca) = angle.sin_cos();
                    let x1 = vis_cx + ca * base_r;
                    let y1 = vis_cy + sa * base_r;
                    let x2 = vis_cx + ca * (base_r + len);
                    let y2 = vis_cy + sa * (base_r + len);

                    let mut pb = PathBuilder::new();
                    pb.move_to(x1, y1);
                    pb.line_to(x2, y2);
                    if let Some(path) = pb.finish() {
                        let mut paint = Paint::default();
                        paint.set_color(if i % 2 == 0 { vis_primary } else { vis_accent });
                        paint.anti_alias = true;
                        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                    }
                }
            }
        }
    }

    // 4. Progress Bar
    if preset.visible.progress {
        let prog = &preset.layout.progress;
        let prog_cx = prog.x * w;
        let prog_cy = prog.y * h;
        let prog_w = w * if preset.ratio == "9:16" { 0.66 } else { 0.48 } * prog.scale;
        let start_x = prog_cx - prog_w * 0.5;
        let tip_x = start_x + prog_w * progress.clamp(0.0, 1.0);
        let line_w = (2.6 * res_scale * prog.scale.min(1.8)).max(2.0);
        let prog_col = preset
            .custom_colors
            .progress
            .as_deref()
            .map(|c| parse_hex_color(c, primary))
            .unwrap_or(primary);

        let stroke = Stroke {
            width: line_w,
            line_cap: LineCap::Round,
            ..Default::default()
        };

        let mut bg_pb = PathBuilder::new();
        bg_pb.move_to(start_x, prog_cy);
        bg_pb.line_to(prog_cx + prog_w * 0.5, prog_cy);
        if let Some(path) = bg_pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(mist);
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }

        if progress > 0.0 {
            let mut fg_pb = PathBuilder::new();
            fg_pb.move_to(start_x, prog_cy);
            fg_pb.line_to(tip_x, prog_cy);
            if let Some(path) = fg_pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(prog_col);
                pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
            }
        }
    }

    // 5. Central Logo (Custom PNG or Default Vector Cloud-Note Emblem)
    if extras.show_logo {
        let lcx = extras.logo_x * w;
        let lcy = extras.logo_y * h;
        if let Some(logo) = logo_pixmap {
            let lx = (lcx - (logo.width() as f32 * extras.logo_scale) * 0.5).round() as i32;
            let ly = (lcy - (logo.height() as f32 * extras.logo_scale) * 0.5).round() as i32;
            let paint = tiny_skia::PixmapPaint {
                opacity: 0.92,
                blend_mode: tiny_skia::BlendMode::SourceOver,
                quality: tiny_skia::FilterQuality::Bilinear,
            };
            let tf = Transform::from_scale(extras.logo_scale, extras.logo_scale);
            pixmap.draw_pixmap(lx, ly, logo.as_ref(), &paint, tf, None);
        } else {
            draw_vector_cloud_logo(
                &mut pixmap,
                lcx,
                lcy,
                res_scale * 2.5 * extras.logo_scale,
                primary,
                accent,
            );
        }
    }

    // 6. Song Title, Artist Name & Tag/Handle
    if let Some(fonts) = load_fonts_for(&extras.font_family) {
        let (title_rgb, artist_rgb) = if preset.dark_canvas {
            ([247, 246, 242], [176, 196, 216])
        } else {
            ([36, 41, 51], [127, 149, 170])
        };

        let title_size = (46.0 * res_scale * extras.title_scale).max(16.0);
        let artist_size = (24.0 * res_scale * extras.title_scale).max(12.0);
        let title_cx = w * extras.title_x;
        let title_y = h * extras.title_y;
        let artist_y = title_y + title_size * 0.95;

        draw_centered_text(
            &mut pixmap,
            fonts,
            &preset.song_title,
            title_size,
            title_cx,
            title_y,
            title_rgb,
            1.0,
            extras,
            res_scale,
        );
        draw_centered_text(
            &mut pixmap,
            fonts,
            &preset.artist_name,
            artist_size,
            title_cx,
            artist_y,
            artist_rgb,
            1.0,
            extras,
            res_scale,
        );

        // Tag / Handle (or Cover Badge Pill)
        if extras.show_tag && !extras.handle.trim().is_empty() {
            let tag_rgb = extras
                .tag_color
                .as_deref()
                .map(|c| parse_hex_rgb(c, artist_rgb))
                .unwrap_or(artist_rgb);
            let tag_size = (20.0 * res_scale * extras.tag_scale).max(11.0);
            let tcx = w * extras.tag_x;
            let tcy = h * extras.tag_y;

            if extras.tag_pill {
                let approx_w = (extras.handle.chars().count() as f32 * tag_size * 0.62)
                    + (44.0 * res_scale * extras.tag_scale);
                let pill_w = approx_w.max(120.0 * res_scale);
                let pill_h = tag_size + 22.0 * res_scale * extras.tag_scale;
                let r = pill_h * 0.5;
                let x0 = tcx - pill_w * 0.5;
                let y0 = tcy - pill_h * 0.5;
                let x1 = x0 + pill_w;
                let y1 = y0 + pill_h;
                let k = r * 0.5522848;

                let mut pb = PathBuilder::new();
                pb.move_to(x0 + r, y0);
                pb.line_to(x1 - r, y0);
                pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
                pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
                pb.line_to(x0 + r, y1);
                pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
                pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
                pb.close();
                if let Some(path) = pb.finish() {
                    let mut paint = Paint::default();
                    paint.set_color(Color::from_rgba8(tag_rgb[0], tag_rgb[1], tag_rgb[2], 215));
                    paint.anti_alias = true;
                    let stroke = Stroke {
                        width: (2.0 * res_scale).max(1.5),
                        ..Default::default()
                    };
                    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
                }
            }

            draw_centered_text(
                &mut pixmap,
                fonts,
                &extras.handle,
                tag_size,
                tcx,
                tcy,
                tag_rgb,
                0.92,
                extras,
                res_scale,
            );
        }
    }

    // 7. Intro / Outro Atmospheric Dim + Floating Logo & Artist Overlay
    if extras.io_alpha > 0.005 {
        let alpha = extras.io_alpha.clamp(0.0, 1.0);
        let veil_alpha = (alpha * 0.78 * 255.0).round() as u8;
        let veil_col = if preset.dark_canvas {
            Color::from_rgba8(12, 15, 20, veil_alpha)
        } else {
            Color::from_rgba8(247, 246, 242, veil_alpha)
        };
        if let Some(full_rect) = Rect::from_xywh(0.0, 0.0, w, h) {
            let mut pb = PathBuilder::new();
            pb.push_rect(full_rect);
            if let Some(path) = pb.finish() {
                let mut paint = Paint::default();
                paint.set_color(veil_col);
                pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }

        let float_y = (extras.phase * 2.1).sin() * 14.0 * res_scale;
        if let Some(logo) = logo_pixmap {
            let lx = ((w - logo.width() as f32) * 0.5).round() as i32;
            let ly = ((h * 0.42 + float_y) - logo.height() as f32 * 0.5).round() as i32;
            let paint = tiny_skia::PixmapPaint {
                opacity: alpha,
                blend_mode: tiny_skia::BlendMode::SourceOver,
                quality: tiny_skia::FilterQuality::Bilinear,
            };
            pixmap.draw_pixmap(lx, ly, logo.as_ref(), &paint, Transform::identity(), None);
        } else {
            draw_vector_cloud_logo(
                &mut pixmap,
                w * 0.5,
                h * 0.42 + float_y,
                res_scale * 3.5,
                primary,
                accent,
            );
        }

        let rule_w = 46.0 * res_scale * (0.7 + 0.3 * alpha);
        let rule_y = h * 0.54 + float_y * 0.45;
        let mut pb = PathBuilder::new();
        pb.move_to(w * 0.5 - rule_w * 0.5, rule_y);
        pb.line_to(w * 0.5 + rule_w * 0.5, rule_y);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(accent);
            let stroke = Stroke {
                width: (2.0 * res_scale).max(1.5),
                line_cap: LineCap::Round,
                ..Default::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }

        if let Some(fonts) = load_fonts_for(&extras.font_family) {
            let text_rgb = if preset.dark_canvas {
                [232, 236, 242]
            } else {
                [36, 41, 51]
            };
            let artist_sz = (42.0 * res_scale).max(16.0);
            draw_centered_text(
                &mut pixmap,
                fonts,
                &preset.artist_name,
                artist_sz,
                w * 0.5,
                h * 0.60 + float_y * 0.45,
                text_rgb,
                alpha,
                extras,
                res_scale,
            );
        }
    }

    Ok(pixmap.take())
}

/// Export buffer RGBA ke PNG atau JPG (untuk Cover Art Studio).
pub fn export_cover_image(
    rgba: Vec<u8>,
    width: u32,
    height: u32,
    out_path: &Path,
) -> Result<(), String> {
    let img = RgbaImage::from_raw(width, height, rgba).ok_or("Ukuran buffer RGBA tidak valid")?;
    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    if ext == "jpg" || ext == "jpeg" {
        DynamicImage::ImageRgba8(img)
            .to_rgb8()
            .save(out_path)
            .map_err(|e| format!("Gagal simpan JPG: {e}"))
    } else {
        img.save(out_path)
            .map_err(|e| format!("Gagal simpan PNG: {e}"))
    }
}

/// Offline Direct Render ke MP4 (H.264 + AAC) via FFmpeg pipe.
pub fn export_mp4_ffmpeg<F>(
    preset: &Preset,
    audio: &DecodedAudio,
    audio_path: &Path,
    bg_path: Option<&Path>,
    logo_path: Option<&Path>,
    out_path: &Path,
    start_sec: f32,
    end_sec: Option<f32>,
    extras: RenderExtras,
    cancel_flag: &AtomicBool,
    mut on_progress: F,
) -> Result<(), String>
where
    F: FnMut(f32, usize, usize),
{
    let (w, h) = resolve_dimensions(&preset.ratio, preset.resolution);
    let bg_pixmap = match bg_path {
        Some(p) => Some(load_bg_pixmap(p, w, h)?),
        None => None,
    };
    let logo_max = ((w.min(h) as f32) * 0.16).round() as u32;
    let logo_pixmap = match logo_path {
        Some(p) => Some(load_logo_pixmap(p, logo_max)?),
        None => None,
    };
    let fps = preset.fps.clamp(24, 60);
    let clip_start = start_sec.clamp(0.0, (audio.duration_sec - 0.1).max(0.0));
    let clip_end = end_sec
        .unwrap_or(audio.duration_sec)
        .clamp(clip_start + 0.1, audio.duration_sec);
    let duration = clip_end - clip_start;
    let total_frames = (duration * fps as f32).ceil() as usize;

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-f",
        "rawvideo",
        "-pixel_format",
        "rgba",
        "-video_size",
        &format!("{w}x{h}"),
        "-framerate",
        &fps.to_string(),
        "-i",
        "pipe:0",
        "-ss",
        &format!("{clip_start:.3}"),
        "-t",
        &format!("{duration:.3}"),
        "-i",
        audio_path.to_str().ok_or("Path audio tidak valid")?,
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-b:v",
        &preset.video_bitrate.to_string(),
        "-c:a",
        "aac",
        "-b:a",
        &preset.audio_bitrate.to_string(),
        "-movflags",
        "+faststart",
        "-shortest",
        out_path.to_str().ok_or("Path output tidak valid")?,
    ])
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::null());

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Gagal menjalankan ffmpeg (pastikan ffmpeg ada di PATH): {e}"))?;

    let mut stdin = child.stdin.take().ok_or("Gagal membuka stdin ffmpeg")?;
    let mut analyzer = SpectrumAnalyzer::new();

    for frame_idx in 0..total_frames {
        if cancel_flag.load(Ordering::Relaxed) {
            let _ = child.kill();
            return Err("Render dibatalkan".into());
        }

        let time_sec = frame_idx as f32 / fps as f32;
        let bars = analyzer.analyze_bars(
            audio,
            clip_start + time_sec,
            34,
            preset.min_freq as f32,
            preset.max_freq as f32,
            preset.eq_bands,
            preset.smoothing,
            preset.sensitivity,
        );
        let progress = (time_sec / duration).clamp(0.0, 1.0);
        let mut frame_extras = extras.clone();
        frame_extras.phase = time_sec;
        frame_extras.io_alpha = compute_intro_outro_alpha(
            time_sec,
            duration,
            extras.intro_enabled,
            extras.intro_duration,
            extras.outro_enabled,
            extras.outro_duration,
        );

        let rgba = render_frame_rgba(
            preset,
            &bars,
            progress,
            w,
            h,
            bg_pixmap.as_ref(),
            logo_pixmap.as_ref(),
            &frame_extras,
        )?;

        stdin
            .write_all(&rgba)
            .map_err(|e| format!("Gagal menulis frame ke ffmpeg: {e}"))?;

        if frame_idx % 5 == 0 || frame_idx + 1 == total_frames {
            on_progress(progress, frame_idx + 1, total_frames);
        }
    }

    drop(stdin);
    let status = child
        .wait()
        .map_err(|e| format!("Error menunggu ffmpeg: {e}"))?;
    if !status.success() {
        return Err(format!("FFmpeg keluar dengan kode: {:?}", status.code()));
    }
    Ok(())
}

/// Render 1 frame visualizer langsung ke PNG bytes (untuk ditampilkan di GPUI).
pub fn render_frame_png(
    preset: &Preset,
    bars: &[f32],
    progress: f32,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let rgba = render_frame_rgba(
        preset,
        bars,
        progress,
        width,
        height,
        None,
        None,
        &RenderExtras::default(),
    )?;
    let img = RgbaImage::from_raw(width, height, rgba).ok_or("Ukuran buffer RGBA tidak valid")?;
    let mut out = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| format!("Gagal encode PNG preview: {e}"))?;
    Ok(out.into_inner())
}
