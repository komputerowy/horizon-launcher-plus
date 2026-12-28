//! Ukryj wiadomości systemowe czatu — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientChatReceivedEvent, ClientHost, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_chat_hide_system";
#[derive(Debug)]
pub struct State { pub keep_overlay: bool,  }
impl Default for State {
    fn default() -> Self { Self { keep_overlay: true,  } }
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
            "keep_overlay" => if let Some(v) = host.setting_bool("keep_overlay") { s.keep_overlay = v; },
            _ => {}
        }
    }
}

pub fn should_hide(system: bool, overlay: bool, keep_overlay: bool) -> bool {
    system && !(overlay && keep_overlay)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("keep_overlay", "setting.horizon_plus_chat_hide_system.keep_overlay", true)
            .tooltip("setting.horizon_plus_chat_hide_system.keep_overlay.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_chat_received(&self, host: &mut dyn ClientHost, event: &mut ClientChatReceivedEvent<'_>) -> Flow {
        if host.on(ID) && should_hide(event.system, event.overlay, self.state().keep_overlay) {
            Flow::Cancel
        } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_only_system() {
        assert!(should_hide(true, false, true));
        assert!(!should_hide(true, true, true));
        assert!(should_hide(true, true, false));
        assert!(!should_hide(false, false, false));
    }
}
