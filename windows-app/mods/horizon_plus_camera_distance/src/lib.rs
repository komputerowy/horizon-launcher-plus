//! Dalsza kamera — mod biblioteki Horizon Launcher Plus
//! (implementacja własna, publiczne API). Hook camera_distance mnoży
//! dystans kamery trzeciej osoby.
use std::sync::Mutex;
use mod_api::{CameraDistanceEvent, ClientHost, Hooks, RegistrationContext, Registrar,
    SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_camera_distance";
#[derive(Debug)]
pub struct State { pub multiplier: f64 }
impl Default for State { fn default() -> Self { Self { multiplier: 1.5 } } }
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
pub fn scaled_distance(distance: f32, multiplier: f64) -> f32 {
    if !distance.is_finite() || !multiplier.is_finite() { return distance; }
    (distance as f64 * multiplier.clamp(0.5, 4.0)).clamp(0.0, 1024.0) as f32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "multiplier", "setting.horizon_plus_camera_distance.multiplier", 0.5, 4.0, 0.1, 1.5)
            .tooltip("setting.horizon_plus_camera_distance.multiplier.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "multiplier" {
            if let Some(v) = host.setting_f64("multiplier") {
                self.state().multiplier = v.clamp(0.5, 4.0);
            }
        }
    }
    fn camera_distance(&self, host: &dyn ClientHost, event: &mut CameraDistanceEvent<'_>) {
        if host.on(ID) {
            event.distance = scaled_distance(event.distance, self.state().multiplier);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scaling() {
        assert_eq!(scaled_distance(4.0, 1.5), 6.0);
        assert_eq!(scaled_distance(4.0, 100.0), 16.0);
        assert_eq!(scaled_distance(f32::NAN, 1.5).is_nan(), true);
    }
}
