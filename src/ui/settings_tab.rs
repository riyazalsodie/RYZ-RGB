use gpui::{Context, IntoElement, SharedString, Styled, div, prelude::*, px};

use crate::ui::RyzApp;
use crate::ui::theme::{
    AMBER, BG_CARD_ALT, BORDER_SUBTLE, DANGER, EMERALD_BRIGHT, TEXT_MUTED, TEXT_PRIMARY,
    TEXT_SECONDARY, c_rgb, c_rgba,
};
use crate::ui::widgets::{action_button, card, card_header, pill_button, spring_switch};

pub fn render_settings_tab(this: &RyzApp, cx: &mut Context<RyzApp>) -> impl IntoElement {
    let settings = &this.state.settings;
    let tel = &this.telemetry;
    let cfg_path = tel.config_path.clone();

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
                        .child("Settings"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c_rgb(TEXT_MUTED))
                        .child("Startup, tray behavior, hardware refresh rate, and diagnostics."),
                ),
        )
        // General Preferences
        .child(
            card()
                .child(card_header("General", None))
                .child(setting_row(
                    "Start with Windows",
                    "Launch automatically when you sign in",
                    spring_switch("sw-autostart", settings.auto_startup, cx, |this, v, _| {
                        this.engine.mutate_settings(|s| s.auto_startup = v);
                        this.refresh_state();
                    }),
                ))
                .child(setting_row(
                    "Minimize to System Tray",
                    "Keep running cleanly in the background",
                    spring_switch("sw-mintray", settings.minimize_to_tray, cx, |this, v, _| {
                        this.engine.mutate_settings(|s| s.minimize_to_tray = v);
                        this.refresh_state();
                    }),
                ))
                .child(setting_row(
                    "Close Button Hides to Tray",
                    "Prevent closing from turning off your lights",
                    spring_switch("sw-closetray", settings.close_to_tray, cx, |this, v, _| {
                        this.engine.mutate_settings(|s| s.close_to_tray = v);
                        this.refresh_state();
                    }),
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt_2()
                        .border_t_1()
                        .border_color(c_rgb(BORDER_SUBTLE))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_rgb(TEXT_PRIMARY))
                                        .child("Hardware LED Stream Rate"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_rgb(TEXT_MUTED))
                                        .child("Higher rate = smoother physical animations (UI stays 100+ FPS)"),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_1p5()
                                .children(
                                    [30u32, 45, 60, 90]
                                        .into_iter()
                                        .map(|fps| {
                                            pill_button(
                                                SharedString::from(format!("fps-{fps}")),
                                                format!("{fps} FPS"),
                                                settings.stream_rate_fps == fps
                                                    || (fps == 30 && settings.stream_rate_fps == 33),
                                                cx,
                                                move |this, _| {
                                                    this.engine
                                                        .mutate_settings(|s| s.stream_rate_fps = fps);
                                                    this.refresh_state();
                                                },
                                            )
                                        })
                                        .collect::<Vec<_>>(),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt_2()
                        .border_t_1()
                        .border_color(c_rgb(BORDER_SUBTLE))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(c_rgb(TEXT_PRIMARY))
                                        .child("Configuration File"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c_rgb(TEXT_MUTED))
                                        .child(cfg_path.to_string_lossy().to_string()),
                                ),
                        )
                        .child(action_button(
                            "btn-open-cfg",
                            "Reveal Folder",
                            false,
                            cx,
                            move |_, cx| {
                                cx.reveal_path(&cfg_path);
                            },
                        )),
                ),
        )
        // Collapsible Hardware & Troubleshooting
        .child(
            card()
                .child(
                    div()
                        .id("toggle-hw-diag")
                        .flex()
                        .items_center()
                        .justify_between()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.show_hw_diag = !this.show_hw_diag;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(c_rgb(TEXT_PRIMARY))
                                .child("Hardware & Troubleshooting"),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(c_rgb(EMERALD_BRIGHT))
                                .child(if this.show_hw_diag {
                                    "Hide ▲"
                                } else {
                                    "Show Diagnostics ▼"
                                }),
                        ),
                )
                .when(this.show_hw_diag, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .pt_2()
                            .border_t_1()
                            .border_color(c_rgb(BORDER_SUBTLE))
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(2)
                                    .gap_3()
                                    .child(diag_card(
                                        "Motherboard (MSI HID)",
                                        tel.mb_connected,
                                        format!(
                                            "Packets: {} • Errors: {} • {}",
                                            tel.mb_packets,
                                            tel.mb_errors,
                                            if tel.mb_in_sync { "Synced" } else { "Standby" }
                                        ),
                                    ))
                                    .child(diag_card(
                                        &format!("GPU ({})", tel.gpu_info.name),
                                        tel.gpu_connected,
                                        format!(
                                            "Packets: {} • Errors: {} • NVAPI I2C",
                                            tel.gpu_packets, tel.gpu_errors
                                        ),
                                    )),
                            )
                            .when(!tel.conflicting_processes.is_empty(), |c| {
                                c.child(
                                    div()
                                        .p_3()
                                        .rounded(px(10.0))
                                        .bg(c_rgba(DANGER, 28))
                                        .border_1()
                                        .border_color(c_rgba(DANGER, 110))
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
                                                        .text_color(c_rgb(DANGER))
                                                        .child("Conflicting RGB Software Detected"),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(c_rgb(TEXT_SECONDARY))
                                                        .child(
                                                            tel.conflicting_processes
                                                                .iter()
                                                                .map(|p| format!("{} ({})", p.name, p.pid))
                                                                .collect::<Vec<_>>()
                                                                .join(", "),
                                                        ),
                                                ),
                                        )
                                        .child(action_button(
                                            "btn-stop-conflicts",
                                            "Stop Apps",
                                            true,
                                            cx,
                                            |this, _| {
                                                let n = this.engine.stop_conflicting_processes();
                                                this.status_banner = Some(format!(
                                                    "Stopped {n} conflicting process(es)."
                                                ));
                                                this.refresh_state();
                                            },
                                        )),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(action_button(
                                        "btn-wake-gpu",
                                        "Wake GPU RGB",
                                        false,
                                        cx,
                                        |this, _| {
                                            let ok = this.engine.wake_gpu_rgb();
                                            this.status_banner = Some(if ok {
                                                "GPU NVAPI wake succeeded.".into()
                                            } else {
                                                "GPU wake attempted — verify NVAPI access.".into()
                                            });
                                            this.refresh_state();
                                        },
                                    ))
                                    .child(action_button(
                                        "btn-autofix",
                                        "Auto-Fix All Hardware",
                                        true,
                                        cx,
                                        |this, _| {
                                            let (mb, gpu) = this.engine.auto_fix_hardware();
                                            this.status_banner = Some(format!(
                                                "Auto-fix complete (MB: {}, GPU: {}).",
                                                if mb { "OK" } else { "Retry" },
                                                if gpu { "OK" } else { "Retry" }
                                            ));
                                            this.refresh_state();
                                        },
                                    )),
                            ),
                    )
                }),
        )
}

fn setting_row(
    title: &'static str,
    subtitle: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .py_1()
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_rgb(TEXT_PRIMARY))
                        .child(title),
                )
                .child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child(subtitle)),
        )
        .child(control)
}

fn diag_card(title: &str, connected: bool, detail: String) -> impl IntoElement {
    div()
        .p_3()
        .rounded(px(11.0))
        .bg(c_rgb(BG_CARD_ALT))
        .border_1()
        .border_color(c_rgb(BORDER_SUBTLE))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(c_rgb(TEXT_PRIMARY))
                        .child(title.to_string()),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(c_rgb(if connected { EMERALD_BRIGHT } else { AMBER }))
                        .child(if connected { "Connected" } else { "Searching" }),
                ),
        )
        .child(div().text_xs().text_color(c_rgb(TEXT_MUTED)).child(detail))
}

