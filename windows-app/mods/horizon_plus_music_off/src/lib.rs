//! Bez muzyki — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Hook music wybiera muzykę klienta co tick.
use mod_api::{ClientHost, Hooks, Music, MusicEvent, RegistrationContext, Registrar,
    SettingSpec};
pub const ID: &str = "horizon_plus_music_off";
#[derive(Default)]
struct Mod;
pub fn silenced(menu_too: bool, playing: bool) -> bool { menu_too || playing }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle(
            "menu_too", "setting.horizon_plus_music_off.menu_too", true)
            .tooltip("setting.horizon_plus_music_off.menu_too.tooltip"));
    }
    fn music(&self, host: &dyn ClientHost, event: &mut MusicEvent<'_>) {
        if !host.on(ID) { return; }
        let menu_too = host.setting_bool("menu_too").unwrap_or(true);
        if menu_too || host.playing() {
            *event.music = None;
            event.volume = 0.0;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert!(silenced(true, false)); assert!(silenced(false, true)); assert!(!silenced(false, false)); }
}
