//! Toggle sprint — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Hook movement_input: sprint przy ruchu w przód.
use mod_api::{ClientHost, Hooks, MovementInputEvent, RegistrationContext, Registrar,
    SettingChangedEvent, SettingSpec};
use std::sync::Mutex;
pub const ID: &str = "horizon_plus_toggle_sprint";
#[derive(Debug)]
pub struct State { pub only_forward: bool }
impl Default for State { fn default() -> Self { Self { only_forward: true } } }
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
pub fn want_sprint(forward: f32, forward_key: bool, sneak: bool, only_forward: bool) -> bool {
    !sneak && (!only_forward || forward > 0.0 || forward_key)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle(
            "only_forward", "setting.horizon_plus_toggle_sprint.only_forward", true)
            .tooltip("setting.horizon_plus_toggle_sprint.only_forward.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "only_forward" {
            if let Some(v) = host.setting_bool("only_forward") { self.state().only_forward = v; }
        }
    }
    fn movement_input(&self, host: &dyn ClientHost, event: &mut MovementInputEvent) {
        if host.on(ID) && want_sprint(event.forward, event.forward_key, event.sneak, self.state().only_forward) {
            event.sprint = true;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sprint_logic() {
        assert!(want_sprint(1.0, false, false, true));
        assert!(!want_sprint(0.0, false, false, true));
        assert!(want_sprint(0.0, true, false, true));
        assert!(!want_sprint(1.0, true, true, true));
        assert!(want_sprint(0.0, false, false, false));
    }
}
