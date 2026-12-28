//! Bez deszczu i śniegu — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SkyEnvironmentEvent};
pub const ID: &str = "horizon_plus_no_rain";
#[derive(Debug)]
pub struct State { pub clear: bool, pub rain: Option<f32>, pub thunder: Option<f32>, pub last_ms: u64, }
impl Default for State {
    fn default() -> Self { Self { clear: true, rain: None, thunder: None, last_ms: 0, } }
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
            "clear" => if let Some(v) = host.setting_bool("clear") { s.clear = v; },
            _ => {}
        }
    }
}

pub fn smooth(current: f32, target: f32, dt_ms: u64) -> f32 {
    if !current.is_finite() { return target.clamp(0.0, 1.0); }
    let k = 1.0 - (-(dt_ms as f32) / 600.0).exp();
    (current + (target - current) * k).clamp(0.0, 1.0)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("clear", "setting.horizon_plus_no_rain.clear", true)
            .tooltip("setting.horizon_plus_no_rain.clear.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn sky_environment(&self, host: &dyn ClientHost, event: &mut SkyEnvironmentEvent) {
        let mut s = self.state();
        if !host.on(ID) { s.rain = None; s.thunder = None; s.last_ms = 0; return; }
        let now = host.millis();
        let dt = if s.last_ms == 0 { 16 } else { now.saturating_sub(s.last_ms).min(250) };
        s.last_ms = now;
        let target = if s.clear { 0.0 } else { 1.0 };
        let rain = smooth(s.rain.unwrap_or(event.rain), event.rain * target, dt);
        let thunder = smooth(s.thunder.unwrap_or(event.thunder), event.thunder * target, dt);
        s.rain = Some(rain);
        s.thunder = Some(thunder);
        event.rain = rain;
        event.thunder = thunder;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_fades_smoothly() {
        let v = smooth(1.0, 0.0, 16);
        assert!(v < 1.0 && v > 0.9);
        assert!(smooth(1.0, 0.0, 10_000) < 0.01);
        assert_eq!(smooth(f32::NAN, 0.5, 16), 0.5);
    }
}
