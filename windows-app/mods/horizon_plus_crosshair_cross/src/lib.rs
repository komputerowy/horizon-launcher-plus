//! Celownik: krzyż — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Flow, GuiLayerPreEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_crosshair_cross";
#[derive(Debug)]
pub struct State { pub color: u32, pub arm_px: f64, pub gap_px: f64,  }
impl Default for State {
    fn default() -> Self { Self { color: 0xffffff, arm_px: 6.0, gap_px: 3.0,  } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn apply_setting(&self, host: &mut dyn ClientHost, event: &SettingChangedEvent<'_>) {
        if event.mod_id != ID { return; }
        let mut s = self.state();
        match event.key {
            "color" => if let Some(v) = host.setting_color("color") { s.color = v & 0xFF_FFFF; },
            "arm_px" => if let Some(v) = host.setting_f64("arm_px") { s.arm_px = v.clamp(1.0, 30.0); },
            "gap_px" => if let Some(v) = host.setting_f64("gap_px") { s.gap_px = v.clamp(0.0, 20.0); },
            _ => {}
        }
    }
}

pub fn arm_len(arm_px: f64) -> f32 {
    if arm_px.is_finite() { (arm_px as f32).clamp(1.0, 30.0) } else { 6.0 }
}
pub fn gap_px(gap: f64) -> f32 {
    if gap.is_finite() { (gap as f32).clamp(0.0, 20.0) } else { 3.0 }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::color("color", "setting.horizon_plus_crosshair_cross.color", 0xffffff)
            .tooltip("setting.horizon_plus_crosshair_cross.color.tooltip"));
        let _ = r.register_setting(SettingSpec::range("arm_px", "setting.horizon_plus_crosshair_cross.arm_px", 1.0, 30.0, 1.0, 6.0)
            .tooltip("setting.horizon_plus_crosshair_cross.arm_px.tooltip"));
        let _ = r.register_setting(SettingSpec::range("gap_px", "setting.horizon_plus_crosshair_cross.gap_px", 0.0, 20.0, 1.0, 3.0)
            .tooltip("setting.horizon_plus_crosshair_cross.gap_px.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn gui_layer_pre(&self, host: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        if host.on(ID) && event.layer == "minecraft:crosshair" { Flow::Cancel } else { Flow::Continue }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let s = self.state();
        let size = event.batch.size();
        let (cx, cy) = (size[0] / 2.0, size[1] / 2.0);
        let arm = arm_len(s.arm_px);
        let gap = gap_px(s.gap_px);
        let color = 0xFF00_0000 | (s.color & 0xFF_FFFF);
        event.batch.fill([cx - gap - arm, cy - 0.5, arm, 1.0], color);
        event.batch.fill([cx + gap, cy - 0.5, arm, 1.0], color);
        event.batch.fill([cx - 0.5, cy - gap - arm, 1.0, arm], color);
        event.batch.fill([cx - 0.5, cy + gap, 1.0, arm], color);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_geometry() {
        assert_eq!(arm_len(6.0), 6.0);
        assert_eq!(arm_len(100.0), 30.0);
        assert_eq!(gap_px(-1.0), 0.0);
        assert_eq!(gap_px(f64::NAN), 3.0);
    }
}
