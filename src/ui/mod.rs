pub mod cooler_tab;
pub mod icons;
pub mod lighting_tab;
pub mod presets_tab;
pub mod preview_tab;
pub mod settings_tab;
pub mod sidebar;
pub mod theme;
pub mod titlebar;
pub mod widgets;

use std::collections::{HashMap, VecDeque};
use std::f32::consts::PI;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt as _, Bounds, Context, IntoElement, KeyDownEvent, MouseButton,
    MouseMoveEvent, Pixels, Point, RenderImage, ResizeEdge, Styled, Window, div, ease_out_quint,
    prelude::*, px,
};

use crate::cooler_render::overlay_item_norm_rect;
use crate::engine::{AppEngine, SavedCoolerTheme, TelemetrySnapshot};
use crate::hw::cooler_hw::CoolerDeviceInfo;
use crate::hw::effects::{ZoneConfig, hsv_to_rgb};
use crate::hw::sensors::SystemSensors;
use crate::state::AppState;

use self::theme::{
    BG_OLED, BORDER_ACTIVE, EMERALD, EMERALD_BRIGHT, TEXT_PRIMARY, c_rgb, c_rgba,
    effect_uses_palette, is_color_mode_effect, rgb_to_hsv,
};
use self::widgets::ActiveDrag;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    Lighting,
    Cooler,
    Presets,
    Preview,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LightingMode {
    Effect,
    Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoolerSubTab {
    Editor,
    LocalThemes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    CoolerItemText,
    CoolerThemeName,
    ProfileName,
}

#[derive(Hash, PartialEq, Eq, Clone, Copy)]
enum DragBoundsKey {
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

impl From<ActiveDrag> for DragBoundsKey {
    fn from(value: ActiveDrag) -> Self {
        match value {
            ActiveDrag::MbBrightness => Self::MbBrightness,
            ActiveDrag::GpuBrightness => Self::GpuBrightness,
            ActiveDrag::Speed => Self::Speed,
            ActiveDrag::WaveWidth => Self::WaveWidth,
            ActiveDrag::LedsPerFan => Self::LedsPerFan,
            ActiveDrag::ColorHue(i) => Self::ColorHue(i),
            ActiveDrag::ColorSat(i) => Self::ColorSat(i),
            ActiveDrag::ColorR(i) => Self::ColorR(i),
            ActiveDrag::ColorG(i) => Self::ColorG(i),
            ActiveDrag::ColorB(i) => Self::ColorB(i),
            ActiveDrag::CoolerBrightness => Self::CoolerBrightness,
            ActiveDrag::CoolerZoom => Self::CoolerZoom,
            ActiveDrag::CoolerPanX => Self::CoolerPanX,
            ActiveDrag::CoolerPanY => Self::CoolerPanY,
            ActiveDrag::CoolerDim => Self::CoolerDim,
            ActiveDrag::CoolerBlur => Self::CoolerBlur,
            ActiveDrag::CoolerPreviewCanvas => Self::CoolerPreviewCanvas,
            ActiveDrag::CoolerItemSize(id) => Self::CoolerItemSize(id),
            ActiveDrag::Compass => Self::Compass,
        }
    }
}

pub struct RyzApp {
    pub engine: Arc<AppEngine>,
    pub logo_image: Option<Arc<RenderImage>>,
    pub state: AppState,
    pub telemetry: TelemetrySnapshot,
    pub cooler_info: CoolerDeviceInfo,
    pub sensors: SystemSensors,

    pub active_tab: AppTab,
    pub tab_seq: u64,
    pub lighting_mode: LightingMode,
    pub last_color_effect: i32,
    pub last_preset_effect: i32,
    pub cooler_subtab: CoolerSubTab,
    pub selected_zone: &'static str,
    pub selected_swatch: usize,
    pub show_all_effects: bool,
    pub show_more_lighting: bool,
    pub show_hw_diag: bool,

    pub focused_field: Option<TextField>,
    pub cooler_item_text_draft: String,
    pub cooler_theme_name_draft: String,
    pub profile_name_draft: String,
    pub status_banner: Option<String>,
    banner_set_at: Option<Instant>,

    pub selected_cooler_item: Option<u32>,
    pub saved_cooler_themes: Vec<SavedCoolerTheme>,
    cooler_drag_item: Option<(u32, f32, f32)>,
    cooler_drag_bg: Option<(f32, f32, f32, f32)>,
    pub snap_guide_x: bool,
    pub snap_guide_y: bool,

    pub cooler_preview_image: Option<Arc<RenderImage>>,
    last_cooler_gen: u64,

    active_drag: Option<ActiveDrag>,
    drag_bounds: HashMap<DragBoundsKey, Bounds<Pixels>>,

    frame_times: VecDeque<Instant>,
    pub ui_fps: f32,
    last_poll: Instant,
    last_rgn_state: Option<(i32, i32, bool)>,
    focus_handle: gpui::FocusHandle,
}

impl RyzApp {
    pub fn new(
        engine: Arc<AppEngine>,
        logo_image: Option<Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = engine.state_snapshot();
        let telemetry = engine.telemetry();
        let cooler_info = engine.cooler_info();
        let sensors = engine.sensors_snapshot();
        let saved_cooler_themes = engine.saved_cooler_themes();
        let selected_cooler_item = state
            .cooler
            .overlays
            .iter()
            .find(|o| o.id == 2)
            .or_else(|| state.cooler.overlays.first())
            .map(|o| o.id);
        let cooler_item_text_draft = selected_cooler_item
            .and_then(|id| state.cooler.overlays.iter().find(|o| o.id == id))
            .map(|o| o.text.clone())
            .unwrap_or_default();
        let initial_effect = if state.sync_all {
            state.master_zone.effect
        } else {
            state.zone1.effect
        };
        let lighting_mode = if initial_effect == 2 {
            LightingMode::Color
        } else {
            LightingMode::Effect
        };
        let last_color_effect = if is_color_mode_effect(initial_effect) {
            initial_effect
        } else {
            2
        };
        let last_preset_effect = if !is_color_mode_effect(initial_effect) && initial_effect != 33 {
            initial_effect
        } else {
            0
        };

        Self {
            engine,
            logo_image,
            state,
            telemetry,
            cooler_info,
            sensors,
            active_tab: AppTab::Lighting,
            tab_seq: 0,
            lighting_mode,
            last_color_effect,
            last_preset_effect,
            cooler_subtab: CoolerSubTab::Editor,
            selected_zone: "master",
            selected_swatch: 0,
            show_all_effects: false,
            show_more_lighting: false,
            show_hw_diag: false,
            focused_field: None,
            cooler_item_text_draft,
            cooler_theme_name_draft: String::new(),
            profile_name_draft: String::new(),
            status_banner: None,
            banner_set_at: None,
            selected_cooler_item,
            saved_cooler_themes,
            cooler_drag_item: None,
            cooler_drag_bg: None,
            snap_guide_x: false,
            snap_guide_y: false,
            cooler_preview_image: None,
            last_cooler_gen: 0,
            active_drag: None,
            drag_bounds: HashMap::new(),
            frame_times: VecDeque::with_capacity(256),
            ui_fps: 0.0,
            last_poll: Instant::now(),
            last_rgn_state: None,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn switch_tab(&mut self, next: AppTab) {
        if self.active_tab != next {
            self.active_tab = next;
            self.tab_seq = self.tab_seq.wrapping_add(1);
            self.focused_field = None;
        }
    }

    pub fn set_lighting_mode(&mut self, mode: LightingMode) {
        self.lighting_mode = mode;
        let zk = self.active_zone_key().to_string();
        let last_color = self.last_color_effect;
        let last_preset = self.last_preset_effect;

        match mode {
            LightingMode::Color => {
                let mut next_eff = last_color;
                self.engine.mutate_active_zone(&zk, |z| {
                    if !is_color_mode_effect(z.effect) {
                        z.effect = last_color;
                    }
                    next_eff = z.effect;
                    if z.brightness <= 0 {
                        z.brightness = 60;
                    }
                });
                if matches!(next_eff, 2 | 4) {
                    self.selected_swatch = 0;
                } else if next_eff == 5 && self.selected_swatch > 1 {
                    self.selected_swatch = 1;
                }
                self.last_color_effect = next_eff;
            }
            LightingMode::Effect => {
                self.engine.mutate_active_zone(&zk, |z| {
                    if z.effect == 2 {
                        z.effect = last_preset;
                    }
                    if z.effect != 33 && z.brightness <= 0 {
                        z.brightness = 60;
                    }
                });
            }
        }
        self.engine.set_master_power(true);
        self.refresh_state();
    }

    pub fn apply_picked_color(&mut self, slot: usize, r: f32, g: f32, b: f32, save: bool) {
        let zk = self.active_zone_key().to_string();
        let mut switched_mode = false;
        let mut next_eff = 0i32;

        self.engine.mutate_active_zone(&zk, |z| {
            if let Some(c) = z.palette.colors.get_mut(slot) {
                c.r = r.clamp(0.0, 1.0);
                c.g = g.clamp(0.0, 1.0);
                c.b = b.clamp(0.0, 1.0);
            }
            if !effect_uses_palette(z.effect) {
                z.effect = if slot == 0 { 2 } else { 1 };
                switched_mode = true;
            } else if slot > 0 && matches!(z.effect, 2 | 4) {
                z.effect = 1;
                switched_mode = true;
            }
            if slot >= z.palette.count {
                z.palette.count = (slot + 1).clamp(2, 6);
            }
            if z.brightness <= 0 {
                z.brightness = 60;
            }
            next_eff = z.effect;
        });

        self.engine.set_master_power(true);
        if switched_mode {
            self.lighting_mode = LightingMode::Color;
            self.last_color_effect = next_eff;
            self.status_banner = Some("Switched to Color Mode to show your selected color.".into());
            self.banner_set_at = Some(Instant::now());
        }
        if save {
            self.engine.save_config();
        }
        self.refresh_state();
    }

    pub fn refresh_state(&mut self) {
        self.state = self.engine.state_snapshot();
        self.telemetry = self.engine.telemetry();
        self.cooler_info = self.engine.cooler_info();
        self.sensors = self.engine.sensors_snapshot();
        self.saved_cooler_themes = self.engine.saved_cooler_themes();
        if let Some(sel) = self.selected_cooler_item
            && !self.state.cooler.overlays.iter().any(|o| o.id == sel)
        {
            self.selected_cooler_item = self.state.cooler.overlays.first().map(|o| o.id);
        }
        if self.status_banner.is_some() && self.banner_set_at.is_none() {
            self.banner_set_at = Some(Instant::now());
        }
    }

    pub fn select_cooler_item(&mut self, id: Option<u32>) {
        self.selected_cooler_item = id;
        if let Some(sel) = id
            && let Some(item) = self.state.cooler.overlays.iter().find(|o| o.id == sel)
            && item.kind == "text"
        {
            self.cooler_item_text_draft = item.text.clone();
        }
    }

    pub fn begin_cooler_preview_drag(&mut self, pos: Point<Pixels>) {
        let Some(&bounds) = self.drag_bounds.get(&DragBoundsKey::CoolerPreviewCanvas) else {
            return;
        };
        let w = f32::from(bounds.size.width).max(1.0);
        let h = f32::from(bounds.size.height).max(1.0);
        let nx = ((f32::from(pos.x) - f32::from(bounds.origin.x)) / w).clamp(0.0, 1.0);
        let ny = ((f32::from(pos.y) - f32::from(bounds.origin.y)) / h).clamp(0.0, 1.0);

        let panel_w = self.cooler_info.width.max(128).min(480);
        let panel_h = self.cooler_info.height.max(128).min(480);

        self.cooler_drag_item = None;
        self.cooler_drag_bg = None;
        self.snap_guide_x = false;
        self.snap_guide_y = false;

        // Hit-test overlay items in reverse draw order (top-most wins)
        let mut hit: Option<(u32, f32, f32)> = None;
        if self.state.cooler.overlays_enabled {
            for item in self.state.cooler.overlays.iter().rev() {
                if !item.visible {
                    continue;
                }
                let (cx, cy, hw, hh) = overlay_item_norm_rect(
                    item,
                    panel_w,
                    panel_h,
                    &self.state.cooler,
                    &self.sensors,
                );
                if (nx - cx).abs() <= hw && (ny - cy).abs() <= hh {
                    hit = Some((item.id, nx - item.x, ny - item.y));
                    break;
                }
            }
        }

        if let Some((id, dx, dy)) = hit {
            self.select_cooler_item(Some(id));
            self.cooler_drag_item = Some((id, dx, dy));
            self.active_drag = Some(ActiveDrag::CoolerPreviewCanvas);
        } else if matches!(self.state.cooler.theme.as_str(), "custom" | "media") {
            self.selected_cooler_item = None;
            self.cooler_drag_bg = Some((
                nx,
                ny,
                self.state.cooler.media_pan_x,
                self.state.cooler.media_pan_y,
            ));
            self.active_drag = Some(ActiveDrag::CoolerPreviewCanvas);
        } else {
            self.selected_cooler_item = None;
        }
    }

    pub fn active_zone_key(&self) -> &'static str {
        if self.state.sync_all {
            "master"
        } else {
            self.selected_zone
        }
    }

    pub fn active_zone_config(&self) -> &ZoneConfig {
        if self.state.sync_all {
            &self.state.master_zone
        } else {
            match self.selected_zone {
                "zone1" => &self.state.zone1,
                "zone2" => &self.state.zone2,
                "gpu" => &self.state.gpu_zone,
                _ => &self.state.master_zone,
            }
        }
    }

    pub fn record_drag_bounds(&mut self, kind: ActiveDrag, bounds: Bounds<Pixels>) {
        self.drag_bounds.insert(kind.into(), bounds);
    }

    pub fn begin_drag(&mut self, kind: ActiveDrag, pos: Point<Pixels>) {
        self.active_drag = Some(kind);
        self.apply_drag_at(kind, pos);
    }

    fn apply_drag_at(&mut self, kind: ActiveDrag, pos: Point<Pixels>) {
        let Some(&bounds) = self.drag_bounds.get(&kind.into()) else {
            return;
        };
        let w = f32::from(bounds.size.width).max(1.0);
        let frac = ((f32::from(pos.x) - f32::from(bounds.origin.x)) / w).clamp(0.0, 1.0);
        let zk = self.active_zone_key().to_string();

        match kind {
            ActiveDrag::MbBrightness => {
                let pct = (frac * 100.0).round() as i32;
                self.engine.mutate_active_zone(&zk, |z| z.brightness = pct);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::GpuBrightness => {
                let pct = (frac * 100.0).round() as i32;
                self.engine.set_gpu_brightness(pct);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::Speed => {
                let speed = ((0.1 + frac * 4.9) * 10.0).round() / 10.0;
                self.engine.mutate_active_zone(&zk, |z| z.speed = speed);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::WaveWidth => {
                let ww = ((0.3 + frac * 3.7) * 10.0).round() / 10.0;
                self.engine.mutate_active_zone(&zk, |z| z.wave_width = ww);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::LedsPerFan => {
                let n = (6.0 + frac * 18.0).round() as i32;
                self.engine.mutate_active_zone(&zk, |z| z.leds_per_fan = n);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::CoolerPreviewCanvas => {
                let h = f32::from(bounds.size.height).max(1.0);
                let nx = ((f32::from(pos.x) - f32::from(bounds.origin.x)) / w).clamp(0.0, 1.0);
                let ny = ((f32::from(pos.y) - f32::from(bounds.origin.y)) / h).clamp(0.0, 1.0);
                if let Some((id, dx, dy)) = self.cooler_drag_item {
                    let mut tx = (nx - dx).clamp(0.04, 0.96);
                    let mut ty = (ny - dy).clamp(0.04, 0.96);
                    if (tx - 0.50).abs() < 0.018 {
                        tx = 0.50;
                        self.snap_guide_x = true;
                    } else {
                        self.snap_guide_x = false;
                    }
                    if (ty - 0.50).abs() < 0.018 {
                        ty = 0.50;
                        self.snap_guide_y = true;
                    } else {
                        self.snap_guide_y = false;
                    }
                    self.engine.mutate_cooler(false, |c| {
                        if let Some(item) = c.overlays.iter_mut().find(|o| o.id == id) {
                            item.x = tx;
                            item.y = ty;
                        }
                    });
                    self.state = self.engine.state_snapshot();
                } else if let Some((sx, sy, ox, oy)) = self.cooler_drag_bg {
                    let pan_x = (ox + (nx - sx) * 180.0).clamp(-100.0, 100.0);
                    let pan_y = (oy + (ny - sy) * 180.0).clamp(-100.0, 100.0);
                    self.engine.mutate_cooler(false, |c| {
                        c.media_pan_x = pan_x;
                        c.media_pan_y = pan_y;
                    });
                    self.state = self.engine.state_snapshot();
                }
            }
            ActiveDrag::CoolerItemSize(id) => {
                let sz = (1.0 + frac * 7.0).round() as u8;
                self.engine.mutate_cooler(false, |c| {
                    if let Some(item) = c.overlays.iter_mut().find(|o| o.id == id) {
                        item.size = sz.clamp(1, 8);
                    }
                });
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::ColorHue(i) => {
                let (s, v) = {
                    let c = &self.active_zone_config().palette.colors[i.min(5)];
                    let (_, s, v) = rgb_to_hsv(c.r, c.g, c.b);
                    (if s < 0.15 { 1.0 } else { s }, if v < 0.2 { 1.0 } else { v })
                };
                let (r, g, b) = hsv_to_rgb(frac * 360.0, s, v);
                self.apply_picked_color(i, r, g, b, false);
            }
            ActiveDrag::ColorSat(i) => {
                let (h, v) = {
                    let c = &self.active_zone_config().palette.colors[i.min(5)];
                    let (h, _, v) = rgb_to_hsv(c.r, c.g, c.b);
                    (h, if v < 0.2 { 1.0 } else { v })
                };
                let (r, g, b) = hsv_to_rgb(h, frac, v);
                self.apply_picked_color(i, r, g, b, false);
            }
            ActiveDrag::ColorR(i) => {
                let (g, b) = {
                    let c = &self.active_zone_config().palette.colors[i.min(5)];
                    (c.g, c.b)
                };
                self.apply_picked_color(i, frac, g, b, false);
            }
            ActiveDrag::ColorG(i) => {
                let (r, b) = {
                    let c = &self.active_zone_config().palette.colors[i.min(5)];
                    (c.r, c.b)
                };
                self.apply_picked_color(i, r, frac, b, false);
            }
            ActiveDrag::ColorB(i) => {
                let (r, g) = {
                    let c = &self.active_zone_config().palette.colors[i.min(5)];
                    (c.r, c.g)
                };
                self.apply_picked_color(i, r, g, frac, false);
            }
            ActiveDrag::CoolerBrightness => {
                let b = (5.0 + frac * 95.0).round() as u8;
                self.engine.mutate_cooler(false, |c| c.brightness = b);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::CoolerZoom => {
                let z = ((0.5 + frac * 2.5) * 20.0).round() / 20.0;
                self.engine.mutate_cooler(false, |c| c.media_zoom = z);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::CoolerPanX => {
                let p = (-100.0 + frac * 200.0).round();
                self.engine.mutate_cooler(false, |c| c.media_pan_x = p);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::CoolerPanY => {
                let p = (-100.0 + frac * 200.0).round();
                self.engine.mutate_cooler(false, |c| c.media_pan_y = p);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::CoolerDim => {
                let d = (frac * 85.0).round() as u8;
                self.engine.mutate_cooler(false, |c| c.media_dim = d);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::CoolerBlur => {
                let b = (frac * 16.0).round() as u8;
                self.engine.mutate_cooler(false, |c| c.media_blur = b);
                self.state = self.engine.state_snapshot();
            }
            ActiveDrag::Compass => {
                let cx_b = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
                let cy_b = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
                let dx = f32::from(pos.x) - cx_b;
                let dy = f32::from(pos.y) - cy_b;
                let deg = (dy.atan2(dx) * 180.0 / PI + 90.0).rem_euclid(360.0);
                self.engine.mutate_active_zone(&zk, |z| z.angle_degrees = deg);
                self.state = self.engine.state_snapshot();
            }
        }
    }

    fn end_drag(&mut self) {
        if self.active_drag.take().is_some() {
            self.cooler_drag_item = None;
            self.cooler_drag_bg = None;
            self.snap_guide_x = false;
            self.snap_guide_y = false;
            self.engine.save_config();
        }
    }

    fn handle_key_down(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(field) = self.focused_field else {
            return;
        };
        let key = ev.keystroke.key.as_str();
        let target = match field {
            TextField::CoolerItemText => &mut self.cooler_item_text_draft,
            TextField::CoolerThemeName => &mut self.cooler_theme_name_draft,
            TextField::ProfileName => &mut self.profile_name_draft,
        };

        match key {
            "backspace" => {
                target.pop();
                cx.notify();
            }
            "escape" => {
                self.focused_field = None;
                cx.notify();
            }
            "enter" => {
                match field {
                    TextField::CoolerItemText => {
                        if let Some(id) = self.selected_cooler_item {
                            let txt = self.cooler_item_text_draft.trim().to_string();
                            self.engine.mutate_cooler(true, |c| {
                                if let Some(item) = c.overlays.iter_mut().find(|o| o.id == id) {
                                    item.text = txt;
                                }
                            });
                        }
                    }
                    TextField::CoolerThemeName => {
                        let name = self.cooler_theme_name_draft.trim().to_string();
                        if !name.is_empty() {
                            self.engine.save_cooler_theme(&name);
                            self.cooler_theme_name_draft.clear();
                            self.status_banner = Some(format!("Saved cooler theme \"{name}\"."));
                        }
                    }
                    TextField::ProfileName => {
                        let name = self.profile_name_draft.trim().to_string();
                        if !name.is_empty() {
                            self.engine.save_profile(&name);
                            self.profile_name_draft.clear();
                            self.status_banner = Some(format!("Saved preset \"{name}\"."));
                        }
                    }
                }
                self.focused_field = None;
                self.refresh_state();
                cx.notify();
            }
            "space" => {
                if target.len() < 40 {
                    target.push(' ');
                    cx.notify();
                }
            }
            _ => {
                if !ev.keystroke.modifiers.control && !ev.keystroke.modifiers.alt {
                    if let Some(ch) = ev.keystroke.key_char.as_deref() {
                        if ch.chars().count() == 1 && target.len() < 40 {
                            target.push_str(ch);
                            cx.notify();
                        }
                    } else if key.chars().count() == 1 && target.len() < 40 {
                        if ev.keystroke.modifiers.shift {
                            target.push_str(&key.to_ascii_uppercase());
                        } else {
                            target.push_str(key);
                        }
                        cx.notify();
                    }
                }
            }
        }
    }

    fn sync_cooler_texture(&mut self, window: &mut Window) {
        if self.active_tab != AppTab::Cooler {
            return;
        }
        let next = {
            let guard = self.engine.latest_cooler_image.lock().unwrap();
            if guard.0 > self.last_cooler_gen {
                Some((guard.0, guard.1.clone()))
            } else {
                None
            }
        };
        if let Some((frame_gen, maybe_img)) = next {
            // CRITICAL: release previous DX11 texture atlas slot before replacing
            if let Some(old) = self.cooler_preview_image.take() {
                let _ = window.drop_image(old);
            }
            self.cooler_preview_image = maybe_img;
            self.last_cooler_gen = frame_gen;
        }
    }

    fn tick_frame_metrics(&mut self) {
        let now = Instant::now();
        self.frame_times.push_back(now);
        while let Some(&front) = self.frame_times.front() {
            if now.duration_since(front) > Duration::from_secs(1) {
                self.frame_times.pop_front();
            } else {
                break;
            }
        }
        self.ui_fps = self.frame_times.len() as f32;

        if now.duration_since(self.last_poll) >= Duration::from_millis(500) {
            self.telemetry = self.engine.telemetry();
            self.cooler_info = self.engine.cooler_info();
            self.sensors = self.engine.sensors_snapshot();
            self.last_poll = now;
        }

        if let Some(t) = self.banner_set_at
            && t.elapsed() >= Duration::from_secs(4)
        {
            self.status_banner = None;
            self.banner_set_at = None;
        }
    }
}

impl gpui::Render for RyzApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick_frame_metrics();
        self.sync_cooler_texture(window);

        // Sync Windows 10 rounded window region when viewport size or maximize state changes
        let vp = window.viewport_size();
        let is_max = window.is_maximized();
        let rgn_state = (
            f32::from(vp.width).round() as i32,
            f32::from(vp.height).round() as i32,
            is_max,
        );
        if self.last_rgn_state != Some(rgn_state) {
            self.last_rgn_state = Some(rgn_state);
            let hwnd = self.engine.main_hwnd.load(std::sync::atomic::Ordering::Relaxed);
            if hwnd != 0 {
                #[cfg(windows)]
                crate::apply_rounded_window_frame(hwnd, is_max);
            }
        }

        // Request next vsync frame continuously for silky 100+ FPS GPU animations & live previews
        window.request_animation_frame();

        let radius = if is_max { px(0.0) } else { px(14.0) };
        let tab_seq = self.tab_seq;
        let content = match self.active_tab {
            AppTab::Lighting => lighting_tab::render_lighting_tab(self, cx).into_any_element(),
            AppTab::Cooler => cooler_tab::render_cooler_tab(self, cx).into_any_element(),
            AppTab::Presets => presets_tab::render_presets_tab(self, cx).into_any_element(),
            AppTab::Preview => preview_tab::render_preview_tab(self, cx).into_any_element(),
            AppTab::Settings => settings_tab::render_settings_tab(self, cx).into_any_element(),
        };

        div()
            .id("ryz-root")
            .track_focus(&self.focus_handle)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .rounded(radius)
            .overflow_hidden()
            .bg(c_rgb(BG_OLED))
            .when(!is_max, |el| el.border_1().border_color(c_rgb(BORDER_ACTIVE)))
            .text_color(c_rgb(TEXT_PRIMARY))
            .font_family("JetBrains Mono")
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                this.handle_key_down(ev, cx);
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if let Some(kind) = this.active_drag {
                    this.apply_drag_at(kind, ev.position);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.end_drag();
                    cx.notify();
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.end_drag();
                    cx.notify();
                }),
            )
            // Custom frameless titlebar with native Win32 drag area
            .child(titlebar::render_titlebar(self, cx))
            // Main workspace: sidebar + scrollable animated tab content
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(sidebar::render_sidebar(self, cx))
                    .child(
                        div()
                            .id("main-scroll")
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_y_scroll()
                            .p_5()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .max_w(px(1080.0))
                                    .w_full()
                                    .when_some(self.status_banner.clone(), |el, msg| {
                                        el.child(
                                            div()
                                                .px_3()
                                                .py_2()
                                                .rounded(px(10.0))
                                                .bg(c_rgba(EMERALD, 30))
                                                .border_1()
                                                .border_color(c_rgba(EMERALD, 120))
                                                .text_xs()
                                                .text_color(c_rgb(EMERALD_BRIGHT))
                                                .child(msg),
                                        )
                                    })
                                    .child(
                                        div().child(content).with_animation(
                                            gpui::SharedString::from(format!("tab-anim-{tab_seq}")),
                                            Animation::new(Duration::from_millis(180))
                                                .with_easing(ease_out_quint()),
                                            |el, delta| {
                                                el.opacity(0.25 + delta * 0.75)
                                                    .pt(px((1.0 - delta) * 10.0))
                                            },
                                        ),
                                    ),
                            ),
                    ),
            )
            // Transparent edge & corner resize grips on Windows 10 when unmaximized
            .when(!is_max, |el| {
                el.child(
                    div()
                        .id("resize-left")
                        .absolute()
                        .left_0()
                        .top(px(12.0))
                        .bottom(px(12.0))
                        .w(px(5.0))
                        .cursor_ew_resize()
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.start_window_resize(ResizeEdge::Left);
                            cx.stop_propagation();
                        }),
                )
                .child(
                    div()
                        .id("resize-right")
                        .absolute()
                        .right_0()
                        .top(px(42.0))
                        .bottom(px(12.0))
                        .w(px(5.0))
                        .cursor_ew_resize()
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.start_window_resize(ResizeEdge::Right);
                            cx.stop_propagation();
                        }),
                )
                .child(
                    div()
                        .id("resize-bottom")
                        .absolute()
                        .bottom_0()
                        .left(px(12.0))
                        .right(px(12.0))
                        .h(px(5.0))
                        .cursor_ns_resize()
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.start_window_resize(ResizeEdge::Bottom);
                            cx.stop_propagation();
                        }),
                )
                .child(
                    div()
                        .id("resize-bl")
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .size(px(12.0))
                        .cursor_nesw_resize()
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.start_window_resize(ResizeEdge::BottomLeft);
                            cx.stop_propagation();
                        }),
                )
                .child(
                    div()
                        .id("resize-br")
                        .absolute()
                        .bottom_0()
                        .right_0()
                        .size(px(12.0))
                        .cursor_nwse_resize()
                        .on_mouse_down(MouseButton::Left, |_, window, cx| {
                            window.start_window_resize(ResizeEdge::BottomRight);
                            cx.stop_propagation();
                        }),
                )
            })
    }
}

