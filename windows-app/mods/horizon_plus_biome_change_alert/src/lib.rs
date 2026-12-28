//! Alert zmiany biomu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Krótki komunikat nad paskiem przy wejściu do nowego biomu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_biome_change_alert";
#[derive(Debug)]
pub struct State { pub sound: bool, pub last_biome: String }
impl Default for State {
    fn default() -> Self { Self { sound: false, last_biome: String::new() } }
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
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_biome_change_alert.sound", false)
            .tooltip("setting.horizon_plus_biome_change_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut changed = None;
        if let (Some(cam), Some(player)) = (host.camera(), host.local_player()) {
            if let Some(level) = player.level(host) {
                let pos = [cam.position[0].floor() as i32, cam.position[1].floor() as i32, cam.position[2].floor() as i32];
                if let Some(biome) = level.client_biome(host, pos) {
                    let mut s = self.state();
                    if !s.last_biome.is_empty() && s.last_biome != biome {
                        changed = Some(pretty_id(&biome));
                    }
                    s.last_biome = biome;
                }
            }
        }
        if let Some(name) = changed {
            let _ = host.show_action_bar(Text::literal(format!("Biom: {name}")));
            if self.state().sound {
                host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.pling"), 0);
            }
        }
    }
}

pub fn pretty_id(id: &str) -> String {
    id.rsplit(':').next().unwrap_or(id).replace('_', " ")
}
pub fn biome_changed(prev: &str, now: &str) -> bool {
    !prev.is_empty() && prev != now
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn biome_logic() {
        assert!(biome_changed("minecraft:plains", "minecraft:desert"));
        assert!(!biome_changed("", "minecraft:desert"));
        assert!(!biome_changed("minecraft:desert", "minecraft:desert"));
        assert_eq!(pretty_id("minecraft:dark_forest"), "dark forest");
    }
}

