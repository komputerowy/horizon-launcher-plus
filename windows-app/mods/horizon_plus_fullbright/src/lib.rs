//! Pełna jasność — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Klawisz B przełącza ClientHost::set_fullbright.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_fullbright";
#[derive(Debug, Default)]
pub struct State { pub on: bool, pub applied: Option<bool> }
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.b")
            .label("key.horizon_plus_fullbright.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle(
            "start_on", "setting.horizon_plus_fullbright.start_on", false)
            .tooltip("setting.horizon_plus_fullbright.start_on.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "start_on" {
            if let Some(v) = host.setting_bool("start_on") { self.state().on = v; }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.consume_click(ID, "toggle") {
            let mut s = self.state();
            s.on = !s.on;
        }
        let want = self.state().on && host.on(ID);
        if self.state().applied != Some(want) {
            if host.set_fullbright(want) {
                self.state().applied = Some(want);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn id_is_stable() { assert_eq!(super::ID, "horizon_plus_fullbright"); }
}
