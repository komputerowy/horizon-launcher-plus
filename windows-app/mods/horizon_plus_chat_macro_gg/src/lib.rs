//! Makro czatu: gg — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_chat_macro_gg";
#[derive(Debug)]
pub struct State { pub exclaim: bool,  }
impl Default for State {
    fn default() -> Self { Self { exclaim: false,  } }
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
            "exclaim" => if let Some(v) = host.setting_bool("exclaim") { s.exclaim = v; },
            _ => {}
        }
    }
}

pub fn macro_message(exclaim: bool) -> &'static str { if exclaim { "gg!" } else { "gg" } }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("send", "key.keyboard.unknown")
            .label("key.horizon_plus_chat_macro_gg.send").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("exclaim", "setting.horizon_plus_chat_macro_gg.exclaim", false)
            .tooltip("setting.horizon_plus_chat_macro_gg.exclaim.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.on(ID) && host.playing() && host.consume_click(ID, "send") {
            let _ = host.send_chat(macro_message(self.state().exclaim));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macro_text() {
        assert_eq!(macro_message(false), "gg");
        assert_eq!(macro_message(true), "gg!");
    }
}
