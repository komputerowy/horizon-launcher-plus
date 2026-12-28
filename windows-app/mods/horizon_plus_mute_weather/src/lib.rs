//! Wycisz pogodę — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, LoopContext, PlaySoundEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_mute_weather";
#[derive(Debug)]
pub struct State { pub enabled: bool, pub volume: f64, pub host_on: bool, }
impl Default for State {
    fn default() -> Self { Self { enabled: true, volume: 0.0, host_on: true, } }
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
            "enabled" => if let Some(v) = host.setting_bool("enabled") { s.enabled = v; },
            "volume" => if let Some(v) = host.setting_f64("volume") { s.volume = v.clamp(0.0, 1.0); },
            _ => {}
        }
    }
}

pub fn is_weather(source_index: usize) -> bool { source_index == 3 }
pub fn muted_volume(volume: f32, scale: f32) -> f32 {
    let k = if scale.is_finite() { scale.clamp(0.0, 1.0) } else { 0.0 };
    (volume * k).clamp(0.0, 4.0)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enabled", "setting.horizon_plus_mute_weather.enabled", true)
            .tooltip("setting.horizon_plus_mute_weather.enabled.tooltip"));
        let _ = r.register_setting(SettingSpec::range("volume", "setting.horizon_plus_mute_weather.volume", 0.0, 1.0, 0.05, 0.0)
            .tooltip("setting.horizon_plus_mute_weather.volume.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.state().host_on = host.on(ID);
    }
    fn play_sound(&self, context: &dyn LoopContext, event: &mut PlaySoundEvent<'_>) {
        let s = self.state();
        let setting_on = context.setting(ID, "enabled").map(|v| v != "false").unwrap_or(true);
        if !s.host_on || !s.enabled || !setting_on { return; }
        if let Some(sound) = event.sound.as_mut() {
            if is_weather(sound.source.index()) { sound.volume = muted_volume(sound.volume, s.volume as f32); }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weather_muted() {
        assert!(is_weather(3));
        assert!(!is_weather(4));
        assert_eq!(muted_volume(1.0, 0.0), 0.0);
        assert_eq!(muted_volume(1.0, 0.3), 0.3);
    }
}
