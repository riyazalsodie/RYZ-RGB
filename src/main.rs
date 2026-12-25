#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cooler_render;
mod engine;
mod hw;
mod state;
mod ui;

use std::borrow::Cow;
use std::sync::Arc;

use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, px, size,
};
use gpui_platform::application;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::engine::{AppEngine, SystemTray, acquire_single_instance};
use crate::ui::RyzApp;

pub static LOGO_PNG_BYTES: &[u8] = include_bytes!("../assets/logo.png");

fn load_bundled_fonts(cx: &App) {
    let fonts = vec![
        Cow::Borrowed(include_bytes!("../assets/nasalization.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/jetbrains_mono.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/jetbrains_mono_bold.ttf").as_slice()),
    ];
    let _ = cx.text_system().add_fonts(fonts);
}

#[cfg(windows)]
pub fn apply_rounded_window_frame(hwnd: isize, is_maximized: bool) {
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_ROUND, DwmSetWindowAttribute,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        ClientToScreen, CreateRoundRectRgn, DeleteObject, SetWindowRgn,
    };
    use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, IsZoomed};

    let hwnd_raw = hwnd as HWND;
    let dark_mode: u32 = 1;
    let corner_pref: i32 = DWMWCP_ROUND;
    // COLORREF BGR: subtle OLED neon green border #165c2e
    let border_color: u32 = 0x002E_5C16;
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd_raw,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &dark_mode as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
        let hr = DwmSetWindowAttribute(
            hwnd_raw,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &corner_pref as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if hr == 0 {
            let _ = DwmSetWindowAttribute(
                hwnd_raw,
                DWMWA_BORDER_COLOR as u32,
                &border_color as *const u32 as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );
            return;
        }

        // Windows 10 fallback (Build < 22000 returns E_INVALIDARG for DWMWA_WINDOW_CORNER_PREFERENCE):
        // Clip the HWND to the exact rounded client area so corners are cleanly rounded with no square grey frame.
        if is_maximized || IsZoomed(hwnd_raw) != 0 {
            let _ = SetWindowRgn(hwnd_raw, null_mut(), 1);
            return;
        }
        let mut wr: RECT = std::mem::zeroed();
        let mut cr: RECT = std::mem::zeroed();
        let mut pt: POINT = std::mem::zeroed();
        if GetWindowRect(hwnd_raw, &mut wr) == 0 || GetClientRect(hwnd_raw, &mut cr) == 0 {
            return;
        }
        if ClientToScreen(hwnd_raw, &mut pt) == 0 {
            return;
        }
        let dpi = GetDpiForWindow(hwnd_raw);
        let dpi_f = if dpi == 0 { 96.0 } else { dpi as f32 };
        let diam = (28.0 * dpi_f / 96.0).round() as i32;
        let left = pt.x - wr.left;
        let top = pt.y - wr.top;
        let right = left + cr.right;
        let bottom = top + cr.bottom;
        let rgn = CreateRoundRectRgn(left, top, right + 1, bottom + 1, diam, diam);
        if !rgn.is_null() {
            // Windows owns `rgn` when SetWindowRgn succeeds; delete only on failure.
            if SetWindowRgn(hwnd_raw, rgn, 1) == 0 {
                let _ = DeleteObject(rgn);
            }
        }
    }
}

fn decode_logo_render_image() -> Option<Arc<gpui::RenderImage>> {
    let img = image::load_from_memory(LOGO_PNG_BYTES).ok()?.to_rgba8();
    let resized = image::imageops::resize(&img, 64, 64, image::imageops::FilterType::Lanczos3);
    Some(cooler_render::rgba_to_bgra_render_image(&resized))
}

fn main() {
    let Some(_instance_guard) = acquire_single_instance() else {
        return;
    };

    let engine = AppEngine::start();
    let start_minimized = std::env::args().any(|a| a == "-minimized" || a == "/tray");
    let logo_image = decode_logo_render_image();

    let engine_for_run = Arc::clone(&engine);
    application()
        .with_assets(crate::ui::icons::EmbeddedAssets)
        .run(move |cx: &mut App| {
        load_bundled_fonts(cx);
        let tray = SystemTray::create(LOGO_PNG_BYTES);

        let bounds = Bounds::centered(None, size(px(1240.0), px(820.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(1020.0), px(680.0))),
            titlebar: Some(TitlebarOptions {
                title: Some("RYZ RGB".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            inactive_frame_interval: None,
            low_power_frame_interval: None,
            thermal_frame_interval: None,
            window_background: WindowBackgroundAppearance::Transparent,
            is_resizable: true,
            is_minimizable: true,
            is_movable: true,
            focus: !start_minimized,
            show: !start_minimized,
            ..Default::default()
        };

        let engine_win = Arc::clone(&engine_for_run);
        let engine_close = Arc::clone(&engine_for_run);
        let engine_tray = Arc::clone(&engine_for_run);

        let open_task = cx.open_window(options, move |window, cx| {
            let hwnd_opt = HasWindowHandle::window_handle(window).ok().and_then(|handle| {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    Some(win32.hwnd.get() as isize)
                } else {
                    None
                }
            });
            if let Some(hwnd) = hwnd_opt {
                engine_win.set_main_hwnd(hwnd);
                #[cfg(windows)]
                apply_rounded_window_frame(hwnd, window.is_maximized());
            }

            window.on_window_should_close(cx, move |_window, cx| {
                let close_to_tray = engine_close.state.lock().unwrap().settings.close_to_tray;
                if close_to_tray {
                    engine_close.hide_main_window();
                    false
                } else {
                    engine_close.shutdown_blackout();
                    cx.quit();
                    true
                }
            });

            cx.new(|cx| {
                if let Some(hwnd) = hwnd_opt {
                    cx.observe_window_bounds(window, move |_, window, _| {
                        #[cfg(windows)]
                        apply_rounded_window_frame(hwnd, window.is_maximized());
                    })
                    .detach();
                }
                RyzApp::new(engine_win, logo_image, cx)
            })
        });

        cx.spawn(async move |cx: &mut gpui::AsyncApp| {
            let win_handle = open_task.await.ok();
            let Some(tray) = tray else {
                return;
            };
            let show_id = tray.show_id.clone();
            let toggle_id = tray.toggle_id.clone();
            let resync_id = tray.resync_id.clone();
            let quit_id = tray.quit_id.clone();

            let restore_window = |cx: &mut gpui::AsyncApp| {
                engine_tray.show_main_window();
                cx.update(|cx| {
                    cx.activate(true);
                    if let Some(wh) = win_handle {
                        let _ = wh.update(cx, |this, window, cx| {
                            window.activate_window();
                            this.refresh_state();
                            cx.notify();
                        });
                    }
                });
            };

            loop {
                let mut should_restore = false;
                while let Ok(ev) = tray_icon::TrayIconEvent::receiver().try_recv() {
                    match ev {
                        tray_icon::TrayIconEvent::Click {
                            button: tray_icon::MouseButton::Left,
                            button_state: tray_icon::MouseButtonState::Up,
                            ..
                        }
                        | tray_icon::TrayIconEvent::DoubleClick {
                            button: tray_icon::MouseButton::Left,
                            ..
                        } => {
                            should_restore = true;
                        }
                        _ => {}
                    }
                }
                if should_restore {
                    restore_window(cx);
                }

                let mut should_quit = false;
                while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                    if ev.id == show_id {
                        restore_window(cx);
                    } else if ev.id == toggle_id {
                        engine_tray.toggle_master_power();
                        cx.update(|cx| {
                            if let Some(wh) = win_handle {
                                let _ = wh.update(cx, |this, _window, cx| {
                                    this.refresh_state();
                                    cx.notify();
                                });
                            }
                        });
                    } else if ev.id == resync_id {
                        let _ = engine_tray.auto_fix_hardware();
                        cx.update(|cx| {
                            if let Some(wh) = win_handle {
                                let _ = wh.update(cx, |this, _window, cx| {
                                    this.refresh_state();
                                    cx.notify();
                                });
                            }
                        });
                    } else if ev.id == quit_id {
                        should_quit = true;
                    }
                }
                if should_quit {
                    engine_tray.shutdown_blackout();
                    cx.update(|cx| cx.quit());
                    break;
                }

                cx.background_executor()
                    .timer(std::time::Duration::from_millis(50))
                    .await;
            }
        })
        .detach();

        cx.activate(true);
    });

    engine.shutdown_blackout();
}

