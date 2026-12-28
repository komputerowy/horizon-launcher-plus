//! Cichsza muzyka — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Hook music wybiera muzykę klienta co tick.
use mod_api::{ClientHost, Hooks, Music, MusicEvent, RegistrationContext, Registrar,
    SettingSpec};
pub const ID: &str = "horizon_plus_quiet_music";
#[derive(Default)]
struct Mod;
pub fn scaled_volume(volume: f32, scale: f64) -> f32 {
    if !volume.is_finite() || !scale.is_finite() { return volume; }
    (volume as f64 * scale.clamp(0.0, 1.0)).clamp(0.0, 1.0) as f32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "scale", "setting.horizon_plus_quiet_music.scale", 0.0, 1.0, 0.05, 0.4)
            .tooltip("setting.horizon_plus_quiet_music.scale.tooltip"));
    }
    fn music(&self, host: &dyn ClientHost, event: &mut MusicEvent<'_>) {
        if !host.on(ID) { return; }
        let scale = host.setting_f64("scale").unwrap_or(0.4);
        event.volume = scaled_volume(event.volume, scale);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(scaled_volume(1.0, 0.4), 0.4); assert_eq!(scaled_volume(0.5, 2.0), 0.5); }
}
