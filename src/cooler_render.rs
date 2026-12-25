use std::f32::consts::PI;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::RenderImage;
use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, Frame, RgbImage, RgbaImage};
use smallvec::smallvec;

use crate::hw::cooler_hw::{CoolerConfig, CoolerOverlayItem};
use crate::hw::effects::PreviewFrame;
use crate::hw::sensors::SystemSensors;

/// Cached decoded static image or multi-frame animated GIF for the Cooler LCD.
pub struct CoolerMediaCache {
    loaded_key: String,
    frames: Vec<RgbaImage>,
    cum_end_ms: Vec<u64>,
    total_ms: u64,
    start_instant: Instant,
}

impl Default for CoolerMediaCache {
    fn default() -> Self {
        Self::new()
    }
}

impl CoolerMediaCache {
    pub fn new() -> Self {
        Self {
            loaded_key: String::new(),
            frames: Vec::new(),
            cum_end_ms: Vec::new(),
            total_ms: 1000,
            start_instant: Instant::now(),
        }
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    fn ensure_loaded(&mut self, media_dir: &Path, filename: &str) {
        let trimmed = filename.trim();
        if trimmed.is_empty() {
            if !self.loaded_key.is_empty() {
                self.loaded_key.clear();
                self.frames.clear();
                self.cum_end_ms.clear();
                self.total_ms = 1000;
            }
            return;
        }

        let key = format!("{}/{trimmed}", media_dir.display());
        if key != self.loaded_key {
            self.loaded_key = key;
            self.frames.clear();
            self.cum_end_ms.clear();
            self.total_ms = 0;
            self.start_instant = Instant::now();

            let path = media_dir.join(trimmed);
            if let Ok(loaded) = decode_media_frames(&path) {
                let mut acc = 0u64;
                for (img, d) in loaded {
                    acc += d.as_millis().max(16) as u64;
                    self.frames.push(img);
                    self.cum_end_ms.push(acc);
                }
                self.total_ms = acc.max(50);
            }
        }
    }

    /// Returns `(frame_index, &RgbaImage)` using O(log N) binary search on cumulative timings.
    pub fn current_frame_with_index(
        &mut self,
        media_dir: &Path,
        filename: &str,
    ) -> Option<(usize, &RgbaImage)> {
        self.ensure_loaded(media_dir, filename);
        if self.frames.is_empty() {
            return None;
        }
        if self.frames.len() == 1 {
            return Some((0, &self.frames[0]));
        }

        let elapsed_ms = (self.start_instant.elapsed().as_millis() as u64) % self.total_ms.max(1);
        let idx = self
            .cum_end_ms
            .partition_point(|&end| end <= elapsed_ms)
            .min(self.frames.len() - 1);
        Some((idx, &self.frames[idx]))
    }

    pub fn current_frame(&mut self, media_dir: &Path, filename: &str) -> Option<&RgbaImage> {
        self.current_frame_with_index(media_dir, filename)
            .map(|(_, img)| img)
    }
}

fn decode_media_frames(path: &Path) -> Result<Vec<(RgbaImage, Duration)>, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let mut out = Vec::new();
    if ext == "gif" {
        let file = File::open(path).map_err(|e| e.to_string())?;
        let decoder = GifDecoder::new(BufReader::new(file)).map_err(|e| e.to_string())?;
        let frames = decoder
            .into_frames()
            .collect_frames()
            .map_err(|e| e.to_string())?;
        let n = frames.len();
        if n == 0 {
            return Ok(out);
        }

        // Preserve exact cumulative timing even if frame count exceeds max_frames (300).
        let max_frames = 300usize;
        let frame_delays: Vec<u64> = frames
            .iter()
            .map(|f| {
                let (numer, denom) = f.delay().numer_denom_ms();
                if denom == 0 {
                    50
                } else {
                    let raw = numer as u64 / denom as u64;
                    if raw == 0 { 50 } else { raw.max(20) }
                }
            })
            .collect();

        if n <= max_frames {
            for (frame, d_ms) in frames.into_iter().zip(frame_delays.into_iter()) {
                let img = downscale_if_large(frame.into_buffer(), 480);
                out.push((img, Duration::from_millis(d_ms)));
            }
        } else {
            let mut prev_src = 0usize;
            for k in 0..max_frames {
                let src_idx = (k * n) / max_frames;
                let next_src = (((k + 1) * n) / max_frames).min(n);
                let span_ms: u64 = frame_delays[prev_src..next_src.max(prev_src + 1)]
                    .iter()
                    .sum();
                let img = downscale_if_large(frames[src_idx].buffer().clone(), 480);
                out.push((img, Duration::from_millis(span_ms.max(20))));
                prev_src = next_src;
            }
        }
    } else {
        let decoded = image::open(path).map_err(|e| e.to_string())?.to_rgba8();
        let img = downscale_if_large(decoded, 720);
        out.push((img, Duration::from_secs(1)));
    }
    Ok(out)
}

fn downscale_if_large(img: RgbaImage, max_dim: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w <= max_dim && h <= max_dim {
        return img;
    }
    let scale = max_dim as f32 / w.max(h) as f32;
    let nw = ((w as f32 * scale).round() as u32).max(1);
    let nh = ((h as f32 * scale).round() as u32).max(1);
    image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle)
}

/// O(1)-per-pixel separable running-sum box blur applied directly to the canvas.
fn fast_box_blur_o1(img: &mut RgbaImage, radius: usize) {
    if radius == 0 {
        return;
    }
    let (w, h) = img.dimensions();
    let wi = w as usize;
    let hi = h as usize;
    if wi == 0 || hi == 0 {
        return;
    }
    let r = radius.min(16);
    let win = (r * 2 + 1) as u32;
    let src_raw = img.as_raw();
    let mut temp = vec![0u8; src_raw.len()];

    // Horizontal running-sum pass
    for y in 0..hi {
        let row = y * wi * 4;
        let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
        for k in -(r as isize)..=(r as isize) {
            let ix = k.clamp(0, (wi - 1) as isize) as usize;
            let p = row + ix * 4;
            sr += src_raw[p] as u32;
            sg += src_raw[p + 1] as u32;
            sb += src_raw[p + 2] as u32;
        }
        for x in 0..wi {
            let dp = row + x * 4;
            temp[dp] = (sr / win) as u8;
            temp[dp + 1] = (sg / win) as u8;
            temp[dp + 2] = (sb / win) as u8;
            temp[dp + 3] = 255;

            let out_x = (x as isize - r as isize).clamp(0, (wi - 1) as isize) as usize;
            let in_x = (x as isize + r as isize + 1).clamp(0, (wi - 1) as isize) as usize;
            let po = row + out_x * 4;
            let pi = row + in_x * 4;
            sr = sr + src_raw[pi] as u32 - src_raw[po] as u32;
            sg = sg + src_raw[pi + 1] as u32 - src_raw[po + 1] as u32;
            sb = sb + src_raw[pi + 2] as u32 - src_raw[po + 2] as u32;
        }
    }

    // Vertical running-sum pass
    let dst = img.as_mut();
    for x in 0..wi {
        let (mut sr, mut sg, mut sb) = (0u32, 0u32, 0u32);
        for k in -(r as isize)..=(r as isize) {
            let iy = k.clamp(0, (hi - 1) as isize) as usize;
            let p = (iy * wi + x) * 4;
            sr += temp[p] as u32;
            sg += temp[p + 1] as u32;
            sb += temp[p + 2] as u32;
        }
        for y in 0..hi {
            let dp = (y * wi + x) * 4;
            dst[dp] = (sr / win) as u8;
            dst[dp + 1] = (sg / win) as u8;
            dst[dp + 2] = (sb / win) as u8;
            dst[dp + 3] = 255;

            let out_y = (y as isize - r as isize).clamp(0, (hi - 1) as isize) as usize;
            let in_y = (y as isize + r as isize + 1).clamp(0, (hi - 1) as isize) as usize;
            let po = (out_y * wi + x) * 4;
            let pi = (in_y * wi + x) * 4;
            sr = sr + temp[pi] as u32 - temp[po] as u32;
            sg = sg + temp[pi + 1] as u32 - temp[po + 1] as u32;
            sb = sb + temp[pi + 2] as u32 - temp[po + 2] as u32;
        }
    }
}

pub fn parse_hex_rgb(hex: &str, fallback: [u8; 3]) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(fallback[0]);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(fallback[1]);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(fallback[2]);
        [r, g, b]
    } else {
        fallback
    }
}

/// Convert RGBA pixel buffer into a GPUI BGRA RenderImage (R & B swapped).
pub fn rgba_to_bgra_render_image(src: &RgbaImage) -> Arc<RenderImage> {
    let (w, h) = src.dimensions();
    let mut bgra = src.as_raw().clone();
    for px in bgra.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = RgbaImage::from_raw(w, h, bgra).expect("valid bgra dimensions");
    let frame = Frame::new(img);
    Arc::new(RenderImage::new(smallvec![frame]))
}

/// Convert RGBA pixel buffer directly to RGB for WinUSB LCD streaming.
pub fn rgba_to_rgb_image(src: &RgbaImage) -> RgbImage {
    let (w, h) = src.dimensions();
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    for px in src.as_raw().chunks_exact(4) {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    RgbImage::from_raw(w, h, rgb).expect("valid rgb dimensions")
}

/// Render a complete Cooler Studio frame at `width x height`.
pub fn render_cooler_frame(
    width: u32,
    height: u32,
    is_circular: bool,
    time_s: f32,
    config: &CoolerConfig,
    sensors: &SystemSensors,
    preview: &PreviewFrame,
    media_dir: &Path,
    media_cache: &mut CoolerMediaCache,
) -> RgbaImage {
    let w = width.max(64);
    let h = height.max(64);
    let mut canvas = RgbaImage::from_pixel(w, h, image::Rgba([6, 10, 8, 255]));

    if !config.enabled {
        return canvas;
    }

    let accent = parse_hex_rgb(&config.accent_hex, [16, 185, 129]);

    // 1. Theme / media backdrop (dim fused into media blit + O(1) blur on canvas only)
    match config.theme.as_str() {
        "matrix" => draw_matrix_bg(&mut canvas, time_s, accent),
        "rgb_sync" | "sync" => draw_rgb_sync_bg(&mut canvas, time_s, preview, accent),
        "liquid" => draw_liquid_bg(&mut canvas, time_s, accent, sensors),
        "minimal" => draw_minimal_bg(&mut canvas, accent),
        "custom" | "media" => {
            if let Some(media_img) = media_cache.current_frame(media_dir, &config.media_file) {
                draw_media_bg(&mut canvas, media_img, config, config.media_dim);
                if config.media_blur > 0 {
                    fast_box_blur_o1(&mut canvas, config.media_blur as usize);
                }
            } else {
                draw_cyber_bg(&mut canvas, time_s, accent);
                draw_centered_text(
                    &mut canvas,
                    "UPLOAD IMAGE / GIF",
                    (h / 2).saturating_sub(6) as i32,
                    2,
                    [accent[0], accent[1], accent[2]],
                    220,
                );
            }
        }
        _ => draw_cyber_bg(&mut canvas, time_s, accent),
    }

    // 2. Overlay mask
    match config.mask.as_str() {
        "ring" => draw_mask_ring(&mut canvas, time_s, accent),
        "hud" => draw_mask_hud(&mut canvas, accent),
        "vignette" => draw_mask_vignette(&mut canvas),
        "scanlines" => draw_mask_scanlines(&mut canvas),
        _ => {}
    }

    // 4. Free-positioned overlay elements (TRCC-style drag & drop canvas)
    if config.overlays_enabled {
        for item in &config.overlays {
            if item.visible {
                draw_overlay_item(&mut canvas, item, config, sensors, accent);
            }
        }
    }

    // 5. Circular bezel clipping if panel is round
    if is_circular {
        let cx = w as f32 * 0.5;
        let cy = h as f32 * 0.5;
        let r = w.min(h) as f32 * 0.5;
        let r2 = r * r;
        let raw = canvas.as_mut();
        for y in 0..h {
            let dy = y as f32 - cy;
            for x in 0..w {
                let dx = x as f32 - cx;
                if dx * dx + dy * dy > r2 {
                    let i = ((y * w + x) * 4) as usize;
                    raw[i] = 0;
                    raw[i + 1] = 0;
                    raw[i + 2] = 0;
                    raw[i + 3] = 255;
                }
            }
        }
    }

    canvas
}

/// Format an overlay item into `(label_prefix, display_value, pct_0_to_1)`.
pub fn format_overlay_item_text(
    item: &CoolerOverlayItem,
    config: &CoolerConfig,
    sensors: &SystemSensors,
) -> (String, String, f32) {
    match item.kind.as_str() {
        "gpu_temp" => {
            let temp = sensors.gpu_temp_c.unwrap_or(0);
            let val = if temp > 0 {
                format!("{temp}°C")
            } else {
                "--".to_string()
            };
            ("GPU".to_string(), val, (temp as f32 / 95.0).clamp(0.0, 1.0))
        }
        "gpu_load" => {
            let load = sensors.gpu_load_pct.unwrap_or(0);
            (
                "GPU".to_string(),
                format!("{load}%"),
                (load as f32 / 100.0).clamp(0.0, 1.0),
            )
        }
        "cpu_load" => {
            let cpu = sensors.cpu_load_pct;
            (
                "CPU".to_string(),
                format!("{cpu}%"),
                (cpu as f32 / 100.0).clamp(0.0, 1.0),
            )
        }
        "ram_pct" => {
            let ram = sensors.ram_load_pct;
            (
                "RAM".to_string(),
                format!("{ram}%"),
                (ram as f32 / 100.0).clamp(0.0, 1.0),
            )
        }
        "ram_gb" => (
            "RAM".to_string(),
            format!("{:.1}G", sensors.ram_used_gb),
            (sensors.ram_load_pct as f32 / 100.0).clamp(0.0, 1.0),
        ),
        "time" => (
            String::new(),
            format_clock(&sensors.time_str, config.use_24h, config.show_seconds, sensors.seconds),
            1.0,
        ),
        "date" => (
            String::new(),
            if sensors.date_str.is_empty() {
                "JAN 01".to_string()
            } else {
                sensors.date_str.to_ascii_uppercase()
            },
            1.0,
        ),
        "weekday" => (
            String::new(),
            if sensors.weekday_str.is_empty() {
                "MON".to_string()
            } else {
                sensors.weekday_str.to_ascii_uppercase()
            },
            1.0,
        ),
        _ => {
            let txt = if item.text.trim().is_empty() {
                "TEXT".to_string()
            } else {
                item.text.trim().to_ascii_uppercase()
            };
            (String::new(), txt, 1.0)
        }
    }
}

/// Returns normalized `(cx, cy, half_w, half_h)` in `0.0..=1.0` for hit-testing & selection boxes.
/// Shared verbatim between raster rendering and GPUI interactive drag-and-drop overlay.
pub fn overlay_item_norm_rect(
    item: &CoolerOverlayItem,
    width: u32,
    height: u32,
    config: &CoolerConfig,
    sensors: &SystemSensors,
) -> (f32, f32, f32, f32) {
    let wf = width.max(64) as f32;
    let hf = height.max(64) as f32;
    let res_scale = (wf.min(hf) / 480.0).clamp(0.4, 1.25);
    let sz = item.size.clamp(1, 8) as f32;
    let (label, val, _) = format_overlay_item_text(item, config, sensors);

    let (pw, ph) = match item.style.as_str() {
        "gauge" => {
            let r = (24.0 + sz * 7.5) * res_scale;
            let extra_h = if item.show_label && !label.is_empty() {
                18.0 * res_scale
            } else {
                0.0
            };
            (r * 2.0 + 12.0 * res_scale, r * 2.0 + 10.0 * res_scale + extra_h)
        }
        "bar" => {
            let bw = (110.0 + sz * 26.0) * res_scale;
            let bh = (30.0 + sz * 3.5) * res_scale;
            (bw, bh)
        }
        "pill" => {
            let text_scale = (sz * res_scale).round().max(1.0);
            let char_count = val.chars().count().max(label.chars().count()).max(3) as f32;
            let pw = (char_count * 6.0 * text_scale + 22.0 * res_scale).max(74.0 * res_scale);
            let label_h = if item.show_label && !label.is_empty() {
                14.0 * res_scale
            } else {
                0.0
            };
            let ph = (7.0 * text_scale + 20.0 * res_scale + label_h).max(38.0 * res_scale);
            (pw, ph)
        }
        _ => {
            let text_scale = (sz * res_scale).round().max(1.0);
            let full_len = if item.show_label && !label.is_empty() {
                format!("{label} {val}").chars().count()
            } else {
                val.chars().count()
            }
            .max(1) as f32;
            let tw = full_len * 6.0 * text_scale - text_scale;
            let th = 7.0 * text_scale;
            (tw + 14.0 * res_scale, th + 10.0 * res_scale)
        }
    };

    let hw = (pw * 0.5 / wf).clamp(0.06, 0.48);
    let hh = (ph * 0.5 / hf).clamp(0.045, 0.46);
    (item.x.clamp(0.04, 0.96), item.y.clamp(0.04, 0.96), hw, hh)
}

fn format_clock(base: &str, use_24h: bool, show_seconds: bool, live_sec: u8) -> String {
    let mut parts = base.split(':');
    let h: u32 = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(12);
    let m: u32 = parts.next().and_then(|s| s.trim().parse().ok()).unwrap_or(0);
    let s: u32 = live_sec as u32 % 60;

    let (dh, suffix) = if use_24h {
        (h, "")
    } else {
        let suf = if h >= 12 { "P" } else { "A" };
        let h12 = match h % 12 {
            0 => 12,
            v => v,
        };
        (h12, suf)
    };

    if show_seconds {
        format!("{dh:02}:{m:02}:{s:02}{suffix}")
    } else {
        format!("{dh:02}:{m:02}{suffix}")
    }
}

fn draw_cyber_bg(img: &mut RgbaImage, time_s: f32, accent: [u8; 3]) {
    let (w, h) = img.dimensions();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let max_r = (w.min(h) as f32) * 0.55;
    let raw = img.as_mut();

    for y in 0..h {
        let dy = y as f32 - cy;
        let row_grid = (y % 28) == 0;
        for x in 0..w {
            let dx = x as f32 - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            let norm = (dist / max_r).clamp(0.0, 1.0);
            let glow = (1.0 - norm).powf(2.2) * 0.24;
            let grid = if row_grid || (x % 28) == 0 { 0.06 } else { 0.0 };
            let i = ((y * w + x) * 4) as usize;
            raw[i] = (5.0 + accent[0] as f32 * (glow + grid)).min(255.0) as u8;
            raw[i + 1] = (9.0 + accent[1] as f32 * (glow + grid)).min(255.0) as u8;
            raw[i + 2] = (8.0 + accent[2] as f32 * (glow + grid)).min(255.0) as u8;
            raw[i + 3] = 255;
        }
    }

    // Rotating neon radar arc
    let arc_r = w.min(h) as f32 * 0.44;
    let start_ang = time_s * 1.4;
    draw_arc_thick(img, cx, cy, arc_r, start_ang, start_ang + 1.5, 4.0, accent, 190);
    draw_arc_thick(
        img,
        cx,
        cy,
        arc_r * 0.92,
        -start_ang * 0.7,
        -start_ang * 0.7 + 0.9,
        2.0,
        [6, 182, 212],
        130,
    );
}

fn draw_matrix_bg(img: &mut RgbaImage, time_s: f32, accent: [u8; 3]) {
    let (w, h) = img.dimensions();
    let cols = (w / 14).max(8);
    for px in img.as_mut().chunks_exact_mut(4) {
        px[0] = 3;
        px[1] = 8;
        px[2] = 5;
        px[3] = 255;
    }

    for c in 0..cols {
        let seed = ((c * 73 + 19) % 100) as f32 / 100.0;
        let speed = 55.0 + seed * 90.0;
        let head_y = ((time_s * speed + seed * h as f32) % (h as f32 + 120.0)) - 60.0;
        let x0 = c * 14 + 3;
        let tail_len = 80.0 + seed * 90.0;
        let y_start = (head_y - tail_len).max(0.0) as u32;
        let y_end = head_y.min(h as f32 - 1.0).max(0.0) as u32;
        for y in (y_start..=y_end).step_by(6) {
            let t = ((y as f32 - (head_y - tail_len)) / tail_len).clamp(0.0, 1.0);
            let col = if t > 0.9 {
                [215, 255, 235]
            } else {
                [
                    (accent[0] as f32 * t) as u8,
                    (accent[1] as f32 * t) as u8,
                    (accent[2] as f32 * t) as u8,
                ]
            };
            fill_rect(img, x0 as i32, y as i32, 6, 4, col, (t * 220.0) as u8);
        }
    }
}

fn draw_rgb_sync_bg(img: &mut RgbaImage, time_s: f32, preview: &PreviewFrame, fallback: [u8; 3]) {
    let (w, h) = img.dimensions();
    let c1 = preview.fan1.first().copied().unwrap_or(fallback);
    let c2 = preview.fan2.get(6).copied().unwrap_or(preview.gpu_rgb);
    let c3 = if preview.gpu_rgb == [0, 0, 0] { fallback } else { preview.gpu_rgb };
    let shift = time_s * 0.4;
    let raw = img.as_mut();

    for y in 0..h {
        let ny = y as f32 / h as f32;
        for x in 0..w {
            let nx = x as f32 / w as f32;
            let wave = (nx * 1.1 + ny * 0.8 + shift).sin() * 0.5 + 0.5;
            let mix1 = blend_rgb(c1, c2, wave);
            let mix2 = blend_rgb(mix1, c3, (ny * 0.7).clamp(0.0, 1.0));
            let i = ((y * w + x) * 4) as usize;
            raw[i] = (mix2[0] as f32 * 0.52) as u8;
            raw[i + 1] = (mix2[1] as f32 * 0.52) as u8;
            raw[i + 2] = (mix2[2] as f32 * 0.52) as u8;
            raw[i + 3] = 255;
        }
    }
}

fn draw_liquid_bg(img: &mut RgbaImage, time_s: f32, accent: [u8; 3], sensors: &SystemSensors) {
    let (w, h) = img.dimensions();
    let load = (sensors.cpu_load_pct as f32 / 100.0).clamp(0.15, 0.9);
    let base_y = h as f32 * (0.78 - load * 0.35);
    let raw = img.as_mut();
    for y in 0..h {
        let ny = y as f32 / h as f32;
        for x in 0..w {
            let nx = x as f32 / w as f32;
            let w1 = base_y + (nx * PI * 2.4 + time_s * 2.0).sin() * 16.0;
            let w2 = base_y + 18.0 + (nx * PI * 3.1 - time_s * 1.5).sin() * 12.0;
            let i = ((y * w + x) * 4) as usize;
            if y as f32 > w2 {
                let d = (1.0 - ny * 0.35).clamp(0.25, 1.0);
                raw[i] = (accent[0] as f32 * 0.75 * d) as u8;
                raw[i + 1] = (accent[1] as f32 * 0.75 * d) as u8;
                raw[i + 2] = (accent[2] as f32 * 0.75 * d) as u8;
            } else if y as f32 > w1 {
                raw[i] = (accent[0] as f32 * 0.42) as u8;
                raw[i + 1] = (accent[1] as f32 * 0.42) as u8;
                raw[i + 2] = (accent[2] as f32 * 0.42) as u8;
            } else {
                raw[i] = 7;
                raw[i + 1] = 11;
                raw[i + 2] = 10;
            }
            raw[i + 3] = 255;
        }
    }
}

fn draw_minimal_bg(img: &mut RgbaImage, accent: [u8; 3]) {
    let (w, h) = img.dimensions();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let raw = img.as_mut();
    for y in 0..h {
        let dy = (y as f32 - cy) / h as f32;
        for x in 0..w {
            let dx = (x as f32 - cx) / w as f32;
            let d = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - (d * 1.8).min(1.0)).powf(2.0) * 0.08;
            let i = ((y * w + x) * 4) as usize;
            raw[i] = (5.0 + accent[0] as f32 * glow) as u8;
            raw[i + 1] = (7.0 + accent[1] as f32 * glow) as u8;
            raw[i + 2] = (7.0 + accent[2] as f32 * glow) as u8;
            raw[i + 3] = 255;
        }
    }
}

fn draw_media_bg(canvas: &mut RgbaImage, src: &RgbaImage, config: &CoolerConfig, dim_pct: u8) {
    let (dw, dh) = canvas.dimensions();
    let (sw, sh) = src.dimensions();
    if sw == 0 || sh == 0 {
        return;
    }
    let zoom = config.media_zoom.clamp(0.5, 3.0);
    let fit_scale = if config.media_fit == "contain" {
        (dw as f32 / sw as f32).min(dh as f32 / sh as f32)
    } else {
        (dw as f32 / sw as f32).max(dh as f32 / sh as f32)
    };
    let inv_scale = 1.0 / (fit_scale * zoom).max(0.05);
    let pan_x = (config.media_pan_x / 100.0) * (dw as f32 * 0.45);
    let pan_y = (config.media_pan_y / 100.0) * (dh as f32 * 0.45);

    let d_cx = dw as f32 * 0.5 + pan_x;
    let d_cy = dh as f32 * 0.5 + pan_y;
    let s_cx = sw as f32 * 0.5;
    let s_cy = sh as f32 * 0.5;

    let dim_clamped = dim_pct.min(85);
    let dim_mul: u32 = ((100u32 - dim_clamped as u32) * 256) / 100;
    let no_dim = dim_clamped == 0;

    // Precompute horizontal source byte offsets once per frame (zero float divisions in inner loop)
    let mut x_src_lut = vec![-1i32; dw as usize];
    for x in 0..dw {
        let sx_f = s_cx + (x as f32 - d_cx) * inv_scale;
        if sx_f >= 0.0 && sx_f < sw as f32 {
            x_src_lut[x as usize] = (sx_f as i32) * 4;
        }
    }

    let src_raw = src.as_raw();
    let dst_raw = canvas.as_mut();
    let src_row_stride = (sw as usize) * 4;
    let dst_row_stride = (dw as usize) * 4;

    for y in 0..dh {
        let sy_f = s_cy + (y as f32 - d_cy) * inv_scale;
        if sy_f < 0.0 || sy_f >= sh as f32 {
            continue;
        }
        let s_row = (sy_f as usize) * src_row_stride;
        let d_row = (y as usize) * dst_row_stride;

        for (x, &sx_off) in x_src_lut.iter().enumerate() {
            if sx_off < 0 {
                continue;
            }
            let si = s_row + sx_off as usize;
            let di = d_row + x * 4;
            let sa = src_raw[si + 3];
            if sa == 255 {
                if no_dim {
                    dst_raw[di..di + 4].copy_from_slice(&src_raw[si..si + 4]);
                } else {
                    dst_raw[di] = ((src_raw[si] as u32 * dim_mul) >> 8) as u8;
                    dst_raw[di + 1] = ((src_raw[si + 1] as u32 * dim_mul) >> 8) as u8;
                    dst_raw[di + 2] = ((src_raw[si + 2] as u32 * dim_mul) >> 8) as u8;
                    dst_raw[di + 3] = 255;
                }
            } else if sa > 0 {
                let a = sa as u32;
                let inv = 255 - a;
                let r = (src_raw[si] as u32 * a + dst_raw[di] as u32 * inv) / 255;
                let g = (src_raw[si + 1] as u32 * a + dst_raw[di + 1] as u32 * inv) / 255;
                let b = (src_raw[si + 2] as u32 * a + dst_raw[di + 2] as u32 * inv) / 255;
                dst_raw[di] = ((r * dim_mul) >> 8) as u8;
                dst_raw[di + 1] = ((g * dim_mul) >> 8) as u8;
                dst_raw[di + 2] = ((b * dim_mul) >> 8) as u8;
                dst_raw[di + 3] = 255;
            }
        }
    }
}

fn draw_mask_ring(img: &mut RgbaImage, time_s: f32, accent: [u8; 3]) {
    let (w, h) = img.dimensions();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let r = w.min(h) as f32 * 0.46;
    draw_arc_thick(img, cx, cy, r, 0.0, PI * 2.0, 2.5, accent, 140);
    let head = time_s * 1.1;
    draw_arc_thick(img, cx, cy, r, head, head + 0.9, 4.5, accent, 240);
}

fn draw_mask_hud(img: &mut RgbaImage, accent: [u8; 3]) {
    let (w, h) = img.dimensions();
    let pad = 18i32;
    let len = (w.min(h) / 9) as i32;
    let t = 4i32;
    let wi = w as i32;
    let hi = h as i32;
    // Top-left
    fill_rect(img, pad, pad, len, t, accent, 220);
    fill_rect(img, pad, pad, t, len, accent, 220);
    // Top-right
    fill_rect(img, wi - pad - len, pad, len, t, accent, 220);
    fill_rect(img, wi - pad - t, pad, t, len, accent, 220);
    // Bottom-left
    fill_rect(img, pad, hi - pad - t, len, t, accent, 220);
    fill_rect(img, pad, hi - pad - len, t, len, accent, 220);
    // Bottom-right
    fill_rect(img, wi - pad - len, hi - pad - t, len, t, accent, 220);
    fill_rect(img, wi - pad - t, hi - pad - len, t, len, accent, 220);
}

fn draw_mask_vignette(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let max_d = (cx * cx + cy * cy).sqrt();
    let raw = img.as_mut();
    for y in 0..h {
        let dy = y as f32 - cy;
        for x in 0..w {
            let dx = x as f32 - cx;
            let n = ((dx * dx + dy * dy).sqrt() / max_d).clamp(0.0, 1.0);
            let factor = 1.0 - (n * n * 0.72);
            let i = ((y * w + x) * 4) as usize;
            raw[i] = (raw[i] as f32 * factor) as u8;
            raw[i + 1] = (raw[i + 1] as f32 * factor) as u8;
            raw[i + 2] = (raw[i + 2] as f32 * factor) as u8;
        }
    }
}

fn draw_mask_scanlines(img: &mut RgbaImage) {
    let (w, h) = img.dimensions();
    let raw = img.as_mut();
    for y in (0..h).step_by(4) {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            raw[i] = (raw[i] as f32 * 0.72) as u8;
            raw[i + 1] = (raw[i + 1] as f32 * 0.72) as u8;
            raw[i + 2] = (raw[i + 2] as f32 * 0.72) as u8;
        }
    }
}

fn draw_overlay_item(
    img: &mut RgbaImage,
    item: &CoolerOverlayItem,
    config: &CoolerConfig,
    sensors: &SystemSensors,
    fallback_accent: [u8; 3],
) {
    let (w, h) = img.dimensions();
    let wf = w as f32;
    let hf = h as f32;
    let res_scale = (wf.min(hf) / 480.0).clamp(0.4, 1.25);
    let cx = item.x.clamp(0.04, 0.96) * wf;
    let cy = item.y.clamp(0.04, 0.96) * hf;
    let sz = item.size.clamp(1, 8) as f32;
    let text_scale = (sz * res_scale).round().max(1.0) as i32;
    let color = parse_hex_rgb(&item.color_hex, fallback_accent);
    let (label, val, pct) = format_overlay_item_text(item, config, sensors);

    match item.style.as_str() {
        "gauge" => {
            let r = (24.0 + sz * 7.5) * res_scale;
            let thick = (4.5 * res_scale).max(2.0);
            draw_arc_thick(img, cx, cy, r, 0.0, PI * 2.0, thick, [24, 38, 32], 210);
            let sweep = (pct * PI * 1.98).max(0.18);
            draw_arc_thick(img, cx, cy, r, -PI * 0.5, -PI * 0.5 + sweep, thick, color, 255);

            let vs = ((sz * 0.95).clamp(1.0, 3.0) * res_scale).round().max(1.0) as i32;
            draw_text_centered_in(
                img,
                &val,
                (cx - r) as i32,
                (r * 2.0) as i32,
                (cy - (vs as f32 * 3.5)) as i32,
                vs,
                [248, 250, 252],
                255,
            );
            if item.show_label && !label.is_empty() {
                let ls = (1.5 * res_scale).round().max(1.0) as i32;
                draw_text_centered_in(
                    img,
                    &label,
                    (cx - r) as i32,
                    (r * 2.0) as i32,
                    (cy + r + 5.0 * res_scale) as i32,
                    ls,
                    color,
                    235,
                );
            }
        }
        "bar" => {
            let bw = ((110.0 + sz * 26.0) * res_scale) as i32;
            let bx = cx as i32 - bw / 2;
            let bar_h = (8.0 * res_scale).round().max(4.0) as i32;
            let ls = (1.6 * res_scale).round().max(1.0) as i32;
            let top_y = cy as i32 - (bar_h + ls * 7 + 4) / 2;

            if item.show_label && !label.is_empty() {
                draw_text(img, &label, bx, top_y, ls, [226, 232, 240], 235);
            }
            let val_w = val.chars().count() as i32 * 6 * ls - ls;
            draw_text(img, &val, bx + bw - val_w, top_y, ls, color, 255);

            let by = top_y + ls * 7 + 5;
            fill_rect(img, bx, by, bw, bar_h, [20, 32, 28], 220);
            fill_rect(img, bx, by, (bw as f32 * pct) as i32, bar_h, color, 245);
        }
        "pill" => {
            let char_count = val.chars().count().max(label.chars().count()).max(3) as f32;
            let pw = ((char_count * 6.0 * text_scale as f32 + 22.0 * res_scale).max(74.0 * res_scale)) as i32;
            let label_h = if item.show_label && !label.is_empty() {
                (14.0 * res_scale) as i32
            } else {
                0
            };
            let ph = ((7.0 * text_scale as f32 + 18.0 * res_scale) as i32 + label_h).max((36.0 * res_scale) as i32);
            let px = cx as i32 - pw / 2;
            let py = cy as i32 - ph / 2;

            fill_rect(img, px, py, pw, ph, [8, 14, 12], 220);
            fill_rect(img, px, py, pw, (3.0 * res_scale).max(2.0) as i32, color, 245);
            let mut ty = py + (6.0 * res_scale) as i32;
            if item.show_label && !label.is_empty() {
                let ls = (1.3 * res_scale).round().max(1.0) as i32;
                draw_text_centered_in(img, &label, px, pw, ty, ls, [203, 213, 225], 215);
                ty += ls * 7 + 4;
            }
            draw_text_centered_in(img, &val, px, pw, ty, text_scale, color, 255);
        }
        _ => {
            let display = if item.show_label && !label.is_empty() {
                format!("{label} {val}")
            } else {
                val
            };
            let tw = display.chars().count() as i32 * 6 * text_scale - text_scale;
            let th = 7 * text_scale;
            let tx = cx as i32 - tw / 2;
            let ty = cy as i32 - th / 2;
            draw_text(img, &display, tx + 2, ty + 2, text_scale, [0, 0, 0], 150);
            draw_text(img, &display, tx, ty, text_scale, color, 255);
        }
    }
}

fn draw_arc_thick(
    img: &mut RgbaImage,
    cx: f32,
    cy: f32,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    thickness: f32,
    color: [u8; 3],
    alpha: u8,
) {
    let span = (end_rad - start_rad).abs();
    let steps = ((radius * span * 2.0) as usize).clamp(16, 420);
    let half = thickness * 0.5;
    let r_lo = (radius - half).max(0.0);
    let r_hi = radius + half;
    let (w, h) = img.dimensions();

    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let ang = start_rad + (end_rad - start_rad) * t;
        let (sa, ca) = ang.sin_cos();
        let mut r = r_lo;
        while r <= r_hi {
            let x = (cx + ca * r).round() as i32;
            let y = (cy + sa * r).round() as i32;
            if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
                blend_pixel(img, x as u32, y as u32, color, alpha);
            }
            r += 0.9;
        }
    }
}

#[inline]
fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, color: [u8; 3], alpha: u8) {
    let w = img.width();
    let i = ((y * w + x) * 4) as usize;
    let raw = img.as_mut();
    let a = alpha as f32 / 255.0;
    let inv = 1.0 - a;
    raw[i] = (color[0] as f32 * a + raw[i] as f32 * inv) as u8;
    raw[i + 1] = (color[1] as f32 * a + raw[i + 1] as f32 * inv) as u8;
    raw[i + 2] = (color[2] as f32 * a + raw[i + 2] as f32 * inv) as u8;
    raw[i + 3] = 255;
}

fn fill_rect(img: &mut RgbaImage, x: i32, y: i32, rw: i32, rh: i32, color: [u8; 3], alpha: u8) {
    if rw <= 0 || rh <= 0 {
        return;
    }
    let w = img.width() as i32;
    let h = img.height() as i32;
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + rw).min(w);
    let y1 = (y + rh).min(h);
    for py in y0..y1 {
        for px in x0..x1 {
            blend_pixel(img, px as u32, py as u32, color, alpha);
        }
    }
}

#[inline]
fn blend_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let f = t.clamp(0.0, 1.0);
    [
        (a[0] as f32 + (b[0] as f32 - a[0] as f32) * f) as u8,
        (a[1] as f32 + (b[1] as f32 - a[1] as f32) * f) as u8,
        (a[2] as f32 + (b[2] as f32 - a[2] as f32) * f) as u8,
    ]
}

fn draw_centered_text(img: &mut RgbaImage, text: &str, y: i32, scale: i32, color: [u8; 3], alpha: u8) {
    let tw = text.chars().count() as i32 * 6 * scale - scale;
    let x = (img.width() as i32 - tw) / 2;
    draw_text(img, text, x + 2, y + 2, scale, [0, 0, 0], (alpha as f32 * 0.55) as u8);
    draw_text(img, text, x, y, scale, color, alpha);
}

fn draw_text_centered_in(
    img: &mut RgbaImage,
    text: &str,
    box_x: i32,
    box_w: i32,
    y: i32,
    scale: i32,
    color: [u8; 3],
    alpha: u8,
) {
    let tw = text.chars().count() as i32 * 6 * scale - scale;
    let x = box_x + (box_w - tw) / 2;
    draw_text(img, text, x + 1, y + 1, scale, [0, 0, 0], (alpha as f32 * 0.5) as u8);
    draw_text(img, text, x, y, scale, color, alpha);
}

fn draw_text(img: &mut RgbaImage, text: &str, start_x: i32, start_y: i32, scale: i32, color: [u8; 3], alpha: u8) {
    let mut cx = start_x;
    for ch in text.chars() {
        let glyph = glyph_5x7(ch);
        for (row_idx, bits) in glyph.iter().enumerate() {
            for col_idx in 0..5 {
                if (bits >> (4 - col_idx)) & 1 == 1 {
                    fill_rect(
                        img,
                        cx + col_idx * scale,
                        start_y + row_idx as i32 * scale,
                        scale,
                        scale,
                        color,
                        alpha,
                    );
                }
            }
        }
        cx += 6 * scale;
    }
}

fn glyph_5x7(c: char) -> [u8; 7] {
    match c.to_ascii_uppercase() {
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b11100],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        '°' => [0b00110, 0b01001, 0b01001, 0b00110, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_to_bgra_swaps_red_and_blue() {
        let mut rgba = RgbaImage::new(2, 1);
        rgba.put_pixel(0, 0, image::Rgba([255, 10, 20, 255]));
        rgba.put_pixel(1, 0, image::Rgba([5, 128, 250, 255]));
        let render = rgba_to_bgra_render_image(&rgba);
        let bytes = render.as_bytes(0).expect("frame 0 bytes");
        assert_eq!(&bytes[0..4], &[20, 10, 255, 255]);
        assert_eq!(&bytes[4..8], &[250, 128, 5, 255]);
    }

    #[test]
    fn renders_all_themes_and_rgb_output() {
        let mut cache = CoolerMediaCache::new();
        let sensors = SystemSensors {
            cpu_load_pct: 42,
            ram_used_gb: 11.4,
            ram_total_gb: 32.0,
            ram_load_pct: 36,
            gpu_temp_c: Some(54),
            gpu_load_pct: Some(67),
            cpu_temp_c: None,
            time_str: "14:25".into(),
            date_str: "DEC 24".into(),
            weekday_str: "THU".into(),
            seconds: 12,
        };
        let preview = PreviewFrame::default();
        for theme in ["cyber", "matrix", "rgb_sync", "liquid", "minimal", "custom"] {
            let mut cfg = CoolerConfig::default();
            cfg.theme = theme.into();
            let frame = render_cooler_frame(
                160,
                160,
                theme == "minimal",
                1.5,
                &cfg,
                &sensors,
                &preview,
                Path::new("."),
                &mut cache,
            );
            assert_eq!(frame.dimensions(), (160, 160));
            let rgb = rgba_to_rgb_image(&frame);
            assert_eq!(rgb.dimensions(), (160, 160));
        }
    }

    #[test]
    fn overlay_item_norm_rect_clamps_and_tracks_position() {
        let cfg = CoolerConfig::default();
        let sensors = SystemSensors::default();
        let item = CoolerOverlayItem {
            id: 7,
            kind: "gpu_temp".into(),
            x: 0.72,
            y: 0.31,
            size: 3,
            color_hex: "#10b981".into(),
            style: "gauge".into(),
            show_label: true,
            text: String::new(),
            visible: true,
        };
        let (cx, cy, hw, hh) = overlay_item_norm_rect(&item, 480, 480, &cfg, &sensors);
        assert!((cx - 0.72).abs() < 1e-4);
        assert!((cy - 0.31).abs() < 1e-4);
        assert!(hw >= 0.06 && hw <= 0.48);
        assert!(hh >= 0.045 && hh <= 0.46);
    }

    #[test]
    fn fused_dim_blit_and_o1_blur_work_accurately() {
        let src = RgbaImage::from_pixel(64, 64, image::Rgba([200, 100, 50, 255]));
        let mut dst = RgbaImage::from_pixel(64, 64, image::Rgba([0, 0, 0, 255]));
        let cfg = CoolerConfig::default();
        draw_media_bg(&mut dst, &src, &cfg, 50);
        let px = dst.get_pixel(32, 32);
        assert!((px[0] as i32 - 100).abs() <= 2);
        assert!((px[1] as i32 - 50).abs() <= 2);
        assert!((px[2] as i32 - 25).abs() <= 2);

        fast_box_blur_o1(&mut dst, 4);
        assert_eq!(dst.dimensions(), (64, 64));
        let bpx = dst.get_pixel(32, 32);
        assert!((bpx[0] as i32 - 100).abs() <= 2);
    }
}

