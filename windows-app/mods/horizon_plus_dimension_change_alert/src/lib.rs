//! Alert zmiany wymiaru — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Krótki komunikat nad paskiem przy przejściu do innego wymiaru (portal do Netheru albo Endu).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_dimension_change_alert";
#[derive(Debug)]
pub struct State { pub sound: bool, pub last_dimension: String }
impl Default for State {
    fn default() -> Self { Self { sound: true, last_dimension: String::new() } }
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
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_dimension_change_alert.sound", true)
            .tooltip("setting.horizon_plus_dimension_change_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut changed = None;
        if let Some(cam) = host.camera() {
            let mut s = self.state();
            if !s.last_dimension.is_empty() && s.last_dimension != cam.dimension {
                changed = Some(dimension_name(&cam.dimension));
            }
            s.last_dimension = cam.dimension.clone();
        }
        if let Some(name) = changed {
            let _ = host.show_action_bar(Text::literal(format!("Wymiar: {name}")));
            if self.state().sound {
                host.play_local_sound(&SoundPlay::ui("minecraft:block.portal.travel"), 0);
            }
        }
    }
}

pub fn dimension_name(id: &str) -> String {
    match id {
        "minecraft:overworld" => "Overworld".to_string(),
        "minecraft:the_nether" => "Nether".to_string(),
        "minecraft:the_end" => "End".to_string(),
        other => other.rsplit(':').next().unwrap_or(other).replace('_', " "),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dimension_names() {
        assert_eq!(dimension_name("minecraft:the_end"), "End");
        assert_eq!(dimension_name("minecraft:overworld"), "Overworld");
    }
}

