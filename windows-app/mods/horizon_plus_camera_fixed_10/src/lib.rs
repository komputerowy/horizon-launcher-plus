//! Kamera F5 na 10 bloków — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Preset hooka camera_distance (kamera F5).
use std::sync::Mutex;
use mod_api::{CameraDistanceEvent, ClientHost, ClientTickPostEvent, Hooks,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_camera_fixed_10";
pub const PRESET: f64 = 10.0;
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

pub fn apply(_distance: f32, value: f64) -> f32 {
    if !value.is_finite() { return _distance; }
    value.clamp(1.0, 64.0) as f32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "value", "setting.horizon_plus_camera_fixed_10.value", 2.0, 64.0, 0.5, PRESET)
            .tooltip("setting.horizon_plus_camera_fixed_10.value.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "value" {
            if let Some(v) = host.setting_f64("value") {
                self.state().value = v.clamp(2.0, 64.0);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if let Some(v) = host.setting_f64("value") {
            self.state().value = v.clamp(2.0, 64.0);
        }
    }
    fn camera_distance(&self, host: &dyn ClientHost, event: &mut CameraDistanceEvent<'_>) {
        if host.on(ID) {
            event.distance = apply(event.distance, self.state().value);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(apply(4.0, 10.0), 10.0); assert_eq!(apply(4.0, 1000.0), 64.0); }
}
