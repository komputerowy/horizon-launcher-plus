//! Filtr linków na czacie — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientChatReceivedEvent, ClientHost, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_chat_filter_links";
#[derive(Debug)]
pub struct State { pub filter_system: bool,  }
impl Default for State {
    fn default() -> Self { Self { filter_system: false,  } }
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
            "filter_system" => if let Some(v) = host.setting_bool("filter_system") { s.filter_system = v; },
            _ => {}
        }
    }
}

pub fn contains_link(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    t.contains("http://") || t.contains("https://") || t.contains("www.")
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("filter_system", "setting.horizon_plus_chat_filter_links.filter_system", false)
            .tooltip("setting.horizon_plus_chat_filter_links.filter_system.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_chat_received(&self, host: &mut dyn ClientHost, event: &mut ClientChatReceivedEvent<'_>) -> Flow {
        if !host.on(ID) { return Flow::Continue; }
        if event.system && !self.state().filter_system { return Flow::Continue; }
        let text = host.text_string(event.message).unwrap_or_default();
        if contains_link(&text) { Flow::Cancel } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_detection() {
        assert!(contains_link("zobacz https://example.com"));
        assert!(contains_link("WWW.EXAMPLE.COM"));
        assert!(!contains_link("zwykla wiadomosc gracza"));
    }
}
