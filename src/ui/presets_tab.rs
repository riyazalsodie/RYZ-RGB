use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::hw::effects::{ColorRgba, MultiColorPalette, ZoneConfig};
use crate::ui::theme::{
    BG_CARD_ALT, BORDER_STRONG, BORDER_SUBTLE, DANGER, TEXT_MUTED, TEXT_PRIMARY, c_rgb, c_rgba,
    effect_name, rgb_bytes,
};
use crate::ui::widgets::{action_button, card, card_header, inline_text_input};
use crate::ui::{RyzApp, TextField};

pub fn render_presets_tab(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let moods: &[(&str, &str, i32, i32, f32, [(f32, f32, f32); 3])] = &[
        (
            "Cyberpunk Night",
            "Neon cyan & hot magenta",
            6,
            90,
            1.4,
            [(0.0, 0.94, 1.0), (1.0, 0.12, 0.56), (0.58, 0.2, 0.98)],
        ),
        (
            "Emerald Stealth",
            "Calm RYZ signature green",
            1,
            65,
            0.8,
            [(0.06, 0.72, 0.51), (0.02, 0.4, 0.28), (0.0, 1.0, 0.6)],
        ),
        (
            "Sunset Flow",
            "Warm amber, coral & violet",
            0,
            80,
            1.0,
            [(1.0, 0.42, 0.0), (1.0, 0.15, 0.45), (0.48, 0.1, 0.9)],
        ),
        (
            "Ice Aurora",
            "Arctic teal & deep blue",
            1,
            70,
            0.7,
            [(0.0, 0.95, 0.85), (0.1, 0.5, 1.0), (0.05, 0.2, 0.7)],
        ),
        (
            "Pure White",
            "Crisp studio lighting",
            2,
            85,
            1.0,
            [(1.0, 1.0, 1.0), (0.9, 0.95, 1.0), (1.0, 1.0, 1.0)],
        ),
        (
            "Blackout",
            "Turn all LEDs off",
            33,
            0,
            0.5,
            [(0.0, 0.0, 0.0), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)],
        ),
    ];

    div()
        .flex()
        .flex_col()
        .gap_4()
        .w_full()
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
                        .child("Presets"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c_rgb(TEXT_MUTED))
                        .child("Save your favorite setups or switch moods in one click."),
                ),
        )
        // Save current setup card
        .child(
            card()
                .child(card_header("Save Current Lighting", None))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(inline_text_input(
                            "input-profile-name",
                            &this.profile_name_draft,
                            "Preset name (e.g. Gaming Night)...",
                            this.focused_field == Some(TextField::ProfileName),
                            cx,
                            |this| {
                                this.focused_field = Some(TextField::ProfileName);
                            },
                        ))
                        .child(action_button("btn-save-profile", "Save Preset", true, cx, |this, _| {
                            let name = this.profile_name_draft.trim().to_string();
                            if !name.is_empty() {
                                this.engine.save_profile(&name);
                                this.profile_name_draft.clear();
                                this.focused_field = None;
                                this.status_banner = Some(format!("Saved preset \"{name}\"."));
                                this.refresh_state();
                            }
                        })),
                ),
        )
        // Built-in mood presets
        .child(
            card()
                .child(card_header("Quick Moods", Some("Built-in one-click looks")))
                .child(
                    div()
                        .grid()
                        .grid_cols(3)
                        .gap_2p5()
                        .children(moods.iter().map(|&(name, desc, eff, bright, speed, cols)| {
                            div()
                                .id(SharedString::from(format!("mood-{name}")))
                                .p_3()
                                .rounded(px(12.0))
                                .bg(c_rgb(BG_CARD_ALT))
                                .border_1()
                                .border_color(c_rgb(BORDER_SUBTLE))
                                .cursor_pointer()
                                .hover(|s| s.border_color(c_rgb(BORDER_STRONG)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut pal = MultiColorPalette::default();
                                    pal.count = 3;
                                    for i in 0..3 {
                                        pal.colors[i] =
                                            ColorRgba::new(cols[i].0, cols[i].1, cols[i].2, 1.0);
                                    }
                                    let z = ZoneConfig {
                                        palette: pal,
                                        effect: eff,
                                        brightness: bright,
                                        speed,
                                        wave_width: 1.0,
                                        direction: 0,
                                        angle_degrees: 0.0,
                                        leds_per_fan: 12,
                                    };
                                    this.engine.apply_zone_to_active(z);
                                    this.status_banner = Some(format!("Applied mood \"{name}\"."));
                                    this.refresh_state();
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .gap_1()
                                        .pb_2()
                                        .children(cols.iter().map(|&(r, g, b)| {
                                            div()
                                                .flex_1()
                                                .h(px(6.0))
                                                .rounded_full()
                                                .bg(rgb_bytes(
                                                    (r * 255.0) as u8,
                                                    (g * 255.0) as u8,
                                                    (b * 255.0) as u8,
                                                ))
                                        })),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_rgb(TEXT_PRIMARY))
                                        .child(name),
                                )
                                .child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child(desc))
                        })),
                ),
        )
        // Saved user profiles
        .child(
            card()
                .child(card_header(
                    "My Saved Presets",
                    Some("Stored in ryzrgb_config.ini"),
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .children(this.state.profiles.iter().enumerate().map(|(idx, prof)| {
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .p_3()
                                .rounded(px(11.0))
                                .bg(c_rgb(BG_CARD_ALT))
                                .border_1()
                                .border_color(c_rgb(BORDER_SUBTLE))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .child(
                                            div().flex().gap_1().children(
                                                prof.zone
                                                    .palette
                                                    .colors
                                                    .iter()
                                                    .take(prof.zone.palette.count.min(4))
                                                    .map(|c| {
                                                        div().size(px(14.0)).rounded_full().bg(
                                                            rgb_bytes(
                                                                (c.r * 255.0) as u8,
                                                                (c.g * 255.0) as u8,
                                                                (c.b * 255.0) as u8,
                                                            ),
                                                        )
                                                    }),
                                            ),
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
                                                        .child(prof.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(c_rgb(TEXT_MUTED))
                                                        .child(format!(
                                                            "{} • {}% • {:.1}×",
                                                            effect_name(prof.zone.effect),
                                                            prof.zone.brightness,
                                                            prof.zone.speed
                                                        )),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(action_button(
                                            SharedString::from(format!("prof-apply-{idx}")),
                                            "Apply",
                                            true,
                                            cx,
                                            move |this, _| {
                                                this.engine.apply_profile(idx);
                                                this.refresh_state();
                                            },
                                        ))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("prof-del-{idx}")))
                                                .px_3()
                                                .py_2()
                                                .rounded(px(10.0))
                                                .bg(c_rgba(DANGER, 28))
                                                .border_1()
                                                .border_color(c_rgba(DANGER, 100))
                                                .text_xs()
                                                .text_color(c_rgb(DANGER))
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.engine.delete_profile(idx);
                                                    this.refresh_state();
                                                    cx.notify();
                                                }))
                                                .child("Delete"),
                                        ),
                                )
                        })),
                ),
        )
}

