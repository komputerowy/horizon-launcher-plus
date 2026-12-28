//! Płynne rozglądanie — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Flow, Hooks, PlayerTurnEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_smooth_turn";
#[derive(Debug)]
pub struct State { pub strength: f64, pub carry_x: f64, pub carry_y: f64, }
impl Default for State {
    fn default() -> Self { Self { strength: 0.5, carry_x: 0.0, carry_y: 0.0, } }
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
            "strength" => if let Some(v) = host.setting_f64("strength") { s.strength = v.clamp(0.0, 0.95); },
            _ => {}
        }
    }
}

pub fn smooth_step(input: f64, carry: f64, strength: f64) -> (f64, f64) {
    if !input.is_finite() || !carry.is_finite() { return (input, 0.0); }
    let k = if strength.is_finite() { strength.clamp(0.0, 0.95) } else { 0.0 };
    let total = input + carry;
    let applied = total * (1.0 - k);
    (applied, total - applied)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("strength", "setting.horizon_plus_smooth_turn.strength", 0.0, 0.95, 0.05, 0.5)
            .tooltip("setting.horizon_plus_smooth_turn.strength.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn player_turn(&self, host: &dyn ClientHost, event: &mut PlayerTurnEvent) -> Flow {
        if !host.on(ID) { return Flow::Continue; }
        let mut s = self.state();
        let (xo, carry_x) = smooth_step(event.xo, s.carry_x, s.strength);
        let (yo, carry_y) = smooth_step(event.yo, s.carry_y, s.strength);
        s.carry_x = carry_x;
        s.carry_y = carry_y;
        event.xo = xo;
        event.yo = yo;
        Flow::Continue
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smoothing_carries_remainder() {
        let (applied, carry) = smooth_step(100.0, 0.0, 0.5);
        assert_eq!(applied, 50.0);
        assert_eq!(carry, 50.0);
        let (applied2, carry2) = smooth_step(0.0, carry, 0.5);
        assert_eq!(applied2, 25.0);
        assert_eq!(carry2, 25.0);
        assert_eq!(smooth_step(10.0, 0.0, 0.0), (10.0, 0.0));
    }
}
