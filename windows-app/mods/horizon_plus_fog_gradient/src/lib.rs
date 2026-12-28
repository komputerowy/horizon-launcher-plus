//! Mgła z miękkim przejściem — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Preset hooka render_fog tylko dla mgły Atmospheric.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, RegistrationContext, Registrar,
    RenderFogEvent, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_fog_gradient";
pub const PRESET: f64 = 0.25;
#[derive(Debug)]
pub struct State { pub value: f64 }
impl Default for State { fn default() -> Self { Self { value: PRESET } } }

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn gradient_start(start: f32, end: f32, ratio: f32) -> f32 {
    if !start.is_finite() || !end.is_finite() || !ratio.is_finite() || end <= 0.0 {
        return start;
    }
    start.min(end * ratio.clamp(0.05, 0.9))
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "value", "setting.horizon_plus_fog_gradient.value", 0.05, 0.9, 0.05, PRESET)
            .tooltip("setting.horizon_plus_fog_gradient.value.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "value" {
            if let Some(v) = host.setting_f64("value") {
                self.state().value = v.clamp(0.05, 0.9);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if let Some(v) = host.setting_f64("value") {
            self.state().value = v.clamp(0.05, 0.9);
        }
    }
    fn render_fog(&self, host: &dyn ClientHost, event: &mut RenderFogEvent<'_>) {
        if !host.on(ID) { return; }
        if !matches!(event.fog_type, mod_api::client::fog::FogType::Atmospheric) { return; }
        let ratio = self.state().value as f32;
        let fog = &mut *event.fog;
        fog.environmental_start = gradient_start(fog.environmental_start, fog.environmental_end, ratio);
        fog.render_distance_start = gradient_start(fog.render_distance_start, fog.render_distance_end, ratio);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(gradient_start(90.0, 100.0, 0.25), 25.0); assert_eq!(gradient_start(10.0, 100.0, 0.25), 10.0); }
}
