//! Blokada wyrzucania (Q) — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Flow, Hooks, KeyMappingPreEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_drop_lock";
#[derive(Debug)]
pub struct State { pub double_press: bool, pub window_ms: f64, pub last_press_ms: u64, }
impl Default for State {
    fn default() -> Self { Self { double_press: true, window_ms: 400.0, last_press_ms: 0, } }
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
            "double_press" => if let Some(v) = host.setting_bool("double_press") { s.double_press = v; },
            "window_ms" => if let Some(v) = host.setting_f64("window_ms") { s.window_ms = v.clamp(100.0, 1500.0); },
            _ => {}
        }
    }
}

pub fn double_press_allows(last_press_ms: u64, now_ms: u64, window_ms: u64) -> bool {
    last_press_ms != 0 && now_ms.saturating_sub(last_press_ms) <= window_ms.max(50)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("double_press", "setting.horizon_plus_drop_lock.double_press", true)
            .tooltip("setting.horizon_plus_drop_lock.double_press.tooltip"));
        let _ = r.register_setting(SettingSpec::range("window_ms", "setting.horizon_plus_drop_lock.window_ms", 100.0, 1500.0, 50.0, 400.0)
            .tooltip("setting.horizon_plus_drop_lock.window_ms.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn key_mapping_pre(&self, host: &mut dyn ClientHost, event: &mut KeyMappingPreEvent<'_>) -> Flow {
        if !host.on(ID) || event.mapping != "key.drop" || !event.pressed { return Flow::Continue; }
        let mut s = self.state();
        if !s.double_press { return Flow::Cancel; }
        let now = host.millis();
        let allow = double_press_allows(s.last_press_ms, now, s.window_ms as u64);
        s.last_press_ms = if allow { 0 } else { now };
        if allow { Flow::Continue } else { Flow::Cancel }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn double_q_window() {
        assert!(double_press_allows(1000, 1300, 400));
        assert!(!double_press_allows(1000, 2000, 400));
        assert!(!double_press_allows(0, 1000, 400));
    }
}
