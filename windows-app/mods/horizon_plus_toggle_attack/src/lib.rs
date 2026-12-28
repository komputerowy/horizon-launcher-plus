//! Toggle ataku — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_toggle_attack";
#[derive(Debug)]
pub struct State { pub confirm: bool, pub active: bool, }
impl Default for State {
    fn default() -> Self { Self { confirm: true, active: false, } }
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
            "confirm" => if let Some(v) = host.setting_bool("confirm") { s.confirm = v; },
            _ => {}
        }
    }
}

pub fn attack_held(active: bool, enabled: bool) -> bool { active && enabled }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.unknown")
            .label("key.horizon_plus_toggle_attack.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("confirm", "setting.horizon_plus_toggle_attack.confirm", true)
            .tooltip("setting.horizon_plus_toggle_attack.confirm.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) {
            if self.state().active { self.state().active = false; let _ = host.set_mapping_down("key.attack", false); }
            return;
        }
        if host.consume_click(ID, "toggle") && self.state().confirm {
            let mut s = self.state();
            s.active = !s.active;
            let active = s.active;
            drop(s);
            let _ = host.set_mapping_down("key.attack", active);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attack_toggle_state() {
        assert!(attack_held(true, true));
        assert!(!attack_held(true, false));
        assert!(!attack_held(false, true));
    }
}
