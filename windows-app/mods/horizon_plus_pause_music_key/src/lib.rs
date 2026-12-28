//! Pauza muzyki klawiszem — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Klawisz do przypisania w Opcje > Sterowanie.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec, SoundSource};
pub const ID: &str = "horizon_plus_pause_music_key";
#[derive(Debug)]
pub struct State { pub paused: bool, pub start_applied: bool }
impl Default for State {
    fn default() -> Self { Self { paused: false, start_applied: false } }
}

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn next_paused(paused: bool) -> bool { !paused }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.unknown")
            .label("key.horizon_plus_pause_music_key.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle(
            "start_paused", "setting.horizon_plus_pause_music_key.start_paused", false)
            .tooltip("setting.horizon_plus_pause_music_key.start_paused.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        let _ = event;
        let _ = host;
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) {
            if self.state().paused {
                host.sound_source_pause(SoundSource::Music, false);
                self.state().paused = false;
            }
            return;
        }
        if !self.state().start_applied && host.playing() {
            self.state().start_applied = true;
            if host.setting_bool("start_paused").unwrap_or(false)
                && host.sound_source_pause(SoundSource::Music, true) {
                self.state().paused = true;
            }
        }
        if host.consume_click(ID, "toggle") {
            let paused = !self.state().paused;
            if host.sound_source_pause(SoundSource::Music, paused) {
                self.state().paused = paused;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert!(next_paused(false)); assert!(!next_paused(true)); }
}
