use gpui::{Context, ImageSource, IntoElement, Styled, WindowControlArea, div, img, prelude::*, px};

use crate::ui::RyzApp;
use crate::ui::theme::{
    BG_HOVER, BG_SIDEBAR, BORDER_SUBTLE, DANGER, EMERALD, EMERALD_BRIGHT, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, c_rgb, c_rgba,
};

pub fn render_titlebar(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let ui_fps = this.ui_fps;
    let hw_fps = this.engine.live_hw_fps();

    div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(42.0))
        .w_full()
        .px_3()
        .bg(c_rgb(BG_SIDEBAR))
        .border_b_1()
        .border_color(c_rgb(BORDER_SUBTLE))
        // Left: Brand logo & GPU FPS badge
        .child(
            div()
                .flex()
                .items_center()
                .gap_2p5()
                .when_some(this.logo_image.clone(), |el, logo| {
                    el.child(img(ImageSource::Render(logo)).size(px(22.0)).rounded(px(6.0)))
                })
                .child(
                    div()
                        .font_family("Nasalization")
                        .text_sm()
                        .text_color(c_rgb(TEXT_PRIMARY))
                        .child("RYZ RGB"),
                )
                .child(
                    div()
                        .px_2()
                        .py(px(2.0))
                        .rounded_full()
                        .bg(c_rgba(EMERALD, 32))
                        .border_1()
                        .border_color(c_rgba(EMERALD, 110))
                        .text_color(c_rgb(EMERALD_BRIGHT))
                        .text_xs()
                        .child(format!("GPU {ui_fps:.0} FPS • HW {hw_fps:.0}")),
                ),
        )
        // Center: Native draggable window titlebar area
        .child(
            div()
                .id("titlebar-drag")
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_xs()
                        .text_color(c_rgb(TEXT_MUTED))
                        .child("DirectX 11 • Native Rounded Frame"),
                ),
        )
        // Right: Window controls (Minimize / Maximize / Close)
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    div()
                        .id("win-min")
                        .w(px(34.0))
                        .h(px(26.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(c_rgb(TEXT_SECONDARY))
                        .cursor_pointer()
                        .hover(|s| s.bg(c_rgb(BG_HOVER)).text_color(c_rgb(TEXT_PRIMARY)))
                        .on_click(cx.listener(|this, _, window, cx| {
                            let to_tray = this.state.settings.minimize_to_tray;
                            if to_tray {
                                this.engine.hide_main_window();
                            } else {
                                window.minimize_window();
                            }
                            cx.notify();
                        }))
                        .child("─"),
                )
                .child(
                    div()
                        .id("win-max")
                        .w(px(34.0))
                        .h(px(26.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(c_rgb(TEXT_SECONDARY))
                        .cursor_pointer()
                        .hover(|s| s.bg(c_rgb(BG_HOVER)).text_color(c_rgb(TEXT_PRIMARY)))
                        .on_click(cx.listener(|_, _, window, _| {
                            window.zoom_window();
                        }))
                        .child("□"),
                )
                .child(
                    div()
                        .id("win-close")
                        .w(px(34.0))
                        .h(px(26.0))
                        .rounded(px(6.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xs()
                        .text_color(c_rgb(TEXT_SECONDARY))
                        .cursor_pointer()
                        .hover(|s| s.bg(c_rgb(DANGER)).text_color(c_rgb(0xffffff)))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.state.settings.close_to_tray {
                                this.engine.hide_main_window();
                            } else {
                                this.engine.shutdown_blackout();
                                cx.quit();
                            }
                        }))
                        .child("✕"),
                ),
        )
}

