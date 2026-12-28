//! Bez muzyki w grze — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, MusicEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_no_music";
#[derive(Debug)]
pub struct State { pub enabled: bool, pub volume: f64,  }
impl Default for State {
    fn default() -> Self { Self { enabled: true, volume: 0.0,  } }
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

pub fn music_volume(vanilla: f32, scale: f32) -> f32 {
    let k = if scale.is_finite() { scale.clamp(0.0, 1.0) } else { 0.0 };
    (vanilla * k).clamp(0.0, 1.0)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enabled", "setting.horizon_plus_no_music.enabled", true)
            .tooltip("setting.horizon_plus_no_music.enabled.tooltip"));
        let _ = r.register_setting(SettingSpec::range("volume", "setting.horizon_plus_no_music.volume", 0.0, 1.0, 0.05, 0.0)
            .tooltip("setting.horizon_plus_no_music.volume.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn music(&self, host: &dyn ClientHost, event: &mut MusicEvent<'_>) {
        if !host.on(ID) || !self.state().enabled { return; }
        if self.state().volume <= 0.0 {
            *event.music = None;
        } else {
            event.volume = music_volume(event.volume, self.state().volume as f32);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn music_scaled() {
        assert_eq!(music_volume(1.0, 0.0), 0.0);
        assert_eq!(music_volume(0.8, 0.5), 0.4);
        assert_eq!(music_volume(1.0, f32::NAN), 0.0);
    }
}
