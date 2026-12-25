use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, GenericImageView, RgbImage};
use nusb::transfer::RequestBuffer;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

use crate::hw::sensors::SystemSensors;

pub const TRCC_VID: u16 = 0x87AD;
pub const TRCC_PID: u16 = 0x70DB;
pub const EP_OUT: u8 = 0x01;
pub const EP_IN: u8 = 0x81;
const MAX_JPEG_PAYLOAD: usize = 450_000;
const RECONNECT_BACKOFF: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoolerDeviceInfo {
    pub connected: bool,
    pub model_name: String,
    pub pm: u8,
    pub pm_sub: u8,
    pub width: u32,
    pub height: u32,
    pub is_circular: bool,
    pub encoding: String,
    pub serial: String,
    pub frames_sent: u64,
    pub last_error: Option<String>,
    pub trcc_running: bool,
}

impl Default for CoolerDeviceInfo {
    fn default() -> Self {
        Self {
            connected: false,
            model_name: "Thermalright LCD".to_string(),
            pm: 0,
            pm_sub: 0,
            width: 480,
            height: 480,
            is_circular: false,
            encoding: "JPEG".to_string(),
            serial: String::new(),
            frames_sent: 0,
            last_error: None,
            trcc_running: false,
        }
    }
}

fn default_mask() -> String {
    "ring".to_string()
}
fn default_text_hex() -> String {
    "#f8fafc".to_string()
}
fn default_true() -> bool {
    true
}
fn default_pos_top() -> String {
    "top".to_string()
}
fn default_pos_bottom() -> String {
    "bottom".to_string()
}
fn default_md() -> String {
    "md".to_string()
}
fn default_stats_style() -> String {
    "gauges".to_string()
}
fn default_label_font() -> String {
    "cyber".to_string()
}
fn default_media_fit() -> String {
    "cover".to_string()
}
fn default_zoom() -> f32 {
    1.0
}
fn default_dim() -> u8 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CoolerOverlayItem {
    pub id: u32,
    /// "gpu_temp" | "gpu_load" | "cpu_load" | "ram_pct" | "ram_gb" | "time" | "date" | "weekday" | "text"
    pub kind: String,
    /// Normalized center X on the LCD canvas (0.0..=1.0)
    pub x: f32,
    /// Normalized center Y on the LCD canvas (0.0..=1.0)
    pub y: f32,
    /// Font/widget scale (1..=8)
    pub size: u8,
    /// Per-element hex color (e.g. "#10b981")
    pub color_hex: String,
    /// "text" | "pill" | "bar" | "gauge"
    pub style: String,
    /// Show prefix label ("GPU", "CPU", "RAM")
    pub show_label: bool,
    /// Custom text when kind == "text"
    pub text: String,
    pub visible: bool,
}

pub fn default_cooler_overlays() -> Vec<CoolerOverlayItem> {
    vec![
        CoolerOverlayItem {
            id: 1,
            kind: "text".to_string(),
            x: 0.50,
            y: 0.10,
            size: 2,
            color_hex: "#10b981".to_string(),
            style: "text".to_string(),
            show_label: false,
            text: "RYZ".to_string(),
            visible: true,
        },
        CoolerOverlayItem {
            id: 2,
            kind: "time".to_string(),
            x: 0.50,
            y: 0.27,
            size: 5,
            color_hex: "#f8fafc".to_string(),
            style: "text".to_string(),
            show_label: false,
            text: String::new(),
            visible: true,
        },
        CoolerOverlayItem {
            id: 3,
            kind: "date".to_string(),
            x: 0.50,
            y: 0.42,
            size: 2,
            color_hex: "#94f2cf".to_string(),
            style: "text".to_string(),
            show_label: false,
            text: String::new(),
            visible: true,
        },
        CoolerOverlayItem {
            id: 4,
            kind: "gpu_temp".to_string(),
            x: 0.21,
            y: 0.74,
            size: 2,
            color_hex: "#10b981".to_string(),
            style: "gauge".to_string(),
            show_label: true,
            text: String::new(),
            visible: true,
        },
        CoolerOverlayItem {
            id: 5,
            kind: "cpu_load".to_string(),
            x: 0.50,
            y: 0.74,
            size: 2,
            color_hex: "#06b6d4".to_string(),
            style: "gauge".to_string(),
            show_label: true,
            text: String::new(),
            visible: true,
        },
        CoolerOverlayItem {
            id: 6,
            kind: "ram_pct".to_string(),
            x: 0.79,
            y: 0.74,
            size: 2,
            color_hex: "#a855f7".to_string(),
            style: "gauge".to_string(),
            show_label: true,
            text: String::new(),
            visible: true,
        },
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoolerConfig {
    pub enabled: bool,
    pub theme: String,
    pub brightness: u8,
    pub rotation: u16,
    pub show_clock: bool,
    pub show_gpu_temp: bool,
    pub show_cpu_load: bool,
    pub show_ram: bool,
    pub custom_label: String,
    pub accent_hex: String,
    #[serde(default = "default_mask")]
    pub mask: String,
    #[serde(default = "default_text_hex")]
    pub text_hex: String,
    #[serde(default)]
    pub show_gpu_load: bool,
    #[serde(default)]
    pub show_ram_gb: bool,
    #[serde(default = "default_true")]
    pub show_date: bool,
    #[serde(default = "default_true")]
    pub use_24h: bool,
    #[serde(default)]
    pub show_seconds: bool,
    #[serde(default = "default_pos_top")]
    pub clock_position: String,
    #[serde(default = "default_md")]
    pub clock_size: String,
    #[serde(default = "default_stats_style")]
    pub stats_style: String,
    #[serde(default = "default_pos_bottom")]
    pub stats_position: String,
    #[serde(default = "default_label_font")]
    pub label_font: String,
    #[serde(default)]
    pub media_file: String,
    #[serde(default = "default_media_fit")]
    pub media_fit: String,
    #[serde(default = "default_zoom")]
    pub media_zoom: f32,
    #[serde(default)]
    pub media_pan_x: f32,
    #[serde(default)]
    pub media_pan_y: f32,
    #[serde(default = "default_dim")]
    pub media_dim: u8,
    #[serde(default)]
    pub media_blur: u8,
    #[serde(default = "default_true")]
    pub overlays_enabled: bool,
    #[serde(default = "default_cooler_overlays")]
    pub overlays: Vec<CoolerOverlayItem>,
}

impl Default for CoolerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            theme: "cyber".to_string(),
            brightness: 100,
            rotation: 0,
            show_clock: true,
            show_gpu_temp: true,
            show_cpu_load: true,
            show_ram: true,
            custom_label: "RYZ".to_string(),
            accent_hex: "#10b981".to_string(),
            mask: default_mask(),
            text_hex: default_text_hex(),
            show_gpu_load: false,
            show_ram_gb: false,
            show_date: true,
            use_24h: true,
            show_seconds: false,
            clock_position: default_pos_top(),
            clock_size: default_md(),
            stats_style: default_stats_style(),
            stats_position: default_pos_bottom(),
            label_font: default_label_font(),
            media_file: String::new(),
            media_fit: default_media_fit(),
            media_zoom: 1.0,
            media_pan_x: 0.0,
            media_pan_y: 0.0,
            media_dim: 30,
            media_blur: 0,
            overlays_enabled: true,
            overlays: default_cooler_overlays(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelSpec {
    pub model_name: String,
    pub width: u32,
    pub height: u32,
    pub is_circular: bool,
    pub is_rgb565: bool,
}

/// Resolves TRCC handshake `(pm, pm_sub)` to exact panel dimensions, shape, and codec.
pub fn resolve_panel_spec(pm: u8, pm_sub: u8) -> PanelSpec {
    match (pm, pm_sub) {
        (32, _) => PanelSpec {
            model_name: if pm_sub == 1 {
                "Frozen Warframe Pro".to_string()
            } else {
                "Elite Vision".to_string()
            },
            width: 320,
            height: 320,
            is_circular: false,
            is_rgb565: true,
        },
        (5, _) => PanelSpec {
            model_name: "Mjolnir Vision".to_string(),
            width: 320,
            height: 240,
            is_circular: false,
            is_rgb565: false,
        },
        (7, _) | (14, _) => PanelSpec {
            model_name: if pm_sub == 2 {
                "Mjolnir Vision Pro".to_string()
            } else {
                "Stream Vision".to_string()
            },
            width: 640,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
        (9, _) | (11, _) => PanelSpec {
            model_name: "Thermalright Wide LCD".to_string(),
            width: 854,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
        (10, _) | (16, _) => PanelSpec {
            model_name: "Thermalright Vision".to_string(),
            width: 960,
            height: 540,
            is_circular: false,
            is_rgb565: false,
        },
        (12, _) => PanelSpec {
            model_name: "Thermalright Vision 800".to_string(),
            width: 800,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
        (13, _) | (17, _) => PanelSpec {
            model_name: "Thermalright Bar 960".to_string(),
            width: 960,
            height: 320,
            is_circular: false,
            is_rgb565: false,
        },
        (15, _) => PanelSpec {
            model_name: "Thermalright Bar 640".to_string(),
            width: 640,
            height: 172,
            is_circular: false,
            is_rgb565: false,
        },
        (63, _) | (64, _) | (1, 48) => PanelSpec {
            model_name: "Thermalright Ultra Wide".to_string(),
            width: 1600,
            height: 720,
            is_circular: false,
            is_rgb565: false,
        },
        (65, _) | (66, _) | (1, 49) => PanelSpec {
            model_name: "Thermalright Panoramic".to_string(),
            width: 1920,
            height: 462,
            is_circular: false,
            is_rgb565: false,
        },
        (68, _) => PanelSpec {
            model_name: "Thermalright Vision 1280".to_string(),
            width: 1280,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
        (69, _) => PanelSpec {
            model_name: "Thermalright Panoramic 440".to_string(),
            width: 1920,
            height: 440,
            is_circular: false,
            is_rgb565: false,
        },
        (1, _) => PanelSpec {
            model_name: "Grand Vision".to_string(),
            width: 480,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
        (3, _) => PanelSpec {
            model_name: "Core Vision".to_string(),
            width: 480,
            height: 480,
            is_circular: true,
            is_rgb565: false,
        },
        (4, _) => PanelSpec {
            model_name: "Hyper Vision".to_string(),
            width: 480,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
        (6, _) => PanelSpec {
            model_name: if pm_sub == 2 {
                "Frozen Vision V2".to_string()
            } else {
                "Frozen Warframe Ultra".to_string()
            },
            width: 480,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
        _ => PanelSpec {
            model_name: format!("Thermalright LCD (PM {pm})"),
            width: 480,
            height: 480,
            is_circular: false,
            is_rgb565: false,
        },
    }
}

/// Builds the exact 64-byte TRCC USBLCDNEW frame header + payload.
pub fn build_frame_packet(width: u32, height: u32, is_rgb565: bool, payload: &[u8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(64 + payload.len());
    let mut hdr = [0u8; 64];
    hdr[0..4].copy_from_slice(&[0x12, 0x34, 0x56, 0x78]);
    let mode: u32 = if is_rgb565 { 3 } else { 2 };
    hdr[4..8].copy_from_slice(&mode.to_le_bytes());
    hdr[8..12].copy_from_slice(&width.to_le_bytes());
    hdr[12..16].copy_from_slice(&height.to_le_bytes());
    // SSCRM_CMD_TYPE_PICTURE = 2
    hdr[56..60].copy_from_slice(&2u32.to_le_bytes());
    hdr[60..64].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    packet.extend_from_slice(&hdr);
    packet.extend_from_slice(payload);
    packet
}

/// Encodes an RGB8 image as big-endian RGB565 matching TRCC's `FormCZTV.ImageTo565`.
pub fn encode_rgb565_be(img: &RgbImage) -> Vec<u8> {
    let raw = img.as_raw();
    let mut out = Vec::with_capacity((img.width() * img.height() * 2) as usize);
    for px in raw.chunks_exact(3) {
        let r = px[0];
        let g = px[1];
        let b = px[2];
        let hi = (r & 0xF8) | (g >> 5);
        let lo = ((g << 3) & 0xE0) | (b >> 3);
        out.push(hi);
        out.push(lo);
    }
    out
}

pub fn apply_rotation_and_brightness(
    img: DynamicImage,
    rotation: u16,
    brightness: u8,
    target_w: u32,
    target_h: u32,
) -> RgbImage {
    let rotated = match rotation % 360 {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };
    let resized = if rotated.dimensions() != (target_w, target_h) {
        rotated.resize_exact(target_w, target_h, image::imageops::FilterType::Triangle)
    } else {
        rotated
    };
    let mut rgb = resized.to_rgb8();
    if brightness < 100 {
        let scale = brightness as f32 / 100.0;
        for px in rgb.as_mut() {
            *px = (*px as f32 * scale).round().clamp(0.0, 255.0) as u8;
        }
    }
    rgb
}

fn encode_jpeg_within_limit(img: &RgbImage) -> Result<Vec<u8>, String> {
    for &quality in &[78u8, 68, 58, 48, 40] {
        let mut buf = Vec::new();
        let mut enc = JpegEncoder::new_with_quality(&mut buf, quality);
        enc.encode_image(img).map_err(|e| format!("JPEG encode error: {e}"))?;
        if buf.len() < MAX_JPEG_PAYLOAD {
            return Ok(buf);
        }
    }
    Err("Encoded JPEG exceeded 450KB limit".to_string())
}

pub struct ThermalrightCoolerEngine {
    interface: Option<nusb::Interface>,
    info: CoolerDeviceInfo,
    is_rgb565: bool,
    last_connect_attempt: Option<Instant>,
}

impl Default for ThermalrightCoolerEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ThermalrightCoolerEngine {
    fn drop(&mut self) {
        self.disconnect();
    }
}

impl ThermalrightCoolerEngine {
    pub fn new() -> Self {
        Self {
            interface: None,
            info: CoolerDeviceInfo::default(),
            is_rgb565: false,
            last_connect_attempt: None,
        }
    }

    pub fn info(&self) -> CoolerDeviceInfo {
        self.info.clone()
    }

    pub fn is_connected(&self) -> bool {
        self.interface.is_some() && self.info.connected
    }

    pub fn set_trcc_running(&mut self, running: bool) {
        self.info.trcc_running = running;
    }

    pub fn disconnect(&mut self) {
        self.interface = None;
        self.info.connected = false;
    }

    pub fn ensure_connected(&mut self, bypass_backoff: bool) -> bool {
        if self.interface.is_some() && self.info.connected {
            return true;
        }
        if !bypass_backoff {
            if let Some(last) = self.last_connect_attempt {
                if last.elapsed() < RECONNECT_BACKOFF {
                    return false;
                }
            }
        }
        self.last_connect_attempt = Some(Instant::now());

        if let Err(err) = self.connect_inner() {
            self.disconnect();
            self.info.last_error = Some(err);
            false
        } else {
            self.info.last_error = None;
            true
        }
    }

    fn connect_inner(&mut self) -> Result<(), String> {
        let devices = nusb::list_devices().map_err(|e| format!("USB scan failed: {e}"))?;
        let dev_info = devices
            .into_iter()
            .find(|d| d.vendor_id() == TRCC_VID && d.product_id() == TRCC_PID)
            .ok_or_else(|| "Cooler display not found (VID:87AD PID:70DB)".to_string())?;

        let device = dev_info
            .open()
            .map_err(|e| format!("Cannot open display (TRCC may be using it): {e}"))?;
        let iface = device
            .claim_interface(0)
            .map_err(|e| format!("Cannot claim USB interface 0: {e}"))?;

        let mut handshake = vec![0u8; 64];
        handshake[0..4].copy_from_slice(&[0x12, 0x34, 0x56, 0x78]);
        handshake[56] = 0x01;

        let out_res = pollster::block_on(async {
            iface.bulk_out(EP_OUT, handshake).await
        });
        out_res
            .into_result()
            .map_err(|e| format!("Handshake write failed: {e}"))?;

        let in_res = pollster::block_on(async {
            iface.bulk_in(EP_IN, RequestBuffer::new(1024)).await
        });
        let resp = in_res
            .into_result()
            .map_err(|e| format!("Handshake read failed: {e}"))?;

        if resp.len() <= 24 || resp[24] == 0 {
            return Err("Invalid handshake response from cooler display".to_string());
        }

        let pm = resp[24];
        let pm_sub = resp.get(36).copied().unwrap_or(0);
        let serial = if resp.len() >= 57 && resp[56] == 0x81 {
            format!("{:02X}{:02X}{:02X}{:02X}", resp[48], resp[49], resp[50], resp[51])
        } else {
            dev_info.serial_number().unwrap_or_default().to_string()
        };

        let spec = resolve_panel_spec(pm, pm_sub);
        self.is_rgb565 = spec.is_rgb565;
        self.info.connected = true;
        self.info.pm = pm;
        self.info.pm_sub = pm_sub;
        self.info.model_name = spec.model_name;
        self.info.width = spec.width;
        self.info.height = spec.height;
        self.info.is_circular = spec.is_circular;
        self.info.encoding = if spec.is_rgb565 {
            "RGB565".to_string()
        } else {
            "JPEG".to_string()
        };
        self.info.serial = serial;
        self.interface = Some(iface);
        Ok(())
    }

    #[allow(dead_code)]
    pub fn send_jpeg_bytes(
        &mut self,
        jpeg_bytes: &[u8],
        rotation: u16,
        brightness: u8,
    ) -> Result<(), String> {
        if !self.ensure_connected(false) {
            return Err(self
                .info
                .last_error
                .clone()
                .unwrap_or_else(|| "Cooler disconnected".to_string()));
        }

        let need_transform = self.is_rgb565 || rotation % 360 != 0 || brightness < 100;
        let payload = if need_transform {
            let decoded =
                image::load_from_memory(jpeg_bytes).map_err(|e| format!("Decode failed: {e}"))?;
            let rgb = apply_rotation_and_brightness(
                decoded,
                rotation,
                brightness,
                self.info.width,
                self.info.height,
            );
            if self.is_rgb565 {
                encode_rgb565_be(&rgb)
            } else {
                encode_jpeg_within_limit(&rgb)?
            }
        } else if jpeg_bytes.len() < MAX_JPEG_PAYLOAD {
            jpeg_bytes.to_vec()
        } else {
            let decoded =
                image::load_from_memory(jpeg_bytes).map_err(|e| format!("Decode failed: {e}"))?;
            let rgb =
                apply_rotation_and_brightness(decoded, 0, 100, self.info.width, self.info.height);
            encode_jpeg_within_limit(&rgb)?
        };

        self.write_payload(&payload)
    }

    pub fn send_rgb_image(
        &mut self,
        img: &RgbImage,
        rotation: u16,
        brightness: u8,
    ) -> Result<(), String> {
        if !self.ensure_connected(false) {
            return Err(self
                .info
                .last_error
                .clone()
                .unwrap_or_else(|| "Cooler disconnected".to_string()));
        }

        let need_transform = rotation % 360 != 0
            || brightness < 100
            || img.width() != self.info.width
            || img.height() != self.info.height;

        let owned;
        let rgb: &RgbImage = if need_transform {
            let mut work = match rotation % 360 {
                90 => image::imageops::rotate90(img),
                180 => image::imageops::rotate180(img),
                270 => image::imageops::rotate270(img),
                _ => img.clone(),
            };
            if work.width() != self.info.width || work.height() != self.info.height {
                work = image::imageops::resize(
                    &work,
                    self.info.width,
                    self.info.height,
                    image::imageops::FilterType::Triangle,
                );
            }
            if brightness < 100 {
                let scale_256 = (brightness as u32 * 256) / 100;
                for px in work.as_mut() {
                    *px = ((*px as u32 * scale_256) >> 8) as u8;
                }
            }
            owned = work;
            &owned
        } else {
            img
        };

        let payload = if self.is_rgb565 {
            encode_rgb565_be(rgb)
        } else {
            encode_jpeg_within_limit(rgb)?
        };

        self.write_payload(&payload)
    }

    #[allow(dead_code)]
    pub fn send_fallback_frame(
        &mut self,
        config: &CoolerConfig,
        sensors: &SystemSensors,
    ) -> Result<(), String> {
        if !self.ensure_connected(false) {
            return Err(self
                .info
                .last_error
                .clone()
                .unwrap_or_else(|| "Cooler disconnected".to_string()));
        }
        let img = render_fallback_image(self.info.width, self.info.height, config, sensors);
        let rgb = apply_rotation_and_brightness(
            DynamicImage::ImageRgb8(img),
            config.rotation,
            config.brightness,
            self.info.width,
            self.info.height,
        );
        let payload = if self.is_rgb565 {
            encode_rgb565_be(&rgb)
        } else {
            encode_jpeg_within_limit(&rgb)?
        };
        self.write_payload(&payload)
    }

    pub fn send_blackout(&mut self) {
        if !self.is_connected() {
            return;
        }
        let black = RgbImage::new(self.info.width, self.info.height);
        let payload = if self.is_rgb565 {
            Ok(encode_rgb565_be(&black))
        } else {
            encode_jpeg_within_limit(&black)
        };
        if let Ok(bytes) = payload {
            let _ = self.write_payload(&bytes);
        }
    }

    fn write_payload(&mut self, payload: &[u8]) -> Result<(), String> {
        let packet = build_frame_packet(self.info.width, self.info.height, self.is_rgb565, payload);
        let send_zlp = packet.len() % 512 == 0;
        let iface = self
            .interface
            .as_ref()
            .ok_or_else(|| "Cooler interface missing".to_string())?;

        let write_res = pollster::block_on(async {
            let res = iface.bulk_out(EP_OUT, packet).await;
            res.into_result()?;
            if send_zlp {
                let zlp = iface.bulk_out(EP_OUT, Vec::new()).await;
                zlp.into_result()?;
            }
            Ok::<(), nusb::transfer::TransferError>(())
        });

        match write_res {
            Ok(()) => {
                self.info.frames_sent += 1;
                self.info.last_error = None;
                Ok(())
            }
            Err(e) => {
                let msg = format!("USB write failed: {e}");
                self.info.last_error = Some(msg.clone());
                self.disconnect();
                Err(msg)
            }
        }
    }
}

#[allow(dead_code)]
fn parse_hex_color(hex: &str) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(16);
        let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(185);
        let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(129);
        [r, g, b]
    } else {
        [16, 185, 129]
    }
}

/// Crisp native Rust fallback frame used when window is minimized/hidden in tray.
#[allow(dead_code)]
fn render_fallback_image(
    width: u32,
    height: u32,
    config: &CoolerConfig,
    sensors: &SystemSensors,
) -> RgbImage {
    let mut img = RgbImage::from_pixel(width, height, image::Rgb([6, 10, 8]));
    let accent = parse_hex_color(&config.accent_hex);

    if !config.enabled {
        return img;
    }

    // Subtle glowing accent border bar at top and bottom
    let bar_h = (height / 80).max(3);
    for y in 0..bar_h {
        for x in 0..width {
            img.put_pixel(x, y, image::Rgb(accent));
            img.put_pixel(x, height - 1 - y, image::Rgb(accent));
        }
    }

    // Draw clock centered near top
    let scale_lg = (width / 64).max(3);
    let scale_md = (width / 110).max(2);
    if config.show_clock {
        draw_text_centered(&mut img, &sensors.time_str, height / 6, scale_lg, [242, 248, 244]);
        draw_text_centered(&mut img, &sensors.date_str, height / 6 + scale_lg * 9, scale_md, accent);
    }

    // Draw sensor text rows
    let mut y = height / 2;
    let line_step = scale_md * 11;
    if config.show_gpu_temp {
        let txt = match sensors.gpu_temp_c {
            Some(t) => format!("GPU {}C", t),
            None => "GPU --".to_string(),
        };
        draw_text_centered(&mut img, &txt, y, scale_md, accent);
        y += line_step;
    }
    if config.show_cpu_load {
        let txt = format!("CPU {}%", sensors.cpu_load_pct);
        draw_text_centered(&mut img, &txt, y, scale_md, [220, 236, 226]);
        y += line_step;
    }
    if config.show_ram {
        let txt = format!("RAM {}%", sensors.ram_load_pct);
        draw_text_centered(&mut img, &txt, y, scale_md, [160, 210, 245]);
    }
    if !config.custom_label.trim().is_empty() {
        let lbl = config.custom_label.trim().to_ascii_uppercase();
        draw_text_centered(&mut img, &lbl, height.saturating_sub(scale_md * 14), scale_md, accent);
    }

    img
}

#[allow(dead_code)]
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        '%' => [0x19, 0x19, 0x02, 0x04, 0x08, 0x13, 0x13],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        _ => [0x00; 7],
    }
}

#[allow(dead_code)]
fn draw_text_centered(img: &mut RgbImage, text: &str, y_top: u32, scale: u32, color: [u8; 3]) {
    let char_w = 6 * scale;
    let total_w = (text.chars().count() as u32) * char_w;
    let start_x = img.width().saturating_sub(total_w) / 2;
    for (ci, ch) in text.chars().enumerate() {
        let rows = glyph_5x7(ch);
        let cx = start_x + (ci as u32) * char_w;
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits & (1 << (4 - rx))) != 0 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = cx + rx * scale + sx;
                            let py = y_top + (ry as u32) * scale + sy;
                            if px < img.width() && py < img.height() {
                                img.put_pixel(px, py, image::Rgb(color));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_resolution_mapping_matches_trcc() {
        let p32 = resolve_panel_spec(32, 1);
        assert_eq!((p32.width, p32.height, p32.is_rgb565), (320, 320, true));

        let p3 = resolve_panel_spec(3, 0);
        assert_eq!((p3.width, p3.height, p3.is_circular, p3.is_rgb565), (480, 480, true, false));

        let p1 = resolve_panel_spec(1, 0);
        assert_eq!((p1.width, p1.height, p1.is_rgb565), (480, 480, false));

        let p5 = resolve_panel_spec(5, 0);
        assert_eq!((p5.width, p5.height), (320, 240));

        let p7 = resolve_panel_spec(7, 0);
        assert_eq!((p7.width, p7.height), (640, 480));

        let p63 = resolve_panel_spec(63, 0);
        assert_eq!((p63.width, p63.height), (1600, 720));

        let p65 = resolve_panel_spec(65, 0);
        assert_eq!((p65.width, p65.height), (1920, 462));
    }

    #[test]
    fn frame_packet_header_matches_usblcdnew_protocol() {
        let payload = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x01, 0x02];
        let pkt = build_frame_packet(480, 480, false, &payload);
        assert_eq!(pkt.len(), 64 + payload.len());
        assert_eq!(&pkt[0..4], &[0x12, 0x34, 0x56, 0x78]);
        assert_eq!(u32::from_le_bytes(pkt[4..8].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(pkt[8..12].try_into().unwrap()), 480);
        assert_eq!(u32::from_le_bytes(pkt[12..16].try_into().unwrap()), 480);
        assert_eq!(u32::from_le_bytes(pkt[56..60].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(pkt[60..64].try_into().unwrap()), payload.len() as u32);
        assert_eq!(&pkt[64..], payload.as_slice());

        let pkt565 = build_frame_packet(320, 320, true, &payload);
        assert_eq!(u32::from_le_bytes(pkt565[4..8].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(pkt565[8..12].try_into().unwrap()), 320);
    }

    #[test]
    fn rgb565_big_endian_encoding_matches_trcc() {
        let mut img = RgbImage::new(2, 1);
        img.put_pixel(0, 0, image::Rgb([255, 0, 0])); // pure red -> 0xF8, 0x00
        img.put_pixel(1, 0, image::Rgb([0, 255, 0])); // pure green -> 0x07, 0xE0
        let enc = encode_rgb565_be(&img);
        assert_eq!(enc, vec![0xF8, 0x00, 0x07, 0xE0]);
    }
}
