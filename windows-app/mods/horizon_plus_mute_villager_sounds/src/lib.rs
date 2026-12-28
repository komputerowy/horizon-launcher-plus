//! Wycisz wieśniaków — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Hook play_sound skaluje/wycisza wybrane dźwięki;
//! stan włączenia i skala synchronizowane co tick (play_sound nie ma
//! dostępu do hosta gry, tylko LoopContext).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, LoopContext, PlaySoundEvent,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec, SoundSource};
pub const ID: &str = "horizon_plus_mute_villager_sounds";
pub const DEFAULT_SCALE: f64 = 0.0;
#[derive(Debug)]
pub struct State { pub enabled: bool, pub scale: f64 }
impl Default for State {
    fn default() -> Self { Self { enabled: false, scale: DEFAULT_SCALE } }
}

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn matches_sound(identifier: &str, _source: SoundSource) -> bool {
    identifier.contains("entity.villager")
}
pub fn scaled_volume(volume: f32, scale: f64) -> f32 {
    if !volume.is_finite() || !scale.is_finite() { return volume; }
    (volume as f64 * scale.clamp(0.0, 2.0)).clamp(0.0, 4.0) as f32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "scale", "setting.horizon_plus_mute_villager_sounds.scale", 0.0, 2.0, 0.05, DEFAULT_SCALE)
            .tooltip("setting.horizon_plus_mute_villager_sounds.scale.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "scale" {
            if let Some(v) = host.setting_f64("scale") {
                self.state().scale = v.clamp(0.0, 2.0);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let mut s = self.state();
        s.enabled = host.on(ID);
        if let Some(v) = host.setting_f64("scale") { s.scale = v.clamp(0.0, 2.0); }
    }
    fn play_sound(&self, _context: &dyn LoopContext, event: &mut PlaySoundEvent<'_>) {
        let (enabled, scale) = { let s = self.state(); (s.enabled, s.scale) };
        if !enabled { return; }
        if !matches_sound(&event.original.identifier, event.original.source) { return; }
        if scale <= 0.0 {
            *event.sound = None;
        } else if let Some(sound) = event.sound.as_mut() {
            sound.volume = scaled_volume(event.original.volume, scale);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matching() { assert!(matches_sound("minecraft:entity.villager.ambient", SoundSource::Neutral));
        assert!(!matches_sound("minecraft:entity.pig.ambient", SoundSource::Neutral)); }
    #[test]
    fn scaling() {
        assert_eq!(scaled_volume(1.0, 0.5), 0.5);
        assert_eq!(scaled_volume(1.0, 0.0), 0.0);
        assert_eq!(scaled_volume(1.0, 100.0), 2.0);
        assert!(scaled_volume(f32::NAN, 0.5).is_nan());
    }
}
