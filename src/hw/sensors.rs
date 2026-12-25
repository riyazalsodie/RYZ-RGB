use serde::{Deserialize, Serialize};
use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{FreeLibrary, FILETIME, HMODULE};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::SystemInformation::{
    GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX,
};
use windows_sys::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSensors {
    pub cpu_load_pct: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub ram_load_pct: u8,
    pub gpu_temp_c: Option<i32>,
    pub gpu_load_pct: Option<u8>,
    pub cpu_temp_c: Option<i32>,
    pub time_str: String,
    pub date_str: String,
    #[serde(default)]
    pub weekday_str: String,
    #[serde(default)]
    pub seconds: u8,
}

impl Default for SystemSensors {
    fn default() -> Self {
        Self {
            cpu_load_pct: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            ram_load_pct: 0,
            gpu_temp_c: None,
            gpu_load_pct: None,
            cpu_temp_c: None,
            time_str: "00:00".to_string(),
            date_str: "JAN 01".to_string(),
            weekday_str: "MON".to_string(),
            seconds: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NvGpuThermalSensor {
    controller: i32,
    default_min_temp: i32,
    default_max_temp: i32,
    current_temp: i32,
    target: i32,
}

#[repr(C)]
struct NvGpuThermalSettingsV2 {
    version: u32,
    count: u32,
    sensor: [NvGpuThermalSensor; 3],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NvGpuDynamicPstateUtilization {
    b_is_present: u32,
    percentage: u32,
}

#[repr(C)]
struct NvGpuDynamicPstatesInfoEx {
    version: u32,
    flags: u32,
    utilization: [NvGpuDynamicPstateUtilization; 8],
}

type NvStatus = i32;
type NvInitializeFn = unsafe extern "C" fn() -> NvStatus;
type NvEnumGpusFn = unsafe extern "C" fn(*mut *mut c_void, *mut u32) -> NvStatus;
type NvGetThermalSettingsFn =
    unsafe extern "C" fn(*mut c_void, u32, *mut NvGpuThermalSettingsV2) -> NvStatus;
type NvGetDynamicPstatesFn =
    unsafe extern "C" fn(*mut c_void, *mut NvGpuDynamicPstatesInfoEx) -> NvStatus;

struct NvSensorHandle {
    h_nvapi: HMODULE,
    h_gpu: *mut c_void,
    p_thermal: Option<NvGetThermalSettingsFn>,
    p_pstates: Option<NvGetDynamicPstatesFn>,
}

unsafe impl Send for NvSensorHandle {}
unsafe impl Sync for NvSensorHandle {}

impl Drop for NvSensorHandle {
    fn drop(&mut self) {
        if !self.h_nvapi.is_null() {
            unsafe {
                FreeLibrary(self.h_nvapi);
            }
            self.h_nvapi = null_mut();
        }
    }
}

impl NvSensorHandle {
    fn init() -> Option<Self> {
        unsafe {
            let mut h_nvapi = LoadLibraryA(b"C:\\Windows\\System32\\nvapi64.dll\0".as_ptr());
            if h_nvapi.is_null() {
                h_nvapi = LoadLibraryA(b"nvapi64.dll\0".as_ptr());
            }
            if h_nvapi.is_null() {
                return None;
            }
            let Some(q_fn) = GetProcAddress(h_nvapi, b"nvapi_QueryInterface\0".as_ptr()) else {
                FreeLibrary(h_nvapi);
                return None;
            };
            let query_interface: unsafe extern "C" fn(u32) -> *mut c_void = std::mem::transmute(q_fn);

            let init_ptr = query_interface(0x0150_E828);
            let enum_ptr = query_interface(0xE5AC_921F);
            let thermal_ptr = query_interface(0xE364_0A56);
            let pstates_ptr = query_interface(0x60DE_D2ED);

            if init_ptr.is_null() || enum_ptr.is_null() {
                FreeLibrary(h_nvapi);
                return None;
            }

            let p_init: NvInitializeFn = std::mem::transmute(init_ptr);
            let p_enum: NvEnumGpusFn = std::mem::transmute(enum_ptr);
            if p_init() != 0 {
                FreeLibrary(h_nvapi);
                return None;
            }

            let mut gpus: [*mut c_void; 16] = [null_mut(); 16];
            let mut count: u32 = 0;
            if p_enum(gpus.as_mut_ptr(), &mut count) != 0 || count == 0 {
                FreeLibrary(h_nvapi);
                return None;
            }

            let p_thermal = if thermal_ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, NvGetThermalSettingsFn>(
                    thermal_ptr,
                ))
            };
            let p_pstates = if pstates_ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*mut c_void, NvGetDynamicPstatesFn>(
                    pstates_ptr,
                ))
            };

            Some(Self {
                h_nvapi,
                h_gpu: gpus[0],
                p_thermal,
                p_pstates,
            })
        }
    }

    fn read_gpu(&self) -> (Option<i32>, Option<u8>) {
        let temp = self.p_thermal.and_then(|f| {
            let mut ts = NvGpuThermalSettingsV2 {
                version: (std::mem::size_of::<NvGpuThermalSettingsV2>() as u32) | (2 << 16),
                count: 0,
                sensor: [NvGpuThermalSensor {
                    controller: 0,
                    default_min_temp: 0,
                    default_max_temp: 0,
                    current_temp: 0,
                    target: 0,
                }; 3],
            };
            // NVAPI_THERMAL_TARGET_ALL = 15
            let st = unsafe { f(self.h_gpu, 15, &mut ts) };
            if st == 0 && ts.count > 0 {
                let c = ts.sensor[0].current_temp;
                if (0..150).contains(&c) {
                    Some(c)
                } else {
                    None
                }
            } else {
                None
            }
        });

        let load = self.p_pstates.and_then(|f| {
            let mut ps = NvGpuDynamicPstatesInfoEx {
                version: (std::mem::size_of::<NvGpuDynamicPstatesInfoEx>() as u32) | (1 << 16),
                flags: 0,
                utilization: [NvGpuDynamicPstateUtilization {
                    b_is_present: 0,
                    percentage: 0,
                }; 8],
            };
            let st = unsafe { f(self.h_gpu, &mut ps) };
            if st == 0 && ps.utilization[0].b_is_present != 0 {
                Some(ps.utilization[0].percentage.min(100) as u8)
            } else {
                None
            }
        });

        (temp, load)
    }
}

pub struct SensorMonitor {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev_cpu: bool,
    nv: Option<NvSensorHandle>,
    nv_attempted: bool,
}

impl Default for SensorMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SensorMonitor {
    pub fn new() -> Self {
        Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev_cpu: false,
            nv: None,
            nv_attempted: false,
        }
    }

    pub fn poll(&mut self) -> SystemSensors {
        let cpu_load_pct = self.sample_cpu_load();
        let (ram_used_gb, ram_total_gb, ram_load_pct) = sample_ram();

        if !self.nv_attempted {
            self.nv_attempted = true;
            self.nv = NvSensorHandle::init();
        }
        let (gpu_temp_c, gpu_load_pct) = match &self.nv {
            Some(nv) => nv.read_gpu(),
            None => (None, None),
        };

        let (time_str, date_str, weekday_str, seconds) = sample_local_clock();

        SystemSensors {
            cpu_load_pct,
            ram_used_gb,
            ram_total_gb,
            ram_load_pct,
            gpu_temp_c,
            gpu_load_pct,
            cpu_temp_c: None,
            time_str,
            date_str,
            weekday_str,
            seconds,
        }
    }

    fn sample_cpu_load(&mut self) -> u8 {
        unsafe {
            let mut idle: FILETIME = std::mem::zeroed();
            let mut kernel: FILETIME = std::mem::zeroed();
            let mut user: FILETIME = std::mem::zeroed();
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0 {
                return 0;
            }
            let idle_u = ft_to_u64(idle);
            let kernel_u = ft_to_u64(kernel);
            let user_u = ft_to_u64(user);

            if !self.has_prev_cpu {
                self.prev_idle = idle_u;
                self.prev_kernel = kernel_u;
                self.prev_user = user_u;
                self.has_prev_cpu = true;
                return 0;
            }

            let d_idle = idle_u.saturating_sub(self.prev_idle);
            let d_kernel = kernel_u.saturating_sub(self.prev_kernel);
            let d_user = user_u.saturating_sub(self.prev_user);
            let total = d_kernel.saturating_add(d_user);

            self.prev_idle = idle_u;
            self.prev_kernel = kernel_u;
            self.prev_user = user_u;

            if total == 0 {
                return 0;
            }
            let busy = total.saturating_sub(d_idle);
            ((busy as f64 / total as f64) * 100.0).round().clamp(0.0, 100.0) as u8
        }
    }
}

#[inline]
fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn sample_ram() -> (f32, f32, u8) {
    unsafe {
        let mut status: MEMORYSTATUSEX = std::mem::zeroed();
        status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 {
            return (0.0, 0.0, 0);
        }
        let total_gb = (status.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0)) as f32;
        let avail_gb = (status.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0)) as f32;
        let used_gb = (total_gb - avail_gb).max(0.0);
        let pct = status.dwMemoryLoad.min(100) as u8;
        (used_gb, total_gb, pct)
    }
}

fn sample_local_clock() -> (String, String, String, u8) {
    const MONTHS: [&str; 12] = [
        "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
    ];
    const WEEKDAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
    unsafe {
        let mut lt: windows_sys::Win32::Foundation::SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut lt);
        let time = format!("{:02}:{:02}", lt.wHour, lt.wMinute);
        let month_idx = (lt.wMonth as usize).saturating_sub(1).min(11);
        let date = format!("{} {:02}", MONTHS[month_idx], lt.wDay);
        let wd_idx = (lt.wDayOfWeek as usize).min(6);
        (time, date, WEEKDAYS[wd_idx].to_string(), lt.wSecond as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nv_sensor_structs_match_expected_sizes() {
        assert_eq!(std::mem::size_of::<NvGpuThermalSettingsV2>(), 68);
        assert_eq!(std::mem::size_of::<NvGpuDynamicPstatesInfoEx>(), 72);
    }

    #[test]
    fn sample_ram_and_clock_return_sane_values() {
        let (used, total, pct) = sample_ram();
        assert!(total > 0.0);
        assert!(used >= 0.0 && used <= total + 0.1);
        assert!(pct <= 100);
        let (t, d, wd, sec) = sample_local_clock();
        assert_eq!(t.len(), 5);
        assert!(d.len() >= 6);
        assert_eq!(wd.len(), 3);
        assert!(sec < 60);
    }
}
