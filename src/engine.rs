use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use gpui::RenderImage;

use crate::cooler_render::{
    CoolerMediaCache, render_cooler_frame, rgba_to_bgra_render_image, rgba_to_rgb_image,
};
use crate::hw::cooler_hw::{
    CoolerConfig, CoolerDeviceInfo, CoolerOverlayItem, ThermalrightCoolerEngine,
    default_cooler_overlays,
};
use serde::{Deserialize, Serialize};
use crate::hw::effects::{PreviewFrame, ZoneConfig, generate_led_buffer};
use crate::hw::gpu_hw::{
    GpuTelemetryInfo, MsiGpuHardwareEngine, detect_gpu_hardware, get_process_ram_mb,
};
use crate::hw::msi_hw::MsiHardwareEngine;
use crate::hw::sensors::{SensorMonitor, SystemSensors};
use crate::state::{
    AppSettings, AppState, CustomProfile, check_windows_autostartup, resolve_config_path,
    set_windows_autostartup,
};

pub const MAX_COOLER_MEDIA_BYTES: usize = 25 * 1024 * 1024;

const CONFLICTING_EXE_NAMES: &[&str] = &[
    "ryzrgb.exe",
    "ledkeeper2.exe",
    "mysticlight.exe",
    "signalrgb.exe",
    "openrgb.exe",
];

const TRCC_EXE_NAMES: &[&str] = &["trcc.exe", "usblcdnew.exe", "usblcd.exe"];

#[derive(Debug, Clone)]
pub struct ConflictingProcess {
    pub pid: u32,
    pub name: String,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct TelemetrySnapshot {
    pub mb_connected: bool,
    pub mb_in_sync: bool,
    pub mb_packets: u64,
    pub mb_errors: i32,
    pub gpu_connected: bool,
    pub gpu_packets: u64,
    pub gpu_errors: i32,
    pub gpu_info: GpuTelemetryInfo,
    pub master_power: bool,
    pub sync_all: bool,
    pub gpu_independent_brightness: bool,
    pub active_mb_brightness: i32,
    pub active_gpu_brightness: i32,
    pub stream_rate_fps: u32,
    pub live_fps: f32,
    pub ram_mb: f32,
    pub config_path: PathBuf,
    pub conflicting_processes: Vec<ConflictingProcess>,
}

pub struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = OsStr::new("Local\\RYZRGB_SingleInstance")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let handle = CreateMutexW(null(), 0, name.as_ptr());
        if handle.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            return None;
        }
        Some(SingleInstanceGuard(handle))
    }
}

fn find_processes_by_name(names: &[&str]) -> Vec<ConflictingProcess> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;

    let mut result = Vec::new();
    let self_pid = unsafe { GetCurrentProcessId() };

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
            return result;
        }

        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;

        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                if entry.th32ProcessID != self_pid {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                    let lower = name.to_ascii_lowercase();
                    if names.iter().any(|&c| c == lower) {
                        result.push(ConflictingProcess {
                            pid: entry.th32ProcessID,
                            name,
                        });
                    }
                }
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }

        CloseHandle(snapshot);
    }

    result
}

pub fn detect_conflicting_processes() -> Vec<ConflictingProcess> {
    find_processes_by_name(CONFLICTING_EXE_NAMES)
}

pub fn detect_trcc_processes() -> Vec<ConflictingProcess> {
    find_processes_by_name(TRCC_EXE_NAMES)
}

pub fn cooler_media_dir(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("cooler_media")
}

fn sanitize_media_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("media.png");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned == "." || cleaned == ".." {
        "media.png".to_string()
    } else {
        cleaned
    }
}

struct TimerPeriodGuard;

impl TimerPeriodGuard {
    fn new() -> Self {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Media::timeBeginPeriod(1);
        }
        Self
    }
}

impl Drop for TimerPeriodGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            windows_sys::Win32::Media::timeEndPeriod(1);
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedCoolerTheme {
    pub name: String,
    pub config: CoolerConfig,
}

fn cooler_themes_path(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("cooler_themes.json")
}

struct CoolerUsbPending {
    seq: u64,
    frame: Option<(image::RgbImage, u16, u8, bool, bool)>,
    dirty: bool,
    animated: bool,
}

pub struct AppEngine {
    pub state: Arc<Mutex<AppState>>,
    pub saved_cooler_themes: Arc<Mutex<Vec<SavedCoolerTheme>>>,
    pub mb_hw: Arc<Mutex<MsiHardwareEngine>>,
    pub gpu_hw: Arc<Mutex<MsiGpuHardwareEngine>>,
    gpu_target: Arc<Mutex<(u8, u8, u8, i32)>>,
    pub cooler_hw: Arc<Mutex<ThermalrightCoolerEngine>>,
    pub cooler_sensors: Arc<Mutex<SystemSensors>>,
    pub preview: Arc<Mutex<PreviewFrame>>,
    pub latest_cooler_image: Arc<Mutex<(u64, Option<Arc<RenderImage>>)>>,
    cooler_usb_slot: Arc<(Mutex<CoolerUsbPending>, Condvar)>,
    cooler_gen: Arc<AtomicU64>,
    pub gpu_info: GpuTelemetryInfo,
    pub config_path: PathBuf,
    live_fps_x10: Arc<AtomicU32>,
    stop_flag: Arc<AtomicBool>,
    quitting: Arc<AtomicBool>,
    pub main_hwnd: AtomicIsize,
    worker: Mutex<Option<JoinHandle<()>>>,
    gpu_worker: Mutex<Option<JoinHandle<()>>>,
    cooler_worker: Mutex<Option<JoinHandle<()>>>,
    cooler_usb_worker: Mutex<Option<JoinHandle<()>>>,
}

impl AppEngine {
    pub fn start() -> Arc<Self> {
        let config_path = resolve_config_path();
        let mut initial_state = AppState::default();
        if !initial_state.load_from_file(&config_path) {
            let _ = initial_state.save_to_file(&config_path);
        }
        initial_state.settings.auto_startup = check_windows_autostartup();

        let gpu_info = detect_gpu_hardware();
        let loaded_themes: Vec<SavedCoolerTheme> =
            std::fs::read_to_string(cooler_themes_path(&config_path))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();

        let engine = Arc::new(Self {
            state: Arc::new(Mutex::new(initial_state)),
            saved_cooler_themes: Arc::new(Mutex::new(loaded_themes)),
            mb_hw: Arc::new(Mutex::new(MsiHardwareEngine::new())),
            gpu_hw: Arc::new(Mutex::new(MsiGpuHardwareEngine::new())),
            gpu_target: Arc::new(Mutex::new((0, 0, 0, 0))),
            cooler_hw: Arc::new(Mutex::new(ThermalrightCoolerEngine::new())),
            cooler_sensors: Arc::new(Mutex::new(SystemSensors::default())),
            preview: Arc::new(Mutex::new(PreviewFrame::default())),
            latest_cooler_image: Arc::new(Mutex::new((0, None))),
            cooler_usb_slot: Arc::new((
                Mutex::new(CoolerUsbPending {
                    seq: 0,
                    frame: None,
                    dirty: false,
                    animated: true,
                }),
                Condvar::new(),
            )),
            cooler_gen: Arc::new(AtomicU64::new(0)),
            gpu_info,
            config_path,
            live_fps_x10: Arc::new(AtomicU32::new(600)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            quitting: Arc::new(AtomicBool::new(false)),
            main_hwnd: AtomicIsize::new(0),
            worker: Mutex::new(None),
            gpu_worker: Mutex::new(None),
            cooler_worker: Mutex::new(None),
            cooler_usb_worker: Mutex::new(None),
        });

        let w1 = spawn_streaming_worker(Arc::clone(&engine));
        *engine.worker.lock().unwrap() = Some(w1);
        let w2 = spawn_gpu_worker(Arc::clone(&engine));
        *engine.gpu_worker.lock().unwrap() = Some(w2);
        let w3 = spawn_cooler_worker(Arc::clone(&engine));
        *engine.cooler_worker.lock().unwrap() = Some(w3);
        let w4 = spawn_cooler_usb_worker(Arc::clone(&engine));
        *engine.cooler_usb_worker.lock().unwrap() = Some(w4);

        engine
    }

    pub fn set_main_hwnd(&self, hwnd: isize) {
        self.main_hwnd.store(hwnd, Ordering::SeqCst);
    }

    pub fn show_main_window(&self) {
        let raw = self.main_hwnd.load(Ordering::SeqCst);
        if raw != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                BringWindowToTop, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsZoomed, SW_RESTORE,
                SW_SHOW, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SetForegroundWindow, SetWindowPos,
                ShowWindow,
            };
            let hwnd = raw as windows_sys::Win32::Foundation::HWND;
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
                let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
                let _ = SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
                #[cfg(windows)]
                crate::apply_rounded_window_frame(raw, IsZoomed(hwnd) != 0);
            }
        }
    }

    pub fn hide_main_window(&self) {
        let raw = self.main_hwnd.load(Ordering::SeqCst);
        if raw != 0 {
            use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, ShowWindow};
            let hwnd = raw as windows_sys::Win32::Foundation::HWND;
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }

    pub fn telemetry(&self) -> TelemetrySnapshot {
        let s = self.state.lock().unwrap();
        let mb = self.mb_hw.lock().unwrap();
        let gpu = self.gpu_hw.lock().unwrap();

        let active_mb_brightness = if s.master_power {
            if s.sync_all {
                s.master_zone.brightness
            } else {
                s.zone1.brightness.max(s.zone2.brightness)
            }
        } else {
            0
        };
        let active_gpu_brightness = if s.master_power {
            if s.gpu_independent_brightness {
                s.gpu_zone.brightness
            } else {
                active_mb_brightness
            }
        } else {
            0
        };

        TelemetrySnapshot {
            mb_connected: mb.is_connected(),
            mb_in_sync: mb.is_in_sync(),
            mb_packets: mb.packets_sent(),
            mb_errors: mb.error_count(),
            gpu_connected: gpu.is_connected(),
            gpu_packets: gpu.packets_sent(),
            gpu_errors: gpu.error_count(),
            gpu_info: self.gpu_info.clone(),
            master_power: s.master_power,
            sync_all: s.sync_all,
            gpu_independent_brightness: s.gpu_independent_brightness,
            active_mb_brightness,
            active_gpu_brightness,
            stream_rate_fps: s.settings.stream_rate_fps,
            live_fps: self.live_fps_x10.load(Ordering::Relaxed) as f32 / 10.0,
            ram_mb: get_process_ram_mb(),
            config_path: self.config_path.clone(),
            conflicting_processes: detect_conflicting_processes(),
        }
    }

    pub fn state_snapshot(&self) -> AppState {
        self.state.lock().unwrap().clone()
    }

    pub fn preview_snapshot(&self) -> PreviewFrame {
        self.preview.lock().unwrap().clone()
    }

    pub fn cooler_info(&self) -> CoolerDeviceInfo {
        self.cooler_hw.lock().unwrap().info()
    }

    pub fn sensors_snapshot(&self) -> SystemSensors {
        self.cooler_sensors.lock().unwrap().clone()
    }

    pub fn live_hw_fps(&self) -> f32 {
        self.live_fps_x10.load(Ordering::Relaxed) as f32 / 10.0
    }

    pub fn save_config(&self) {
        if let Ok(s) = self.state.lock() {
            let _ = s.save_to_file(&self.config_path);
        }
    }

    pub fn set_master_power(&self, enabled: bool) {
        let mut s = self.state.lock().unwrap();
        s.master_power = enabled;
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn toggle_master_power(&self) {
        let mut s = self.state.lock().unwrap();
        s.master_power = !s.master_power;
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn set_sync_all(&self, enabled: bool) {
        let mut s = self.state.lock().unwrap();
        if s.sync_all && !enabled {
            s.zone1 = s.master_zone.clone();
            s.zone2 = s.master_zone.clone();
        }
        s.sync_all = enabled;
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn set_gpu_independent_brightness(&self, enabled: bool) {
        let mut s = self.state.lock().unwrap();
        s.gpu_independent_brightness = enabled;
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn set_gpu_brightness(&self, brightness: i32) {
        let mut s = self.state.lock().unwrap();
        s.gpu_zone.brightness = brightness.clamp(0, 100);
    }

    pub fn mutate_active_zone(&self, zone_key: &str, f: impl FnOnce(&mut ZoneConfig)) {
        let mut s = self.state.lock().unwrap();
        let target = match zone_key {
            "zone1" => &mut s.zone1,
            "zone2" => &mut s.zone2,
            "gpu" => &mut s.gpu_zone,
            _ => &mut s.master_zone,
        };
        f(target);
        target.brightness = target.brightness.clamp(0, 100);
        target.speed = target.speed.clamp(0.1, 5.0);
        target.wave_width = target.wave_width.clamp(0.3, 4.0);
        target.leds_per_fan = target.leds_per_fan.clamp(6, 24);
        target.angle_degrees = target.angle_degrees.rem_euclid(360.0);
        target.palette.ensure_len();
    }

    pub fn apply_zone_to_active(&self, zone: ZoneConfig) {
        let mut s = self.state.lock().unwrap();
        s.master_power = zone.brightness > 0;
        if s.sync_all {
            s.master_zone = zone;
        } else {
            s.zone1 = zone.clone();
            s.zone2 = zone;
        }
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn save_profile(&self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let mut s = self.state.lock().unwrap();
        let active_zone = if s.sync_all {
            s.master_zone.clone()
        } else {
            s.zone1.clone()
        };
        if let Some(existing) = s.profiles.iter_mut().find(|p| p.name == trimmed) {
            existing.zone = active_zone;
        } else {
            s.profiles.push(CustomProfile {
                name: trimmed.to_string(),
                zone: active_zone,
            });
        }
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn apply_profile(&self, index: usize) {
        let mut s = self.state.lock().unwrap();
        if let Some(zone) = s.profiles.get(index).map(|p| p.zone.clone()) {
            s.master_power = true;
            if s.sync_all {
                s.master_zone = zone;
            } else {
                s.zone1 = zone.clone();
                s.zone2 = zone;
            }
            let _ = s.save_to_file(&self.config_path);
        }
    }

    pub fn delete_profile(&self, index: usize) {
        let mut s = self.state.lock().unwrap();
        if index < s.profiles.len() {
            s.profiles.remove(index);
            let _ = s.save_to_file(&self.config_path);
        }
    }

    pub fn mutate_settings(&self, f: impl FnOnce(&mut AppSettings)) {
        let mut s = self.state.lock().unwrap();
        let old_auto = s.settings.auto_startup;
        let old_min = s.settings.start_minimized;
        f(&mut s.settings);
        if s.settings.auto_startup != old_auto
            || (s.settings.auto_startup && s.settings.start_minimized != old_min)
        {
            set_windows_autostartup(s.settings.auto_startup, s.settings.start_minimized);
        }
        s.settings.auto_startup = check_windows_autostartup();
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn mutate_cooler(&self, save: bool, f: impl FnOnce(&mut CoolerConfig)) {
        let mut s = self.state.lock().unwrap();
        f(&mut s.cooler);
        s.cooler.brightness = s.cooler.brightness.clamp(0, 100);
        s.cooler.media_zoom = s.cooler.media_zoom.clamp(0.5, 3.0);
        s.cooler.media_pan_x = s.cooler.media_pan_x.clamp(-100.0, 100.0);
        s.cooler.media_pan_y = s.cooler.media_pan_y.clamp(-100.0, 100.0);
        s.cooler.media_dim = s.cooler.media_dim.min(85);
        s.cooler.media_blur = s.cooler.media_blur.min(16);
        if save {
            let _ = s.save_to_file(&self.config_path);
        }
    }

    pub fn save_cooler_media_from_path(&self, src: &Path) -> Result<String, String> {
        let bytes = std::fs::read(src).map_err(|e| format!("Failed to read file: {e}"))?;
        if bytes.is_empty() {
            return Err("Selected file is empty".to_string());
        }
        if bytes.len() > MAX_COOLER_MEDIA_BYTES {
            return Err("File too large (max 25 MB)".to_string());
        }
        let raw_name = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("media.png");
        let safe_name = sanitize_media_filename(raw_name);
        let dir = cooler_media_dir(&self.config_path);
        std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create folder: {e}"))?;
        std::fs::write(dir.join(&safe_name), &bytes)
            .map_err(|e| format!("Failed to copy media: {e}"))?;

        let mut s = self.state.lock().unwrap();
        s.cooler.media_file = safe_name.clone();
        s.cooler.theme = "custom".to_string();
        let _ = s.save_to_file(&self.config_path);
        Ok(safe_name)
    }

    pub fn clear_cooler_media(&self) {
        let mut s = self.state.lock().unwrap();
        s.cooler.media_file.clear();
        if s.cooler.theme == "custom" {
            s.cooler.theme = "cyber".to_string();
        }
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn saved_cooler_themes(&self) -> Vec<SavedCoolerTheme> {
        self.saved_cooler_themes.lock().unwrap().clone()
    }

    pub fn save_cooler_theme(&self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let cfg = self.state.lock().unwrap().cooler.clone();
        let mut themes = self.saved_cooler_themes.lock().unwrap();
        if let Some(existing) = themes.iter_mut().find(|t| t.name.eq_ignore_ascii_case(trimmed)) {
            existing.config = cfg;
        } else {
            themes.push(SavedCoolerTheme {
                name: trimmed.to_string(),
                config: cfg,
            });
        }
        if let Ok(json) = serde_json::to_string_pretty(&*themes) {
            let _ = std::fs::write(cooler_themes_path(&self.config_path), json);
        }
    }

    pub fn apply_cooler_theme(&self, index: usize) {
        let maybe_cfg = self
            .saved_cooler_themes
            .lock()
            .unwrap()
            .get(index)
            .map(|t| t.config.clone());
        if let Some(cfg) = maybe_cfg {
            let mut s = self.state.lock().unwrap();
            s.cooler = cfg;
            let _ = s.save_to_file(&self.config_path);
        }
    }

    pub fn delete_cooler_theme(&self, index: usize) {
        let mut themes = self.saved_cooler_themes.lock().unwrap();
        if index < themes.len() {
            themes.remove(index);
            if let Ok(json) = serde_json::to_string_pretty(&*themes) {
                let _ = std::fs::write(cooler_themes_path(&self.config_path), json);
            }
        }
    }

    pub fn add_cooler_overlay(&self, kind: &str) -> u32 {
        let mut s = self.state.lock().unwrap();
        let next_id = s
            .cooler
            .overlays
            .iter()
            .map(|o| o.id)
            .max()
            .unwrap_or(0)
            + 1;
        let stagger = ((s.cooler.overlays.len() % 5) as f32 - 2.0) * 0.05;
        let (style, color, size, show_label, text) = match kind {
            "gpu_temp" => ("gauge", "#10b981", 2, true, ""),
            "gpu_load" => ("gauge", "#06b6d4", 2, true, ""),
            "cpu_load" => ("gauge", "#34d399", 2, true, ""),
            "ram_pct" => ("pill", "#a855f7", 2, true, ""),
            "ram_gb" => ("pill", "#c084fc", 2, true, ""),
            "time" => ("text", "#f8fafc", 4, false, ""),
            "date" => ("text", "#94f2cf", 2, false, ""),
            "weekday" => ("text", "#38bdf8", 2, false, ""),
            _ => ("text", "#10b981", 2, false, "RYZ"),
        };
        s.cooler.overlays.push(CoolerOverlayItem {
            id: next_id,
            kind: kind.to_string(),
            x: (0.50 + stagger).clamp(0.15, 0.85),
            y: (0.50 + stagger).clamp(0.15, 0.85),
            size,
            color_hex: color.to_string(),
            style: style.to_string(),
            show_label,
            text: text.to_string(),
            visible: true,
        });
        s.cooler.overlays_enabled = true;
        let _ = s.save_to_file(&self.config_path);
        next_id
    }

    pub fn delete_cooler_overlay(&self, id: u32) {
        let mut s = self.state.lock().unwrap();
        s.cooler.overlays.retain(|o| o.id != id);
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn reset_cooler_overlays(&self) {
        let mut s = self.state.lock().unwrap();
        s.cooler.overlays = default_cooler_overlays();
        s.cooler.overlays_enabled = true;
        let _ = s.save_to_file(&self.config_path);
    }

    pub fn wake_gpu_rgb(&self) -> bool {
        self.gpu_hw.lock().unwrap().auto_fix_gpu()
    }

    pub fn auto_fix_hardware(&self) -> (bool, bool) {
        let mb_ok = self.mb_hw.lock().unwrap().auto_fix_hardware();
        let gpu_ok = self.gpu_hw.lock().unwrap().auto_fix_gpu();
        (mb_ok, gpu_ok)
    }

    pub fn stop_conflicting_processes(&self) -> usize {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };

        let conflicts = detect_conflicting_processes();
        let mut stopped = 0usize;

        for proc in conflicts {
            unsafe {
                let handle = OpenProcess(PROCESS_TERMINATE, 0, proc.pid);
                if !handle.is_null() {
                    if TerminateProcess(handle, 0) != 0 {
                        stopped += 1;
                    }
                    CloseHandle(handle);
                }
            }
        }

        if stopped > 0 {
            thread::sleep(Duration::from_millis(80));
            let _ = self.mb_hw.lock().unwrap().auto_fix_hardware();
            let _ = self.gpu_hw.lock().unwrap().auto_fix_gpu();
        }
        stopped
    }

    pub fn reconnect_cooler(&self) -> CoolerDeviceInfo {
        let trcc_running = !detect_trcc_processes().is_empty();
        let mut cooler = self.cooler_hw.lock().unwrap();
        cooler.set_trcc_running(trcc_running);
        cooler.disconnect();
        if !trcc_running {
            cooler.ensure_connected(true);
        }
        cooler.info()
    }

    pub fn take_over_cooler_from_trcc(&self) -> CoolerDeviceInfo {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };

        for proc in detect_trcc_processes() {
            unsafe {
                let handle = OpenProcess(PROCESS_TERMINATE, 0, proc.pid);
                if !handle.is_null() {
                    let _ = TerminateProcess(handle, 0);
                    CloseHandle(handle);
                }
            }
        }

        thread::sleep(Duration::from_millis(350));
        let mut cooler = self.cooler_hw.lock().unwrap();
        let trcc_running = !detect_trcc_processes().is_empty();
        cooler.set_trcc_running(trcc_running);
        cooler.disconnect();
        cooler.ensure_connected(true);
        cooler.info()
    }

    pub fn shutdown_blackout(&self) {
        if self.quitting.swap(true, Ordering::SeqCst) {
            return;
        }
        self.stop_flag.store(true, Ordering::SeqCst);
        self.cooler_usb_slot.1.notify_all();

        if let Some(handle) = self.worker.lock().unwrap().take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.gpu_worker.lock().unwrap().take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.cooler_worker.lock().unwrap().take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.cooler_usb_worker.lock().unwrap().take() {
            let _ = handle.join();
        }

        self.save_config();

        let zeros = vec![0u8; 360];
        if let Ok(mut mb) = self.mb_hw.lock() {
            mb.stream_spatial_leds(&zeros, &zeros, 0, 0, 0, 0, false, true);
            mb.close();
        }
        if let Ok(mut gpu) = self.gpu_hw.lock() {
            gpu.stream_gpu_leds(0, 0, 0, 0, true);
            gpu.close();
        }
        if let Ok(mut cooler) = self.cooler_hw.lock() {
            cooler.send_blackout();
            cooler.disconnect();
        }
    }
}

fn spawn_gpu_worker(engine: Arc<AppEngine>) -> JoinHandle<()> {
    thread::spawn(move || {
        while !engine.stop_flag.load(Ordering::Relaxed) {
            let (r, g, b, bright) = *engine.gpu_target.lock().unwrap();
            if let Ok(mut gpu) = engine.gpu_hw.lock() {
                gpu.stream_gpu_leds(r, g, b, bright, false);
            }
            thread::sleep(Duration::from_millis(33));
        }
    })
}

fn spawn_cooler_usb_worker(engine: Arc<AppEngine>) -> JoinHandle<()> {
    thread::spawn(move || {
        let mut last_usb_push = Instant::now() - Duration::from_secs(5);
        while !engine.stop_flag.load(Ordering::Relaxed) {
            let taken = {
                let (lock, cvar) = &*engine.cooler_usb_slot;
                let guard = lock.lock().unwrap();
                let mut guard = if !guard.dirty && !engine.stop_flag.load(Ordering::Relaxed) {
                    let (g, _) = cvar.wait_timeout(guard, Duration::from_millis(100)).unwrap();
                    g
                } else {
                    guard
                };
                if guard.dirty {
                    guard.dirty = false;
                    guard.frame.take().map(|f| (f, guard.animated))
                } else {
                    None
                }
            };

            let Some(((rgb, rotation, brightness, enabled, trcc_running), is_animated)) = taken else {
                continue;
            };

            let min_interval = if is_animated {
                Duration::from_millis(33)
            } else {
                Duration::from_millis(350)
            };
            let elapsed = last_usb_push.elapsed();
            if elapsed < min_interval {
                thread::sleep(min_interval - elapsed);
            }
            if engine.stop_flag.load(Ordering::Relaxed) {
                break;
            }

            if let Ok(mut cooler) = engine.cooler_hw.lock() {
                cooler.set_trcc_running(trcc_running);
                if trcc_running {
                    cooler.disconnect();
                } else if enabled {
                    let _ = cooler.send_rgb_image(&rgb, rotation, brightness);
                } else if cooler.is_connected() {
                    cooler.send_blackout();
                }
            }
            last_usb_push = Instant::now();
        }
    })
}

fn spawn_cooler_worker(engine: Arc<AppEngine>) -> JoinHandle<()> {
    thread::spawn(move || {
        let _timer_guard = TimerPeriodGuard::new();
        let mut monitor = SensorMonitor::new();
        let mut media_cache = CoolerMediaCache::new();
        let media_dir = cooler_media_dir(&engine.config_path);
        let start = Instant::now();
        let mut last_sensor_poll = Instant::now() - Duration::from_secs(5);
        let mut last_trcc_check = Instant::now() - Duration::from_secs(5);
        let mut last_anim_render = Instant::now() - Duration::from_secs(5);
        let mut cached_sensors = monitor.poll();
        let mut trcc_running = !detect_trcc_processes().is_empty();
        let mut last_gif_idx: Option<usize> = None;
        let mut last_key = String::new();
        let mut next_tick = Instant::now();
        const RENDER_INTERVAL: Duration = Duration::from_millis(16);

        *engine.cooler_sensors.lock().unwrap() = cached_sensors.clone();

        while !engine.stop_flag.load(Ordering::Relaxed) {
            let now = Instant::now();
            if now < next_tick {
                thread::sleep(next_tick - now);
                continue;
            }
            next_tick += RENDER_INTERVAL;
            let after_sleep = Instant::now();
            if after_sleep > next_tick + RENDER_INTERVAL {
                next_tick = after_sleep + RENDER_INTERVAL;
            }

            if after_sleep.duration_since(last_sensor_poll) >= Duration::from_secs(1) {
                cached_sensors = monitor.poll();
                *engine.cooler_sensors.lock().unwrap() = cached_sensors.clone();
                last_sensor_poll = after_sleep;
            }
            if after_sleep.duration_since(last_trcc_check) >= Duration::from_secs(2) {
                trcc_running = !detect_trcc_processes().is_empty();
                last_trcc_check = after_sleep;
            }

            let config = engine.state.lock().unwrap().cooler.clone();
            let (panel_w, panel_h, is_circular) = {
                let info = engine.cooler_hw.lock().unwrap().info();
                (info.width.max(128), info.height.max(128), info.is_circular)
            };

            let is_media_theme = matches!(config.theme.as_str(), "custom" | "media");
            let cur_gif_idx = if is_media_theme {
                media_cache
                    .current_frame_with_index(&media_dir, &config.media_file)
                    .map(|(i, _)| i)
            } else {
                None
            };
            let has_animated_gif = is_media_theme && media_cache.frame_count() > 1;
            let has_animated_mask = config.mask == "ring";
            let is_procedural_anim =
                matches!(config.theme.as_str(), "cyber" | "matrix" | "liquid" | "rgb_sync");
            let is_animated = has_animated_gif || has_animated_mask || is_procedural_anim;

            // Lightweight fingerprint to skip redundant re-renders on identical static frames
            let key = format!(
                "{}|{panel_w}x{panel_h}|{is_circular}|{}|{}|{}|{}|{}|{:?}|{:?}",
                serde_json::to_string(&config).unwrap_or_default(),
                cached_sensors.time_str,
                cached_sensors.seconds,
                cached_sensors.cpu_load_pct,
                cached_sensors.ram_load_pct,
                cached_sensors.gpu_temp_c.unwrap_or(-1),
                cached_sensors.gpu_load_pct,
                trcc_running,
            );

            let key_changed = key != last_key;
            let gif_advanced = has_animated_gif && cur_gif_idx != last_gif_idx;
            let anim_due = (is_procedural_anim || has_animated_mask)
                && after_sleep.duration_since(last_anim_render) >= Duration::from_millis(33);

            if !key_changed && !gif_advanced && !anim_due {
                continue;
            }

            let preview = engine.preview.lock().unwrap().clone();
            let time_s = start.elapsed().as_secs_f32();
            let render_w = panel_w.min(480);
            let render_h = panel_h.min(480);

            let rgba = render_cooler_frame(
                render_w,
                render_h,
                is_circular,
                time_s,
                &config,
                &cached_sensors,
                &preview,
                &media_dir,
                &mut media_cache,
            );

            // Publish BGRA RenderImage for GPUI GPU preview (never blocked by USB!)
            let render_img = rgba_to_bgra_render_image(&rgba);
            let frame_gen = engine.cooler_gen.fetch_add(1, Ordering::Relaxed) + 1;
            *engine.latest_cooler_image.lock().unwrap() = (frame_gen, Some(render_img));

            // Hand off freshest RGB frame to dedicated USB sender thread (drops stale unconsumed frames)
            let rgb = rgba_to_rgb_image(&rgba);
            {
                let (lock, cvar) = &*engine.cooler_usb_slot;
                let mut guard = lock.lock().unwrap();
                guard.seq = guard.seq.wrapping_add(1);
                guard.frame = Some((rgb, config.rotation, config.brightness, config.enabled, trcc_running));
                guard.dirty = true;
                guard.animated = is_animated;
                cvar.notify_one();
            }

            last_key = key;
            last_gif_idx = cur_gif_idx;
            if anim_due || key_changed {
                last_anim_render = after_sleep;
            }
        }
    })
}

fn spawn_streaming_worker(engine: Arc<AppEngine>) -> JoinHandle<()> {
    thread::spawn(move || {
        let _timer_guard = TimerPeriodGuard::new();
        let mut last_tick = Instant::now();
        let mut next_tick = Instant::now();
        let mut phase_master = 0.0f32;
        let mut phase_z1 = 0.0f32;
        let mut phase_z2 = 0.0f32;
        let mut phase_gpu = 0.0f32;

        while !engine.stop_flag.load(Ordering::Relaxed) {
            let (master_power, sync_all, gpu_indep, master_z, z1, z2, gpu_z, target_fps, auto_heal) = {
                let s = engine.state.lock().unwrap();
                (
                    s.master_power,
                    s.sync_all,
                    s.gpu_independent_brightness,
                    s.master_zone.clone(),
                    s.zone1.clone(),
                    s.zone2.clone(),
                    s.gpu_zone.clone(),
                    s.settings.stream_rate_fps,
                    s.settings.auto_heal_usb,
                )
            };

            let effective_fps = match target_fps {
                33 | 0 => 30u32,
                fps => fps.clamp(10, 90),
            };
            let interval = Duration::from_micros((1_000_000 / effective_fps).max(11_111) as u64);

            let now = Instant::now();
            if now < next_tick {
                thread::sleep(next_tick - now);
                continue;
            }

            let tick_now = Instant::now();
            let dt = tick_now.duration_since(last_tick).as_secs_f32().clamp(0.0001, 0.25);
            last_tick = tick_now;
            let live_fps = (1.0 / dt).clamp(0.0, 240.0);
            engine
                .live_fps_x10
                .store((live_fps * 10.0).round() as u32, Ordering::Relaxed);

            phase_master = (phase_master + dt * master_z.speed.max(0.05)).rem_euclid(10_000.0);
            phase_z1 = (phase_z1 + dt * z1.speed.max(0.05)).rem_euclid(10_000.0);
            phase_z2 = (phase_z2 + dt * z2.speed.max(0.05)).rem_euclid(10_000.0);
            phase_gpu = (phase_gpu + dt * gpu_z.speed.max(0.05)).rem_euclid(10_000.0);

            let active_mb_bright = if master_power {
                if sync_all {
                    master_z.brightness
                } else {
                    z1.brightness.max(z2.brightness)
                }
            } else {
                0
            };
            let active_gpu_bright = if master_power {
                if gpu_indep {
                    gpu_z.brightness
                } else {
                    active_mb_bright
                }
            } else {
                0
            };

            let (buf1, avg_r1, avg_g1, avg_b1);
            let buf2;
            let (buf_gpu, avg_rgpu, avg_ggpu, avg_bgpu);
            let active_angle;
            let active_dir;

            if sync_all {
                let mut m_cfg = master_z.clone();
                m_cfg.speed = 1.0;
                let r1 = generate_led_buffer(&m_cfg, master_power, phase_master, 0.0);
                let r2 = generate_led_buffer(&m_cfg, master_power, phase_master, 0.5);
                let mut g_cfg = m_cfg;
                if gpu_indep {
                    g_cfg.brightness = gpu_z.brightness;
                }
                let rg = generate_led_buffer(&g_cfg, master_power, phase_master, 0.25);
                buf1 = r1.0;
                avg_r1 = r1.1;
                avg_g1 = r1.2;
                avg_b1 = r1.3;
                buf2 = r2.0;
                buf_gpu = rg.0;
                avg_rgpu = rg.1;
                avg_ggpu = rg.2;
                avg_bgpu = rg.3;
                active_angle = master_z.angle_degrees;
                active_dir = master_z.direction;
            } else {
                let mut c1 = z1.clone();
                c1.speed = 1.0;
                let mut c2 = z2.clone();
                c2.speed = 1.0;
                let mut cg = gpu_z.clone();
                cg.speed = 1.0;
                let r1 = generate_led_buffer(&c1, master_power, phase_z1, 0.0);
                let r2 = generate_led_buffer(&c2, master_power, phase_z2, 0.5);
                let rg = generate_led_buffer(&cg, master_power, phase_gpu, 0.25);
                buf1 = r1.0;
                avg_r1 = r1.1;
                avg_g1 = r1.2;
                avg_b1 = r1.3;
                buf2 = r2.0;
                buf_gpu = rg.0;
                avg_rgpu = rg.1;
                avg_ggpu = rg.2;
                avg_bgpu = rg.3;
                active_angle = z1.angle_degrees;
                active_dir = z1.direction;
            }

            if let Ok(mut mb) = engine.mb_hw.lock() {
                mb.stream_spatial_leds(
                    &buf1,
                    &buf2,
                    avg_r1,
                    avg_g1,
                    avg_b1,
                    active_mb_bright,
                    auto_heal,
                    false,
                );
            }

            if let Ok(mut target) = engine.gpu_target.lock() {
                *target = (avg_rgpu, avg_ggpu, avg_bgpu, active_gpu_bright);
            }

            if let Ok(mut preview) = engine.preview.lock() {
                preview.fan1.clear();
                preview.fan2.clear();
                for s in 0..12 {
                    let i = s * 3;
                    preview.fan1.push([buf1[i], buf1[i + 1], buf1[i + 2]]);
                    preview.fan2.push([buf2[i], buf2[i + 1], buf2[i + 2]]);
                }
                preview.strip.clear();
                for seg in 0..24 {
                    let seg_idx = if active_dir == 0 { seg } else { 23 - seg };
                    let led_idx = (seg_idx * 5) % 120;
                    let i = led_idx * 3;
                    preview.strip.push([buf1[i], buf1[i + 1], buf1[i + 2]]);
                }
                preview.gpu_rgb = if master_power && buf_gpu.len() >= 3 {
                    [buf_gpu[0], buf_gpu[1], buf_gpu[2]]
                } else {
                    [0, 0, 0]
                };
                preview.angle_degrees = active_angle;
                preview.direction = active_dir;
                preview.active_gpu_brightness = active_gpu_bright;
                preview.gpu_independent_brightness = gpu_indep;
                preview.master_power = master_power;
            }

            next_tick += interval;
            let after_io = Instant::now();
            if after_io > next_tick + interval {
                next_tick = after_io + interval;
            }
        }
    })
}

/// System tray wrapper keeping the tray icon alive for the lifetime of the app.
pub struct SystemTray {
    _tray: tray_icon::TrayIcon,
    pub show_id: tray_icon::menu::MenuId,
    pub toggle_id: tray_icon::menu::MenuId,
    pub resync_id: tray_icon::menu::MenuId,
    pub quit_id: tray_icon::menu::MenuId,
}

impl SystemTray {
    pub fn create(logo_png_bytes: &[u8]) -> Option<Self> {
        use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
        use tray_icon::{Icon, TrayIconBuilder};

        let img = image::load_from_memory(logo_png_bytes).ok()?.to_rgba8();
        let resized = image::imageops::resize(&img, 32, 32, image::imageops::FilterType::Triangle);
        let (w, h) = resized.dimensions();
        let icon = Icon::from_rgba(resized.into_raw(), w, h).ok()?;

        let menu = Menu::new();
        let show_item = MenuItem::new("Open RYZ RGB", true, None);
        let toggle_item = MenuItem::new("Toggle Master Lights", true, None);
        let resync_item = MenuItem::new("Re-sync Hardware", true, None);
        let quit_item = MenuItem::new("Exit RYZ RGB", true, None);

        let show_id = show_item.id().clone();
        let toggle_id = toggle_item.id().clone();
        let resync_id = resync_item.id().clone();
        let quit_id = quit_item.id().clone();

        let _ = menu.append(&show_item);
        let _ = menu.append(&toggle_item);
        let _ = menu.append(&resync_item);
        let _ = menu.append(&PredefinedMenuItem::separator());
        let _ = menu.append(&quit_item);

        let tray = TrayIconBuilder::new()
            .with_tooltip("RYZ RGB — GPU Accelerated")
            .with_menu(Box::new(menu))
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        Some(Self {
            _tray: tray,
            show_id,
            toggle_id,
            resync_id,
            quit_id,
        })
    }
}

