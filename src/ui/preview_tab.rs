use std::f32::consts::PI;

use gpui::{
    BorderStyle, Bounds, Context, IntoElement, PathBuilder, Point, Styled, canvas, div, fill,
    prelude::*, px, quad, size,
};

use crate::ui::RyzApp;
use crate::ui::theme::{
    BG_CARD_ALT, BG_INPUT, BORDER_ACTIVE, BORDER_SUBTLE, CYAN, EMERALD_BRIGHT, TEXT_MUTED,
    TEXT_PRIMARY, c_rgb, rgb_bytes, rgba_bytes,
};
use crate::ui::widgets::{card, card_header};

pub fn render_preview_tab(this: &RyzApp, _cx: &mut Context<RyzApp>) -> impl IntoElement {
    let preview = this.engine.preview_snapshot();
    let ui_fps = this.ui_fps;
    let hw_fps = this.engine.live_hw_fps();
    let gpu_name = this.telemetry.gpu_info.name.clone();

    div()
        .flex()
        .flex_col()
        .gap_4()
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(c_rgb(TEXT_PRIMARY))
                                .child("Live Chassis Preview"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_rgb(TEXT_MUTED))
                                .child("DirectX 11 GPU-rendered view synced directly with your hardware LED buffers."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(stat_pill("UI RENDER", format!("{ui_fps:.0} FPS"), EMERALD_BRIGHT))
                        .child(stat_pill("HID STREAM", format!("{hw_fps:.0} FPS"), CYAN))
                        .child(stat_pill(
                            "FLOW",
                            if preview.direction == 0 {
                                "→ FWD".to_string()
                            } else {
                                "← REV".to_string()
                            },
                            EMERALD_BRIGHT,
                        )),
                ),
        )
        .child(
            card()
                .child(card_header("PC Case Visualization", Some("JRAINBOW1 • JRAINBOW2 • GPU")))
                .child(
                    div()
                        .w_full()
                        .h(px(440.0))
                        .rounded(px(12.0))
                        .bg(c_rgb(BG_INPUT))
                        .border_1()
                        .border_color(c_rgb(BORDER_SUBTLE))
                        .child(
                            canvas(
                                move |bounds, _, _| bounds,
                                move |bounds, _, window, _| {
                                    let ox = f32::from(bounds.origin.x);
                                    let oy = f32::from(bounds.origin.y);
                                    let w = f32::from(bounds.size.width);
                                    let h = f32::from(bounds.size.height);

                                    // Chassis outer frame
                                    let case_pad_x = (w * 0.08).max(24.0);
                                    let case_pad_y = 26.0;
                                    let case_w = w - case_pad_x * 2.0;
                                    let case_h = h - case_pad_y * 2.0;
                                    let case_b = Bounds::new(
                                        Point::new(px(ox + case_pad_x), px(oy + case_pad_y)),
                                        size(px(case_w), px(case_h)),
                                    );
                                    window.paint_quad(quad(
                                        case_b,
                                        px(18.0),
                                        c_rgb(0x030504),
                                        px(2.0),
                                        c_rgb(BORDER_ACTIVE),
                                        BorderStyle::Solid,
                                    ));

                                    // Motherboard PCB area
                                    let mb_b = Bounds::new(
                                        Point::new(px(ox + case_pad_x + 28.0), px(oy + case_pad_y + 28.0)),
                                        size(px(case_w * 0.56), px(case_h - 56.0)),
                                    );
                                    window.paint_quad(quad(
                                        mb_b,
                                        px(12.0),
                                        c_rgb(0x060a08),
                                        px(1.0),
                                        c_rgb(BORDER_SUBTLE),
                                        BorderStyle::Solid,
                                    ));

                                    // Top LED Strip (24 segments from preview.strip)
                                    let strip_x = ox + case_pad_x + 28.0;
                                    let strip_y = oy + case_pad_y + 10.0;
                                    let strip_w = case_w - 56.0;
                                    let seg_n = preview.strip.len().max(1);
                                    let seg_w = strip_w / seg_n as f32;
                                    for (i, &[r, g, b]) in preview.strip.iter().enumerate() {
                                        let sb = Bounds::new(
                                            Point::new(px(strip_x + i as f32 * seg_w), px(strip_y)),
                                            size(px(seg_w - 2.0), px(8.0)),
                                        );
                                        window.paint_quad(
                                            fill(sb, rgb_bytes(r, g, b)).corner_radii(px(4.0)),
                                        );
                                    }

                                    // Bottom LED Strip mirrored
                                    let b_strip_y = oy + case_pad_y + case_h - 18.0;
                                    for (i, &[r, g, b]) in preview.strip.iter().rev().enumerate() {
                                        let sb = Bounds::new(
                                            Point::new(px(strip_x + i as f32 * seg_w), px(b_strip_y)),
                                            size(px(seg_w - 2.0), px(8.0)),
                                        );
                                        window.paint_quad(
                                            fill(sb, rgb_bytes(r, g, b)).corner_radii(px(4.0)),
                                        );
                                    }

                                    // AIO Cooler LCD Block (center of MB)
                                    let aio_size = 78.0;
                                    let aio_x = ox + case_pad_x + 28.0 + case_w * 0.28 - aio_size * 0.5;
                                    let aio_y = oy + case_pad_y + 84.0;
                                    let aio_ring_col = preview.fan1.first().copied().unwrap_or([16, 185, 129]);
                                    window.paint_quad(quad(
                                        Bounds::new(Point::new(px(aio_x), px(aio_y)), size(px(aio_size), px(aio_size))),
                                        px(99.0),
                                        c_rgb(0x000000),
                                        px(3.5),
                                        rgb_bytes(aio_ring_col[0], aio_ring_col[1], aio_ring_col[2]),
                                        BorderStyle::Solid,
                                    ));

                                    // GPU Card with glowing RGB bar
                                    let [gr, gg, gb] = preview.gpu_rgb;
                                    let gpu_x = ox + case_pad_x + 48.0;
                                    let gpu_y = oy + case_pad_y + case_h * 0.62;
                                    let gpu_w = case_w * 0.52;
                                    let gpu_h = 54.0;
                                    window.paint_quad(quad(
                                        Bounds::new(Point::new(px(gpu_x), px(gpu_y)), size(px(gpu_w), px(gpu_h))),
                                        px(9.0),
                                        c_rgb(0x090f0b),
                                        px(1.5),
                                        rgba_bytes(gr, gg, gb, 190),
                                        BorderStyle::Solid,
                                    ));
                                    // GPU neon edge bar
                                    window.paint_quad(
                                        fill(
                                            Bounds::new(
                                                Point::new(px(gpu_x + 14.0), px(gpu_y + gpu_h * 0.5 - 5.0)),
                                                size(px(gpu_w - 28.0), px(10.0)),
                                            ),
                                            rgb_bytes(gr, gg, gb),
                                        )
                                        .corner_radii(px(5.0)),
                                    );
                                    // Soft GPU glow halo
                                    window.paint_quad(
                                        fill(
                                            Bounds::new(
                                                Point::new(px(gpu_x + 8.0), px(gpu_y + gpu_h * 0.5 - 14.0)),
                                                size(px(gpu_w - 16.0), px(28.0)),
                                            ),
                                            rgba_bytes(gr, gg, gb, 48),
                                        )
                                        .corner_radii(px(14.0)),
                                    );

                                    // Right column: 3 ARGB Case Fans
                                    let fan_x = ox + case_pad_x + case_w - 92.0;
                                    let fan_r = 40.0;
                                    let fan_ys = [
                                        oy + case_pad_y + 82.0,
                                        oy + case_pad_y + case_h * 0.5,
                                        oy + case_pad_y + case_h - 82.0,
                                    ];
                                    for (fi, &fy) in fan_ys.iter().enumerate() {
                                        let buf = if fi % 2 == 0 { &preview.fan1 } else { &preview.fan2 };
                                        draw_rgb_fan(window, fan_x, fy, fan_r, buf);
                                    }
                                },
                            )
                            .size_full(),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_xs()
                        .text_color(c_rgb(TEXT_MUTED))
                        .child(format!("GPU Target: {gpu_name}"))
                        .child(format!(
                            "GPU Brightness: {}% ({})",
                            preview.active_gpu_brightness,
                            if preview.gpu_independent_brightness {
                                "Independent"
                            } else {
                                "Synced"
                            }
                        )),
                ),
        )
}

fn draw_rgb_fan(window: &mut gpui::Window, cx: f32, cy: f32, r: f32, leds: &[[u8; 3]]) {
    // Fan housing ring
    window.paint_quad(quad(
        Bounds::new(Point::new(px(cx - r), px(cy - r)), size(px(r * 2.0), px(r * 2.0))),
        px(999.0),
        c_rgb(0x040705),
        px(1.5),
        c_rgb(BORDER_SUBTLE),
        BorderStyle::Solid,
    ));

    let count = leds.len().max(1);
    let led_r = r * 0.78;
    for (i, &[lr, lg, lb]) in leds.iter().enumerate() {
        let ang = (i as f32 / count as f32) * PI * 2.0 - PI * 0.5;
        let lx = cx + ang.cos() * led_r;
        let ly = cy + ang.sin() * led_r;

        // Soft halo glow
        window.paint_quad(
            fill(
                Bounds::new(Point::new(px(lx - 11.0), px(ly - 11.0)), size(px(22.0), px(22.0))),
                rgba_bytes(lr, lg, lb, 55),
            )
            .corner_radii(px(99.0)),
        );
        // Core LED emitter
        window.paint_quad(
            fill(
                Bounds::new(Point::new(px(lx - 5.0), px(ly - 5.0)), size(px(10.0), px(10.0))),
                rgb_bytes(lr, lg, lb),
            )
            .corner_radii(px(99.0)),
        );
    }

    // Fan hub
    window.paint_quad(quad(
        Bounds::new(Point::new(px(cx - 12.0), px(cy - 12.0)), size(px(24.0), px(24.0))),
        px(99.0),
        c_rgb(0x0a110d),
        px(1.0),
        c_rgb(BORDER_ACTIVE),
        BorderStyle::Solid,
    ));

    // Subtle crosshair spokes
    let mut spokes = PathBuilder::stroke(px(1.0));
    spokes.move_to(Point::new(px(cx - r * 0.55), px(cy)));
    spokes.line_to(Point::new(px(cx + r * 0.55), px(cy)));
    spokes.move_to(Point::new(px(cx), px(cy - r * 0.55)));
    spokes.line_to(Point::new(px(cx), px(cy + r * 0.55)));
    if let Ok(path) = spokes.build() {
        window.paint_path(path, c_rgb(0x112017));
    }
}

fn stat_pill(label: &'static str, value: String, color: u32) -> impl IntoElement {
    div()
        .px_3()
        .py_1p5()
        .rounded_full()
        .bg(c_rgb(BG_CARD_ALT))
        .border_1()
        .border_color(c_rgb(BORDER_SUBTLE))
        .flex()
        .items_center()
        .gap_2()
        .child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child(label))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(c_rgb(color))
                .child(value),
        )
}

