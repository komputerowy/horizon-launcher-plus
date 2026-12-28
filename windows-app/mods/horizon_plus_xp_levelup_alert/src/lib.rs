//! Alert awansu poziomu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Komunikat nad paskiem i dźwięk przy zdobyciu nowego poziomu doświadczenia.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_xp_levelup_alert";
#[derive(Debug)]
pub struct State { pub sound: bool, pub prev_level: i32 }
impl Default for State {
    fn default() -> Self { Self { sound: true, prev_level: -1 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_xp_levelup_alert.sound", true)
            .tooltip("setting.horizon_plus_xp_levelup_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut alert = None;
        if let Some(player) = host.local_player() {
            if let Some(xp) = player.experience(host) {
                let mut s = self.state();
                if level_up(s.prev_level, xp.level) {
                    alert = Some((xp.level, s.sound));
                }
                s.prev_level = xp.level;
            }
        }
        if let Some((level, sound)) = alert {
            let _ = host.show_action_bar(Text::literal(format!("Nowy poziom: {level}!")));
            if sound { host.play_local_sound(&SoundPlay::ui("minecraft:entity.player.levelup"), 0); }
        }
    }
}

pub fn level_up(prev: i32, now: i32) -> bool {
    prev >= 0 && now > prev
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn levelup_logic() {
        assert!(level_up(29, 30));
        assert!(!level_up(30, 30));
        assert!(!level_up(-1, 30));
        assert!(!level_up(30, 5));
    }
}

