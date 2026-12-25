use gpui::{Rgba, rgb, rgba};

// True Pitch-Black OLED + Neon Green palette for RYZ RGB Studio Pro
pub const BG_OLED: u32 = 0x000000;
pub const BG_SIDEBAR: u32 = 0x030303;
pub const BG_CARD: u32 = 0x070a08;
pub const BG_CARD_ALT: u32 = 0x0b100d;
pub const BG_INPUT: u32 = 0x020403;
pub const BG_HOVER: u32 = 0x0f1f15;

pub const BORDER_SUBTLE: u32 = 0x112418;
pub const BORDER_ACTIVE: u32 = 0x165c2e;
pub const BORDER_STRONG: u32 = 0x00e65c;

pub const EMERALD: u32 = 0x00e65c;
pub const EMERALD_BRIGHT: u32 = 0x22ff7a;
pub const CYAN: u32 = 0x00d964;
pub const AMBER: u32 = 0xf59e0b;
pub const DANGER: u32 = 0xef4444;

pub const TEXT_PRIMARY: u32 = 0xf4fff8;
pub const TEXT_SECONDARY: u32 = 0x9fb8a8;
pub const TEXT_MUTED: u32 = 0x587061;

#[inline]
pub fn c_rgb(hex: u32) -> Rgba {
    rgb(hex)
}

#[inline]
pub fn c_rgba(hex: u32, alpha: u8) -> Rgba {
    rgba((hex << 8) | alpha as u32)
}

#[inline]
pub fn rgb_bytes(r: u8, g: u8, b: u8) -> Rgba {
    rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
}

#[inline]
pub fn rgba_bytes(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    rgba(((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32))
}

pub fn f32_rgb_to_hex(r: f32, g: f32, b: f32) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

pub fn hex_to_u8(hex: &str) -> [u8; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        [
            u8::from_str_radix(&clean[0..2], 16).unwrap_or(0),
            u8::from_str_radix(&clean[2..4], 16).unwrap_or(230),
            u8::from_str_radix(&clean[4..6], 16).unwrap_or(92),
        ]
    } else {
        [0, 230, 92]
    }
}

pub fn hex_to_rgba(hex: &str) -> Rgba {
    let [r, g, b] = hex_to_u8(hex);
    rgb_bytes(r, g, b)
}

pub const SWATCH_PRESETS: &[(&str, u32)] = &[
    ("Laser Red", 0xff2a2a),
    ("Sunset Orange", 0xff6b1a),
    ("Amber Gold", 0xffaa00),
    ("Solar Yellow", 0xffe600),
    ("Lime", 0x84ff00),
    ("Neon Mint", 0x00ff88),
    ("Emerald", 0x10b981),
    ("Teal", 0x14b8a6),
    ("Electric Cyan", 0x00eaff),
    ("Sky Blue", 0x38bdf8),
    ("Royal Blue", 0x2979ff),
    ("Indigo", 0x6366f1),
    ("Ultra Violet", 0x9333ea),
    ("Hot Magenta", 0xd946ef),
    ("Cyber Pink", 0xff1e7a),
    ("Pure White", 0xffffff),
];

/// Returns true for effects that read the user's `zone.palette` colors.
pub fn effect_uses_palette(effect: i32) -> bool {
    matches!(effect, 1 | 2 | 4 | 5 | 16 | 18 | 20 | 21 | 28 | 31)
}

/// Returns true for the 4 Color Mode styles (Multi-Color Flow, Solid, Breathing, Dual Tone).
pub fn is_color_mode_effect(effect: i32) -> bool {
    matches!(effect, 1 | 2 | 4 | 5)
}

/// Convert RGB (0.0..=1.0) to HSV (hue: 0.0..360.0, sat: 0.0..=1.0, val: 0.0..=1.0).
pub fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let h = if delta <= 1e-6 {
        0.0
    } else if (max - r).abs() <= 1e-6 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() <= 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max <= 1e-6 { 0.0 } else { delta / max };
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), max.clamp(0.0, 1.0))
}

pub const ALL_EFFECT_NAMES: &[&str] = &[
    "01. SignalRGB Rainbow Wave",
    "02. Flow RGB (Palette Flow)",
    "03. Static Solid Color",
    "04. Color Shift Cycle",
    "05. Breathing Pulse",
    "06. Dual Tone",
    "07. Cyberpunk Neon",
    "08. Matrix Digital Rain",
    "09. Ocean Tide",
    "10. Sunset Horizon",
    "11. Northern Lights",
    "12. Fire & Lava",
    "13. Toxic Acid",
    "14. Vaporwave Sunset",
    "15. Solar Flare",
    "16. Police Pursuit",
    "17. Meteor Shower",
    "18. Starry Night",
    "19. Strobe Storm",
    "20. Ice Blizzard",
    "21. Marquee Chase",
    "22. Heartbeat Pulse",
    "23. Candy Cane",
    "24. Emerald Forest",
    "25. Amethyst Crystal",
    "26. Gold Ingot",
    "27. Blood Moon",
    "28. Heatmap Thermal",
    "29. Lava Lamp",
    "30. Disco Party",
    "31. Screen Ambient",
    "32. Audio Pulse",
    "33. Thermal Guard",
    "34. Blackout (Off)",
];

pub struct HeroEffect {
    pub id: i32,
    pub label: &'static str,
    pub subtitle: &'static str,
    pub color_a: u32,
    pub color_b: u32,
}

pub const HERO_EFFECTS: &[HeroEffect] = &[
    HeroEffect {
        id: 0,
        label: "Rainbow Wave",
        subtitle: "Smooth full spectrum",
        color_a: 0xff2a6d,
        color_b: 0x05d9e8,
    },
    HeroEffect {
        id: 6,
        label: "Cyberpunk",
        subtitle: "Neon cyan & magenta",
        color_a: 0x00f0ff,
        color_b: 0xff1e8e,
    },
    HeroEffect {
        id: 10,
        label: "Aurora",
        subtitle: "Northern lights",
        color_a: 0x10b981,
        color_b: 0x6366f1,
    },
    HeroEffect {
        id: 4,
        label: "Breathing",
        subtitle: "Calm slow pulse",
        color_a: 0x10b981,
        color_b: 0x064e3b,
    },
    HeroEffect {
        id: 2,
        label: "Solid Glow",
        subtitle: "Clean single color",
        color_a: 0x34d399,
        color_b: 0x10b981,
    },
    HeroEffect {
        id: 13,
        label: "Vaporwave",
        subtitle: "Pink & electric cyan",
        color_a: 0xff1ead,
        color_b: 0x00ebff,
    },
    HeroEffect {
        id: 11,
        label: "Fire & Lava",
        subtitle: "Warm flame embers",
        color_a: 0xff5500,
        color_b: 0xffcc00,
    },
    HeroEffect {
        id: 7,
        label: "Matrix",
        subtitle: "Digital emerald rain",
        color_a: 0x00ff66,
        color_b: 0x064e3b,
    },
];

pub fn effect_name(id: i32) -> &'static str {
    ALL_EFFECT_NAMES
        .get(id.clamp(0, (ALL_EFFECT_NAMES.len() - 1) as i32) as usize)
        .copied()
        .unwrap_or("Unknown Effect")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hw::effects::hsv_to_rgb;

    #[test]
    fn rgb_to_hsv_round_trips_vivid_colors() {
        for h in [0.0f32, 60.0, 120.0, 180.0, 240.0, 300.0] {
            let (r, g, b) = hsv_to_rgb(h, 1.0, 1.0);
            let (rh, rs, rv) = rgb_to_hsv(r, g, b);
            assert!((rh - h).abs() < 0.5, "hue mismatch for {h}: got {rh}");
            assert!((rs - 1.0).abs() < 0.01);
            assert!((rv - 1.0).abs() < 0.01);
        }
        let (_, s_white, v_white) = rgb_to_hsv(1.0, 1.0, 1.0);
        assert!(s_white < 0.01 && (v_white - 1.0).abs() < 0.01);
    }
}
