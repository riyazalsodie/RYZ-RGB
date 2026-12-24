use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

type NvStatus = i32;
type NvInitializeFn = unsafe extern "C" fn() -> NvStatus;
type NvEnumGpusFn = unsafe extern "C" fn(*mut *mut c_void, *mut u32) -> NvStatus;
type NvI2cWriteExFn = unsafe extern "C" fn(*mut c_void, *mut NvI2cInfoV3, *mut u32) -> NvStatus;
type NvI2cReadExFn = unsafe extern "C" fn(*mut c_void, *mut NvI2cInfoV3, *mut u32) -> NvStatus;

const NVAPI_RECONNECT_BACKOFF: Duration = Duration::from_secs(2);

#[repr(C)]
struct NvI2cInfoV3 {
    version: u32,
    display_mask: u32,
    b_is_ddc_port: u8,
    i2c_dev_address: u8,
    pb_i2c_reg_address: *mut u8,
    reg_addr_size: u32,
    pb_data: *mut u8,
    cb_size: u32,
    i2c_speed: u32,
    i2c_speed_khz: u32,
    port_id: u8,
    b_is_port_id_set: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuTelemetryInfo {
    pub name: String,
    pub short_name: String,
    pub vendor: String,
    pub subvendor: String,
    pub vendor_id: u32,
    pub device_id: u32,
    pub sub_sys_id: u32,
    pub dedicated_vram_mb: u64,
    pub is_msi: bool,
    pub is_valid: bool,
}

impl Default for GpuTelemetryInfo {
    fn default() -> Self {
        Self {
            name: "Detecting Graphics Adapter...".to_string(),
            short_name: "MSI GPU".to_string(),
            vendor: "NVIDIA".to_string(),
            subvendor: "Standard / OEM".to_string(),
            vendor_id: 0,
            device_id: 0,
            sub_sys_id: 0,
            dedicated_vram_mb: 0,
            is_msi: false,
            is_valid: false,
        }
    }
}

pub fn detect_gpu_hardware() -> GpuTelemetryInfo {
    let mut info = GpuTelemetryInfo::default();

    let factory: Result<IDXGIFactory1, _> = unsafe { CreateDXGIFactory1() };
    let Ok(factory) = factory else {
        info.name = "Graphics Adapter Unavailable".to_string();
        return info;
    };

    let Ok(adapter) = (unsafe { factory.EnumAdapters(0) }) else {
        info.name = "No DXGI Adapter Found".to_string();
        return info;
    };

    let Ok(desc) = (unsafe { adapter.GetDesc() }) else {
        return info;
    };

    let end = desc
        .Description
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(desc.Description.len());
    let name = String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();

    info.name = name.clone();
    info.vendor_id = desc.VendorId;
    info.device_id = desc.DeviceId;
    info.sub_sys_id = desc.SubSysId;
    info.dedicated_vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);

    let sub_lo = (desc.SubSysId & 0xFFFF) as u16;
    let sub_hi = ((desc.SubSysId >> 16) & 0xFFFF) as u16;

    if desc.VendorId == 0x1462 || sub_lo == 0x1462 || sub_hi == 0x1462 {
        info.is_msi = true;
        info.subvendor = "MSI (Micro-Star International)".to_string();
    } else if sub_lo == 0x1043 || sub_hi == 0x1043 {
        info.subvendor = "ASUS".to_string();
    } else if sub_lo == 0x1458 || sub_hi == 0x1458 {
        info.subvendor = "Gigabyte".to_string();
    } else if sub_lo == 0x3842 || sub_hi == 0x3842 {
        info.subvendor = "EVGA".to_string();
    } else if sub_lo == 0x196E || sub_hi == 0x196E {
        info.subvendor = "PNY".to_string();
    } else if sub_lo == 0x10B0 || sub_hi == 0x10B0 {
        info.subvendor = "GAINWARD".to_string();
    } else if sub_lo == 0x19DA || sub_hi == 0x19DA {
        info.subvendor = "Zotac".to_string();
    } else {
        info.subvendor = "Standard / OEM".to_string();
    }

    info.vendor = match desc.VendorId {
        0x10DE => "NVIDIA".to_string(),
        0x1002 => "AMD".to_string(),
        0x8086 => "Intel".to_string(),
        _ => "DirectX".to_string(),
    };

    let mut short = name;
    for prefix in ["NVIDIA GeForce ", "NVIDIA ", "AMD Radeon "] {
        if let Some(pos) = short.find(prefix) {
            short.replace_range(pos..pos + prefix.len(), "");
        }
    }
    info.short_name = if info.is_msi {
        format!("MSI {}", short.trim())
    } else {
        short.trim().to_string()
    };
    info.is_valid = true;
    info
}

pub fn get_process_ram_mb() -> f32 {
    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let ok = K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, counters.cb);
        if ok != 0 {
            (counters.WorkingSetSize as f64 / (1024.0 * 1024.0)) as f32
        } else {
            0.0
        }
    }
}

pub struct MsiGpuHardwareEngine {
    h_nvapi: HMODULE,
    h_gpu: *mut c_void,
    p_init: Option<NvInitializeFn>,
    p_enum: Option<NvEnumGpusFn>,
    p_write_ex: Option<NvI2cWriteExFn>,
    p_read_ex: Option<NvI2cReadExFn>,
    is_connected: bool,
    packets_sent: u64,
    consecutive_errors: i32,
    last_send: Instant,
    last_connect_attempt: Option<Instant>,
    last_r: u8,
    last_g: u8,
    last_b: u8,
    last_brightness: i32,
}

unsafe impl Send for MsiGpuHardwareEngine {}
unsafe impl Sync for MsiGpuHardwareEngine {}

impl Default for MsiGpuHardwareEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MsiGpuHardwareEngine {
    fn drop(&mut self) {
        self.close();
    }
}

impl MsiGpuHardwareEngine {
    pub fn new() -> Self {
        Self {
            h_nvapi: null_mut(),
            h_gpu: null_mut(),
            p_init: None,
            p_enum: None,
            p_write_ex: None,
            p_read_ex: None,
            is_connected: false,
            packets_sent: 0,
            consecutive_errors: 0,
            last_send: Instant::now() - Duration::from_secs(1),
            last_connect_attempt: None,
            last_r: 0,
            last_g: 0,
            last_b: 0,
            last_brightness: -1,
        }
    }

    pub fn close(&mut self) {
        if !self.h_nvapi.is_null() {
            unsafe {
                FreeLibrary(self.h_nvapi);
            }
            self.h_nvapi = null_mut();
        }
        self.h_gpu = null_mut();
        self.p_init = None;
        self.p_enum = None;
        self.p_write_ex = None;
        self.p_read_ex = None;
        self.is_connected = false;
    }

    pub fn ensure_connected(&mut self, bypass_backoff: bool) -> bool {
        if self.is_connected && !self.h_gpu.is_null() {
            return true;
        }

        if !bypass_backoff {
            if let Some(last) = self.last_connect_attempt {
                if last.elapsed() < NVAPI_RECONNECT_BACKOFF {
                    return false;
                }
            }
        }
        self.last_connect_attempt = Some(Instant::now());

        if self.h_nvapi.is_null() {
            let path1 = b"C:\\Windows\\System32\\nvapi64.dll\0";
            let mut handle = unsafe { LoadLibraryA(path1.as_ptr()) };
            if handle.is_null() {
                let path2 = b"nvapi64.dll\0";
                handle = unsafe { LoadLibraryA(path2.as_ptr()) };
            }
            if handle.is_null() {
                return false;
            }
            self.h_nvapi = handle;
        }

        unsafe {
            let q_name = b"nvapi_QueryInterface\0";
            let Some(q_fn) = GetProcAddress(self.h_nvapi, q_name.as_ptr()) else {
                return false;
            };
            let query_interface: unsafe extern "C" fn(u32) -> *mut c_void = std::mem::transmute(q_fn);

            let init_ptr = query_interface(0x0150_E828);
            let enum_ptr = query_interface(0xE5AC_921F);
            let write_ptr = query_interface(0x283A_C65A);
            let read_ptr = query_interface(0x4D7B_0709);

            if init_ptr.is_null() || enum_ptr.is_null() || write_ptr.is_null() || read_ptr.is_null() {
                return false;
            }

            let p_init: NvInitializeFn = std::mem::transmute(init_ptr);
            let p_enum: NvEnumGpusFn = std::mem::transmute(enum_ptr);
            let p_write_ex: NvI2cWriteExFn = std::mem::transmute(write_ptr);
            let p_read_ex: NvI2cReadExFn = std::mem::transmute(read_ptr);

            if p_init() != 0 {
                return false;
            }

            let mut gpus: [*mut c_void; 16] = [null_mut(); 16];
            let mut count: u32 = 0;
            if p_enum(gpus.as_mut_ptr(), &mut count) != 0 || count == 0 {
                return false;
            }

            self.h_gpu = gpus[0];
            self.p_init = Some(p_init);
            self.p_enum = Some(p_enum);
            self.p_write_ex = Some(p_write_ex);
            self.p_read_ex = Some(p_read_ex);
            self.is_connected = true;
            self.consecutive_errors = 0;
            true
        }
    }

    pub fn write_byte(&mut self, reg: u8, val: u8) -> bool {
        if !self.ensure_connected(false) {
            return false;
        }
        let Some(write_fn) = self.p_write_ex else {
            return false;
        };

        let mut r = reg;
        let mut d = val;
        let mut info = NvI2cInfoV3 {
            version: (std::mem::size_of::<NvI2cInfoV3>() as u32) | (3 << 16),
            display_mask: 0,
            b_is_ddc_port: 0,
            i2c_dev_address: 0x68 << 1,
            pb_i2c_reg_address: &mut r,
            reg_addr_size: 1,
            pb_data: &mut d,
            cb_size: 1,
            i2c_speed: 0xFFFF,
            i2c_speed_khz: 0,
            port_id: 1,
            b_is_port_id_set: 1,
        };

        let mut unknown: u32 = 0;
        let st = unsafe { write_fn(self.h_gpu, &mut info, &mut unknown) };
        if st == 0 {
            self.packets_sent += 1;
            self.consecutive_errors = 0;
            true
        } else {
            self.consecutive_errors += 1;
            false
        }
    }

    pub fn stream_gpu_leds(&mut self, r: u8, g: u8, b: u8, brightness_pct: i32, force: bool) -> bool {
        if !force {
            if self.last_send.elapsed() < Duration::from_millis(30) {
                return true;
            }
            self.last_send = Instant::now();

            if r == self.last_r
                && g == self.last_g
                && b == self.last_b
                && brightness_pct == self.last_brightness
            {
                return true;
            }
        }

        if !self.ensure_connected(force) {
            return false;
        }

        self.last_r = r;
        self.last_g = g;
        self.last_b = b;
        self.last_brightness = brightness_pct;

        let bright = brightness_pct.clamp(0, 100) as u8;
        let mut ok = true;
        ok &= self.write_byte(0x36, bright); // Brightness register (0-100)
        ok &= self.write_byte(0x22, 0x20); // Mode: Direct/Software Mode
        ok &= self.write_byte(0x23, r); // Primary zone (Logo)
        ok &= self.write_byte(0x24, g);
        ok &= self.write_byte(0x25, b);
        ok &= self.write_byte(0x26, r); // Secondary zone (Edge bar)
        ok &= self.write_byte(0x27, g);
        ok &= self.write_byte(0x28, b);
        ok
    }

    pub fn auto_fix_gpu(&mut self) -> bool {
        self.close();
        if self.ensure_connected(true) {
            self.stream_gpu_leds(255, 255, 255, 100, true)
        } else {
            false
        }
    }

    pub fn is_connected(&self) -> bool {
        self.is_connected
    }

    pub fn packets_sent(&self) -> u64 {
        self.packets_sent
    }

    pub fn error_count(&self) -> i32 {
        self.consecutive_errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn nv_i2c_info_v3_layout_is_64_bytes() {
        assert_eq!(std::mem::size_of::<NvI2cInfoV3>(), 64);
    }
}
