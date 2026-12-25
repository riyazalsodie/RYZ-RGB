use gpui::{
    AnimationExt as _, Context, IntoElement, SpringAnimation, SpringConfig, Styled, div,
    prelude::*, px, svg,
};

use crate::ui::icons::{
    ICON_COOLER, ICON_CPU, ICON_GPU, ICON_LIGHTING, ICON_POWER, ICON_PRESETS, ICON_PREVIEW,
    ICON_SETTINGS,
};
use crate::ui::theme::{
    AMBER, BG_CARD, BG_CARD_ALT, BG_HOVER, BG_SIDEBAR, BORDER_ACTIVE, BORDER_SUBTLE, DANGER,
    EMERALD, EMERALD_BRIGHT, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY, c_rgb, c_rgba,
};
use crate::ui::{AppTab, RyzApp};

const NAV_ITEMS: &[(AppTab, &str, &str)] = &[
    (AppTab::Lighting, ICON_LIGHTING, "Lighting"),
    (AppTab::Cooler, ICON_COOLER, "Cooler"),
    (AppTab::Presets, ICON_PRESETS, "Presets"),
    (AppTab::Preview, ICON_PREVIEW, "Preview"),
    (AppTab::Settings, ICON_SETTINGS, "Settings"),
];

pub fn render_sidebar(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let active_tab = this.active_tab;
    let active_idx = NAV_ITEMS
        .iter()
        .position(|(t, _, _)| *t == active_tab)
        .unwrap_or(0);
    let pill_y = px(active_idx as f32 * 46.0);
    let spring = SpringConfig::new(300.0, 27.0, 1.0);

    let master_on = this.state.master_power;
    let tel = &this.telemetry;
    let has_conflicts = !tel.conflicting_processes.is_empty();
    let (status_color, status_label) = if has_conflicts {
        (DANGER, "Conflict")
    } else if tel.mb_connected || tel.gpu_connected {
        (EMERALD_BRIGHT, "Ready")
    } else {
        (AMBER, "Connecting")
    };

    let gpu_temp = this
        .sensors
        .gpu_temp_c
        .map(|t| format!("{t}°C"))
        .unwrap_or_else(|| "--°C".into());
    let cpu_pct = format!("{}%", this.sensors.cpu_load_pct);

    div()
        .flex()
        .flex_col()
        .justify_between()
        .w(px(214.0))
        .flex_none()
        .h_full()
        .p_3()
        .bg(c_rgb(BG_SIDEBAR))
        .border_r_1()
        .border_color(c_rgb(BORDER_SUBTLE))
        // Top nav list with spring-sliding active pill
        .child(
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .px_2()
                        .pt_1()
                        .text_xs()
                        .text_color(c_rgb(TEXT_MUTED))
                        .child("CONTROL CENTER"),
                )
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        // Sliding emerald indicator behind active tab
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .h(px(42.0))
                                .rounded(px(11.0))
                                .bg(c_rgba(EMERALD, 36))
                                .border_1()
                                .border_color(c_rgba(EMERALD, 150))
                                .with_spring(
                                    "sidebar-active-pill",
                                    SpringAnimation::new(spring)
                                        .to(pill_y)
                                        .with_epsilon(0.2),
                                    |el, top| el.top(top),
                                ),
                        )
                        .children(NAV_ITEMS.iter().map(|&(tab, icon, label)| {
                            let is_active = tab == active_tab;
                            div()
                                .id(label)
                                .h(px(42.0))
                                .px_3()
                                .rounded(px(11.0))
                                .flex()
                                .items_center()
                                .gap_3()
                                .cursor_pointer()
                                .hover(|s| {
                                    if is_active {
                                        s
                                    } else {
                                        s.bg(c_rgba(BG_HOVER, 120))
                                    }
                                })
                                .active(|s| s.opacity(0.85))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.switch_tab(tab);
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .size(px(22.0))
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path(icon)
                                                .size(px(18.0))
                                                .flex_none()
                                                .text_color(if is_active {
                                                    c_rgb(EMERALD_BRIGHT)
                                                } else {
                                                    c_rgb(TEXT_MUTED)
                                                }),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(if is_active {
                                            gpui::FontWeight::SEMIBOLD
                                        } else {
                                            gpui::FontWeight::MEDIUM
                                        })
                                        .text_color(if is_active {
                                            c_rgb(TEXT_PRIMARY)
                                        } else {
                                            c_rgb(TEXT_SECONDARY)
                                        })
                                        .child(label),
                                )
                        })),
                ),
        )
        // Bottom: Master Lights Power button + Ready dot + Mini live sensors
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .p_3()
                        .rounded(px(12.0))
                        .bg(c_rgb(BG_CARD))
                        .border_1()
                        .border_color(c_rgb(BORDER_SUBTLE))
                        .flex()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            svg()
                                                .path(ICON_GPU)
                                                .size(px(13.0))
                                                .flex_none()
                                                .text_color(c_rgb(EMERALD_BRIGHT)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(c_rgb(TEXT_MUTED))
                                                .child("GPU"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_rgb(EMERALD_BRIGHT))
                                        .child(gpu_temp),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_end()
                                .gap_0p5()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            svg()
                                                .path(ICON_CPU)
                                                .size(px(13.0))
                                                .flex_none()
                                                .text_color(c_rgb(TEXT_SECONDARY)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(c_rgb(TEXT_MUTED))
                                                .child("CPU"),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_rgb(TEXT_PRIMARY))
                                        .child(cpu_pct),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("master-power-btn")
                        .w_full()
                        .py_3()
                        .px_3()
                        .rounded(px(12.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .cursor_pointer()
                        .bg(if master_on {
                            c_rgb(EMERALD)
                        } else {
                            c_rgb(BG_CARD_ALT)
                        })
                        .border_1()
                        .border_color(if master_on {
                            c_rgb(EMERALD_BRIGHT)
                        } else {
                            c_rgb(BORDER_ACTIVE)
                        })
                        .hover(|s| {
                            s.bg(if master_on {
                                c_rgb(EMERALD_BRIGHT)
                            } else {
                                c_rgb(BG_HOVER)
                            })
                        })
                        .active(|s| s.opacity(0.88))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.engine.toggle_master_power();
                            this.refresh_state();
                            cx.notify();
                        }))
                        .child(
                            svg()
                                .path(ICON_POWER)
                                .size(px(16.0))
                                .flex_none()
                                .text_color(if master_on {
                                    c_rgb(0x000000)
                                } else {
                                    c_rgb(EMERALD_BRIGHT)
                                }),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(if master_on {
                                    c_rgb(0x000000)
                                } else {
                                    c_rgb(TEXT_PRIMARY)
                                })
                                .child(if master_on { "LIGHTS ON" } else { "LIGHTS OFF" }),
                        ),
                )
                .child(
                    div()
                        .px_2()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(div().size(px(8.0)).rounded_full().bg(c_rgb(status_color)))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_rgb(status_color))
                                        .child(status_label),
                                ),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_rgb(TEXT_MUTED))
                                .child(format!("{:.0} MB", tel.ram_mb)),
                        ),
                ),
        )
}

