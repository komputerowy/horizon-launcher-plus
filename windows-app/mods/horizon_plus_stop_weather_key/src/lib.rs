//! Ucisz pogodę klawiszem — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Klawisz do przypisania w Opcje > Sterowanie.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec, SoundSource};
pub const ID: &str = "horizon_plus_stop_weather_key";
#[derive(Debug)]
pub struct State { pub stopped: u32 }
impl Default for State {
    fn default() -> Self { Self { stopped: 0 } }
}

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn sources(also_ambient: bool) -> usize { if also_ambient { 2 } else { 1 } }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.unknown")
            .label("key.horizon_plus_stop_weather_key.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle(
            "also_ambient", "setting.horizon_plus_stop_weather_key.also_ambient", false)
            .tooltip("setting.horizon_plus_stop_weather_key.also_ambient.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        let _ = event;
        let _ = host;
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) { return; }
        if host.consume_click(ID, "toggle") {
            if host.sound_source_stop(SoundSource::Weather) {
                self.state().stopped += 1;
            }
            if host.setting_bool("also_ambient").unwrap_or(false) {
                host.sound_source_stop(SoundSource::Ambient);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(sources(false), 1); assert_eq!(sources(true), 2); }
}
