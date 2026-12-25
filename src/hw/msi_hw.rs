use std::ffi::c_void;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_GetAttributes, HidD_GetHidGuid, HidD_SetFeature, HIDD_ATTRIBUTES,
};
use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};

pub const MSI_VID: u16 = 0x1462;
pub const MSI_PID: u16 = 0x7C95;
const RECONNECT_BACKOFF: Duration = Duration::from_secs(1);

pub struct MsiHardwareEngine {
    handle: HANDLE,
    last_brightness: i32,
    last_r12v: u8,
    last_g12v: u8,
    last_b12v: u8,
    last_buf1: Vec<u8>,
    last_buf2: Vec<u8>,
    last_hid_write: Instant,
    last_config_sent: Instant,
    consecutive_errors: i32,
    is_in_sync: bool,
    packets_sent: u64,
    last_connect_attempt: Option<Instant>,
}

// HANDLE is an opaque Win32 kernel handle protected by a Mutex in App state.
unsafe impl Send for MsiHardwareEngine {}
unsafe impl Sync for MsiHardwareEngine {}

impl Default for MsiHardwareEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for MsiHardwareEngine {
    fn drop(&mut self) {
        self.close();
    }
}

impl MsiHardwareEngine {
    pub fn new() -> Self {
        Self {
            handle: INVALID_HANDLE_VALUE,
            last_brightness: -1,
            last_r12v: 0,
            last_g12v: 0,
            last_b12v: 0,
            last_buf1: Vec::new(),
            last_buf2: Vec::new(),
            last_hid_write: Instant::now() - Duration::from_secs(10),
            last_config_sent: Instant::now() - Duration::from_secs(5),
            consecutive_errors: 0,
            is_in_sync: false,
            packets_sent: 0,
            last_connect_attempt: None,
        }
    }

    pub fn close(&mut self) {
        if self.handle != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.handle);
            }
            self.handle = INVALID_HANDLE_VALUE;
        }
        self.is_in_sync = false;
        self.last_buf1.clear();
        self.last_buf2.clear();
    }

    pub fn ensure_connected(&mut self, bypass_backoff: bool) -> bool {
        if self.handle != INVALID_HANDLE_VALUE {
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

        unsafe {
            let mut hid_guid = std::mem::zeroed();
            HidD_GetHidGuid(&mut hid_guid);

            let dev_info = SetupDiGetClassDevsW(
                &hid_guid,
                null_mut(),
                null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );

            if dev_info == INVALID_HANDLE_VALUE as isize || dev_info == 0 {
                return false;
            }

            let mut if_data: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            if_data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;

            let mut index: u32 = 0;
            while SetupDiEnumDeviceInterfaces(dev_info, null_mut(), &hid_guid, index, &mut if_data) != 0 {
                index += 1;
                let mut detail_size: u32 = 0;
                SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &mut if_data,
                    null_mut(),
                    0,
                    &mut detail_size,
                    null_mut(),
                );
                if detail_size < 6 {
                    continue;
                }

                let mut detail_buf = vec![0u8; detail_size as usize];
                let detail = detail_buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
                (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;

                if SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &mut if_data,
                    detail,
                    detail_size,
                    null_mut(),
                    null_mut(),
                ) != 0
                {
                    let device_path = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
                    let h_dev = CreateFileW(
                        device_path,
                        GENERIC_READ | GENERIC_WRITE,
                        FILE_SHARE_READ | FILE_SHARE_WRITE,
                        null_mut(),
                        OPEN_EXISTING,
                        0,
                        null_mut(),
                    );

                    if h_dev != INVALID_HANDLE_VALUE {
                        let mut attrs: HIDD_ATTRIBUTES = std::mem::zeroed();
                        attrs.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;

                        if HidD_GetAttributes(h_dev, &mut attrs)
                            && attrs.VendorID == MSI_VID
                            && attrs.ProductID == MSI_PID
                        {
                            self.handle = h_dev;
                            self.consecutive_errors = 0;
                            SetupDiDestroyDeviceInfoList(dev_info);
                            return true;
                        }
                        CloseHandle(h_dev);
                    }
                }
            }

            SetupDiDestroyDeviceInfoList(dev_info);
            false
        }
    }

    /// Sends 185-byte Mode Configuration (Report 0x52) locking controller into software streaming mode.
    pub fn send_config_report(&mut self, r12v: u8, g12v: u8, b12v: u8, brightness_pct: i32) -> bool {
        if !self.ensure_connected(false) {
            return false;
        }

        let mut config = vec![0u8; 185];
        config[0] = 0x52;

        if brightness_pct <= 0 {
            config[1] = 0x01;
            config[5] = 0x28;
            config[31] = 0x25;
            config[35] = 0x29;
            config[41] = 120;
            config[42] = 0x25;
            config[46] = 0x29;
            config[52] = 120;
            config[171] = 0x01;
            config[175] = 0x28;
            config[184] = 0x00;
        } else {
            config[1] = 0x01;
            config[2] = r12v;
            config[3] = g12v;
            config[4] = b12v;
            config[5] = 0x28;
            config[9] = 0x80;

            config[31] = 0x25;
            config[35] = 0x29;
            config[39] = 0x80;
            config[41] = 120;
            config[42] = 0x25;
            config[46] = 0x29;
            config[50] = 0x80;
            config[52] = 120;

            config[171] = 0x01;
            config[172] = r12v;
            config[173] = g12v;
            config[174] = b12v;
            config[175] = 0x28;
            config[179] = 0x80;
            config[184] = 0x00;
        }

        let ok = unsafe {
            HidD_SetFeature(
                self.handle,
                config.as_ptr() as *const c_void,
                config.len() as u32,
            )
        };

        if ok {
            self.last_brightness = brightness_pct;
            self.last_r12v = r12v;
            self.last_g12v = g12v;
            self.last_b12v = b12v;
            self.last_config_sent = Instant::now();
            self.is_in_sync = true;
            self.consecutive_errors = 0;
            true
        } else {
            self.consecutive_errors += 1;
            self.is_in_sync = false;
            false
        }
    }

    pub fn auto_fix_hardware(&mut self) -> bool {
        let prev_brightness = self.last_brightness;
        let (r, g, b) = if prev_brightness > 0 {
            (self.last_r12v, self.last_g12v, self.last_b12v)
        } else {
            (0, 0, 0)
        };
        self.close();
        std::thread::sleep(Duration::from_millis(40));
        if self.ensure_connected(true) {
            let b_pct = if prev_brightness >= 0 { prev_brightness } else { 0 };
            self.send_config_report(r, g, b, b_pct)
        } else {
            false
        }
    }

    #[inline]
    pub fn needs_config_report(
        is_in_sync: bool,
        force: bool,
        last_brightness: i32,
        brightness_pct: i32,
    ) -> bool {
        let power_toggled = (brightness_pct > 0) != (last_brightness > 0);
        !is_in_sync || force || power_toggled || (brightness_pct - last_brightness).abs() >= 2
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stream_spatial_leds(
        &mut self,
        led_buf1: &[u8],
        led_buf2: &[u8],
        r12v: u8,
        g12v: u8,
        b12v: u8,
        brightness_pct: i32,
        auto_heal: bool,
        force: bool,
    ) -> bool {
        if !self.ensure_connected(force) {
            return false;
        }

        let need_config = Self::needs_config_report(
            self.is_in_sync,
            force,
            self.last_brightness,
            brightness_pct,
        );
        let color_delta = (r12v as i32 - self.last_r12v as i32).abs()
            + (g12v as i32 - self.last_g12v as i32).abs()
            + (b12v as i32 - self.last_b12v as i32).abs();
        let need_12v_color = brightness_pct > 0
            && color_delta >= 12
            && self.last_config_sent.elapsed() >= Duration::from_millis(200);
        let send_cfg = need_config || need_12v_color;
        if send_cfg && !self.send_config_report(r12v, g12v, b12v, brightness_pct) {
            if auto_heal {
                self.auto_fix_hardware();
            }
            return false;
        }

        // Deduplicate unchanged static/blackout frames to avoid hammering the USB MCU.
        if !send_cfg
            && !force
            && self.last_buf1.as_slice() == led_buf1
            && self.last_buf2.as_slice() == led_buf2
            && self.last_hid_write.elapsed() < Duration::from_secs(2)
        {
            return true;
        }

        // Stream JRAINBOW1 (Header 0)
        let mut s1 = vec![0u8; 725];
        s1[0] = 0x53;
        s1[1] = 0x25;
        s1[2] = 0x04;
        s1[3] = 0x00;
        s1[4] = 0x00;
        let copy1 = led_buf1.len().min(360);
        if copy1 > 0 {
            s1[5..5 + copy1].copy_from_slice(&led_buf1[..copy1]);
        }
        let ok1 = unsafe { HidD_SetFeature(self.handle, s1.as_ptr() as *const c_void, s1.len() as u32) };

        // Stream JRAINBOW2 (Header 1)
        let mut s2 = vec![0u8; 725];
        s2[0] = 0x53;
        s2[1] = 0x25;
        s2[2] = 0x04;
        s2[3] = 0x01;
        s2[4] = 0x00;
        let copy2 = led_buf2.len().min(360);
        if copy2 > 0 {
            s2[5..5 + copy2].copy_from_slice(&led_buf2[..copy2]);
        }
        let ok2 = unsafe { HidD_SetFeature(self.handle, s2.as_ptr() as *const c_void, s2.len() as u32) };

        if !ok1 || !ok2 {
            self.consecutive_errors += 1;
            if auto_heal && self.consecutive_errors >= 2 {
                self.auto_fix_hardware();
            }
            return false;
        }

        self.last_buf1.clear();
        self.last_buf1.extend_from_slice(led_buf1);
        self.last_buf2.clear();
        self.last_buf2.extend_from_slice(led_buf2);
        self.last_hid_write = Instant::now();
        self.consecutive_errors = 0;
        self.packets_sent += 2;
        true
    }

    pub fn is_connected(&self) -> bool {
        self.handle != INVALID_HANDLE_VALUE
    }

    pub fn is_in_sync(&self) -> bool {
        self.is_in_sync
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
    fn sp_detail_data_cb_size_is_8_on_x64() {
        assert_eq!(std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>(), 8);
    }

    #[test]
    fn power_transition_zero_to_one_requires_config_report() {
        assert!(MsiHardwareEngine::needs_config_report(true, false, 0, 1));
        assert!(MsiHardwareEngine::needs_config_report(true, false, 1, 0));
        assert!(!MsiHardwareEngine::needs_config_report(true, false, 50, 51));
        assert!(MsiHardwareEngine::needs_config_report(true, false, 50, 52));
        assert!(MsiHardwareEngine::needs_config_report(false, false, 50, 50));
    }
}
