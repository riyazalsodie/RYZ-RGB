use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::ui::theme::{
    ALL_EFFECT_NAMES, BG_CARD_ALT, BG_HOVER, BG_INPUT, BORDER_ACTIVE, BORDER_STRONG, BORDER_SUBTLE,
    CYAN, EMERALD, EMERALD_BRIGHT, HERO_EFFECTS, SWATCH_PRESETS, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, c_rgb, c_rgba, effect_name, effect_uses_palette, f32_rgb_to_hex,
    is_color_mode_effect, rgb_bytes, rgb_to_hsv,
};
use crate::ui::widgets::{
    ActiveDrag, card, card_header, compass_dial, gpu_slider, hue_slider, pill_button,
    spring_switch,
};
use crate::ui::{LightingMode, RyzApp};

const COLOR_STYLES: &[(i32, &str, &str)] = &[
    (2, "Solid", "One steady color"),
    (4, "Breathing", "Slow smooth pulse"),
    (5, "Dual Tone", "Wave of 2 colors"),
    (1, "Multi-Color Flow", "Blend 2–6 colors"),
];

pub fn render_lighting_tab(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let zone_key = this.active_zone_key();
    let zone = this.active_zone_config().clone();
    let master_on = this.state.master_power;
    let sync_all = this.state.sync_all;
    let gpu_indep = this.state.gpu_independent_brightness;
    let gpu_bright = this.state.gpu_zone.brightness;
    let mode = this.lighting_mode;

    let visible_slots = match zone.effect {
        2 | 4 => 1,
        5 => 2,
        _ => zone.palette.count.clamp(2, 6),
    };
    let selected_swatch = this.selected_swatch.min(visible_slots.saturating_sub(1));

    let cur_color = zone
        .palette
        .colors
        .get(selected_swatch)
        .cloned()
        .unwrap_or(crate::hw::effects::ColorRgba::new(0.06, 0.72, 0.51, 1.0));
    let (cur_hue, cur_sat, _cur_val) = rgb_to_hsv(cur_color.r, cur_color.g, cur_color.b);
    let cur_hex = f32_rgb_to_hex(cur_color.r, cur_color.g, cur_color.b);
    let cur_accent = rgb_bytes(
        (cur_color.r * 255.0).round() as u8,
        (cur_color.g * 255.0).round() as u8,
        (cur_color.b * 255.0).round() as u8,
    );

    let bright_frac = zone.brightness as f32 / 100.0;
    let speed_frac = (zone.speed - 0.1) / 4.9;
    let gpu_bright_frac = gpu_bright as f32 / 100.0;
    let wave_frac = (zone.wave_width - 0.3) / 3.7;
    let fan_frac = (zone.leds_per_fan as f32 - 6.0) / 18.0;
    let uses_palette = effect_uses_palette(zone.effect);
    let show_speed = zone.effect != 2;

    div()
        .flex()
        .flex_col()
        .gap_4()
        .w_full()
        // Header row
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
                                .child("Lighting"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_rgb(TEXT_MUTED))
                                .child("Switch easily between animated Effect Mode and custom Color Mode."),
                        ),
                )
                .child(
                    div()
                        .px_3()
                        .py_1p5()
                        .rounded_full()
                        .bg(if master_on {
                            c_rgba(EMERALD, 35)
                        } else {
                            c_rgb(BG_CARD_ALT)
                        })
                        .border_1()
                        .border_color(if master_on {
                            c_rgb(BORDER_STRONG)
                        } else {
                            c_rgb(BORDER_SUBTLE)
                        })
                        .text_xs()
                        .text_color(if master_on {
                            c_rgb(EMERALD_BRIGHT)
                        } else {
                            c_rgb(TEXT_MUTED)
                        })
                        .child(format!(
                            "{} • {}",
                            if sync_all {
                                "All Synced".to_string()
                            } else {
                                zone_key.to_uppercase()
                            },
                            effect_name(zone.effect)
                        )),
                ),
        )
        // Prominent Mode Switcher: Effect Mode vs Color Mode
        .child(
            div()
                .flex()
                .gap_2()
                .p_1p5()
                .rounded(px(14.0))
                .bg(c_rgb(BG_CARD_ALT))
                .border_1()
                .border_color(c_rgb(BORDER_SUBTLE))
                .child(mode_tab_button(
                    "btn-mode-effect",
                    "✦ Effect Mode",
                    "Animated themes & all 34 effects",
                    mode == LightingMode::Effect,
                    cx,
                    |this| this.set_lighting_mode(LightingMode::Effect),
                ))
                .child(mode_tab_button(
                    "btn-mode-color",
                    "◉ Color Mode",
                    "Solid, Breathing, Dual & Custom Flow",
                    mode == LightingMode::Color,
                    cx,
                    |this| this.set_lighting_mode(LightingMode::Color),
                )),
        )
        // Mode-specific cards
        .when(mode == LightingMode::Effect, |el| {
            el.child(render_effect_picker_card(this, &zone, cx))
                .child(render_effect_colors_card(
                    &zone,
                    uses_palette,
                    selected_swatch,
                    cx,
                ))
        })
        .when(mode == LightingMode::Color, |el| {
            el.child(render_color_style_card(&zone, cx))
                .child(render_full_color_picker_card(
                    &zone,
                    visible_slots,
                    selected_swatch,
                    cur_hue,
                    cur_sat,
                    &cur_color,
                    &cur_hex,
                    cur_accent,
                    cx,
                ))
        })
        // Brightness & Speed Card
        .child(
            card()
                .child(card_header("Brightness & Speed", None))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(gpu_slider(
                            "slider-mb-bright",
                            ActiveDrag::MbBrightness,
                            "Brightness",
                            format!("{}%", zone.brightness),
                            bright_frac,
                            c_rgb(EMERALD_BRIGHT),
                            cx,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1p5()
                                .children(
                                    [0i32, 25, 50, 75, 100]
                                        .into_iter()
                                        .map(|pct| {
                                            pill_button(
                                                SharedString::from(format!("b-preset-{pct}")),
                                                format!("{pct}%"),
                                                zone.brightness == pct,
                                                cx,
                                                move |this, _| {
                                                    let zk = this.active_zone_key().to_string();
                                                    this.engine.mutate_active_zone(&zk, |z| {
                                                        z.brightness = pct;
                                                    });
                                                    this.engine.save_config();
                                                    this.refresh_state();
                                                },
                                            )
                                        })
                                        .collect::<Vec<_>>(),
                                ),
                        )
                        .when(show_speed, |s| {
                            s.child(gpu_slider(
                                "slider-speed",
                                ActiveDrag::Speed,
                                "Animation Speed",
                                format!("{:.1}×", zone.speed),
                                speed_frac,
                                c_rgb(CYAN),
                                cx,
                            ))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(c_rgb(TEXT_PRIMARY))
                                                    .child("Animation Direction"),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(c_rgb(TEXT_MUTED))
                                                    .child("Reverse wave & effect travel direction"),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap_1p5()
                                            .child(pill_button(
                                                "dir-fwd",
                                                "→ Forward",
                                                zone.direction == 0,
                                                cx,
                                                |this, _| {
                                                    let zk = this.active_zone_key().to_string();
                                                    this.engine.mutate_active_zone(&zk, |z| {
                                                        z.direction = 0;
                                                    });
                                                    this.engine.save_config();
                                                    this.refresh_state();
                                                },
                                            ))
                                            .child(pill_button(
                                                "dir-rev",
                                                "← Reverse",
                                                zone.direction != 0,
                                                cx,
                                                |this, _| {
                                                    let zk = this.active_zone_key().to_string();
                                                    this.engine.mutate_active_zone(&zk, |z| {
                                                        z.direction = 1;
                                                    });
                                                    this.engine.save_config();
                                                    this.refresh_state();
                                                },
                                            )),
                                    ),
                            )
                        })
                        // Separate GPU Brightness
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .pt_2()
                                .border_t_1()
                                .border_color(c_rgb(BORDER_SUBTLE))
                                .child(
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
                                                        .child("Separate GPU Brightness"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(c_rgb(TEXT_MUTED))
                                                        .child(format!(
                                                            "Control {} independently",
                                                            this.telemetry.gpu_info.name
                                                        )),
                                                ),
                                        )
                                        .child(spring_switch(
                                            "sw-gpu-indep",
                                            gpu_indep,
                                            cx,
                                            |this, next, _| {
                                                this.engine.set_gpu_independent_brightness(next);
                                                this.refresh_state();
                                            },
                                        )),
                                )
                                .when(gpu_indep, |el| {
                                    el.child(gpu_slider(
                                        "slider-gpu-bright",
                                        ActiveDrag::GpuBrightness,
                                        "GPU Brightness",
                                        format!("{gpu_bright}%"),
                                        gpu_bright_frac,
                                        c_rgb(EMERALD_BRIGHT),
                                        cx,
                                    ))
                                }),
                        ),
                ),
        )
        // Collapsible More Options
        .child(
            card()
                .child(
                    div()
                        .id("toggle-more-lighting")
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_more_lighting = !this.show_more_lighting;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c_rgb(TEXT_PRIMARY))
                                .child("More Options"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_rgb(EMERALD_BRIGHT))
                                .child(if this.show_more_lighting {
                                    "Hide ▲"
                                } else {
                                    "Zones, Flow Angle & Tuning ▼"
                                }),
                        ),
                )
                .when(this.show_more_lighting, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .pt_2()
                            .border_t_1()
                            .border_color(c_rgb(BORDER_SUBTLE))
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
                                            .gap_1p5()
                                            .child(pill_button(
                                                "mode-sync",
                                                "Sync All Zones",
                                                sync_all,
                                                cx,
                                                |this, _| {
                                                    this.engine.set_sync_all(true);
                                                    this.refresh_state();
                                                },
                                            ))
                                            .child(pill_button(
                                                "mode-indep",
                                                "Independent Zones",
                                                !sync_all,
                                                cx,
                                                |this, _| {
                                                    this.engine.set_sync_all(false);
                                                    this.refresh_state();
                                                },
                                            )),
                                    )
                                    .when(!sync_all, |zrow| {
                                        zrow.child(
                                            div()
                                                .flex()
                                                .gap_1p5()
                                                .child(pill_button(
                                                    "z-sel-1",
                                                    "JRAINBOW 1",
                                                    this.selected_zone == "zone1",
                                                    cx,
                                                    |this, _| {
                                                        this.selected_zone = "zone1";
                                                    },
                                                ))
                                                .child(pill_button(
                                                    "z-sel-2",
                                                    "JRAINBOW 2",
                                                    this.selected_zone == "zone2",
                                                    cx,
                                                    |this, _| {
                                                        this.selected_zone = "zone2";
                                                    },
                                                ))
                                                .child(pill_button(
                                                    "z-sel-gpu",
                                                    "GPU",
                                                    this.selected_zone == "gpu",
                                                    cx,
                                                    |this, _| {
                                                        this.selected_zone = "gpu";
                                                    },
                                                )),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_4()
                                    .child(gpu_slider(
                                        "slider-wave",
                                        ActiveDrag::WaveWidth,
                                        "Wave Density",
                                        format!("{:.1}×", zone.wave_width),
                                        wave_frac,
                                        c_rgb(EMERALD_BRIGHT),
                                        cx,
                                    ))
                                    .child(gpu_slider(
                                        "slider-fan-leds",
                                        ActiveDrag::LedsPerFan,
                                        "LEDs per Fan",
                                        format!("{} LEDs", zone.leds_per_fan),
                                        fan_frac,
                                        c_rgb(EMERALD_BRIGHT),
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_4()
                                    .p_3()
                                    .rounded(px(12.0))
                                    .bg(c_rgb(BG_CARD_ALT))
                                    .border_1()
                                    .border_color(c_rgb(BORDER_ACTIVE))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_4()
                                            .child(compass_dial(
                                                zone.angle_degrees,
                                                c_rgb(EMERALD_BRIGHT),
                                                cx,
                                            ))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_col()
                                                    .gap_1p5()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                                            .text_color(c_rgb(TEXT_PRIMARY))
                                                            .child(format!(
                                                                "Flow Angle: {:.0}°",
                                                                zone.angle_degrees
                                                            )),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .gap_1()
                                                            .children(
                                                                [0.0f32, 90.0, 180.0, 270.0]
                                                                    .into_iter()
                                                                    .map(|deg| {
                                                                        pill_button(
                                                                            SharedString::from(
                                                                                format!("ang-{deg}"),
                                                                            ),
                                                                            format!("{deg:.0}°"),
                                                                            (zone.angle_degrees - deg)
                                                                                .abs()
                                                                                < 1.0,
                                                                            cx,
                                                                            move |this, _| {
                                                                                let zk = this
                                                                                    .active_zone_key()
                                                                                    .to_string();
                                                                                this.engine
                                                                                    .mutate_active_zone(
                                                                                        &zk,
                                                                                        |z| {
                                                                                            z.angle_degrees =
                                                                                                deg;
                                                                                        },
                                                                                    );
                                                                                this.engine
                                                                                    .save_config();
                                                                                this.refresh_state();
                                                                            },
                                                                        )
                                                                    })
                                                                    .collect::<Vec<_>>(),
                                                            ),
                                                    ),
                                            ),
                                    ),
                            ),
                    )
                }),
        )
}

fn mode_tab_button(
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    active: bool,
    cx: &mut Context<RyzApp>,
    on_click: impl Fn(&mut RyzApp) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .flex_1()
        .flex()
        .flex_col()
        .gap_0p5()
        .px_4()
        .py_2p5()
        .rounded(px(10.0))
        .bg(if active {
            c_rgba(EMERALD, 45)
        } else {
            c_rgb(BG_INPUT)
        })
        .border_1()
        .border_color(if active {
            c_rgb(BORDER_STRONG)
        } else {
            c_rgb(BORDER_SUBTLE)
        })
        .cursor_pointer()
        .hover(|s| {
            s.bg(if active {
                c_rgba(EMERALD, 58)
            } else {
                c_rgb(BG_HOVER)
            })
        })
        .active(|s| s.opacity(0.88))
        .on_click(cx.listener(move |this, _, _, cx| {
            on_click(this);
            cx.notify();
        }))
        .child(
            div()
                .text_sm()
                .font_weight(gpui::FontWeight::BOLD)
                .text_color(if active {
                    c_rgb(EMERALD_BRIGHT)
                } else {
                    c_rgb(TEXT_PRIMARY)
                })
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(if active {
                    c_rgb(TEXT_SECONDARY)
                } else {
                    c_rgb(TEXT_MUTED)
                })
                .child(subtitle),
        )
}

fn render_effect_picker_card(
    this: &RyzApp,
    zone: &crate::hw::effects::ZoneConfig,
    cx: &mut Context<RyzApp>,
) -> impl IntoElement {
    card()
        .child(card_header(
            "Choose Effect",
            Some("One click applies immediately"),
        ))
        .child(
            div()
                .grid()
                .grid_cols(4)
                .gap_2p5()
                .children(HERO_EFFECTS.iter().map(|eff| {
                    let is_active = zone.effect == eff.id;
                    let id = eff.id;
                    div()
                        .id(SharedString::from(format!("hero-eff-{id}")))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(if is_active {
                            c_rgba(EMERALD, 32)
                        } else {
                            c_rgb(BG_CARD_ALT)
                        })
                        .border_1()
                        .border_color(if is_active {
                            c_rgb(BORDER_STRONG)
                        } else {
                            c_rgb(BORDER_SUBTLE)
                        })
                        .cursor_pointer()
                        .hover(|s| {
                            s.bg(if is_active {
                                c_rgba(EMERALD, 48)
                            } else {
                                c_rgb(BG_HOVER)
                            })
                        })
                        .active(|s| s.opacity(0.86))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let zk = this.active_zone_key().to_string();
                            this.engine.mutate_active_zone(&zk, |z| {
                                z.effect = id;
                                if id != 33 && z.brightness <= 0 {
                                    z.brightness = 60;
                                }
                            });
                            if id != 33 {
                                this.last_preset_effect = id;
                                this.engine.set_master_power(true);
                            }
                            this.engine.save_config();
                            this.refresh_state();
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div()
                                        .flex_1()
                                        .h(px(6.0))
                                        .rounded_full()
                                        .bg(c_rgb(eff.color_a)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .h(px(6.0))
                                        .rounded_full()
                                        .bg(c_rgb(eff.color_b)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(if is_active {
                                            c_rgb(EMERALD_BRIGHT)
                                        } else {
                                            c_rgb(TEXT_PRIMARY)
                                        })
                                        .child(eff.label),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_rgb(TEXT_MUTED))
                                        .child(eff.subtitle),
                                ),
                        )
                })),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .pt_1()
                .child(
                    div()
                        .text_xs()
                        .text_color(c_rgb(TEXT_MUTED))
                        .child(format!("Current: {}", effect_name(zone.effect))),
                )
                .child(pill_button(
                    "toggle-all-effects",
                    if this.show_all_effects {
                        "Hide All 34 Effects ▲"
                    } else {
                        "Browse All 34 Effects ▼"
                    },
                    this.show_all_effects,
                    cx,
                    |this, _| {
                        this.show_all_effects = !this.show_all_effects;
                    },
                )),
        )
        .when(this.show_all_effects, |el| {
            el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1p5()
                    .pt_2()
                    .border_t_1()
                    .border_color(c_rgb(BORDER_SUBTLE))
                    .children(
                        ALL_EFFECT_NAMES
                            .iter()
                            .enumerate()
                            .map(|(idx, &name)| {
                                let eff_id = idx as i32;
                                let active = zone.effect == eff_id;
                                pill_button(
                                    SharedString::from(format!("eff-all-{eff_id}")),
                                    name,
                                    active,
                                    cx,
                                    move |this, _| {
                                        let zk = this.active_zone_key().to_string();
                                        this.engine.mutate_active_zone(&zk, |z| {
                                            z.effect = eff_id;
                                            if eff_id != 33 && z.brightness <= 0 {
                                                z.brightness = 60;
                                            }
                                        });
                                        if is_color_mode_effect(eff_id) {
                                            this.last_color_effect = eff_id;
                                        } else if eff_id != 33 {
                                            this.last_preset_effect = eff_id;
                                        }
                                        if eff_id != 33 {
                                            this.engine.set_master_power(true);
                                        }
                                        this.engine.save_config();
                                        this.refresh_state();
                                    },
                                )
                            })
                            .collect::<Vec<_>>(),
                    ),
            )
        })
}

fn render_effect_colors_card(
    zone: &crate::hw::effects::ZoneConfig,
    uses_palette: bool,
    selected_swatch: usize,
    cx: &mut Context<RyzApp>,
) -> impl IntoElement {
    let subtitle = if uses_palette {
        "Active effect uses these custom colors"
    } else {
        "Click any color to switch to Color Mode"
    };

    card()
        .child(card_header("Quick Color Pick", Some(subtitle)))
        .when(!uses_palette, |el| {
            el.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .rounded(px(10.0))
                    .bg(c_rgba(CYAN, 22))
                    .border_1()
                    .border_color(c_rgba(CYAN, 80))
                    .child(
                        div()
                            .text_xs()
                            .text_color(c_rgb(TEXT_SECONDARY))
                            .child(format!(
                                "{} uses fixed theme colors — click any color below to switch straight to Color Mode.",
                                effect_name(zone.effect)
                            )),
                    )
                    .child(pill_button(
                        "btn-open-color-mode",
                        "Open Color Mode →",
                        true,
                        cx,
                        |this, _| {
                            this.set_lighting_mode(LightingMode::Color);
                        },
                    )),
            )
        })
        .when(uses_palette, |el| {
            el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .children((0..zone.palette.count).map(|idx| {
                        let col = &zone.palette.colors[idx];
                        let is_sel = idx == selected_swatch;
                        let sw_rgb = rgb_bytes(
                            (col.r * 255.0).round() as u8,
                            (col.g * 255.0).round() as u8,
                            (col.b * 255.0).round() as u8,
                        );
                        div()
                            .id(SharedString::from(format!("eff-sw-{idx}")))
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_2p5()
                            .py_1p5()
                            .rounded(px(10.0))
                            .bg(if is_sel {
                                c_rgb(BG_HOVER)
                            } else {
                                c_rgb(BG_CARD_ALT)
                            })
                            .border_1()
                            .border_color(if is_sel {
                                c_rgb(BORDER_STRONG)
                            } else {
                                c_rgb(BORDER_SUBTLE)
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_swatch = idx;
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .size(px(20.0))
                                    .rounded_full()
                                    .bg(sw_rgb)
                                    .border_1()
                                    .border_color(c_rgba(0xffffff, 95)),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c_rgb(TEXT_PRIMARY))
                                    .child(format!("C{}", idx + 1)),
                            )
                    }))
                    .child(div().flex_1())
                    .child(pill_button(
                        "btn-full-color-picker",
                        "Full Color Picker →",
                        false,
                        cx,
                        |this, _| {
                            this.set_lighting_mode(LightingMode::Color);
                        },
                    )),
            )
        })
        // 16 one-click color circles
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                .children(SWATCH_PRESETS.iter().map(|&(name, hex_u32)| {
                    div()
                        .id(SharedString::from(format!("eff-quick-{name}")))
                        .size(px(26.0))
                        .rounded_full()
                        .bg(c_rgb(hex_u32))
                        .border_2()
                        .border_color(c_rgba(0xffffff, 65))
                        .cursor_pointer()
                        .hover(|s| s.border_color(c_rgb(0xffffff)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let r = ((hex_u32 >> 16) & 0xff) as f32 / 255.0;
                            let g = ((hex_u32 >> 8) & 0xff) as f32 / 255.0;
                            let b = (hex_u32 & 0xff) as f32 / 255.0;
                            let slot = if uses_palette { this.selected_swatch } else { 0 };
                            this.apply_picked_color(slot, r, g, b, true);
                            cx.notify();
                        }))
                })),
        )
}

fn render_color_style_card(
    zone: &crate::hw::effects::ZoneConfig,
    cx: &mut Context<RyzApp>,
) -> impl IntoElement {
    card()
        .child(card_header(
            "1. Color Style",
            Some("How your selected color(s) display"),
        ))
        .child(
            div()
                .grid()
                .grid_cols(4)
                .gap_2p5()
                .children(COLOR_STYLES.iter().map(|&(eff_id, title, sub)| {
                    let active = zone.effect == eff_id;
                    div()
                        .id(SharedString::from(format!("cstyle-{eff_id}")))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(if active {
                            c_rgba(EMERALD, 36)
                        } else {
                            c_rgb(BG_CARD_ALT)
                        })
                        .border_1()
                        .border_color(if active {
                            c_rgb(BORDER_STRONG)
                        } else {
                            c_rgb(BORDER_SUBTLE)
                        })
                        .cursor_pointer()
                        .hover(|s| {
                            s.bg(if active {
                                c_rgba(EMERALD, 50)
                            } else {
                                c_rgb(BG_HOVER)
                            })
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let zk = this.active_zone_key().to_string();
                            this.engine.mutate_active_zone(&zk, |z| {
                                z.effect = eff_id;
                                if z.brightness <= 0 {
                                    z.brightness = 60;
                                }
                            });
                            this.last_color_effect = eff_id;
                            if matches!(eff_id, 2 | 4) {
                                this.selected_swatch = 0;
                            } else if eff_id == 5 && this.selected_swatch > 1 {
                                this.selected_swatch = 1;
                            }
                            this.engine.set_master_power(true);
                            this.engine.save_config();
                            this.refresh_state();
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(if active {
                                    c_rgb(EMERALD_BRIGHT)
                                } else {
                                    c_rgb(TEXT_PRIMARY)
                                })
                                .child(title),
                        )
                        .child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child(sub))
                })),
        )
}

#[allow(clippy::too_many_arguments)]
fn render_full_color_picker_card(
    zone: &crate::hw::effects::ZoneConfig,
    visible_slots: usize,
    selected_swatch: usize,
    cur_hue: f32,
    cur_sat: f32,
    cur_color: &crate::hw::effects::ColorRgba,
    cur_hex: &str,
    cur_accent: gpui::Rgba,
    cx: &mut Context<RyzApp>,
) -> impl IntoElement {
    let is_flow = zone.effect == 1;

    card()
        .child(card_header(
            "2. Pick Color",
            Some("Updates your lights live instantly"),
        ))
        // Active swatch slots
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2p5()
                .children((0..visible_slots).map(|idx| {
                    let col = &zone.palette.colors[idx];
                    let hex = f32_rgb_to_hex(col.r, col.g, col.b);
                    let is_sel = idx == selected_swatch;
                    let sw_rgb = rgb_bytes(
                        (col.r * 255.0).round() as u8,
                        (col.g * 255.0).round() as u8,
                        (col.b * 255.0).round() as u8,
                    );
                    let slot_label = if visible_slots == 1 {
                        "Active Color".to_string()
                    } else {
                        format!("Color {}", idx + 1)
                    };
                    div()
                        .id(SharedString::from(format!("cslot-{idx}")))
                        .flex()
                        .items_center()
                        .gap_2p5()
                        .px_3()
                        .py_2()
                        .rounded(px(11.0))
                        .bg(if is_sel {
                            c_rgb(BG_HOVER)
                        } else {
                            c_rgb(BG_CARD_ALT)
                        })
                        .border_1()
                        .border_color(if is_sel {
                            c_rgb(BORDER_STRONG)
                        } else {
                            c_rgb(BORDER_SUBTLE)
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.selected_swatch = idx;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .size(px(28.0))
                                .rounded_full()
                                .bg(sw_rgb)
                                .border_2()
                                .border_color(if is_sel {
                                    c_rgb(0xffffff)
                                } else {
                                    c_rgba(0xffffff, 75)
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_rgb(TEXT_PRIMARY))
                                        .child(slot_label),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_rgb(TEXT_MUTED))
                                        .child(hex),
                                ),
                        )
                }))
                .when(is_flow, |el| {
                    el.child(div().flex_1()).child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1p5()
                            .child(pill_button(
                                "slot-dec",
                                "− Color",
                                false,
                                cx,
                                |this, _| {
                                    let zk = this.active_zone_key().to_string();
                                    this.engine.mutate_active_zone(&zk, |z| {
                                        z.palette.count = (z.palette.count.saturating_sub(1)).clamp(2, 6);
                                    });
                                    this.engine.save_config();
                                    this.refresh_state();
                                },
                            ))
                            .child(pill_button(
                                "slot-inc",
                                "+ Color",
                                false,
                                cx,
                                |this, _| {
                                    let zk = this.active_zone_key().to_string();
                                    this.engine.mutate_active_zone(&zk, |z| {
                                        z.palette.count = (z.palette.count + 1).clamp(2, 6);
                                    });
                                    this.engine.save_config();
                                    this.refresh_state();
                                },
                            )),
                    )
                }),
        )
        // 16 Large Quick Color Swatches
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(SWATCH_PRESETS.iter().map(|&(name, hex_u32)| {
                    let target_hex = format!("#{hex_u32:06x}");
                    let is_match = cur_hex.eq_ignore_ascii_case(&target_hex);
                    div()
                        .id(SharedString::from(format!("cpick-{name}")))
                        .size(px(30.0))
                        .rounded_full()
                        .bg(c_rgb(hex_u32))
                        .border_2()
                        .border_color(if is_match {
                            c_rgb(0xffffff)
                        } else {
                            c_rgba(0xffffff, 55)
                        })
                        .cursor_pointer()
                        .hover(|s| s.border_color(c_rgb(0xffffff)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let r = ((hex_u32 >> 16) & 0xff) as f32 / 255.0;
                            let g = ((hex_u32 >> 8) & 0xff) as f32 / 255.0;
                            let b = (hex_u32 & 0xff) as f32 / 255.0;
                            this.apply_picked_color(selected_swatch, r, g, b, true);
                            cx.notify();
                        }))
                })),
        )
        // Open Rainbow Hue Bar + Saturation + Fine RGB Sliders
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .p_3()
                .rounded(px(12.0))
                .bg(c_rgb(BG_CARD_ALT))
                .border_1()
                .border_color(c_rgb(BORDER_SUBTLE))
                .child(hue_slider(
                    "slider-col-hue",
                    ActiveDrag::ColorHue(selected_swatch),
                    cur_hue,
                    cx,
                ))
                .child(gpu_slider(
                    "slider-col-sat",
                    ActiveDrag::ColorSat(selected_swatch),
                    "Color Richness (Saturation)",
                    format!("{}%", (cur_sat * 100.0).round() as u8),
                    cur_sat,
                    cur_accent,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap_3()
                        .pt_1()
                        .border_t_1()
                        .border_color(c_rgb(BORDER_SUBTLE))
                        .child(gpu_slider(
                            "slider-col-r",
                            ActiveDrag::ColorR(selected_swatch),
                            "Red",
                            format!("{}", (cur_color.r * 255.0).round() as u8),
                            cur_color.r,
                            c_rgb(0xef4444),
                            cx,
                        ))
                        .child(gpu_slider(
                            "slider-col-g",
                            ActiveDrag::ColorG(selected_swatch),
                            "Green",
                            format!("{}", (cur_color.g * 255.0).round() as u8),
                            cur_color.g,
                            c_rgb(0x22c55e),
                            cx,
                        ))
                        .child(gpu_slider(
                            "slider-col-b",
                            ActiveDrag::ColorB(selected_swatch),
                            "Blue",
                            format!("{}", (cur_color.b * 255.0).round() as u8),
                            cur_color.b,
                            c_rgb(0x3b82f6),
                            cx,
                        )),
                ),
        )
}
