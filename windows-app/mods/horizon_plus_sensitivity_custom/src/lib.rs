//! Czułość myszy: własna — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{CalculatePlayerTurnEvent, ClientHost, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_sensitivity_custom";
#[derive(Debug)]
pub struct State { pub factor: f64,  }
impl Default for State {
    fn default() -> Self { Self { factor: 0.7,  } }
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
            "factor" => if let Some(v) = host.setting_f64("factor") { s.factor = v.clamp(0.05, 8.0); },
            _ => {}
        }
    }
}

pub fn scaled(base: f64, factor: f64) -> f64 {
    if !base.is_finite() || !factor.is_finite() { return base; }
    (base * factor.clamp(0.05, 8.0)).clamp(0.0, 4.0)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("factor", "setting.horizon_plus_sensitivity_custom.factor", 0.05, 8.0, 0.05, 0.7)
            .tooltip("setting.horizon_plus_sensitivity_custom.factor.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn calculate_player_turn(&self, host: &dyn ClientHost, event: &mut CalculatePlayerTurnEvent) {
        if host.on(ID) {
            event.mouse_sensitivity = scaled(event.mouse_sensitivity, self.state().factor);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitivity_scaled() {
        assert!((scaled(0.5, 0.7) - 0.35).abs() < 1e-9);
        assert_eq!(scaled(0.5, 1.0), 0.5);
        assert_eq!(scaled(0.5, f64::NAN), 0.5);
    }
}
