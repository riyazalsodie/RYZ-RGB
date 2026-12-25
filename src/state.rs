use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::hw::cooler_hw::CoolerConfig;
use crate::hw::effects::{ColorRgba, MultiColorPalette, ZoneConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomProfile {
    pub name: String,
    pub zone: ZoneConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(alias = "minimize_to_tray")]
    pub minimize_to_tray: bool,
    #[serde(alias = "close_to_tray")]
    pub close_to_tray: bool,
    #[serde(alias = "auto_startup")]
    pub auto_startup: bool,
    #[serde(alias = "start_minimized")]
    pub start_minimized: bool,
    #[serde(alias = "stream_rate_fps")]
    pub stream_rate_fps: u32,
    #[serde(alias = "auto_heal_usb")]
    pub auto_heal_usb: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            minimize_to_tray: true,
            close_to_tray: true,
            auto_startup: false,
            start_minimized: false,
            stream_rate_fps: 33,
            auto_heal_usb: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    pub master_power: bool,
    pub sync_all: bool,
    pub gpu_independent_brightness: bool,
    pub master_zone: ZoneConfig,
    pub zone1: ZoneConfig,
    pub zone2: ZoneConfig,
    pub gpu_zone: ZoneConfig,
    pub settings: AppSettings,
    pub profiles: Vec<CustomProfile>,
    #[serde(default)]
    pub cooler: CoolerConfig,
}

impl Default for AppState {
    fn default() -> Self {
        let mut p1_palette = MultiColorPalette::default();
        p1_palette.count = 4;
        p1_palette.colors[0] = ColorRgba::new(0.0, 0.95, 1.0, 1.0);
        p1_palette.colors[1] = ColorRgba::new(0.9, 0.1, 1.0, 1.0);
        p1_palette.colors[2] = ColorRgba::new(1.0, 0.2, 0.2, 1.0);
        p1_palette.colors[3] = ColorRgba::new(1.0, 0.8, 0.0, 1.0);

        let mut p3_palette = MultiColorPalette::default();
        p3_palette.count = 3;
        p3_palette.colors[0] = ColorRgba::new(0.0, 0.4, 1.0, 1.0);
        p3_palette.colors[1] = ColorRgba::new(0.0, 1.0, 0.7, 1.0);
        p3_palette.colors[2] = ColorRgba::new(0.5, 0.0, 1.0, 1.0);

        Self {
            master_power: true,
            sync_all: true,
            gpu_independent_brightness: true,
            master_zone: ZoneConfig::default(),
            zone1: ZoneConfig::default(),
            zone2: ZoneConfig::default(),
            gpu_zone: ZoneConfig {
                brightness: 70,
                ..ZoneConfig::default()
            },
            settings: AppSettings::default(),
            cooler: CoolerConfig::default(),
            profiles: vec![
                CustomProfile {
                    name: "Cyberpunk Drift".to_string(),
                    zone: ZoneConfig {
                        effect: 1,
                        brightness: 75,
                        speed: 1.2,
                        wave_width: 1.0,
                        direction: 0,
                        angle_degrees: 45.0,
                        leds_per_fan: 12,
                        palette: p1_palette,
                    },
                },
                CustomProfile {
                    name: "SignalRGB Liquid Wave".to_string(),
                    zone: ZoneConfig {
                        effect: 0,
                        brightness: 70,
                        speed: 1.0,
                        wave_width: 1.0,
                        direction: 0,
                        angle_degrees: 0.0,
                        leds_per_fan: 12,
                        palette: MultiColorPalette::default(),
                    },
                },
                CustomProfile {
                    name: "Aurora Deep Blue".to_string(),
                    zone: ZoneConfig {
                        effect: 1,
                        brightness: 65,
                        speed: 0.7,
                        wave_width: 1.2,
                        direction: 0,
                        angle_degrees: 180.0,
                        leds_per_fan: 12,
                        palette: p3_palette,
                    },
                },
            ],
        }
    }
}

pub fn resolve_config_path() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let candidate = exe_dir.join("ryzrgb_config.ini");
            if candidate.exists() {
                return candidate;
            }
            // When running inside target/debug or target/release, share workspace root INI.
            let is_cargo_target = exe_dir
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("debug") || n.eq_ignore_ascii_case("release"));
            if is_cargo_target {
                if let Ok(cwd) = std::env::current_dir() {
                    let cwd_ini = cwd.join("ryzrgb_config.ini");
                    if cwd_ini.exists() {
                        return cwd_ini;
                    }
                    if let Some(parent) = cwd.parent() {
                        let parent_ini = parent.join("ryzrgb_config.ini");
                        if parent_ini.exists() {
                            return parent_ini;
                        }
                    }
                }
                if let Some(workspace) = exe_dir.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                    let ws_ini = workspace.join("ryzrgb_config.ini");
                    if ws_ini.exists() {
                        return ws_ini;
                    }
                }
            }
            return candidate;
        }
    }
    PathBuf::from("ryzrgb_config.ini")
}

fn format_float(v: f32) -> String {
    let s = format!("{:.6}", v);
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" || trimmed.is_empty() {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_bool(v: &str) -> bool {
    v == "1" || v.eq_ignore_ascii_case("true")
}

fn parse_zone_kv(z: &mut ZoneConfig, k: &str, v: &str) {
    match k {
        "effect" => {
            if let Ok(val) = v.parse::<i32>() {
                z.effect = val;
            }
        }
        "brightness" => {
            if let Ok(val) = v.parse::<i32>() {
                z.brightness = val.clamp(0, 100);
            }
        }
        "speed" => {
            if let Ok(val) = v.parse::<f32>() {
                z.speed = val;
            }
        }
        "waveWidth" | "wave_width" => {
            if let Ok(val) = v.parse::<f32>() {
                z.wave_width = val;
            }
        }
        "direction" => {
            if let Ok(val) = v.parse::<i32>() {
                z.direction = val;
            }
        }
        "angleDegrees" | "angle_degrees" => {
            if let Ok(val) = v.parse::<f32>() {
                z.angle_degrees = val;
            }
        }
        "ledsPerFan" | "leds_per_fan" => {
            if let Ok(val) = v.parse::<i32>() {
                z.leds_per_fan = val;
            }
        }
        "paletteCount" => {
            if let Ok(val) = v.parse::<usize>() {
                z.palette.count = val.clamp(2, 6);
            }
        }
        _ if k.starts_with("color") => {
            if let Ok(idx) = k[5..].parse::<usize>() {
                if idx < 6 {
                    let parts: Vec<&str> = v.split(',').collect();
                    if parts.len() >= 3 {
                        z.palette.ensure_len();
                        let r = parts[0].trim().parse::<f32>().unwrap_or(1.0);
                        let g = parts[1].trim().parse::<f32>().unwrap_or(1.0);
                        let b = parts[2].trim().parse::<f32>().unwrap_or(1.0);
                        let a = parts
                            .get(3)
                            .and_then(|s| s.trim().parse::<f32>().ok())
                            .unwrap_or(1.0);
                        z.palette.colors[idx] = ColorRgba::new(r, g, b, a);
                    }
                }
            }
        }
        _ => {}
    }
}

fn serialize_zone_fields(out: &mut String, z: &ZoneConfig) {
    out.push_str(&format!("effect={}\n", z.effect));
    out.push_str(&format!("brightness={}\n", z.brightness));
    out.push_str(&format!("speed={}\n", format_float(z.speed)));
    out.push_str(&format!("waveWidth={}\n", format_float(z.wave_width)));
    out.push_str(&format!("direction={}\n", z.direction));
    out.push_str(&format!("angleDegrees={}\n", format_float(z.angle_degrees)));
    out.push_str(&format!("ledsPerFan={}\n", z.leds_per_fan));
    out.push_str(&format!("paletteCount={}\n", z.palette.count.clamp(2, 6)));
    let defaults = MultiColorPalette::default().colors;
    for c_idx in 0..6 {
        let c = z.palette.colors.get(c_idx).unwrap_or(&defaults[c_idx]);
        out.push_str(&format!(
            "color{}={},{},{},{}\n",
            c_idx,
            format_float(c.r),
            format_float(c.g),
            format_float(c.b),
            format_float(c.a)
        ));
    }
}

impl AppState {
    pub fn load_from_ini_str(&mut self, content: &str) {
        let mut current_section = String::new();
        let mut loaded_profiles: Vec<CustomProfile> = Vec::new();
        let mut current_prof: Option<CustomProfile> = None;

        for raw_line in content.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }

            if line.starts_with('[') && line.ends_with(']') {
                if let Some(mut prof) = current_prof.take() {
                    if !prof.name.is_empty() {
                        prof.zone.palette.ensure_len();
                        loaded_profiles.push(prof);
                    }
                }
                current_section = line[1..line.len() - 1].to_string();
                if current_section.starts_with("Profile_") {
                    current_prof = Some(CustomProfile {
                        name: String::new(),
                        zone: ZoneConfig::default(),
                    });
                }
                continue;
            }

            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = val.trim();

            match current_section.as_str() {
                "General" => match key {
                    "masterPower" => self.master_power = parse_bool(val),
                    "syncAll" => self.sync_all = parse_bool(val),
                    "gpuIndependentBrightness" => self.gpu_independent_brightness = parse_bool(val),
                    "streamRateFps" => {
                        if let Ok(fps) = val.parse::<u32>() {
                            self.settings.stream_rate_fps = fps;
                        }
                    }
                    "minimizeToTray" => self.settings.minimize_to_tray = parse_bool(val),
                    "closeToTray" => self.settings.close_to_tray = parse_bool(val),
                    "autoStartup" => self.settings.auto_startup = parse_bool(val),
                    "startMinimized" => self.settings.start_minimized = parse_bool(val),
                    "autoHealUsb" => self.settings.auto_heal_usb = parse_bool(val),
                    _ => {}
                },
                "MasterZone" => parse_zone_kv(&mut self.master_zone, key, val),
                "Zone1" => parse_zone_kv(&mut self.zone1, key, val),
                "Zone2" => parse_zone_kv(&mut self.zone2, key, val),
                "GpuZone" => parse_zone_kv(&mut self.gpu_zone, key, val),
                "CoolerDisplay" => match key {
                    "enabled" => self.cooler.enabled = parse_bool(val),
                    "theme" => self.cooler.theme = val.to_string(),
                    "brightness" => {
                        if let Ok(b) = val.parse::<u8>() {
                            self.cooler.brightness = b.min(100);
                        }
                    }
                    "rotation" => {
                        if let Ok(r) = val.parse::<u16>() {
                            self.cooler.rotation = match r {
                                90 | 180 | 270 => r,
                                _ => 0,
                            };
                        }
                    }
                    "showClock" => self.cooler.show_clock = parse_bool(val),
                    "showGpuTemp" => self.cooler.show_gpu_temp = parse_bool(val),
                    "showCpuLoad" => self.cooler.show_cpu_load = parse_bool(val),
                    "showRam" => self.cooler.show_ram = parse_bool(val),
                    "customLabel" => self.cooler.custom_label = val.to_string(),
                    "accentHex" => self.cooler.accent_hex = val.to_string(),
                    "mask" => self.cooler.mask = val.to_string(),
                    "textHex" => self.cooler.text_hex = val.to_string(),
                    "showGpuLoad" => self.cooler.show_gpu_load = parse_bool(val),
                    "showRamGb" => self.cooler.show_ram_gb = parse_bool(val),
                    "showDate" => self.cooler.show_date = parse_bool(val),
                    "use24h" => self.cooler.use_24h = parse_bool(val),
                    "showSeconds" => self.cooler.show_seconds = parse_bool(val),
                    "clockPosition" => self.cooler.clock_position = val.to_string(),
                    "clockSize" => self.cooler.clock_size = val.to_string(),
                    "statsStyle" => self.cooler.stats_style = val.to_string(),
                    "statsPosition" => self.cooler.stats_position = val.to_string(),
                    "labelFont" => self.cooler.label_font = val.to_string(),
                    "mediaFile" => self.cooler.media_file = val.to_string(),
                    "mediaFit" => self.cooler.media_fit = val.to_string(),
                    "mediaZoom" => {
                        if let Ok(z) = val.parse::<f32>() {
                            self.cooler.media_zoom = z.clamp(0.5, 3.0);
                        }
                    }
                    "mediaPanX" => {
                        if let Ok(px) = val.parse::<f32>() {
                            self.cooler.media_pan_x = px.clamp(-100.0, 100.0);
                        }
                    }
                    "mediaPanY" => {
                        if let Ok(py) = val.parse::<f32>() {
                            self.cooler.media_pan_y = py.clamp(-100.0, 100.0);
                        }
                    }
                    "mediaDim" => {
                        if let Ok(d) = val.parse::<u8>() {
                            self.cooler.media_dim = d.min(85);
                        }
                    }
                    "mediaBlur" => {
                        if let Ok(bl) = val.parse::<u8>() {
                            self.cooler.media_blur = bl.min(16);
                        }
                    }
                    "overlaysEnabled" => self.cooler.overlays_enabled = parse_bool(val),
                    "overlaysJson" => {
                        if !val.trim().is_empty()
                            && let Ok(items) = serde_json::from_str::<
                                Vec<crate::hw::cooler_hw::CoolerOverlayItem>,
                            >(val)
                        {
                            self.cooler.overlays = items;
                        }
                    }
                    _ => {}
                },
                _ if current_section.starts_with("Profile_") => {
                    if let Some(ref mut prof) = current_prof {
                        if key == "name" {
                            prof.name = val.to_string();
                        } else {
                            parse_zone_kv(&mut prof.zone, key, val);
                        }
                    }
                }
                _ => {}
            }
        }

        if let Some(mut prof) = current_prof {
            if !prof.name.is_empty() {
                prof.zone.palette.ensure_len();
                loaded_profiles.push(prof);
            }
        }

        self.master_zone.palette.ensure_len();
        self.zone1.palette.ensure_len();
        self.zone2.palette.ensure_len();
        self.gpu_zone.palette.ensure_len();

        if !loaded_profiles.is_empty() {
            self.profiles = loaded_profiles;
        }
        if self.gpu_zone.brightness <= 0 {
            self.gpu_zone.brightness = 70;
        }
    }

    pub fn serialize_to_ini(&self) -> String {
        let mut out = String::with_capacity(2048);
        out.push_str("[General]\n");
        out.push_str(&format!("masterPower={}\n", i32::from(self.master_power)));
        out.push_str(&format!("syncAll={}\n", i32::from(self.sync_all)));
        out.push_str(&format!(
            "gpuIndependentBrightness={}\n",
            i32::from(self.gpu_independent_brightness)
        ));
        out.push_str(&format!("streamRateFps={}\n", self.settings.stream_rate_fps));
        out.push_str(&format!(
            "minimizeToTray={}\n",
            i32::from(self.settings.minimize_to_tray)
        ));
        out.push_str(&format!(
            "closeToTray={}\n",
            i32::from(self.settings.close_to_tray)
        ));
        out.push_str(&format!(
            "autoStartup={}\n",
            i32::from(self.settings.auto_startup)
        ));
        out.push_str(&format!(
            "startMinimized={}\n",
            i32::from(self.settings.start_minimized)
        ));
        out.push_str(&format!(
            "autoHealUsb={}\n\n",
            i32::from(self.settings.auto_heal_usb)
        ));

        for (sec, zone) in [
            ("MasterZone", &self.master_zone),
            ("Zone1", &self.zone1),
            ("Zone2", &self.zone2),
            ("GpuZone", &self.gpu_zone),
        ] {
            out.push_str(&format!("[{}]\n", sec));
            serialize_zone_fields(&mut out, zone);
            out.push('\n');
        }

        out.push_str("[CoolerDisplay]\n");
        out.push_str(&format!("enabled={}\n", i32::from(self.cooler.enabled)));
        out.push_str(&format!("theme={}\n", self.cooler.theme));
        out.push_str(&format!("brightness={}\n", self.cooler.brightness.min(100)));
        out.push_str(&format!("rotation={}\n", self.cooler.rotation));
        out.push_str(&format!("showClock={}\n", i32::from(self.cooler.show_clock)));
        out.push_str(&format!("showGpuTemp={}\n", i32::from(self.cooler.show_gpu_temp)));
        out.push_str(&format!("showCpuLoad={}\n", i32::from(self.cooler.show_cpu_load)));
        out.push_str(&format!("showRam={}\n", i32::from(self.cooler.show_ram)));
        out.push_str(&format!("customLabel={}\n", self.cooler.custom_label));
        out.push_str(&format!("accentHex={}\n", self.cooler.accent_hex));
        out.push_str(&format!("mask={}\n", self.cooler.mask));
        out.push_str(&format!("textHex={}\n", self.cooler.text_hex));
        out.push_str(&format!("showGpuLoad={}\n", i32::from(self.cooler.show_gpu_load)));
        out.push_str(&format!("showRamGb={}\n", i32::from(self.cooler.show_ram_gb)));
        out.push_str(&format!("showDate={}\n", i32::from(self.cooler.show_date)));
        out.push_str(&format!("use24h={}\n", i32::from(self.cooler.use_24h)));
        out.push_str(&format!("showSeconds={}\n", i32::from(self.cooler.show_seconds)));
        out.push_str(&format!("clockPosition={}\n", self.cooler.clock_position));
        out.push_str(&format!("clockSize={}\n", self.cooler.clock_size));
        out.push_str(&format!("statsStyle={}\n", self.cooler.stats_style));
        out.push_str(&format!("statsPosition={}\n", self.cooler.stats_position));
        out.push_str(&format!("labelFont={}\n", self.cooler.label_font));
        out.push_str(&format!("mediaFile={}\n", self.cooler.media_file));
        out.push_str(&format!("mediaFit={}\n", self.cooler.media_fit));
        out.push_str(&format!("mediaZoom={}\n", format_float(self.cooler.media_zoom)));
        out.push_str(&format!("mediaPanX={}\n", format_float(self.cooler.media_pan_x)));
        out.push_str(&format!("mediaPanY={}\n", format_float(self.cooler.media_pan_y)));
        out.push_str(&format!("mediaDim={}\n", self.cooler.media_dim));
        out.push_str(&format!("mediaBlur={}\n", self.cooler.media_blur));
        out.push_str(&format!(
            "overlaysEnabled={}\n",
            i32::from(self.cooler.overlays_enabled)
        ));
        if let Ok(json) = serde_json::to_string(&self.cooler.overlays) {
            out.push_str(&format!("overlaysJson={json}\n"));
        }
        out.push('\n');

        out.push_str("[Profiles]\n");
        out.push_str(&format!("count={}\n\n", self.profiles.len()));
        for (idx, prof) in self.profiles.iter().enumerate() {
            out.push_str(&format!("[Profile_{}]\n", idx));
            out.push_str(&format!("name={}\n", prof.name));
            serialize_zone_fields(&mut out, &prof.zone);
            out.push('\n');
        }
        out
    }

    pub fn load_from_file(&mut self, path: &Path) -> bool {
        let Ok(content) = std::fs::read_to_string(path) else {
            return false;
        };
        self.load_from_ini_str(&content);
        true
    }

    pub fn save_to_file(&self, path: &Path) -> bool {
        std::fs::write(path, self.serialize_to_ini()).is_ok()
    }
}

pub fn set_windows_autostartup(enable: bool, start_minimized: bool) -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };

    let subkey: Vec<u16> = OsStr::new("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new("RYZRGB")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
            return false;
        }
        let ok = if enable {
            if let Ok(exe_path) = std::env::current_exe() {
                let mut cmd = format!("\"{}\"", exe_path.to_string_lossy());
                if start_minimized {
                    cmd.push_str(" -minimized");
                }
                let cmd_w: Vec<u16> = OsStr::new(&cmd)
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                RegSetValueExW(
                    hkey,
                    value_name.as_ptr(),
                    0,
                    REG_SZ,
                    cmd_w.as_ptr() as *const u8,
                    (cmd_w.len() * 2) as u32,
                ) == 0
            } else {
                false
            }
        } else {
            let status = RegDeleteValueW(hkey, value_name.as_ptr());
            status == 0 || status == 2 // ERROR_FILE_NOT_FOUND
        };
        RegCloseKey(hkey);
        ok
    }
}

pub fn check_windows_autostartup() -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    };

    let subkey: Vec<u16> = OsStr::new("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new("RYZRGB")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let mut hkey: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return false;
        }
        let mut val_type = 0u32;
        let mut size = 0u32;
        let status = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            null_mut(),
            &mut val_type,
            null_mut(),
            &mut size,
        );
        RegCloseKey(hkey);
        status == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_round_trip_matches_cpp_schema() {
        let sample = "\
[General]
masterPower=0
syncAll=1
gpuIndependentBrightness=1
streamRateFps=100
minimizeToTray=1
closeToTray=1
autoStartup=0
startMinimized=0
autoHealUsb=1

[MasterZone]
effect=1
brightness=1
speed=1.2
waveWidth=1
direction=0
angleDegrees=45
ledsPerFan=12
paletteCount=2
color0=0.0682587,0.996575,0,1
color1=0,0,0,1

[GpuZone]
effect=1
brightness=100
speed=1.2
waveWidth=1
direction=0
angleDegrees=45
ledsPerFan=12
paletteCount=2
color0=0.0682587,0.996575,0,1
color1=0,0,0,1

[Profiles]
count=1

[Profile_0]
name=TERMINAL
effect=1
brightness=1
speed=1.2
waveWidth=1
direction=0
angleDegrees=45
ledsPerFan=12
paletteCount=2
color0=0.0335429,0.489726,0,1
color1=0,0,0,1
";
        let mut state = AppState::default();
        state.load_from_ini_str(sample);
        assert!(!state.master_power);
        assert!(state.sync_all);
        assert!(state.gpu_independent_brightness);
        assert_eq!(state.settings.stream_rate_fps, 100);
        assert_eq!(state.master_zone.brightness, 1);
        assert_eq!(state.gpu_zone.brightness, 100);
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.profiles[0].name, "TERMINAL");

        let serialized = state.serialize_to_ini();
        assert!(serialized.contains("[General]"));
        assert!(serialized.contains("streamRateFps=100"));
        assert!(serialized.contains("[MasterZone]"));
        assert!(serialized.contains("waveWidth=1"));
        assert!(serialized.contains("angleDegrees=45"));
        assert!(serialized.contains("ledsPerFan=12"));
        assert!(serialized.contains("paletteCount=2"));
        assert!(serialized.contains("name=TERMINAL"));

        let mut reparsed = AppState::default();
        reparsed.load_from_ini_str(&serialized);
        assert_eq!(reparsed.master_power, state.master_power);
        assert_eq!(reparsed.settings.stream_rate_fps, 100);
        assert_eq!(reparsed.master_zone.effect, 1);
        assert_eq!(reparsed.master_zone.brightness, 1);
        assert_eq!(reparsed.profiles[0].name, "TERMINAL");
        assert!((reparsed.profiles[0].zone.palette.colors[0].g - 0.489726).abs() < 1e-4);
    }

    #[test]
    fn cooler_overlays_survive_ini_round_trip() {
        let mut state = AppState::default();
        state.cooler.overlays_enabled = true;
        state.cooler.overlays = vec![crate::hw::cooler_hw::CoolerOverlayItem {
            id: 42,
            kind: "text".to_string(),
            x: 0.33,
            y: 0.67,
            size: 4,
            color_hex: "#00f0ff".to_string(),
            style: "pill".to_string(),
            show_label: false,
            text: "TRCC PRO".to_string(),
            visible: true,
        }];
        let ini = state.serialize_to_ini();
        assert!(ini.contains("overlaysEnabled=1"));
        assert!(ini.contains("overlaysJson="));

        let mut loaded = AppState::default();
        loaded.load_from_ini_str(&ini);
        assert_eq!(loaded.cooler.overlays.len(), 1);
        let item = &loaded.cooler.overlays[0];
        assert_eq!(item.id, 42);
        assert!((item.x - 0.33).abs() < 1e-4);
        assert!((item.y - 0.67).abs() < 1e-4);
        assert_eq!(item.size, 4);
        assert_eq!(item.color_hex, "#00f0ff");
        assert_eq!(item.style, "pill");
        assert_eq!(item.text, "TRCC PRO");
    }
}
