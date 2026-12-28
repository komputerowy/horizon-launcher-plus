//! Kamera kinowa — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{CalculatePlayerTurnEvent, ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_cinematic_camera";
#[derive(Debug)]
pub struct State { pub start_active: bool, pub active: bool, pub synced: bool, }
impl Default for State {
    fn default() -> Self { Self { start_active: false, active: false, synced: false, } }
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
            "start_active" => if let Some(v) = host.setting_bool("start_active") { s.start_active = v; },
            _ => {}
        }
    }
}

pub fn cinematic_value(active: bool, vanilla: bool) -> bool { active || vanilla }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.unknown")
            .label("key.horizon_plus_cinematic_camera.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("start_active", "setting.horizon_plus_cinematic_camera.start_active", false)
            .tooltip("setting.horizon_plus_cinematic_camera.start_active.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) { return; }
        {
            let mut s = self.state();
            if !s.synced { s.synced = true; s.active = s.start_active; }
        }
        if host.consume_click(ID, "toggle") {
            let mut s = self.state();
            s.active = !s.active;
        }
    }
    fn calculate_player_turn(&self, host: &dyn ClientHost, event: &mut CalculatePlayerTurnEvent) {
        if host.on(ID) && self.state().active {
            event.cinematic_camera_enabled = cinematic_value(true, event.cinematic_camera_enabled);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cinematic_on() {
        assert!(cinematic_value(true, false));
        assert!(!cinematic_value(false, false));
        assert!(cinematic_value(false, true));
    }
}
