//! Biom: jesień — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{BiomeColorsEvent, ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_biome_autumn";
#[derive(Debug)]
pub struct State { pub enabled: bool, pub strength: f64, pub applied: bool, }
impl Default for State {
    fn default() -> Self { Self { enabled: true, strength: 1.0, applied: false, } }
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
            "strength" => if let Some(v) = host.setting_f64("strength") { s.strength = v.clamp(0.0, 1.0); },
            _ => {}
        }
    }
}

pub fn mix(vanilla: u32, preset: u32, strength: f32) -> u32 {
    let k = if strength.is_finite() { strength.clamp(0.0, 1.0) } else { 0.0 };
    let ch = |shift: u32| {
        let a = ((vanilla >> shift) & 0xFF) as f32;
        let b = ((preset >> shift) & 0xFF) as f32;
        ((a + (b - a) * k).round() as u32) << shift
    };
    ch(16) | ch(8) | ch(0)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("enabled", "setting.horizon_plus_biome_autumn.enabled", true)
            .tooltip("setting.horizon_plus_biome_autumn.enabled.tooltip"));
        let _ = r.register_setting(SettingSpec::range("strength", "setting.horizon_plus_biome_autumn.strength", 0.0, 1.0, 0.05, 1.0)
            .tooltip("setting.horizon_plus_biome_autumn.strength.tooltip"));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let on = host.on(ID) && self.state().enabled;
        let mut s = self.state();
        if on != s.applied { s.applied = on; drop(s); host.refresh_biome_colors(); }
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
        if event.mod_id == ID { host.refresh_biome_colors(); }
    }
    fn biome_colors(&self, host: &dyn ClientHost, event: &mut BiomeColorsEvent<'_>) {
        if !host.on(ID) || !self.state().enabled { return; }
        let k = self.state().strength as f32;
        let before = *event.colors;
        event.colors.grass = 0xb07a2e;
        event.colors.foliage = 0xc65a1e;
        event.colors.dry_foliage = 0x8a5a2a;
        event.colors.water = 0x2e6e8a;
        event.colors.grass = mix(before.grass, event.colors.grass, k);
        event.colors.foliage = mix(before.foliage, event.colors.foliage, k);
        event.colors.dry_foliage = mix(before.dry_foliage, event.colors.dry_foliage, k);
        event.colors.water = mix(before.water, event.colors.water, k);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn biome_mix() {
        assert_eq!(mix(0x000000, 0xFFFFFF, 1.0), 0xFFFFFF);
        assert_eq!(mix(0x102030, 0xFFFFFF, 0.0), 0x102030);
        assert_eq!(mix(0x000000, 0xFFFFFF, 0.5), 0x808080);
    }
}
