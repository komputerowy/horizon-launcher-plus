//! Zawsze południe — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SkyEnvironmentEvent};
pub const ID: &str = "horizon_plus_always_noon";
#[derive(Debug)]
pub struct State { pub enabled: bool, pub shown: Option<f64>, pub last_ms: u64, }
impl Default for State {
    fn default() -> Self { Self { enabled: true, shown: None, last_ms: 0, } }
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
            "enabled" => if let Some(v) = host.setting_bool("enabled") { s.enabled = v; },
            _ => {}
        }
    }
}

pub const TARGET: i64 = 6000;
pub fn step_toward(current: f64, target: f64, dt_ms: u64) -> f64 {
    if !current.is_finite() { return target; }
    let day = (current / 24_000.0).floor() * 24_000.0;
    let mut goal = day + target;
    if goal - current > 12_000.0 { goal -= 24_000.0; }
    if current - goal > 12_000.0 { goal += 24_000.0; }
    let max_step = 4.0 * dt_ms as f64;
    current + (goal - current).clamp(-max_step, max_step)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enabled", "setting.horizon_plus_always_noon.enabled", true)
            .tooltip("setting.horizon_plus_always_noon.enabled.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn sky_environment(&self, host: &dyn ClientHost, event: &mut SkyEnvironmentEvent) {
        let mut s = self.state();
        if !host.on(ID) || !s.enabled { s.shown = None; s.last_ms = 0; return; }
        let now = host.millis();
        let dt = if s.last_ms == 0 { 16 } else { now.saturating_sub(s.last_ms).min(250) };
        s.last_ms = now;
        let current = s.shown.unwrap_or(event.day_time as f64);
        let next = step_toward(current, TARGET as f64, dt);
        s.shown = Some(next);
        event.day_time = next.round() as i64;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_moves_smoothly() {
        let v = step_toward(0.0, TARGET as f64, 16);
        assert!(v != 0.0 && v.abs() <= 64.0);
        assert_eq!(step_toward(TARGET as f64, TARGET as f64, 16), TARGET as f64);
        assert_eq!(step_toward(f64::NAN, TARGET as f64, 16), TARGET as f64);
    }
}
