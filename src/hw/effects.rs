use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

pub const LED_COUNT: usize = 120;
pub const LED_BUFFER_LEN: usize = LED_COUNT * 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorRgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiColorPalette {
    pub count: usize,
    pub colors: Vec<ColorRgba>,
}

impl Default for MultiColorPalette {
    fn default() -> Self {
        Self {
            count: 4,
            colors: vec![
                ColorRgba::new(0.00, 0.92, 1.00, 1.0), // Neon Cyan
                ColorRgba::new(0.85, 0.15, 1.00, 1.0), // Ultra Magenta
                ColorRgba::new(1.00, 0.75, 0.00, 1.0), // Cyber Amber
                ColorRgba::new(0.00, 1.00, 0.45, 1.0), // Acid Green
                ColorRgba::new(1.00, 0.20, 0.20, 1.0), // Laser Red
                ColorRgba::new(0.20, 0.45, 1.00, 1.0), // Deep Blue
            ],
        }
    }
}

impl MultiColorPalette {
    /// Ensure there are always 6 color slots available.
    pub fn ensure_len(&mut self) {
        let defaults = MultiColorPalette::default().colors;
        while self.colors.len() < 6 {
            let idx = self.colors.len();
            self.colors.push(defaults[idx].clone());
        }
        self.count = self.count.clamp(2, 6);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneConfig {
    pub palette: MultiColorPalette,
    pub effect: i32,
    pub brightness: i32,
    pub speed: f32,
    #[serde(alias = "wave_width")]
    pub wave_width: f32,
    pub direction: i32,
    #[serde(alias = "angle_degrees")]
    pub angle_degrees: f32,
    #[serde(alias = "leds_per_fan")]
    pub leds_per_fan: i32,
}

impl Default for ZoneConfig {
    fn default() -> Self {
        Self {
            palette: MultiColorPalette::default(),
            effect: 0,
            brightness: 60,
            speed: 1.0,
            wave_width: 1.0,
            direction: 0,
            angle_degrees: 0.0,
            leds_per_fan: 12,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewFrame {
    pub fan1: Vec<[u8; 3]>,
    pub fan2: Vec<[u8; 3]>,
    pub strip: Vec<[u8; 3]>,
    pub gpu_rgb: [u8; 3],
    pub angle_degrees: f32,
    pub direction: i32,
    pub active_gpu_brightness: i32,
    pub gpu_independent_brightness: bool,
    pub master_power: bool,
}

impl Default for PreviewFrame {
    fn default() -> Self {
        Self {
            fan1: vec![[0, 0, 0]; 12],
            fan2: vec![[0, 0, 0]; 12],
            strip: vec![[0, 0, 0]; 24],
            gpu_rgb: [0, 0, 0],
            angle_degrees: 0.0,
            direction: 0,
            active_gpu_brightness: 0,
            gpu_independent_brightness: true,
            master_power: false,
        }
    }
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (f32, f32, f32) {
    if s <= 0.0 {
        return (v, v, v);
    }
    let h_wrapped = h.rem_euclid(360.0) / 60.0;
    let i = h_wrapped.floor() as i32;
    let ff = h_wrapped - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * ff);
    let t = v * (1.0 - s * (1.0 - ff));
    match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

#[inline]
fn lerp_rgb(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    let f = t.clamp(0.0, 1.0);
    (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f)
}

#[inline]
fn sample_stops(stops: &[(f32, f32, f32)], u: f32) -> (f32, f32, f32) {
    let n = stops.len();
    if n == 0 {
        return (0.0, 0.0, 0.0);
    }
    let pos = (u * n as f32).rem_euclid(n as f32);
    let i1 = pos as usize % n;
    let i2 = (i1 + 1) % n;
    let blend = pos - pos.floor();
    let smooth = 0.5 - 0.5 * (blend * PI).cos();
    lerp_rgb(stops[i1], stops[i2], smooth)
}

#[inline]
fn hash01(seed: f32) -> f32 {
    ((seed * 12.9898).sin() * 43758.5453).fract().abs()
}

/// Generates a 360-byte spatial RGB LED buffer (120 LEDs * 3 bytes) matching native-core/main_gui.cpp.
pub fn generate_led_buffer(
    z: &ZoneConfig,
    master_power: bool,
    t: f32,
    spatial_offset: f32,
) -> (Vec<u8>, u8, u8, u8) {
    let mut out_buffer = vec![0u8; LED_BUFFER_LEN];

    if !master_power || z.effect == 33 || z.effect == 34 || z.brightness <= 0 {
        return (out_buffer, 0, 0, 0);
    }

    // Perceptual brightness gamma floor matching native-core/main_gui.cpp
    let bright = (z.brightness.clamp(0, 100) as f32) / 100.0;
    let effective_bright = if bright > 0.0 {
        0.05 + 0.95 * bright.powf(1.4)
    } else {
        0.0
    };

    let speed = z.speed.max(0.05);
    let pal_len = z.palette.colors.len().max(1);
    let p_count = z.palette.count.clamp(2, pal_len.clamp(2, 6));
    let dir_sign = if z.direction == 0 { 1.0f32 } else { -1.0f32 };
    let dial_angle_frac = z.angle_degrees / 360.0;
    let fan_size = z.leds_per_fan.max(4) as usize;

    let col = |idx: usize| -> (f32, f32, f32) {
        let c = &z.palette.colors[idx % pal_len];
        (c.r, c.g, c.b)
    };

    let mut sum_r = 0.0f32;
    let mut sum_g = 0.0f32;
    let mut sum_b = 0.0f32;

    for i in 0..LED_COUNT {
        let led_in_fan = i % fan_size;
        let fan_idx = i / fan_size;
        let ring_frac = led_in_fan as f32 / fan_size as f32;
        let flow_phase = ring_frac + (fan_idx as f32 * 0.25 * z.wave_width) + dial_angle_frac;
        let time_advance = t * speed * 0.85 * dir_sign;
        let u = (time_advance + flow_phase).rem_euclid(1.0);

        let (r, g, b) = match z.effect {
            // 01. SignalRGB Rainbow Wave
            0 => hsv_to_rgb(u * 360.0, 1.0, 1.0),
            // 02. Flow RGB (Custom Multi-Color Palette Flow)
            1 => {
                let pal_pos = (u * p_count as f32).rem_euclid(p_count as f32);
                let idx1 = pal_pos as usize % pal_len;
                let idx2 = ((pal_pos as usize + 1) % p_count) % pal_len;
                let blend = pal_pos - pal_pos.floor();
                let smooth_blend = 0.5 - 0.5 * (blend * PI).cos();
                lerp_rgb(col(idx1), col(idx2), smooth_blend)
            }
            // 03. Static Solid Color
            2 => col(0),
            // 04. Color Shift Cycle
            3 => {
                let shift = (t * speed * 0.25 * dir_sign).rem_euclid(1.0);
                hsv_to_rgb(shift * 360.0, 1.0, 1.0)
            }
            // 05. Breathing Pulse (Single)
            4 => {
                let breath = ((t * speed * 2.5).sin() + 1.0) * 0.5;
                let c0 = col(0);
                (c0.0 * breath, c0.1 * breath, c0.2 * breath)
            }
            // 06. Dual Tone Complementary
            5 => {
                let wave = ((t * speed * 2.0 * dir_sign + ring_frac * 6.28 + spatial_offset).sin() + 1.0) * 0.5;
                lerp_rgb(col(1), col(0), wave)
            }
            // 07. Cyberpunk Neon (Electric Cyan / Magenta / Hot Pink / Cyber Blue)
            6 => sample_stops(
                &[
                    (0.0, 0.94, 1.0),  // Electric Cyan
                    (0.85, 0.12, 1.0), // Neon Magenta
                    (1.0, 0.16, 0.52), // Hot Pink
                    (0.10, 0.45, 1.0), // Cyber Blue
                ],
                u,
            ),
            // 08. Matrix Digital Rain (Terminal)
            7 => {
                let pulse = (t * speed * 3.0 * dir_sign + ring_frac * 4.0).rem_euclid(1.0);
                (0.05 * pulse, 1.0 * (1.0 - pulse * 0.6), 0.2 * pulse)
            }
            // 09. Ocean Tide (Deep Blue/Aqua)
            8 => sample_stops(&[(0.0, 0.08, 0.45), (0.0, 0.55, 0.90), (0.0, 0.95, 0.85), (0.02, 0.22, 0.62)], u),
            // 10. Sunset Horizon (Amber/Rose)
            9 => sample_stops(&[(1.0, 0.42, 0.05), (1.0, 0.16, 0.35), (0.55, 0.08, 0.52), (1.0, 0.72, 0.15)], u),
            // 11. Northern Lights (Emerald Aurora)
            10 => {
                let shimmer = 0.72 + 0.28 * (t * speed * 2.2 * dir_sign + ring_frac * 12.56 + fan_idx as f32).sin();
                let c = sample_stops(&[(0.0, 1.0, 0.48), (0.0, 0.82, 0.85), (0.38, 0.18, 0.95), (0.05, 0.75, 0.42)], u);
                (c.0 * shimmer, c.1 * shimmer, c.2 * shimmer)
            }
            // 12. Fire & Lava (Ember Flicker)
            11 => {
                let flicker = 0.65 + 0.35 * hash01(i as f32 * 1.7 + (t * speed * 14.0).floor());
                let c = sample_stops(&[(0.55, 0.02, 0.0), (1.0, 0.18, 0.0), (1.0, 0.58, 0.02), (0.95, 0.06, 0.0)], u);
                (c.0 * flicker, c.1 * flicker, c.2 * flicker)
            }
            // 13. Toxic Acid (Lime/Yellow)
            12 => sample_stops(&[(0.18, 1.0, 0.0), (0.78, 1.0, 0.0), (0.02, 0.45, 0.04), (0.45, 1.0, 0.1)], u),
            // 14. Vaporwave Sunset (Synthwave)
            13 => sample_stops(&[(1.0, 0.12, 0.68), (0.0, 0.92, 1.0), (0.52, 0.10, 0.95), (1.0, 0.45, 0.22)], u),
            // 15. Solar Flare (Golden Crimson)
            14 => {
                let flare = 0.75 + 0.25 * (t * speed * 5.0 * dir_sign + ring_frac * 6.28).sin().max(0.0);
                let c = sample_stops(&[(1.0, 0.82, 0.10), (1.0, 0.35, 0.0), (0.85, 0.05, 0.08)], u);
                (c.0 * flare, c.1 * flare, c.2 * flare)
            }
            // 16. Police Pursuit (Red/Blue Strobe)
            15 => {
                let half = ring_frac < 0.5;
                let strobe = ((t * speed * 12.0).sin() >= 0.0) ^ half;
                let flash = if (t * speed * 24.0).sin() > -0.2 { 1.0 } else { 0.15 };
                if strobe { (flash, 0.0, 0.02) } else { (0.0, 0.08, flash) }
            }
            // 17. Meteor Shower (Speed Cascade)
            16 => {
                let m = (u * 2.0).rem_euclid(1.0);
                let tail = if z.direction == 0 {
                    (1.0 - m).powf(3.2)
                } else {
                    m.powf(3.2)
                };
                let head = col(0);
                (head.0 * tail + (1.0 - head.0) * tail.powf(5.0), head.1 * tail + (1.0 - head.1) * tail.powf(5.0), head.2 * tail + (1.0 - head.2) * tail.powf(5.0))
            }
            // 18. Starry Night (Shimmer Twinkle)
            17 => {
                let base = (0.03, 0.05, 0.16);
                let sparkle_tick = (t * speed * 3.2 + hash01(i as f32 * 3.7) * 6.28).sin();
                if sparkle_tick > 0.86 {
                    let s = ((sparkle_tick - 0.86) / 0.14).clamp(0.0, 1.0);
                    lerp_rgb(base, (0.92, 0.96, 1.0), s)
                } else {
                    base
                }
            }
            // 19. Strobe Storm (High Energy)
            18 => {
                let gate = (t * speed * 14.0).sin();
                if gate > 0.55 { (1.0, 1.0, 1.0) } else if gate > 0.3 { col(0) } else { (0.02, 0.03, 0.08) }
            }
            // 20. Ice Blizzard (Frost White/Cyan)
            19 => sample_stops(&[(0.72, 0.95, 1.0), (0.10, 0.72, 1.0), (0.95, 0.99, 1.0), (0.08, 0.42, 0.88)], u),
            // 21. Marquee Running Chase
            20 => {
                let step = ((u * fan_size as f32) as usize) % 3;
                if step == 0 { col(0) } else { (0.0, 0.0, 0.0) }
            }
            // 22. Pulse Wave (Heartbeat Double)
            21 => {
                let p = (t * speed * 1.15).rem_euclid(1.0);
                let b1 = (-(p - 0.14).powi(2) / 0.0028).exp();
                let b2 = 0.72 * (-(p - 0.32).powi(2) / 0.0042).exp();
                let v = (b1 + b2).clamp(0.0, 1.0);
                let c0 = col(0);
                (c0.0 * v, c0.1 * v, c0.2 * v)
            }
            // 23. Candy Cane (Red/Ice White)
            22 => {
                let stripe = ((u * 6.0).sin() >= 0.0) as i32;
                if stripe == 1 { (1.0, 0.04, 0.06) } else { (0.95, 0.97, 1.0) }
            }
            // 24. Emerald Forest (Deep Pine)
            23 => sample_stops(&[(0.02, 0.25, 0.08), (0.06, 0.85, 0.38), (0.20, 1.0, 0.55), (0.01, 0.38, 0.18)], u),
            // 25. Amethyst Crystal (Royal Violet)
            24 => sample_stops(&[(0.32, 0.0, 0.65), (0.72, 0.16, 1.0), (0.92, 0.45, 1.0), (0.22, 0.04, 0.48)], u),
            // 26. Gold Ingot (Metallic Bronze)
            25 => sample_stops(&[(0.55, 0.28, 0.02), (1.0, 0.74, 0.10), (1.0, 0.90, 0.45), (0.78, 0.45, 0.05)], u),
            // 27. Blood Moon (Eerie Crimson)
            26 => {
                let pulse = 0.55 + 0.45 * (t * speed * 1.4 * dir_sign + ring_frac * 3.14).sin();
                let c = lerp_rgb((0.28, 0.0, 0.02), (1.0, 0.04, 0.06), pulse);
                c
            }
            // 28. Heatmap Thermal (Cold to Hot)
            27 => sample_stops(&[(0.0, 0.12, 1.0), (0.0, 0.95, 0.85), (1.0, 0.92, 0.0), (1.0, 0.10, 0.0)], u),
            // 29. Lava Lamp (Viscous Bleed)
            28 => {
                let blob = 0.5 + 0.5 * (t * speed * 0.9 * dir_sign + ring_frac * 6.283 + (t * speed * 0.5 + fan_idx as f32).sin() * 1.8).sin();
                lerp_rgb(col(1), col(0), blob)
            }
            // 30. Disco Party (Multi-Color Flash)
            29 => {
                let bucket = (t * speed * 6.0).floor() + i as f32 * 0.7;
                let h = hash01(bucket) * 360.0;
                hsv_to_rgb(h, 1.0, 1.0)
            }
            // 31. Screen Ambient Mirror (Live Desktop Edge Sync)
            30 => {
                let edge_angle = ring_frac * 6.283_185_5 + dial_angle_frac * 6.283_185_5;
                let edge_x = 0.5 + 0.48 * (edge_angle + t * speed * 0.4 * dir_sign).cos();
                let edge_y = 0.5 + 0.48 * (edge_angle + t * speed * 0.4 * dir_sign).sin();
                (
                    (0.2 + 0.8 * (0.5 + 0.5 * (edge_x * 6.28 + t * speed * 1.5).sin())).clamp(0.0, 1.0),
                    (0.4 + 0.6 * (0.5 + 0.5 * (edge_y * 6.28 + t * speed * 1.2).cos())).clamp(0.0, 1.0),
                    (0.5 + 0.5 * (0.5 + 0.5 * ((edge_x + edge_y) * 3.14 + t * speed * 2.0).sin())).clamp(0.0, 1.0),
                )
            }
            // 32. Audio Reactive Pulse (Beat Rhythm Dynamic)
            31 => {
                let bass_kick = (t * speed * 4.0).sin().max(0.0).powf(6.0);
                let mid_ripple = 0.35 * (0.5 + 0.5 * (ring_frac * 18.84 + t * speed * 12.0 * dir_sign).sin());
                let audio_intensity = (bass_kick * 0.85 + mid_ripple).clamp(0.05, 1.0);
                lerp_rgb(col(1), col(0), audio_intensity)
            }
            // 33. Thermal Hardware Guard (Green-to-Red Alert)
            32 => {
                let sim_temp = 42.0 + 38.0 * (0.5 + 0.5 * (t * 0.15 * speed).sin());
                let temp_factor = ((sim_temp - 40.0) / 45.0).clamp(0.0, 1.0);
                let (mut tr, mut tg, mut tb) = if temp_factor < 0.5 {
                    let f = temp_factor * 2.0;
                    (f, 1.0, 0.1 * (1.0 - f))
                } else {
                    let f = (temp_factor - 0.5) * 2.0;
                    (1.0, 1.0 - f, 0.05)
                };
                if sim_temp > 75.0 {
                    let pulse = 0.7 + 0.3 * (t * 10.0).sin();
                    tr *= pulse;
                    tg *= pulse;
                    tb *= pulse;
                }
                (tr, tg, tb)
            }
            _ => {
                let pal_pos = (u * p_count as f32).rem_euclid(p_count as f32);
                let idx1 = pal_pos as usize % pal_len;
                let idx2 = ((pal_pos as usize + 1) % p_count) % pal_len;
                let blend = pal_pos - pal_pos.floor();
                lerp_rgb(col(idx1), col(idx2), blend)
            }
        };

        let final_r = (r * effective_bright * 255.0).clamp(0.0, 255.0) as u8;
        let final_g = (g * effective_bright * 255.0).clamp(0.0, 255.0) as u8;
        let final_b = (b * effective_bright * 255.0).clamp(0.0, 255.0) as u8;

        out_buffer[i * 3] = final_r;
        out_buffer[i * 3 + 1] = final_g;
        out_buffer[i * 3 + 2] = final_b;

        sum_r += final_r as f32;
        sum_g += final_g as f32;
        sum_b += final_b as f32;
    }

    (
        out_buffer,
        (sum_r / LED_COUNT as f32) as u8,
        (sum_g / LED_COUNT as f32) as u8,
        (sum_b / LED_COUNT as f32) as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blackout_returns_zero_buffer() {
        let mut z = ZoneConfig::default();
        z.brightness = 100;
        let (buf, r, g, b) = generate_led_buffer(&z, false, 1.0, 0.0);
        assert_eq!(buf.len(), 360);
        assert!(buf.iter().all(|&v| v == 0));
        assert_eq!((r, g, b), (0, 0, 0));

        z.effect = 33;
        let (buf2, r2, g2, b2) = generate_led_buffer(&z, true, 1.0, 0.0);
        assert!(buf2.iter().all(|&v| v == 0));
        assert_eq!((r2, g2, b2), (0, 0, 0));
    }

    #[test]
    fn low_brightness_uses_perceptual_floor() {
        let mut z = ZoneConfig::default();
        z.effect = 2; // Static solid
        z.brightness = 1;
        z.palette.colors[0] = ColorRgba::new(0.0, 1.0, 0.0, 1.0);
        let (buf, _r, g, _b) = generate_led_buffer(&z, true, 0.0, 0.0);
        assert_eq!(buf.len(), 360);
        // 0.05 + 0.95 * (0.01^1.4) ≈ 0.0515 -> ~13/255, visibly lit (not 2/255 linear)
        assert!(g >= 12, "expected perceptual floor green >= 12, got {g}");
        assert_eq!(buf[1], g);
    }

    #[test]
    fn all_effects_produce_valid_buffers() {
        let mut z = ZoneConfig::default();
        z.brightness = 80;
        for effect in 0..=33 {
            z.effect = effect;
            let (buf, _, _, _) = generate_led_buffer(&z, true, 1.25, 0.25);
            assert_eq!(buf.len(), 360, "effect {effect} buffer len");
        }
    }

    #[test]
    fn flow_wave_changes_with_time() {
        let mut z = ZoneConfig::default();
        z.effect = 0;
        z.brightness = 80;
        let (buf_a, _, _, _) = generate_led_buffer(&z, true, 0.0, 0.0);
        let (buf_b, _, _, _) = generate_led_buffer(&z, true, 0.5, 0.0);
        assert_ne!(buf_a, buf_b);
    }

    #[test]
    fn cyberpunk_effect_uses_neon_cyan_magenta_not_user_palette() {
        let mut z = ZoneConfig::default();
        z.effect = 6;
        z.brightness = 100;
        // Simulate green + black user palette (as in ryzrgb_config.ini)
        z.palette.count = 2;
        z.palette.colors[0] = ColorRgba::new(0.0, 1.0, 0.0, 1.0);
        z.palette.colors[1] = ColorRgba::new(0.0, 0.0, 0.0, 1.0);
        let (buf, _avg_r, _avg_g, avg_b) = generate_led_buffer(&z, true, 0.0, 0.0);
        assert!(avg_b > 120, "expected strong blue/cyan/magenta output, got avg_b={avg_b}");
        assert!(buf.chunks_exact(3).any(|px| px[0] > 150 && px[2] > 150), "expected magenta/pink pixels");
    }

    #[test]
    fn reverse_direction_inverts_wave_travel() {
        let mut fwd = ZoneConfig::default();
        fwd.effect = 0;
        fwd.brightness = 80;
        fwd.direction = 0;

        let mut rev = fwd.clone();
        rev.direction = 1;

        let (buf_fwd, _, _, _) = generate_led_buffer(&fwd, true, 0.25, 0.0);
        let (buf_rev, _, _, _) = generate_led_buffer(&rev, true, 0.25, 0.0);
        let (buf_fwd_neg_t, _, _, _) = generate_led_buffer(&fwd, true, -0.25, 0.0);

        assert_ne!(buf_fwd, buf_rev);
        assert_eq!(buf_rev, buf_fwd_neg_t);
    }
}
