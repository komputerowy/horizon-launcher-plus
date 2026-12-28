//! FOV 110° (szerokie) — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Preset hooka compute_fov; zoom dalej działa.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, ComputeFovEvent, Hooks,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_fov_110";
pub const PRESET: f64 = 110.0;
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

pub fn apply(degrees: f32, base_fov: f32, value: f64) -> f32 {
    if !degrees.is_finite() || !value.is_finite() { return degrees; }
    // Zoom (dużo mniejsze FOV niż bazowe) przechodzi bez zmian.
    if base_fov.is_finite() && degrees < base_fov - 5.0 { return degrees; }
    value.clamp(30.0, 120.0) as f32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "value", "setting.horizon_plus_fov_110.value", 90.0, 120.0, 1.0, PRESET)
            .tooltip("setting.horizon_plus_fov_110.value.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "value" {
            if let Some(v) = host.setting_f64("value") {
                self.state().value = v.clamp(90.0, 120.0);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if let Some(v) = host.setting_f64("value") {
            self.state().value = v.clamp(90.0, 120.0);
        }
    }
    fn compute_fov(&self, host: &dyn ClientHost, event: &mut ComputeFovEvent) {
        if host.on(ID) {
            event.degrees = apply(event.degrees, host.graphics_options().fov, self.state().value);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(apply(75.0, 75.0, 110.0), 110.0); assert_eq!(apply(20.0, 75.0, 110.0), 20.0); }
}
