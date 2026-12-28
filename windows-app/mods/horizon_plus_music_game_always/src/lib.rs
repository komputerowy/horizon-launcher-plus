//! Muzyka świata wszędzie — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Hook music wybiera muzykę klienta co tick.
use mod_api::{ClientHost, Hooks, Music, MusicEvent, RegistrationContext, Registrar,
    SettingSpec};
pub const ID: &str = "horizon_plus_music_game_always";
#[derive(Default)]
struct Mod;
pub fn track(delay: f64) -> Music {
    let d = if delay.is_finite() { delay.clamp(0.0, 48000.0) as i32 } else { 12000 };
    Music::new("minecraft:music.game", d, d.saturating_mul(2).max(d), true)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "delay", "setting.horizon_plus_music_game_always.delay", 0.0, 48000.0, 20.0, 12000.0)
            .tooltip("setting.horizon_plus_music_game_always.delay.tooltip"));
    }
    fn music(&self, host: &dyn ClientHost, event: &mut MusicEvent<'_>) {
        if !host.on(ID) { return; }
        let delay = host.setting_f64("delay").unwrap_or(12000.0);
        *event.music = Some(track(delay));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { let t = track(12000.0); assert_eq!(t.sound, "minecraft:music.game"); assert_eq!(t.min_delay, 12000); assert_eq!(track(f64::NAN).min_delay, 12000); }
}
