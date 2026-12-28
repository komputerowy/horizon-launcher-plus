//! Przechył kamery przy strafie — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{CameraRollEvent, ClientHost, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_strafe_tilt";
#[derive(Debug)]
pub struct State { pub angle: f64, pub current: f32, pub last_ms: u64, }
impl Default for State {
    fn default() -> Self { Self { angle: 4.0, current: 0.0, last_ms: 0, } }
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
            "angle" => if let Some(v) = host.setting_f64("angle") { s.angle = v.clamp(0.0, 30.0); },
            _ => {}
        }
    }
}

pub fn target_tilt(left: bool, right: bool, angle: f32) -> f32 {
    let a = if angle.is_finite() { angle.clamp(0.0, 30.0) } else { 0.0 };
    match (left, right) {
        (true, false) => -a,
        (false, true) => a,
        _ => 0.0,
    }
}
pub fn tilt_step(current: f32, target: f32, dt_ms: u64) -> f32 {
    let k = 1.0 - (-(dt_ms as f32) / 120.0).exp();
    current + (target - current) * k
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("angle", "setting.horizon_plus_strafe_tilt.angle", 0.0, 30.0, 0.5, 4.0)
            .tooltip("setting.horizon_plus_strafe_tilt.angle.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn camera_roll(&self, host: &dyn ClientHost, event: &mut CameraRollEvent) {
        let mut s = self.state();
        if !host.on(ID) { s.current = 0.0; s.last_ms = 0; return; }
        let left = host.mapping("key.left").ok().flatten().map(|m| m.down).unwrap_or(false);
        let right = host.mapping("key.right").ok().flatten().map(|m| m.down).unwrap_or(false);
        let now = host.millis();
        let dt = if s.last_ms == 0 { 16 } else { now.saturating_sub(s.last_ms).min(250) };
        s.last_ms = now;
        s.current = tilt_step(s.current, target_tilt(left, right, s.angle as f32), dt);
        event.roll += s.current;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilt_direction_and_smoothing() {
        assert_eq!(target_tilt(true, false, 4.0), -4.0);
        assert_eq!(target_tilt(false, true, 4.0), 4.0);
        assert_eq!(target_tilt(true, true, 4.0), 0.0);
        let v = tilt_step(0.0, 4.0, 16);
        assert!(v > 0.0 && v < 4.0);
    }
}
