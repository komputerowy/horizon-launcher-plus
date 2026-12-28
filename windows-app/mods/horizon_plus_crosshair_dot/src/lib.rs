//! Celownik: kropka — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Flow, GuiLayerPreEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_crosshair_dot";
#[derive(Debug)]
pub struct State { pub color: u32, pub size_px: f64,  }
impl Default for State {
    fn default() -> Self { Self { color: 0xffffff, size_px: 3.0,  } }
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
            "size_px" => if let Some(v) = host.setting_f64("size_px") { s.size_px = v.clamp(1.0, 15.0); },
            _ => {}
        }
    }
}

pub fn dot_size(size_px: f64) -> f32 {
    if size_px.is_finite() { (size_px as f32).clamp(1.0, 15.0) } else { 3.0 }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::color("color", "setting.horizon_plus_crosshair_dot.color", 0xffffff)
            .tooltip("setting.horizon_plus_crosshair_dot.color.tooltip"));
        let _ = r.register_setting(SettingSpec::range("size_px", "setting.horizon_plus_crosshair_dot.size_px", 1.0, 15.0, 1.0, 3.0)
            .tooltip("setting.horizon_plus_crosshair_dot.size_px.tooltip"));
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
        let d = dot_size(s.size_px);
        event.batch.fill([(size[0] - d) / 2.0, (size[1] - d) / 2.0, d, d],
            0xFF00_0000 | (s.color & 0xFF_FFFF));
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_sizes() {
        assert_eq!(dot_size(3.0), 3.0);
        assert_eq!(dot_size(0.0), 1.0);
        assert_eq!(dot_size(99.0), 15.0);
        assert_eq!(dot_size(f64::NAN), 3.0);
    }
}
