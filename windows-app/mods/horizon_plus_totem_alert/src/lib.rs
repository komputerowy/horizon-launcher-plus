//! Alert totemu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Komunikat na czacie i dźwięk, gdy totem nieśmiertelności uratuje ci życie.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, EntityEventReceivedEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_totem_alert";
#[derive(Debug)]
pub struct State { pub chat: bool, pub sound: bool }
impl Default for State {
    fn default() -> Self { Self { chat: true, sound: true } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_bool("chat") { s.chat = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("chat", "setting.horizon_plus_totem_alert.chat", true)
            .tooltip("setting.horizon_plus_totem_alert.chat.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_totem_alert.sound", true)
            .tooltip("setting.horizon_plus_totem_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);

    }
    fn entity_event_received(&self, host: &mut dyn ClientHost, event: &mut EntityEventReceivedEvent) {
        if !host.on(ID) || !is_totem_event(event.event) { return; }
        let Some(player) = host.local_player() else { return };
        if event.entity != player.entity() { return; }
        if self.state().chat {
            let _ = host.chat_line(Text::literal("Totem cię uratował!"));
        }
        if self.state().sound {
            host.play_local_sound(&SoundPlay::ui("minecraft:item.totem.use"), 0);
        }
    }
}

pub fn is_totem_event(event: u8) -> bool {
    event == 35
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn totem_logic() {
        assert!(is_totem_event(35));
        assert!(!is_totem_event(3));
        assert!(!is_totem_event(2));
    }
}

