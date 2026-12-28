//! Mgła: własny kolor — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ComputeFogColorEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_fog_color_custom";
#[derive(Debug)]
pub struct State { pub color: u32, pub strength: f64, pub current: Option<[f32; 3]>, pub last_ms: u64, }
impl Default for State {
    fn default() -> Self { Self { color: 0x8a5cff, strength: 0.85, current: None, last_ms: 0, } }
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
            "strength" => if let Some(v) = host.setting_f64("strength") { s.strength = v.clamp(0.0, 1.0); },
            _ => {}
        }
    }
}

pub fn rgb_of(color: u32) -> [f32; 3] {
    [((color >> 16) & 0xFF) as f32 / 255.0,
     ((color >> 8) & 0xFF) as f32 / 255.0,
     (color & 0xFF) as f32 / 255.0]
}
pub fn blend(vanilla: [f32; 3], preset: [f32; 3], strength: f32) -> [f32; 3] {
    let k = if strength.is_finite() { strength.clamp(0.0, 1.0) } else { 0.0 };
    [0, 1, 2].map(|i| (vanilla[i] + (preset[i] - vanilla[i]) * k).clamp(0.0, 1.0))
}
pub fn smooth_rgb(current: [f32; 3], target: [f32; 3], dt_ms: u64) -> [f32; 3] {
    let k = 1.0 - (-(dt_ms as f32) / 500.0).exp();
    [0, 1, 2].map(|i| current[i] + (target[i] - current[i]) * k)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::color("color", "setting.horizon_plus_fog_color_custom.color", 0x8a5cff)
            .tooltip("setting.horizon_plus_fog_color_custom.color.tooltip"));
        let _ = r.register_setting(SettingSpec::range("strength", "setting.horizon_plus_fog_color_custom.strength", 0.0, 1.0, 0.05, 0.85)
            .tooltip("setting.horizon_plus_fog_color_custom.strength.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn compute_fog_color(&self, host: &dyn ClientHost, event: &mut ComputeFogColorEvent<'_>) {
        let mut s = self.state();
        if !host.on(ID) { s.current = None; s.last_ms = 0; return; }
        let now = host.millis();
        let dt = if s.last_ms == 0 { 16 } else { now.saturating_sub(s.last_ms).min(250) };
        s.last_ms = now;
        let target = blend(*event.rgb, rgb_of(s.color), s.strength as f32);
        let current = s.current.unwrap_or(*event.rgb);
        let next = smooth_rgb(current, target, dt);
        s.current = Some(next);
        *event.rgb = next;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_fog_color() {
        assert_eq!(rgb_of(0xFF0000), [1.0, 0.0, 0.0]);
        assert_eq!(blend([0.0; 3], [1.0; 3], 0.5), [0.5; 3]);
        let v = smooth_rgb([0.0; 3], [1.0; 3], 16);
        assert!(v[0] > 0.0 && v[0] < 0.2);
    }
}
