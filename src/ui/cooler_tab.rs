use gpui::{
    BorderStyle, Bounds, Context, ImageSource, IntoElement, MouseButton, MouseDownEvent,
    PathBuilder, PathPromptOptions, Point, SharedString, Styled, canvas, div, fill, img,
    prelude::*, px, quad, size,
};

use crate::cooler_render::overlay_item_norm_rect;
use crate::hw::cooler_hw::CoolerOverlayItem;
use crate::ui::theme::{
    AMBER, BG_CARD_ALT, BG_HOVER, BORDER_ACTIVE, BORDER_STRONG, BORDER_SUBTLE, CYAN, DANGER,
    EMERALD, EMERALD_BRIGHT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, c_rgb, c_rgba, hex_to_rgba,
};
use crate::ui::widgets::{
    ActiveDrag, action_button, bounds_reporter, card, card_header, gpu_slider, inline_text_input,
    pill_button, spring_switch,
};
use crate::ui::{CoolerSubTab, RyzApp, TextField};

const COOLER_THEMES: &[(&str, &str)] = &[
    ("cyber", "Cyber"),
    ("matrix", "Matrix"),
    ("rgb_sync", "RGB Sync"),
    ("liquid", "Liquid"),
    ("minimal", "Minimal"),
    ("custom", "Photo / GIF"),
];

const COOLER_MASKS: &[(&str, &str)] = &[
    ("none", "None"),
    ("ring", "Neon Ring"),
    ("hud", "HUD Brackets"),
    ("vignette", "Vignette"),
    ("scanlines", "Scanlines"),
];

const ACCENT_SWATCHES: &[&str] = &[
    "#10b981", "#00ff88", "#06b6d4", "#3b82f6", "#a855f7", "#ec4899", "#ef4444", "#f59e0b",
    "#ffffff",
];

const ELEMENT_COLORS: &[&str] = &[
    "#f8fafc", "#10b981", "#00ff88", "#06b6d4", "#38bdf8", "#3b82f6", "#a855f7", "#d946ef",
    "#ec4899", "#ef4444", "#f59e0b", "#ffe600",
];

const ADD_ELEMENT_KINDS: &[(&str, &str)] = &[
    ("gpu_temp", "+ GPU °C"),
    ("gpu_load", "+ GPU %"),
    ("cpu_load", "+ CPU %"),
    ("ram_pct", "+ RAM %"),
    ("ram_gb", "+ RAM GB"),
    ("time", "+ Clock"),
    ("date", "+ Date"),
    ("weekday", "+ Day"),
    ("text", "+ Text"),
];

fn item_short_label(item: &CoolerOverlayItem) -> String {
    match item.kind.as_str() {
        "gpu_temp" => "GPU °C".into(),
        "gpu_load" => "GPU %".into(),
        "cpu_load" => "CPU %".into(),
        "ram_pct" => "RAM %".into(),
        "ram_gb" => "RAM GB".into(),
        "time" => "Clock".into(),
        "date" => "Date".into(),
        "weekday" => "Day".into(),
        _ => {
            let t = item.text.trim();
            if t.is_empty() {
                "Text".into()
            } else {
                t.chars().take(10).collect()
            }
        }
    }
}

pub fn render_cooler_tab(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let dev = &this.cooler_info;
    let cfg = &this.state.cooler;
    let sub = this.cooler_subtab;

    div()
        .flex()
        .flex_col()
        .gap_3p5()
        .w_full()
        // Header toolbar (TRCC style)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_3()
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
                                .child("Cooler Display Studio"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_rgb(TEXT_MUTED))
                                .child("Drag elements directly on the LCD preview — live WinUSB sync."),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(pill_button(
                            "csub-editor",
                            "⚙ Theme Editor",
                            sub == CoolerSubTab::Editor,
                            cx,
                            |this, _| this.cooler_subtab = CoolerSubTab::Editor,
                        ))
                        .child(pill_button(
                            "csub-local",
                            "◈ Local Themes",
                            sub == CoolerSubTab::LocalThemes,
                            cx,
                            |this, _| this.cooler_subtab = CoolerSubTab::LocalThemes,
                        ))
                        .child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(if dev.connected {
                                    c_rgba(EMERALD, 34)
                                } else {
                                    c_rgba(AMBER, 26)
                                })
                                .border_1()
                                .border_color(if dev.connected {
                                    c_rgb(BORDER_STRONG)
                                } else {
                                    c_rgba(AMBER, 120)
                                })
                                .text_xs()
                                .text_color(if dev.connected {
                                    c_rgb(EMERALD_BRIGHT)
                                } else {
                                    c_rgb(AMBER)
                                })
                                .child(if dev.connected {
                                    format!("● {}×{} {}", dev.width, dev.height, dev.encoding)
                                } else {
                                    "● Preview Mode".into()
                                }),
                        )
                        .child(spring_switch(
                            "sw-cooler-power-top",
                            cfg.enabled,
                            cx,
                            |this, next, _| {
                                this.engine.mutate_cooler(true, |c| {
                                    c.enabled = next;
                                });
                                this.refresh_state();
                            },
                        )),
                ),
        )
        // TRCC takeover banner
        .when(dev.trcc_running, |el| {
            el.child(
                div()
                    .p_3()
                    .rounded(px(12.0))
                    .bg(c_rgba(AMBER, 26))
                    .border_1()
                    .border_color(c_rgba(AMBER, 140))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(c_rgb(AMBER))
                                    .child("TRCC.exe is currently holding your cooler LCD"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_rgb(TEXT_SECONDARY))
                                    .child("Close TRCC to let RYZ RGB take exclusive WinUSB control."),
                            ),
                    )
                    .child(action_button(
                        "takeover-trcc",
                        "Take Over Display",
                        true,
                        cx,
                        |this, _| {
                            this.cooler_info = this.engine.take_over_cooler_from_trcc();
                            this.status_banner = Some("Took over cooler LCD from TRCC.".into());
                        },
                    )),
            )
        })
        // TRCC 2-Pane Workspace: Controls Left, Interactive Preview Right
        .child(
            div()
                .flex()
                .items_start()
                .gap_4()
                .w_full()
                // LEFT PANE: Editor or Local Themes
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(match sub {
                            CoolerSubTab::Editor => render_editor_pane(this, cx).into_any_element(),
                            CoolerSubTab::LocalThemes => {
                                render_local_themes_pane(this, cx).into_any_element()
                            }
                        }),
                )
                // RIGHT PANE: Interactive TRCC Preview Bezel (fixed 368px)
                .child(render_interactive_preview_pane(this, cx)),
        )
}

fn render_interactive_preview_pane(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let cfg = this.state.cooler.clone();
    let dev = &this.cooler_info;
    let sensors = this.sensors.clone();
    let bezel_radius = if dev.is_circular { px(999.0) } else { px(24.0) };
    let selected_id = this.selected_cooler_item;
    let snap_x = this.snap_guide_x;
    let snap_y = this.snap_guide_y;
    let panel_w = dev.width.max(128).min(480);
    let panel_h = dev.height.max(128).min(480);
    let is_editing = this.cooler_subtab == CoolerSubTab::Editor && cfg.overlays_enabled;

    // Precompute overlay hit-boxes in normalized coordinates for the GPU canvas overlay
    let box_items: Vec<(u32, bool, f32, f32, f32, f32, String)> = if is_editing {
        cfg.overlays
            .iter()
            .filter(|o| o.visible)
            .map(|o| {
                let (cx_n, cy_n, hw, hh) =
                    overlay_item_norm_rect(o, panel_w, panel_h, &cfg, &sensors);
                let px_x = (o.x * dev.width as f32).round() as i32;
                let px_y = (o.y * dev.height as f32).round() as i32;
                (
                    o.id,
                    selected_id == Some(o.id),
                    cx_n,
                    cy_n,
                    hw,
                    hh,
                    format!("{px_x},{px_y}"),
                )
            })
            .collect()
    } else {
        Vec::new()
    };

    card()
        .w(px(368.0))
        .flex_none()
        .items_center()
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_rgb(TEXT_PRIMARY))
                        .child("Live Display Preview"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c_rgb(TEXT_MUTED))
                        .child(format!("{}×{}", dev.width, dev.height)),
                ),
        )
        // Metallic outer bezel
        .child(
            div()
                .p_3()
                .rounded(if dev.is_circular { px(999.0) } else { px(32.0) })
                .bg(c_rgb(0x020202))
                .border_2()
                .border_color(c_rgb(BORDER_ACTIVE))
                .flex()
                .items_center()
                .justify_center()
                // EXACT 320×320 interactive surface (BoundsReporter + img + overlay canvas share this box!)
                .child(
                    div()
                        .id("cooler-interactive-surface")
                        .relative()
                        .size(px(320.0))
                        .rounded(bezel_radius)
                        .overflow_hidden()
                        .bg(c_rgb(0x000000))
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                this.begin_cooler_preview_drag(ev.position);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .child(bounds_reporter(ActiveDrag::CoolerPreviewCanvas, cx))
                        // Rendered cooler LCD texture
                        .when_some(this.cooler_preview_image.clone(), |el, frame| {
                            el.child(
                                img(ImageSource::Render(frame))
                                    .size_full()
                                    .rounded(bezel_radius),
                            )
                        })
                        .when(this.cooler_preview_image.is_none(), |el| {
                            el.child(
                                div()
                                    .size_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(c_rgb(TEXT_MUTED))
                                    .child("Rendering LCD..."),
                            )
                        })
                        // GPU-painted drag handles & magnetic center snap guides
                        .child(
                            canvas(
                                move |bounds, _, _| bounds,
                                move |bounds, _, window, _| {
                                    let ox = f32::from(bounds.origin.x);
                                    let oy = f32::from(bounds.origin.y);
                                    let w = f32::from(bounds.size.width).max(1.0);
                                    let h = f32::from(bounds.size.height).max(1.0);

                                    // Center snap guide lines
                                    if snap_x {
                                        let mut line = PathBuilder::stroke(px(1.5));
                                        let sx = px(ox + w * 0.5);
                                        line.move_to(Point::new(sx, px(oy)));
                                        line.line_to(Point::new(sx, px(oy + h)));
                                        if let Ok(p) = line.build() {
                                            window.paint_path(p, c_rgba(EMERALD_BRIGHT, 210));
                                        }
                                    }
                                    if snap_y {
                                        let mut line = PathBuilder::stroke(px(1.5));
                                        let sy = px(oy + h * 0.5);
                                        line.move_to(Point::new(px(ox), sy));
                                        line.line_to(Point::new(px(ox + w), sy));
                                        if let Ok(p) = line.build() {
                                            window.paint_path(p, c_rgba(EMERALD_BRIGHT, 210));
                                        }
                                    }

                                    // Element selection outlines & handles
                                    for (_id, is_sel, cx_n, cy_n, hw, hh, _coord) in &box_items {
                                        let bx = ox + (cx_n - hw) * w;
                                        let by = oy + (cy_n - hh) * h;
                                        let bw = (hw * 2.0 * w).max(18.0);
                                        let bh = (hh * 2.0 * h).max(16.0);
                                        let rect = Bounds::new(
                                            Point::new(px(bx), px(by)),
                                            size(px(bw), px(bh)),
                                        );

                                        if *is_sel {
                                            window.paint_quad(quad(
                                                rect,
                                                px(6.0),
                                                c_rgba(CYAN, 22),
                                                px(1.8),
                                                c_rgb(EMERALD_BRIGHT),
                                                BorderStyle::Solid,
                                            ));
                                            // 4 crisp corner drag handles
                                            for (hx, hy) in [
                                                (bx, by),
                                                (bx + bw, by),
                                                (bx, by + bh),
                                                (bx + bw, by + bh),
                                            ] {
                                                let hb = Bounds::new(
                                                    Point::new(px(hx - 4.0), px(hy - 4.0)),
                                                    size(px(8.0), px(8.0)),
                                                );
                                                window.paint_quad(
                                                    fill(hb, c_rgb(0xffffff)).corner_radii(px(99.0)),
                                                );
                                            }
                                        } else {
                                            window.paint_quad(quad(
                                                rect,
                                                px(5.0),
                                                c_rgba(0xffffff, 0),
                                                px(1.0),
                                                c_rgba(0xffffff, 38),
                                                BorderStyle::Solid,
                                            ));
                                        }
                                    }
                                },
                            )
                            .absolute()
                            .inset_0(),
                        ),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(c_rgb(TEXT_MUTED))
                .child("Drag any element to move • Drag empty space to pan photo"),
        )
        // Selected element live coordinates badge
        .when_some(
            selected_id.and_then(|id| cfg.overlays.iter().find(|o| o.id == id)),
            |el, item| {
                el.child(
                    div()
                        .w_full()
                        .px_3()
                        .py_1p5()
                        .rounded(px(9.0))
                        .bg(c_rgb(BG_CARD_ALT))
                        .border_1()
                        .border_color(c_rgb(BORDER_SUBTLE))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c_rgb(EMERALD_BRIGHT))
                                .child(format!("Selected: {}", item_short_label(item))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_rgb(TEXT_SECONDARY))
                                .child(format!(
                                    "X: {}  Y: {}",
                                    (item.x * dev.width as f32).round() as i32,
                                    (item.y * dev.height as f32).round() as i32
                                )),
                        ),
                )
            },
        )
        // Sensor summary chips
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .w_full()
                .child(sensor_chip(
                    "GPU",
                    sensors
                        .gpu_temp_c
                        .map(|t| format!("{t}°C"))
                        .unwrap_or_else(|| "--".into()),
                    EMERALD_BRIGHT,
                ))
                .child(sensor_chip(
                    "CPU",
                    format!("{}%", sensors.cpu_load_pct),
                    CYAN,
                ))
                .child(sensor_chip(
                    "RAM",
                    format!("{}%", sensors.ram_load_pct),
                    0x4ade80,
                )),
        )
        // Brightness & Rotation (always visible like TRCC)
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .w_full()
                .pt_2()
                .border_t_1()
                .border_color(c_rgb(BORDER_SUBTLE))
                .child(gpu_slider(
                    "slider-cooler-bright",
                    ActiveDrag::CoolerBrightness,
                    "LCD Brightness",
                    format!("{}%", cfg.brightness),
                    cfg.brightness as f32 / 100.0,
                    hex_to_rgba(&cfg.accent_hex),
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_xs().text_color(c_rgb(TEXT_SECONDARY)).child("Rotation"))
                        .child(
                            div()
                                .flex()
                                .gap_1p5()
                                .children(
                                    [0u16, 90, 180, 270]
                                        .into_iter()
                                        .map(|deg| {
                                            pill_button(
                                                SharedString::from(format!("rot-{deg}")),
                                                format!("{deg}°"),
                                                cfg.rotation == deg,
                                                cx,
                                                move |this, _| {
                                                    this.engine.mutate_cooler(true, |c| {
                                                        c.rotation = deg;
                                                    });
                                                    this.refresh_state();
                                                },
                                            )
                                        })
                                        .collect::<Vec<_>>(),
                                ),
                        ),
                ),
        )
}

fn render_editor_pane(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let cfg = &this.state.cooler;
    let has_media = !cfg.media_file.is_empty();
    let is_media_theme = matches!(cfg.theme.as_str(), "custom" | "media");

    div()
        .flex()
        .flex_col()
        .gap_3()
        // 1. Background Display (TRCC UCBeiJingXianShi)
        .child(
            card()
                .child(card_header(
                    "1. Background Display",
                    Some("Theme, image, or animated GIF"),
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1p5()
                        .children(
                            COOLER_THEMES
                                .iter()
                                .map(|&(key, label)| {
                                    let active =
                                        cfg.theme == key || (key == "custom" && cfg.theme == "media");
                                    pill_button(
                                        SharedString::from(format!("ctheme-{key}")),
                                        label,
                                        active,
                                        cx,
                                        move |this, _| {
                                            this.engine.mutate_cooler(true, |c| {
                                                c.theme = key.to_string();
                                            });
                                            this.refresh_state();
                                        },
                                    )
                                })
                                .collect::<Vec<_>>(),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .p_2p5()
                        .rounded(px(10.0))
                        .bg(c_rgb(BG_CARD_ALT))
                        .border_1()
                        .border_color(c_rgb(BORDER_SUBTLE))
                        .child(
                            div()
                                .text_xs()
                                .text_color(if has_media {
                                    c_rgb(TEXT_PRIMARY)
                                } else {
                                    c_rgb(TEXT_MUTED)
                                })
                                .child(if has_media {
                                    format!("Media: {}", cfg.media_file)
                                } else {
                                    "PNG, JPG, WebP, or animated GIF".into()
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1p5()
                                .child(action_button(
                                    "btn-upload-media",
                                    "Upload Image / GIF",
                                    true,
                                    cx,
                                    |this, cx| {
                                        let rx = cx.prompt_for_paths(PathPromptOptions {
                                            files: true,
                                            directories: false,
                                            multiple: false,
                                            prompt: Some("Select Image or Animated GIF".into()),
                                        });
                                        let engine = this.engine.clone();
                                        cx.spawn(async move |weak, cx| {
                                            if let Ok(Ok(Some(paths))) = rx.await
                                                && let Some(first) = paths.first()
                                            {
                                                let res = engine.save_cooler_media_from_path(first);
                                                let _ = weak.update(cx, |this, cx| {
                                                    match res {
                                                        Ok(name) => {
                                                            this.status_banner = Some(format!(
                                                                "Loaded cooler media: {name}"
                                                            ));
                                                        }
                                                        Err(err) => {
                                                            this.status_banner = Some(err);
                                                        }
                                                    }
                                                    this.refresh_state();
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .detach();
                                    },
                                ))
                                .when(has_media, |el| {
                                    el.child(action_button(
                                        "btn-clear-media",
                                        "Clear",
                                        false,
                                        cx,
                                        |this, _| {
                                            this.engine.clear_cooler_media();
                                            this.refresh_state();
                                        },
                                    ))
                                }),
                        ),
                )
                .when(is_media_theme || has_media, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .pt_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1p5()
                                            .child(pill_button(
                                                "mfit-cover",
                                                "Cover",
                                                cfg.media_fit != "contain",
                                                cx,
                                                |this, _| {
                                                    this.engine.mutate_cooler(true, |c| {
                                                        c.media_fit = "cover".into();
                                                    });
                                                    this.refresh_state();
                                                },
                                            ))
                                            .child(pill_button(
                                                "mfit-contain",
                                                "Contain",
                                                cfg.media_fit == "contain",
                                                cx,
                                                |this, _| {
                                                    this.engine.mutate_cooler(true, |c| {
                                                        c.media_fit = "contain".into();
                                                    });
                                                    this.refresh_state();
                                                },
                                            )),
                                    )
                                    .child(pill_button(
                                        "btn-reset-framing",
                                        "Reset Framing",
                                        false,
                                        cx,
                                        |this, _| {
                                            this.engine.mutate_cooler(true, |c| {
                                                c.media_fit = "cover".into();
                                                c.media_zoom = 1.0;
                                                c.media_pan_x = 0.0;
                                                c.media_pan_y = 0.0;
                                                c.media_dim = 30;
                                                c.media_blur = 0;
                                            });
                                            this.refresh_state();
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .child(gpu_slider(
                                        "slider-m-zoom",
                                        ActiveDrag::CoolerZoom,
                                        "Zoom",
                                        format!("{:.2}×", cfg.media_zoom),
                                        (cfg.media_zoom - 0.5) / 2.5,
                                        c_rgb(EMERALD_BRIGHT),
                                        cx,
                                    ))
                                    .child(gpu_slider(
                                        "slider-m-dim",
                                        ActiveDrag::CoolerDim,
                                        "Dim",
                                        format!("{}%", cfg.media_dim),
                                        cfg.media_dim as f32 / 85.0,
                                        c_rgb(AMBER),
                                        cx,
                                    ))
                                    .child(gpu_slider(
                                        "slider-m-blur",
                                        ActiveDrag::CoolerBlur,
                                        "Blur",
                                        format!("{}px", cfg.media_blur),
                                        cfg.media_blur as f32 / 16.0,
                                        c_rgb(0xa855f7),
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_3()
                                    .child(gpu_slider(
                                        "slider-m-panx",
                                        ActiveDrag::CoolerPanX,
                                        "Pan X",
                                        format!("{:+.0}%", cfg.media_pan_x),
                                        (cfg.media_pan_x + 100.0) / 200.0,
                                        c_rgb(CYAN),
                                        cx,
                                    ))
                                    .child(gpu_slider(
                                        "slider-m-pany",
                                        ActiveDrag::CoolerPanY,
                                        "Pan Y",
                                        format!("{:+.0}%", cfg.media_pan_y),
                                        (cfg.media_pan_y + 100.0) / 200.0,
                                        c_rgb(CYAN),
                                        cx,
                                    )),
                            ),
                    )
                }),
        )
        // 2. Overlay Mask & Backdrop Accent (TRCC UCMengBanXianShi)
        .child(
            card()
                .child(card_header("2. Overlay Mask & Accent", None))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1p5()
                                .children(
                                    COOLER_MASKS
                                        .iter()
                                        .map(|&(key, label)| {
                                            pill_button(
                                                SharedString::from(format!("cmask-{key}")),
                                                label,
                                                cfg.mask == key,
                                                cx,
                                                move |this, _| {
                                                    this.engine.mutate_cooler(true, |c| {
                                                        c.mask = key.to_string();
                                                    });
                                                    this.refresh_state();
                                                },
                                            )
                                        })
                                        .collect::<Vec<_>>(),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1p5()
                                .children(ACCENT_SWATCHES.iter().map(|&hex| {
                                    let active = cfg.accent_hex.eq_ignore_ascii_case(hex);
                                    div()
                                        .id(SharedString::from(format!("cacc-{hex}")))
                                        .size(px(20.0))
                                        .rounded_full()
                                        .bg(hex_to_rgba(hex))
                                        .border_2()
                                        .border_color(if active {
                                            c_rgb(0xffffff)
                                        } else {
                                            c_rgba(0xffffff, 45)
                                        })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.engine.mutate_cooler(true, |c| {
                                                c.accent_hex = hex.to_string();
                                            });
                                            this.refresh_state();
                                            cx.notify();
                                        }))
                                })),
                        ),
                ),
        )
        // 3. Display Elements Editor (TRCC UCXiTongXianShi)
        .child(render_elements_card(this, cx))
}

fn render_elements_card(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let cfg = &this.state.cooler;
    let dev = &this.cooler_info;
    let selected = this
        .selected_cooler_item
        .and_then(|id| cfg.overlays.iter().find(|o| o.id == id))
        .cloned();

    card()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c_rgb(TEXT_PRIMARY))
                                .child("3. Display Elements"),
                        )
                        .child(spring_switch(
                            "sw-overlays-on",
                            cfg.overlays_enabled,
                            cx,
                            |this, v, _| {
                                this.engine.mutate_cooler(true, |c| c.overlays_enabled = v);
                                this.refresh_state();
                            },
                        )),
                )
                .child(pill_button(
                    "btn-reset-overlays",
                    "Reset Layout",
                    false,
                    cx,
                    |this, _| {
                        this.engine.reset_cooler_overlays();
                        this.refresh_state();
                        this.select_cooler_item(
                            this.state.cooler.overlays.first().map(|o| o.id),
                        );
                    },
                )),
        )
        // + Add Element row (TRCC UCXiTongXianShiAdd)
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .children(
                    ADD_ELEMENT_KINDS
                        .iter()
                        .map(|&(kind, label)| {
                            pill_button(
                                SharedString::from(format!("add-ov-{kind}")),
                                label,
                                false,
                                cx,
                                move |this, _| {
                                    let new_id = this.engine.add_cooler_overlay(kind);
                                    this.refresh_state();
                                    this.select_cooler_item(Some(new_id));
                                },
                            )
                        })
                        .collect::<Vec<_>>(),
                ),
        )
        // Active elements list strip
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_1p5()
                .pt_1()
                .border_t_1()
                .border_color(c_rgb(BORDER_SUBTLE))
                .children(cfg.overlays.iter().map(|item| {
                    let id = item.id;
                    let is_sel = this.selected_cooler_item == Some(id);
                    let dot = hex_to_rgba(&item.color_hex);
                    div()
                        .id(SharedString::from(format!("ov-chip-{id}")))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_2p5()
                        .py_1()
                        .rounded(px(8.0))
                        .bg(if is_sel {
                            c_rgba(EMERALD, 45)
                        } else {
                            c_rgb(BG_CARD_ALT)
                        })
                        .border_1()
                        .border_color(if is_sel {
                            c_rgb(BORDER_STRONG)
                        } else {
                            c_rgb(BORDER_SUBTLE)
                        })
                        .opacity(if item.visible { 1.0 } else { 0.45 })
                        .cursor_pointer()
                        .hover(|s| s.bg(c_rgb(BG_HOVER)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_cooler_item(Some(id));
                            cx.notify();
                        }))
                        .child(div().size(px(8.0)).rounded_full().bg(dot))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(if is_sel {
                                    gpui::FontWeight::SEMIBOLD
                                } else {
                                    gpui::FontWeight::NORMAL
                                })
                                .text_color(c_rgb(TEXT_PRIMARY))
                                .child(item_short_label(item)),
                        )
                })),
        )
        // Selected element inspector (TRCC UCXiTongXianShiColor + Table)
        .when_some(selected, |el, item| {
            let id = item.id;
            let px_x = (item.x * dev.width as f32).round() as i32;
            let px_y = (item.y * dev.height as f32).round() as i32;
            let is_clock = item.kind == "time";
            let is_text = item.kind == "text";
            let is_sensor = matches!(
                item.kind.as_str(),
                "gpu_temp" | "gpu_load" | "cpu_load" | "ram_pct" | "ram_gb"
            );
            let step_10 = 10.0 / dev.width.max(128) as f32;
            let step_1 = 1.0 / dev.width.max(128) as f32;

            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .p_3()
                    .rounded(px(11.0))
                    .bg(c_rgb(BG_CARD_ALT))
                    .border_1()
                    .border_color(c_rgb(BORDER_ACTIVE))
                    // Inspector top bar
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        div()
                                            .size(px(10.0))
                                            .rounded_full()
                                            .bg(hex_to_rgba(&item.color_hex)),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::BOLD)
                                            .text_color(c_rgb(TEXT_PRIMARY))
                                            .child(format!("Editing: {}", item_short_label(&item))),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(pill_button(
                                        "ov-vis",
                                        if item.visible { "Visible" } else { "Hidden" },
                                        item.visible,
                                        cx,
                                        move |this, _| {
                                            this.engine.mutate_cooler(true, |c| {
                                                if let Some(o) =
                                                    c.overlays.iter_mut().find(|o| o.id == id)
                                                {
                                                    o.visible = !o.visible;
                                                }
                                            });
                                            this.refresh_state();
                                        },
                                    ))
                                    .child(
                                        div()
                                            .id("ov-delete")
                                            .px_2p5()
                                            .py_1()
                                            .rounded(px(8.0))
                                            .bg(c_rgba(DANGER, 30))
                                            .border_1()
                                            .border_color(c_rgba(DANGER, 110))
                                            .text_xs()
                                            .text_color(c_rgb(DANGER))
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.engine.delete_cooler_overlay(id);
                                                this.refresh_state();
                                                cx.notify();
                                            }))
                                            .child("Delete"),
                                    ),
                            ),
                    )
                    // X / Y pixel coordinates + nudge & center buttons
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c_rgb(TEXT_SECONDARY))
                                            .child(format!("X {px_x}")),
                                    )
                                    .child(nudge_btn("nx-m10", "-10", id, -step_10, 0.0, cx))
                                    .child(nudge_btn("nx-m1", "-1", id, -step_1, 0.0, cx))
                                    .child(nudge_btn("nx-p1", "+1", id, step_1, 0.0, cx))
                                    .child(nudge_btn("nx-p10", "+10", id, step_10, 0.0, cx)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(c_rgb(TEXT_SECONDARY))
                                            .child(format!("Y {px_y}")),
                                    )
                                    .child(nudge_btn("ny-m10", "-10", id, 0.0, -step_10, cx))
                                    .child(nudge_btn("ny-m1", "-1", id, 0.0, -step_1, cx))
                                    .child(nudge_btn("ny-p1", "+1", id, 0.0, step_1, cx))
                                    .child(nudge_btn("ny-p10", "+10", id, 0.0, step_10, cx)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_1()
                                    .child(pill_button("ov-cx", "Center X", false, cx, move |this, _| {
                                        this.engine.mutate_cooler(true, |c| {
                                            if let Some(o) =
                                                c.overlays.iter_mut().find(|o| o.id == id)
                                            {
                                                o.x = 0.50;
                                            }
                                        });
                                        this.refresh_state();
                                    }))
                                    .child(pill_button("ov-cy", "Center Y", false, cx, move |this, _| {
                                        this.engine.mutate_cooler(true, |c| {
                                            if let Some(o) =
                                                c.overlays.iter_mut().find(|o| o.id == id)
                                            {
                                                o.y = 0.50;
                                            }
                                        });
                                        this.refresh_state();
                                    })),
                            ),
                    )
                    // Size slider
                    .child(gpu_slider(
                        "slider-ov-size",
                        ActiveDrag::CoolerItemSize(id),
                        "Element Size",
                        format!("Scale {}", item.size),
                        (item.size as f32 - 1.0) / 7.0,
                        hex_to_rgba(&item.color_hex),
                        cx,
                    ))
                    // Style & per-kind options
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .children(
                                [("text", "Text"), ("pill", "Pill"), ("bar", "Bar"), ("gauge", "Gauge")]
                                    .into_iter()
                                    .map(|(k, l)| {
                                        pill_button(
                                            SharedString::from(format!("ov-sty-{k}")),
                                            l,
                                            item.style == k,
                                            cx,
                                            move |this, _| {
                                                this.engine.mutate_cooler(true, |c| {
                                                    if let Some(o) =
                                                        c.overlays.iter_mut().find(|o| o.id == id)
                                                    {
                                                        o.style = k.into();
                                                    }
                                                });
                                                this.refresh_state();
                                            },
                                        )
                                    })
                                    .collect::<Vec<_>>(),
                            )
                            .when(is_sensor, |r| {
                                r.child(pill_button(
                                    "ov-lbl",
                                    "Label",
                                    item.show_label,
                                    cx,
                                    move |this, _| {
                                        this.engine.mutate_cooler(true, |c| {
                                            if let Some(o) =
                                                c.overlays.iter_mut().find(|o| o.id == id)
                                            {
                                                o.show_label = !o.show_label;
                                            }
                                        });
                                        this.refresh_state();
                                    },
                                ))
                            })
                            .when(is_clock, |r| {
                                r.child(pill_button(
                                    "ov-24h",
                                    "24h",
                                    cfg.use_24h,
                                    cx,
                                    |this, _| {
                                        this.engine.mutate_cooler(true, |c| c.use_24h = !c.use_24h);
                                        this.refresh_state();
                                    },
                                ))
                                .child(pill_button(
                                    "ov-sec",
                                    "Seconds",
                                    cfg.show_seconds,
                                    cx,
                                    |this, _| {
                                        this.engine
                                            .mutate_cooler(true, |c| c.show_seconds = !c.show_seconds);
                                        this.refresh_state();
                                    },
                                ))
                            }),
                    )
                    // Custom text editor when editing a "text" item
                    .when(is_text, |r| {
                        r.child(
                            div()
                                .flex()
                                .gap_2()
                                .child(inline_text_input(
                                    "input-ov-text",
                                    &this.cooler_item_text_draft,
                                    "Type custom display text...",
                                    this.focused_field == Some(TextField::CoolerItemText),
                                    cx,
                                    |this| {
                                        this.focused_field = Some(TextField::CoolerItemText);
                                    },
                                ))
                                .child(action_button(
                                    "apply-ov-text",
                                    "Apply",
                                    true,
                                    cx,
                                    move |this, _| {
                                        let txt = this.cooler_item_text_draft.trim().to_string();
                                        this.engine.mutate_cooler(true, |c| {
                                            if let Some(o) =
                                                c.overlays.iter_mut().find(|o| o.id == id)
                                            {
                                                o.text = txt;
                                            }
                                        });
                                        this.focused_field = None;
                                        this.refresh_state();
                                    },
                                )),
                        )
                    })
                    // Per-element color swatches
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_1p5()
                            .child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child("Color:"))
                            .children(ELEMENT_COLORS.iter().map(|&hex| {
                                let active = item.color_hex.eq_ignore_ascii_case(hex);
                                div()
                                    .id(SharedString::from(format!("ov-col-{hex}")))
                                    .size(px(22.0))
                                    .rounded_full()
                                    .bg(hex_to_rgba(hex))
                                    .border_2()
                                    .border_color(if active {
                                        c_rgb(0xffffff)
                                    } else {
                                        c_rgba(0xffffff, 48)
                                    })
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.engine.mutate_cooler(true, |c| {
                                            if let Some(o) =
                                                c.overlays.iter_mut().find(|o| o.id == id)
                                            {
                                                o.color_hex = hex.to_string();
                                            }
                                        });
                                        this.refresh_state();
                                        cx.notify();
                                    }))
                            })),
                    ),
            )
        })
}

fn nudge_btn(
    id: &'static str,
    label: &'static str,
    item_id: u32,
    dx: f32,
    dy: f32,
    cx: &mut Context<RyzApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .px_1p5()
        .py(px(2.0))
        .rounded(px(5.0))
        .bg(c_rgb(0x0d1711))
        .border_1()
        .border_color(c_rgb(BORDER_SUBTLE))
        .text_xs()
        .text_color(c_rgb(TEXT_SECONDARY))
        .cursor_pointer()
        .hover(|s| s.bg(c_rgb(BG_HOVER)).text_color(c_rgb(TEXT_PRIMARY)))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.engine.mutate_cooler(true, |c| {
                if let Some(o) = c.overlays.iter_mut().find(|o| o.id == item_id) {
                    o.x = (o.x + dx).clamp(0.04, 0.96);
                    o.y = (o.y + dy).clamp(0.04, 0.96);
                }
            });
            this.refresh_state();
            cx.notify();
        }))
        .child(label)
}

fn render_local_themes_pane(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let presets: Vec<(&str, &str, &str, &str, Vec<CoolerOverlayItem>)> = vec![
        (
            "Cyberpunk HUD",
            "cyber",
            "hud",
            "#00f0ff",
            vec![
                ov(1, "text", 0.50, 0.11, 2, "#00f0ff", "text", false, "NIGHT CITY"),
                ov(2, "time", 0.50, 0.30, 5, "#f8fafc", "text", false, ""),
                ov(3, "gpu_temp", 0.25, 0.72, 2, "#00f0ff", "gauge", true, ""),
                ov(4, "cpu_load", 0.75, 0.72, 2, "#ec4899", "gauge", true, ""),
            ],
        ),
        (
            "Minimal Clock",
            "minimal",
            "none",
            "#10b981",
            vec![
                ov(1, "time", 0.50, 0.44, 6, "#f8fafc", "text", false, ""),
                ov(2, "date", 0.50, 0.62, 2, "#10b981", "text", false, ""),
                ov(3, "weekday", 0.50, 0.26, 2, "#6b7f77", "text", false, ""),
            ],
        ),
        (
            "Matrix Telemetry",
            "matrix",
            "scanlines",
            "#00ff66",
            vec![
                ov(1, "gpu_temp", 0.50, 0.26, 3, "#00ff66", "bar", true, ""),
                ov(2, "cpu_load", 0.50, 0.48, 3, "#34d399", "bar", true, ""),
                ov(3, "ram_pct", 0.50, 0.70, 3, "#10b981", "bar", true, ""),
            ],
        ),
        (
            "RGB Sync Ring",
            "rgb_sync",
            "ring",
            "#34d399",
            vec![
                ov(1, "time", 0.50, 0.32, 5, "#f8fafc", "text", false, ""),
                ov(2, "gpu_temp", 0.28, 0.72, 2, "#34d399", "pill", true, ""),
                ov(3, "cpu_load", 0.72, 0.72, 2, "#06b6d4", "pill", true, ""),
            ],
        ),
        (
            "Quad Sensor Grid",
            "cyber",
            "ring",
            "#10b981",
            vec![
                ov(1, "gpu_temp", 0.26, 0.28, 2, "#10b981", "gauge", true, ""),
                ov(2, "gpu_load", 0.74, 0.28, 2, "#06b6d4", "gauge", true, ""),
                ov(3, "cpu_load", 0.26, 0.72, 2, "#34d399", "gauge", true, ""),
                ov(4, "ram_pct", 0.74, 0.72, 2, "#a855f7", "gauge", true, ""),
            ],
        ),
        (
            "Big GPU Hero",
            "liquid",
            "vignette",
            "#10b981",
            vec![
                ov(1, "gpu_temp", 0.50, 0.46, 6, "#f8fafc", "text", false, ""),
                ov(2, "text", 0.50, 0.22, 2, "#10b981", "text", false, "GPU TEMP"),
                ov(3, "cpu_load", 0.50, 0.76, 2, "#06b6d4", "pill", true, ""),
            ],
        ),
        (
            "Clean Photo",
            "custom",
            "vignette",
            "#f8fafc",
            vec![
                ov(1, "time", 0.50, 0.82, 4, "#f8fafc", "text", false, ""),
                ov(2, "gpu_temp", 0.18, 0.14, 2, "#10b981", "pill", true, ""),
            ],
        ),
    ];

    div()
        .flex()
        .flex_col()
        .gap_3()
        // Save current theme card
        .child(
            card()
                .child(card_header("Save Current Cooler Theme", Some("Saves layout + media framing")))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(inline_text_input(
                            "input-cooler-theme-name",
                            &this.cooler_theme_name_draft,
                            "Theme name (e.g. My HUD)...",
                            this.focused_field == Some(TextField::CoolerThemeName),
                            cx,
                            |this| {
                                this.focused_field = Some(TextField::CoolerThemeName);
                            },
                        ))
                        .child(action_button(
                            "btn-save-cooler-theme",
                            "Save Theme",
                            true,
                            cx,
                            |this, _| {
                                let name = this.cooler_theme_name_draft.trim().to_string();
                                if !name.is_empty() {
                                    this.engine.save_cooler_theme(&name);
                                    this.cooler_theme_name_draft.clear();
                                    this.focused_field = None;
                                    this.status_banner =
                                        Some(format!("Saved cooler theme \"{name}\"."));
                                    this.refresh_state();
                                }
                            },
                        )),
                ),
        )
        // Built-in TRCC theme gallery
        .child(
            card()
                .child(card_header("Built-In Studio Themes", Some("Click to load full layout")))
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap_2()
                        .children(presets.into_iter().map(|(name, theme, mask, accent, overlays)| {
                            let item_count = overlays.len();
                            div()
                                .id(SharedString::from(format!("cpre-{name}")))
                                .p_3()
                                .rounded(px(11.0))
                                .bg(c_rgb(BG_CARD_ALT))
                                .border_1()
                                .border_color(c_rgb(BORDER_SUBTLE))
                                .cursor_pointer()
                                .hover(|s| s.border_color(c_rgb(BORDER_STRONG)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let ovs = overlays.clone();
                                    this.engine.mutate_cooler(true, |c| {
                                        c.enabled = true;
                                        c.theme = theme.into();
                                        c.mask = mask.into();
                                        c.accent_hex = accent.into();
                                        c.overlays_enabled = true;
                                        c.overlays = ovs;
                                    });
                                    this.refresh_state();
                                    this.select_cooler_item(
                                        this.state.cooler.overlays.first().map(|o| o.id),
                                    );
                                    this.cooler_subtab = CoolerSubTab::Editor;
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .size(px(10.0))
                                                .rounded_full()
                                                .bg(hex_to_rgba(accent)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(c_rgb(TEXT_PRIMARY))
                                                .child(name),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_rgb(TEXT_MUTED))
                                        .child(format!("{theme} • {mask} • {item_count} items")),
                                )
                        })),
                ),
        )
        // Saved user themes
        .when(!this.saved_cooler_themes.is_empty(), |el| {
            el.child(
                card()
                    .child(card_header("My Saved Themes", Some("cooler_themes.json")))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .children(this.saved_cooler_themes.iter().enumerate().map(|(idx, t)| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .p_2p5()
                                    .rounded(px(10.0))
                                    .bg(c_rgb(BG_CARD_ALT))
                                    .border_1()
                                    .border_color(c_rgb(BORDER_SUBTLE))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .size(px(10.0))
                                                    .rounded_full()
                                                    .bg(hex_to_rgba(&t.config.accent_hex)),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(c_rgb(TEXT_PRIMARY))
                                                    .child(t.name.clone()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1p5()
                                            .child(action_button(
                                                SharedString::from(format!("ct-apply-{idx}")),
                                                "Apply",
                                                true,
                                                cx,
                                                move |this, _| {
                                                    this.engine.apply_cooler_theme(idx);
                                                    this.refresh_state();
                                                    this.cooler_subtab = CoolerSubTab::Editor;
                                                },
                                            ))
                                            .child(
                                                div()
                                                    .id(SharedString::from(format!("ct-del-{idx}")))
                                                    .px_2p5()
                                                    .py_2()
                                                    .rounded(px(10.0))
                                                    .bg(c_rgba(DANGER, 28))
                                                    .border_1()
                                                    .border_color(c_rgba(DANGER, 100))
                                                    .text_xs()
                                                    .text_color(c_rgb(DANGER))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.engine.delete_cooler_theme(idx);
                                                        this.refresh_state();
                                                        cx.notify();
                                                    }))
                                                    .child("Delete"),
                                            ),
                                    )
                            })),
                    ),
            )
        })
        // Hardware info & reconnect
        .child(
            card().child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(c_rgb(TEXT_PRIMARY))
                                    .child(format!(
                                        "{} • {}×{} {}",
                                        this.cooler_info.model_name,
                                        this.cooler_info.width,
                                        this.cooler_info.height,
                                        this.cooler_info.encoding
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_rgb(TEXT_MUTED))
                                    .child(format!("Frames Sent: {}", this.cooler_info.frames_sent)),
                            )
                            .when_some(this.cooler_info.last_error.clone(), |el, err| {
                                el.child(div().text_xs().text_color(c_rgb(AMBER)).child(err))
                            }),
                    )
                    .child(action_button(
                        "btn-reconnect-cooler",
                        "Reconnect LCD",
                        false,
                        cx,
                        |this, _| {
                            this.cooler_info = this.engine.reconnect_cooler();
                            this.status_banner = Some("Cooler LCD reconnect attempted.".into());
                        },
                    )),
            ),
        )
}

#[allow(clippy::too_many_arguments)]
fn ov(
    id: u32,
    kind: &str,
    x: f32,
    y: f32,
    size: u8,
    color: &str,
    style: &str,
    show_label: bool,
    text: &str,
) -> CoolerOverlayItem {
    CoolerOverlayItem {
        id,
        kind: kind.into(),
        x,
        y,
        size,
        color_hex: color.into(),
        style: style.into(),
        show_label,
        text: text.into(),
        visible: true,
    }
}

fn sensor_chip(label: &'static str, value: String, color: u32) -> impl IntoElement {
    div()
        .flex_1()
        .py_1p5()
        .px_2()
        .rounded(px(9.0))
        .bg(c_rgb(BG_CARD_ALT))
        .border_1()
        .border_color(c_rgb(BORDER_SUBTLE))
        .flex()
        .flex_col()
        .items_center()
        .child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child(label))
        .child(
            div()
                .text_xs()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(c_rgb(color))
                .child(value),
        )
}
