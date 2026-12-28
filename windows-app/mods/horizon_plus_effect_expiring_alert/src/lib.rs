//! Alert końca efektu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Ostrzega nad paskiem, gdy aktywny efekt mikstury ma mniej czasu niż próg z Configu (raz na efekt).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_effect_expiring_alert";
#[derive(Debug)]
pub struct State { pub warn_seconds: f64, pub sound: bool, pub alerted: Vec<String> }
impl Default for State {
    fn default() -> Self { Self { warn_seconds: 10.0, sound: true, alerted: Vec::new() } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("warn_seconds") { s.warn_seconds = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("warn_seconds", "setting.horizon_plus_effect_expiring_alert.warn_seconds", 1.0, 120.0, 1.0, 10.0)
            .tooltip("setting.horizon_plus_effect_expiring_alert.warn_seconds.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_effect_expiring_alert.sound", true)
            .tooltip("setting.horizon_plus_effect_expiring_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut alerts: Vec<String> = Vec::new();
        if let Some(player) = host.local_player() {
            if let Some(living) = host.living(player.entity()) {
                if let Some(effects) = living.effects(host) {
                    let warn_ticks = (self.state().warn_seconds as i32) * 20;
                    let mut s = self.state();
                    let current: Vec<String> = effects.iter().map(|e| e.id.id(host)).collect();
                    s.alerted.retain(|id| current.contains(id));
                    for e in &effects {
                        let id = e.id.id(host);
                        if expiring(e.duration, warn_ticks) && !s.alerted.contains(&id) {
                            s.alerted.push(id.clone());
                            alerts.push(pretty_id(&id));
                        }
                        if e.duration > warn_ticks {
                            s.alerted.retain(|a| a != &id);
                        }
                    }
                }
            }
        }
        for name in alerts {
            let _ = host.show_action_bar(Text::literal(format!("Efekt {name} zaraz się skończy!")));
            if self.state().sound {
                host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.pling"), 0);
            }
        }
    }
}

pub fn expiring(duration_ticks: i32, warn_ticks: i32) -> bool {
    duration_ticks >= 0 && duration_ticks <= warn_ticks
}
pub fn pretty_id(id: &str) -> String {
    id.rsplit(':').next().unwrap_or(id).replace('_', " ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn expiring_logic() {
        assert!(expiring(100, 200));
        assert!(expiring(0, 200));
        assert!(!expiring(300, 200));
        assert!(!expiring(-1, 200));
    }
}

