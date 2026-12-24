pub mod effects;
pub mod gpu_hw;
pub mod msi_hw;
pub mod state;

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, State, WindowEvent};

use effects::{generate_led_buffer, PreviewFrame, ZoneConfig};
use gpu_hw::{detect_gpu_hardware, get_process_ram_mb, GpuTelemetryInfo, MsiGpuHardwareEngine};
use msi_hw::MsiHardwareEngine;
use state::{
    check_windows_autostartup, resolve_config_path, set_windows_autostartup, AppSettings, AppState,
    CustomProfile,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictingProcess {
    pub pid: u32,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryStatus {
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
    pub config_path: String,
    pub conflicting_processes: Vec<ConflictingProcess>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FullStatePayload {
    pub state: AppState,
    pub telemetry: TelemetryStatus,
    pub config_path: String,
}

struct Backend {
    state: Arc<Mutex<AppState>>,
    mb_hw: Arc<Mutex<MsiHardwareEngine>>,
    gpu_hw: Arc<Mutex<MsiGpuHardwareEngine>>,
    gpu_target: Arc<Mutex<(u8, u8, u8, i32)>>,
    preview: Arc<Mutex<PreviewFrame>>,
    gpu_info: GpuTelemetryInfo,
    config_path: PathBuf,
    live_fps_x10: Arc<AtomicU32>,
    stop_flag: Arc<AtomicBool>,
    quitting: Arc<AtomicBool>,
    worker: Mutex<Option<JoinHandle<()>>>,
    gpu_worker: Mutex<Option<JoinHandle<()>>>,
}

fn build_telemetry(backend: &Backend) -> TelemetryStatus {
    let s = backend.state.lock().unwrap();
    let mb = backend.mb_hw.lock().unwrap();
    let gpu = backend.gpu_hw.lock().unwrap();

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

    TelemetryStatus {
        mb_connected: mb.is_connected(),
        mb_in_sync: mb.is_in_sync(),
        mb_packets: mb.packets_sent(),
        mb_errors: mb.error_count(),
        gpu_connected: gpu.is_connected(),
        gpu_packets: gpu.packets_sent(),
        gpu_errors: gpu.error_count(),
        gpu_info: backend.gpu_info.clone(),
        master_power: s.master_power,
        sync_all: s.sync_all,
        gpu_independent_brightness: s.gpu_independent_brightness,
        active_mb_brightness,
        active_gpu_brightness,
        stream_rate_fps: s.settings.stream_rate_fps,
        live_fps: backend.live_fps_x10.load(Ordering::Relaxed) as f32 / 10.0,
        ram_mb: get_process_ram_mb(),
        config_path: backend.config_path.to_string_lossy().to_string(),
        conflicting_processes: detect_conflicting_processes(),
    }
}

const CONFLICTING_EXE_NAMES: &[&str] = &[
    "ryzrgb.exe",
    "ledkeeper2.exe",
    "mysticlight.exe",
    "signalrgb.exe",
    "openrgb.exe",
];

fn detect_conflicting_processes() -> Vec<ConflictingProcess> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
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
                    if CONFLICTING_EXE_NAMES.iter().any(|&c| c == lower) {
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

struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = OsStr::new("Local\\RYZRGB_Tauri_SingleInstance")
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

fn shutdown_and_blackout(backend: &Backend) {
    if backend.quitting.swap(true, Ordering::SeqCst) {
        return;
    }
    backend.stop_flag.store(true, Ordering::SeqCst);

    if let Some(handle) = backend.worker.lock().unwrap().take() {
        let _ = handle.join();
    }
    if let Some(handle) = backend.gpu_worker.lock().unwrap().take() {
        let _ = handle.join();
    }

    if let Ok(state) = backend.state.lock() {
        let _ = state.save_to_file(&backend.config_path);
    }

    let zeros = vec![0u8; 360];
    if let Ok(mut mb) = backend.mb_hw.lock() {
        mb.stream_spatial_leds(&zeros, &zeros, 0, 0, 0, 0, false, true);
        mb.close();
    }
    if let Ok(mut gpu) = backend.gpu_hw.lock() {
        gpu.stream_gpu_leds(0, 0, 0, 0, true);
        gpu.close();
    }
}

#[tauri::command]
fn get_full_state(backend: State<'_, Arc<Backend>>) -> FullStatePayload {
    let state = backend.state.lock().unwrap().clone();
    let telemetry = build_telemetry(&backend);
    let config_path = backend.config_path.to_string_lossy().to_string();
    FullStatePayload {
        state,
        telemetry,
        config_path,
    }
}

#[tauri::command]
fn get_telemetry(backend: State<'_, Arc<Backend>>) -> TelemetryStatus {
    build_telemetry(&backend)
}

#[tauri::command]
fn get_preview_frame(backend: State<'_, Arc<Backend>>) -> PreviewFrame {
    backend.preview.lock().unwrap().clone()
}

#[tauri::command]
fn set_master_power(backend: State<'_, Arc<Backend>>, enabled: bool) {
    let mut s = backend.state.lock().unwrap();
    s.master_power = enabled;
}

#[tauri::command]
fn set_sync_all(backend: State<'_, Arc<Backend>>, enabled: bool) {
    let mut s = backend.state.lock().unwrap();
    if s.sync_all && !enabled {
        // Mirror C++ behavior: initialize independent channels from Master.
        s.zone1 = s.master_zone.clone();
        s.zone2 = s.master_zone.clone();
    }
    s.sync_all = enabled;
}

#[tauri::command]
fn set_gpu_independent_brightness(backend: State<'_, Arc<Backend>>, enabled: bool) {
    let mut s = backend.state.lock().unwrap();
    s.gpu_independent_brightness = enabled;
}

#[tauri::command]
fn set_gpu_brightness(backend: State<'_, Arc<Backend>>, brightness: i32) {
    let mut s = backend.state.lock().unwrap();
    s.gpu_zone.brightness = brightness.clamp(0, 100);
}

#[tauri::command]
fn update_zone(backend: State<'_, Arc<Backend>>, zone: String, mut config: ZoneConfig) {
    config.brightness = config.brightness.clamp(0, 100);
    config.palette.ensure_len();
    let mut s = backend.state.lock().unwrap();
    match zone.as_str() {
        "master" => s.master_zone = config,
        "zone1" => s.zone1 = config,
        "zone2" => s.zone2 = config,
        "gpu" => s.gpu_zone = config,
        _ => {}
    }
}

#[tauri::command]
fn save_profile(backend: State<'_, Arc<Backend>>, name: String) -> Vec<CustomProfile> {
    let trimmed = name.trim();
    let mut s = backend.state.lock().unwrap();
    if !trimmed.is_empty() {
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
        let _ = s.save_to_file(&backend.config_path);
    }
    s.profiles.clone()
}

#[tauri::command]
fn apply_profile(backend: State<'_, Arc<Backend>>, index: usize) -> Option<AppState> {
    let mut s = backend.state.lock().unwrap();
    let zone = s.profiles.get(index)?.zone.clone();
    if s.sync_all {
        s.master_zone = zone;
    } else {
        s.zone1 = zone.clone();
        s.zone2 = zone;
    }
    Some(s.clone())
}

#[tauri::command]
fn delete_profile(backend: State<'_, Arc<Backend>>, index: usize) -> Vec<CustomProfile> {
    let mut s = backend.state.lock().unwrap();
    if index < s.profiles.len() {
        s.profiles.remove(index);
        let _ = s.save_to_file(&backend.config_path);
    }
    s.profiles.clone()
}

#[tauri::command]
fn update_settings(backend: State<'_, Arc<Backend>>, settings: AppSettings) -> AppSettings {
    let mut s = backend.state.lock().unwrap();
    if settings.auto_startup != s.settings.auto_startup
        || (settings.auto_startup && settings.start_minimized != s.settings.start_minimized)
    {
        set_windows_autostartup(settings.auto_startup, settings.start_minimized);
    }
    s.settings = settings;
    s.settings.auto_startup = check_windows_autostartup();
    let _ = s.save_to_file(&backend.config_path);
    s.settings.clone()
}

#[tauri::command]
fn save_config(backend: State<'_, Arc<Backend>>) -> bool {
    let s = backend.state.lock().unwrap();
    s.save_to_file(&backend.config_path)
}

#[tauri::command]
fn reload_config(backend: State<'_, Arc<Backend>>) -> Option<AppState> {
    let mut s = backend.state.lock().unwrap();
    if s.load_from_file(&backend.config_path) {
        s.settings.auto_startup = check_windows_autostartup();
        Some(s.clone())
    } else {
        None
    }
}

#[tauri::command]
fn resync_mb_hardware(backend: State<'_, Arc<Backend>>) -> bool {
    backend.mb_hw.lock().unwrap().auto_fix_hardware()
}

#[tauri::command]
fn wake_gpu_hardware(backend: State<'_, Arc<Backend>>) -> bool {
    backend.gpu_hw.lock().unwrap().auto_fix_gpu()
}

#[tauri::command]
fn resync_all_hardware(backend: State<'_, Arc<Backend>>) -> (bool, bool) {
    let mb_ok = backend.mb_hw.lock().unwrap().auto_fix_hardware();
    let gpu_ok = backend.gpu_hw.lock().unwrap().auto_fix_gpu();
    (mb_ok, gpu_ok)
}

#[tauri::command]
fn stop_conflicting_processes(backend: State<'_, Arc<Backend>>) -> usize {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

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
        std::thread::sleep(Duration::from_millis(80));
        let _ = backend.mb_hw.lock().unwrap().auto_fix_hardware();
        let _ = backend.gpu_hw.lock().unwrap().auto_fix_gpu();
    }

    stopped
}

#[tauri::command]
fn window_minimize(backend: State<'_, Arc<Backend>>, window: tauri::Window) -> Result<(), String> {
    let minimize_to_tray = backend.state.lock().unwrap().settings.minimize_to_tray;
    if minimize_to_tray {
        window.hide().map_err(|e| e.to_string())
    } else {
        window.minimize().map_err(|e| e.to_string())
    }
}

#[tauri::command]
fn window_toggle_maximize(window: tauri::Window) -> Result<bool, String> {
    if window.is_maximized().unwrap_or(false) {
        window.unmaximize().map_err(|e| e.to_string())?;
        Ok(false)
    } else {
        window.maximize().map_err(|e| e.to_string())?;
        Ok(true)
    }
}

#[tauri::command]
fn window_close(
    app: AppHandle,
    backend: State<'_, Arc<Backend>>,
    window: tauri::Window,
) -> Result<(), String> {
    let close_to_tray = backend.state.lock().unwrap().settings.close_to_tray;
    if close_to_tray {
        window.hide().map_err(|e| e.to_string())
    } else {
        shutdown_and_blackout(&backend);
        app.exit(0);
        Ok(())
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn apply_rounded_corners(window: &tauri::WebviewWindow) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWCP_ROUND, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        };
        if let Ok(hwnd) = window.hwnd() {
            let hwnd_raw = hwnd.0 as windows_sys::Win32::Foundation::HWND;
            let corner_pref: i32 = DWMWCP_ROUND;
            // COLORREF BGR: #1B3D24 subtle dark emerald border
            let border_color: u32 = 0x0024_3D1B;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd_raw,
                    DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                    &corner_pref as *const i32 as *const c_void,
                    std::mem::size_of::<i32>() as u32,
                );
                let _ = DwmSetWindowAttribute(
                    hwnd_raw,
                    DWMWA_BORDER_COLOR as u32,
                    &border_color as *const u32 as *const c_void,
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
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

fn spawn_gpu_worker(backend: Arc<Backend>) -> JoinHandle<()> {
    thread::spawn(move || {
        while !backend.stop_flag.load(Ordering::Relaxed) {
            let (r, g, b, bright) = *backend.gpu_target.lock().unwrap();
            if let Ok(mut gpu) = backend.gpu_hw.lock() {
                gpu.stream_gpu_leds(r, g, b, bright, false);
            }
            thread::sleep(Duration::from_millis(33));
        }
    })
}

fn spawn_streaming_worker(backend: Arc<Backend>) -> JoinHandle<()> {
    thread::spawn(move || {
        let _timer_guard = TimerPeriodGuard::new();
        let mut last_tick = Instant::now();
        let mut next_tick = Instant::now();
        let mut phase_master = 0.0f32;
        let mut phase_z1 = 0.0f32;
        let mut phase_z2 = 0.0f32;
        let mut phase_gpu = 0.0f32;

        while !backend.stop_flag.load(Ordering::Relaxed) {
            let (master_power, sync_all, gpu_indep, master_z, z1, z2, gpu_z, target_fps, auto_heal) = {
                let s = backend.state.lock().unwrap();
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
                fps => fps.clamp(10, 60),
            };
            // True 60 FPS (16.67ms) for Smooth/60/100 FPS; 33.33ms for 30 FPS Eco.
            let interval = Duration::from_micros((1_000_000 / effective_fps).max(16_667) as u64);

            let now = Instant::now();
            if now < next_tick {
                thread::sleep(next_tick - now);
                continue;
            }

            let tick_now = Instant::now();
            let dt = tick_now.duration_since(last_tick).as_secs_f32().clamp(0.0001, 0.25);
            last_tick = tick_now;
            let live_fps = (1.0 / dt).clamp(0.0, 240.0);
            backend
                .live_fps_x10
                .store((live_fps * 10.0).round() as u32, Ordering::Relaxed);

            // Phase-continuous speed integration prevents jumps when dragging the Speed slider.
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

            // Stream to MSI Motherboard HID Controller (never stalled by NVAPI I2C)
            if let Ok(mut mb) = backend.mb_hw.lock() {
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

            // Publish latest GPU color to the decoupled GPU I2C worker thread.
            if let Ok(mut target) = backend.gpu_target.lock() {
                *target = (avg_rgpu, avg_ggpu, avg_bgpu, active_gpu_bright);
            }

            // Update live chassis preview snapshot
            if let Ok(mut preview) = backend.preview.lock() {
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

            // Advance deadline cleanly; snap forward after sleep/wake so we never burst.
            next_tick += interval;
            let after_io = Instant::now();
            if after_io > next_tick + interval {
                next_tick = after_io + interval;
            }
        }
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let Some(_instance_guard) = acquire_single_instance() else {
        return;
    };

    let config_path = resolve_config_path();
    let mut initial_state = AppState::default();
    if !initial_state.load_from_file(&config_path) {
        let _ = initial_state.save_to_file(&config_path);
    }
    initial_state.settings.auto_startup = check_windows_autostartup();

    let gpu_info = detect_gpu_hardware();
    let start_minimized = std::env::args().any(|a| a == "-minimized" || a == "/tray");

    let backend = Arc::new(Backend {
        state: Arc::new(Mutex::new(initial_state)),
        mb_hw: Arc::new(Mutex::new(MsiHardwareEngine::new())),
        gpu_hw: Arc::new(Mutex::new(MsiGpuHardwareEngine::new())),
        gpu_target: Arc::new(Mutex::new((0, 0, 0, 0))),
        preview: Arc::new(Mutex::new(PreviewFrame::default())),
        gpu_info,
        config_path,
        live_fps_x10: Arc::new(AtomicU32::new(600)),
        stop_flag: Arc::new(AtomicBool::new(false)),
        quitting: Arc::new(AtomicBool::new(false)),
        worker: Mutex::new(None),
        gpu_worker: Mutex::new(None),
    });

    let worker_handle = spawn_streaming_worker(Arc::clone(&backend));
    *backend.worker.lock().unwrap() = Some(worker_handle);
    let gpu_handle = spawn_gpu_worker(Arc::clone(&backend));
    *backend.gpu_worker.lock().unwrap() = Some(gpu_handle);

    let backend_setup = Arc::clone(&backend);
    let backend_close = Arc::clone(&backend);
    let backend_exit = Arc::clone(&backend);

    let app = tauri::Builder::default()
        .manage(Arc::clone(&backend))
        .on_window_event(move |window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let is_quitting = backend_close.quitting.load(Ordering::Relaxed);
                let close_to_tray = backend_close.state.lock().unwrap().settings.close_to_tray;
                if !is_quitting && close_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    shutdown_and_blackout(&backend_close);
                }
            }
        })
        .setup(move |app| {
            if let Some(win) = app.get_webview_window("main") {
                apply_rounded_corners(&win);
                if start_minimized {
                    let _ = win.hide();
                }
            }

            let show_i = MenuItem::with_id(app, "show", "Open RYZ RGB", true, None::<&str>)?;
            let resync_i =
                MenuItem::with_id(app, "resync", "Re-sync MSI & GPU Controllers", true, None::<&str>)?;
            let sep1 = PredefinedMenuItem::separator(app)?;
            let toggle_i =
                MenuItem::with_id(app, "toggle", "Toggle Master Power", true, None::<&str>)?;
            let sep2 = PredefinedMenuItem::separator(app)?;
            let exit_i = MenuItem::with_id(app, "exit", "Exit RYZ RGB", true, None::<&str>)?;

            let menu = Menu::with_items(app, &[&show_i, &resync_i, &sep1, &toggle_i, &sep2, &exit_i])?;
            let tray_backend = Arc::clone(&backend_setup);

            let mut builder = TrayIconBuilder::new()
                .tooltip("RYZ RGB")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "show" => show_main_window(app),
                    "resync" => {
                        let _ = tray_backend.mb_hw.lock().unwrap().auto_fix_hardware();
                        let _ = tray_backend.gpu_hw.lock().unwrap().auto_fix_gpu();
                    }
                    "toggle" => {
                        let mut s = tray_backend.state.lock().unwrap();
                        s.master_power = !s.master_power;
                    }
                    "exit" => {
                        shutdown_and_blackout(&tray_backend);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                builder = builder.icon(icon.clone());
            }
            let _ = builder.build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_full_state,
            get_telemetry,
            get_preview_frame,
            set_master_power,
            set_sync_all,
            set_gpu_independent_brightness,
            set_gpu_brightness,
            update_zone,
            save_profile,
            apply_profile,
            delete_profile,
            update_settings,
            save_config,
            reload_config,
            resync_mb_hardware,
            wake_gpu_hardware,
            resync_all_hardware,
            stop_conflicting_processes,
            window_minimize,
            window_toggle_maximize,
            window_close,
        ])
        .build(tauri::generate_context!())
        .expect("error while building RYZ RGB Tauri application");

    app.run(move |_app_handle, event| {
        if let RunEvent::Exit = event {
            shutdown_and_blackout(&backend_exit);
        }
    });
}
