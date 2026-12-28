//! Auto-chodzenie — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration, MovementInputEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_auto_walk";
#[derive(Debug)]
pub struct State { pub with_sprint: bool, pub active: bool, }
impl Default for State {
    fn default() -> Self { Self { with_sprint: false, active: false, } }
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
            "with_sprint" => if let Some(v) = host.setting_bool("with_sprint") { s.with_sprint = v; },
            _ => {}
        }
    }
}

pub fn walk_input(forward: f32, with_sprint: bool) -> (f32, bool) {
    (forward.max(1.0), with_sprint)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.g")
            .label("key.horizon_plus_auto_walk.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("with_sprint", "setting.horizon_plus_auto_walk.with_sprint", false)
            .tooltip("setting.horizon_plus_auto_walk.with_sprint.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.on(ID) && host.consume_click(ID, "toggle") {
            let mut s = self.state();
            s.active = !s.active;
        }
    }
    fn movement_input(&self, host: &dyn ClientHost, event: &mut MovementInputEvent) {
        if host.on(ID) && self.state().active {
            let (forward, sprint) = walk_input(event.forward, self.state().with_sprint);
            event.forward = forward;
            event.forward_key = true;
            if sprint { event.sprint = true; }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_forward() {
        assert_eq!(walk_input(0.0, false), (1.0, false));
        assert_eq!(walk_input(0.0, true), (1.0, true));
        assert_eq!(walk_input(-1.0, false), (1.0, false));
    }
}
