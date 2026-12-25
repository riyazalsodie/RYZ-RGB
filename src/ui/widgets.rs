use std::f32::consts::PI;

use gpui::{
    AnimationExt as _, BorderStyle, Context, ElementId, IntoElement, MouseButton, MouseDownEvent,
    PathBuilder, Point, Rgba, SharedString, SpringAnimation, SpringConfig, Styled, canvas, div,
    fill, prelude::*, px, quad, relative, size,
};

use crate::ui::RyzApp;
use crate::ui::theme::{
    BG_CARD, BG_CARD_ALT, BG_HOVER, BG_INPUT, BORDER_ACTIVE, BORDER_STRONG, BORDER_SUBTLE, EMERALD,
    EMERALD_BRIGHT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, c_rgb, c_rgba,
};

/// Identifies which slider or dial is actively being dragged via root pointer tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveDrag {
    MbBrightness,
    GpuBrightness,
    Speed,
    WaveWidth,
    LedsPerFan,
    ColorHue(usize),
    ColorSat(usize),
    ColorR(usize),
    ColorG(usize),
    ColorB(usize),
    CoolerBrightness,
    CoolerZoom,
    CoolerPanX,
    CoolerPanY,
    CoolerDim,
    CoolerBlur,
    CoolerPreviewCanvas,
    CoolerItemSize(u32),
    Compass,
}

pub fn card() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .rounded(px(14.0))
        .bg(c_rgb(BG_CARD))
        .border_1()
        .border_color(c_rgb(BORDER_SUBTLE))
}

pub fn card_header(title: impl Into<SharedString>, subtitle: Option<&'static str>) -> gpui::Div {
    let mut row = div().flex().items_center().justify_between().child(
        div()
            .text_sm()
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(c_rgb(TEXT_PRIMARY))
            .child(title.into()),
    );
    if let Some(sub) = subtitle {
        row = row.child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child(sub));
    }
    row
}

pub fn pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &mut Context<RyzApp>,
    on_click: impl Fn(&mut RyzApp, &mut Context<RyzApp>) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded(px(8.0))
        .text_xs()
        .font_weight(if active {
            gpui::FontWeight::SEMIBOLD
        } else {
            gpui::FontWeight::MEDIUM
        })
        .bg(if active {
            c_rgba(EMERALD, 45)
        } else {
            c_rgb(BG_CARD_ALT)
        })
        .border_1()
        .border_color(if active {
            c_rgb(BORDER_STRONG)
        } else {
            c_rgb(BORDER_SUBTLE)
        })
        .text_color(if active {
            c_rgb(EMERALD_BRIGHT)
        } else {
            c_rgb(TEXT_SECONDARY)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                c_rgba(EMERALD, 65)
            } else {
                c_rgb(BG_HOVER)
            })
        })
        .active(|s| s.opacity(0.85))
        .on_click(cx.listener(move |this, _, _, cx| {
            on_click(this, cx);
            cx.notify();
        }))
        .child(label.into())
}

pub fn action_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    cx: &mut Context<RyzApp>,
    on_click: impl Fn(&mut RyzApp, &mut Context<RyzApp>) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px_4()
        .py_2()
        .rounded(px(10.0))
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .bg(if primary {
            c_rgb(EMERALD)
        } else {
            c_rgb(BG_CARD_ALT)
        })
        .border_1()
        .border_color(if primary {
            c_rgb(EMERALD_BRIGHT)
        } else {
            c_rgb(BORDER_ACTIVE)
        })
        .text_color(if primary {
            c_rgb(0x000000)
        } else {
            c_rgb(TEXT_PRIMARY)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if primary {
                c_rgb(EMERALD_BRIGHT)
            } else {
                c_rgb(BG_HOVER)
            })
        })
        .active(|s| s.opacity(0.85))
        .on_click(cx.listener(move |this, _, _, cx| {
            on_click(this, cx);
            cx.notify();
        }))
        .child(label.into())
}

/// Spring-animated ON/OFF toggle switch.
pub fn spring_switch(
    id: impl Into<ElementId>,
    checked: bool,
    cx: &mut Context<RyzApp>,
    on_toggle: impl Fn(&mut RyzApp, bool, &mut Context<RyzApp>) + 'static,
) -> impl IntoElement {
    let elem_id = id.into();
    let knob_target = if checked { px(22.0) } else { px(3.0) };
    let spring_cfg = SpringConfig::new(360.0, 28.0, 1.0);

    div()
        .id(elem_id.clone())
        .relative()
        .w(px(44.0))
        .h(px(24.0))
        .rounded_full()
        .bg(if checked {
            c_rgb(EMERALD)
        } else {
            c_rgb(0x111914)
        })
        .border_1()
        .border_color(if checked {
            c_rgb(EMERALD_BRIGHT)
        } else {
            c_rgb(BORDER_SUBTLE)
        })
        .cursor_pointer()
        .on_click(cx.listener(move |this, _, _, cx| {
            on_toggle(this, !checked, cx);
            cx.notify();
        }))
        .child(
            div()
                .absolute()
                .top(px(2.0))
                .size(px(18.0))
                .rounded_full()
                .bg(if checked {
                    c_rgb(0x000000)
                } else {
                    c_rgb(TEXT_SECONDARY)
                })
                .with_spring(
                    SharedString::from(format!("sw-knob-{elem_id:?}")),
                    SpringAnimation::new(spring_cfg)
                        .to(knob_target)
                        .with_epsilon(0.15),
                    |this, left| this.left(left),
                ),
        )
}

/// Smooth GPU slider with root-level drag continuation (never drops drags outside the track).
pub fn gpu_slider(
    id: impl Into<ElementId>,
    drag_kind: ActiveDrag,
    label: impl Into<SharedString>,
    value_text: impl Into<SharedString>,
    fraction: f32,
    accent: Rgba,
    cx: &mut Context<RyzApp>,
) -> impl IntoElement {
    let frac = fraction.clamp(0.0, 1.0);
    let track_id = id.into();
    let label_s = label.into();
    let val_s = value_text.into();

    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_xs().text_color(c_rgb(TEXT_SECONDARY)).child(label_s))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(accent)
                        .child(val_s),
                ),
        )
        .child(
            div()
                .id(track_id)
                .relative()
                .w_full()
                .h(px(22.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        this.begin_drag(drag_kind, ev.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(
                    // Hidden bounds reporter stored on App during prepaint
                    BoundsReporter {
                        drag_kind,
                        app_bounds: cx.entity().clone(),
                    },
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .h(px(6.0))
                        .rounded_full()
                        .bg(c_rgb(0x0e1812)),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .h(px(6.0))
                        .w(relative(frac))
                        .rounded_full()
                        .bg(accent),
                )
                .child(
                    div()
                        .absolute()
                        .left(relative(frac))
                        .ml(px(-8.0))
                        .size(px(16.0))
                        .rounded_full()
                        .bg(c_rgb(0xf8fafc))
                        .border_2()
                        .border_color(accent),
                ),
        )
}

/// Smooth full-spectrum rainbow hue slider (0..360°) painted directly on GPU.
pub fn hue_slider(
    id: impl Into<ElementId>,
    drag_kind: ActiveDrag,
    hue_deg: f32,
    cx: &mut Context<RyzApp>,
) -> impl IntoElement {
    let frac = (hue_deg.rem_euclid(360.0) / 360.0).clamp(0.0, 1.0);
    let track_id = id.into();

    div()
        .flex()
        .flex_col()
        .gap_1p5()
        .w_full()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(c_rgb(TEXT_SECONDARY))
                        .child("Color Spectrum (Hue)"),
                )
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_rgb(TEXT_PRIMARY))
                        .child(format!("{:.0}°", hue_deg.rem_euclid(360.0))),
                ),
        )
        .child(
            div()
                .id(track_id)
                .relative()
                .w_full()
                .h(px(26.0))
                .flex()
                .items_center()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                        this.begin_drag(drag_kind, ev.position);
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
                .child(BoundsReporter {
                    drag_kind,
                    app_bounds: cx.entity().clone(),
                })
                .child(
                    canvas(
                        move |bounds, _, _| bounds,
                        move |bounds, _, window, _| {
                            let segs = 72usize;
                            let ox = f32::from(bounds.origin.x);
                            let oy = f32::from(bounds.origin.y) + 5.0;
                            let w = f32::from(bounds.size.width).max(1.0);
                            let h = 16.0;
                            let seg_w = w / segs as f32;
                            for i in 0..segs {
                                let hue = (i as f32 / segs as f32) * 360.0;
                                let (r, g, b) = crate::hw::effects::hsv_to_rgb(hue, 1.0, 1.0);
                                let sb = gpui::Bounds::new(
                                    Point::new(px(ox + i as f32 * seg_w), px(oy)),
                                    size(px(seg_w + 0.8), px(h)),
                                );
                                let col = crate::ui::theme::rgb_bytes(
                                    (r * 255.0).round() as u8,
                                    (g * 255.0).round() as u8,
                                    (b * 255.0).round() as u8,
                                );
                                let radii = if i == 0 || i + 1 == segs {
                                    px(8.0)
                                } else {
                                    px(0.0)
                                };
                                window.paint_quad(fill(sb, col).corner_radii(radii));
                            }
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(
                    div()
                        .absolute()
                        .left(relative(frac))
                        .ml(px(-9.0))
                        .size(px(18.0))
                        .rounded_full()
                        .bg(c_rgb(0xffffff))
                        .border_2()
                        .border_color(c_rgb(0x000000)),
                ),
        )
}

/// Public helper to record painted screen bounds of any interactive surface (e.g. Cooler LCD preview).
pub fn bounds_reporter(drag_kind: ActiveDrag, cx: &mut Context<RyzApp>) -> impl IntoElement {
    BoundsReporter {
        drag_kind,
        app_bounds: cx.entity().clone(),
    }
}

/// Invisible element that records a slider's painted window bounds for accurate drag math.
struct BoundsReporter {
    drag_kind: ActiveDrag,
    app_bounds: gpui::Entity<RyzApp>,
}

impl IntoElement for BoundsReporter {
    type Element = gpui::Canvas<()>;
    fn into_element(self) -> Self::Element {
        let kind = self.drag_kind;
        let entity = self.app_bounds;
        canvas(
            move |bounds, _, cx| {
                entity.update(cx, |this, _| {
                    this.record_drag_bounds(kind, bounds);
                });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

/// 360-degree interactive GPU compass dial painted via GPUI PathBuilder.
pub fn compass_dial(angle_degrees: f32, accent: Rgba, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let rad = (angle_degrees - 90.0) * PI / 180.0;
    let entity = cx.entity().clone();

    div()
        .id("compass-dial")
        .relative()
        .size(px(96.0))
        .rounded_full()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                this.begin_drag(ActiveDrag::Compass, ev.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .child(
            canvas(
                move |bounds, _, cx| {
                    entity.update(cx, |this, _| {
                        this.record_drag_bounds(ActiveDrag::Compass, bounds);
                    });
                    bounds
                },
                move |bounds, _, window, _| {
                    let center = Point::new(
                        bounds.origin.x + bounds.size.width * 0.5,
                        bounds.origin.y + bounds.size.height * 0.5,
                    );
                    let r = f32::from(bounds.size.width.min(bounds.size.height)) * 0.45;

                    // Outer dark circle background
                    window.paint_quad(fill(bounds, c_rgb(BG_INPUT)).corner_radii(px(999.0)));

                    // Ring outline using polyline segments
                    let segs = 48usize;
                    let mut ring = PathBuilder::stroke(px(1.5));
                    for i in 0..=segs {
                        let a = (i as f32 / segs as f32) * PI * 2.0;
                        let p = Point::new(center.x + px(a.cos() * r), center.y + px(a.sin() * r));
                        if i == 0 {
                            ring.move_to(p);
                        } else {
                            ring.line_to(p);
                        }
                    }
                    if let Ok(path) = ring.build() {
                        window.paint_path(path, c_rgb(BORDER_ACTIVE));
                    }

                    // 4 cardinal ticks
                    for k in 0..4 {
                        let a = k as f32 * PI * 0.5;
                        let mut tick = PathBuilder::stroke(px(1.5));
                        tick.move_to(Point::new(
                            center.x + px(a.cos() * (r - 6.0)),
                            center.y + px(a.sin() * (r - 6.0)),
                        ));
                        tick.line_to(Point::new(
                            center.x + px(a.cos() * r),
                            center.y + px(a.sin() * r),
                        ));
                        if let Ok(path) = tick.build() {
                            window.paint_path(path, c_rgb(TEXT_MUTED));
                        }
                    }

                    // Active heading needle
                    let tip = Point::new(
                        center.x + px(rad.cos() * (r - 8.0)),
                        center.y + px(rad.sin() * (r - 8.0)),
                    );
                    let mut needle = PathBuilder::stroke(px(2.5));
                    needle.move_to(center);
                    needle.line_to(tip);
                    if let Ok(path) = needle.build() {
                        window.paint_path(path, accent);
                    }

                    // Tip knob dot
                    let knob_bounds = gpui::Bounds::new(
                        Point::new(tip.x - px(5.0), tip.y - px(5.0)),
                        size(px(10.0), px(10.0)),
                    );
                    window.paint_quad(quad(
                        knob_bounds,
                        px(99.0),
                        c_rgb(0xf8fafc),
                        px(2.0),
                        accent,
                        BorderStyle::Solid,
                    ));
                },
            )
            .size_full(),
        )
}

/// Clickable inline text input rendered purely in GPUI.
pub fn inline_text_input(
    id: impl Into<ElementId>,
    text: &str,
    placeholder: &'static str,
    focused: bool,
    cx: &mut Context<RyzApp>,
    on_focus: impl Fn(&mut RyzApp) + 'static,
) -> impl IntoElement {
    let display = if text.is_empty() && !focused {
        SharedString::from(placeholder)
    } else if focused {
        SharedString::from(format!("{text}|"))
    } else {
        SharedString::from(text.to_string())
    };
    let is_placeholder = text.is_empty() && !focused;

    div()
        .id(id)
        .flex_1()
        .min_w(px(120.0))
        .px_3()
        .py_2()
        .rounded(px(9.0))
        .bg(c_rgb(BG_INPUT))
        .border_1()
        .border_color(if focused {
            c_rgb(EMERALD_BRIGHT)
        } else {
            c_rgb(BORDER_SUBTLE)
        })
        .text_xs()
        .text_color(if is_placeholder {
            c_rgb(TEXT_MUTED)
        } else {
            c_rgb(TEXT_PRIMARY)
        })
        .cursor_text()
        .on_click(cx.listener(move |this, _, _, cx| {
            on_focus(this);
            cx.stop_propagation();
            cx.notify();
        }))
        .child(display)
}

