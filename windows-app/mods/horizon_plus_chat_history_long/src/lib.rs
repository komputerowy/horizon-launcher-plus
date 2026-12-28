//! Dłuższa historia czatu — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ChatHistoryCapacityEvent, ClientHost, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_chat_history_long";
#[derive(Debug)]
pub struct State { pub lines: f64,  }
impl Default for State {
    fn default() -> Self { Self { lines: 1000.0,  } }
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
            "lines" => if let Some(v) = host.setting_f64("lines") { s.lines = v.clamp(100.0, 16384.0); },
            _ => {}
        }
    }
}

pub fn capacity(lines: f64, vanilla: u32) -> u32 {
    if !lines.is_finite() { return vanilla; }
    (lines.round() as i64).clamp(100, 16_384) as u32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("lines", "setting.horizon_plus_chat_history_long.lines", 100.0, 16384.0, 100.0, 1000.0)
            .tooltip("setting.horizon_plus_chat_history_long.lines.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn chat_history_capacity(&self, host: &dyn ClientHost, event: &mut ChatHistoryCapacityEvent) -> Option<u32> {
        if host.on(ID) { Some(capacity(self.state().lines, event.vanilla)) } else { None }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_clamped() {
        assert_eq!(capacity(1000.0, 100), 1000);
        assert_eq!(capacity(10.0, 100), 100);
        assert_eq!(capacity(999_999.0, 100), 16_384);
        assert_eq!(capacity(f64::NAN, 100), 100);
    }
}
