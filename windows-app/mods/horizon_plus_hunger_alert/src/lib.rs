//! Alarm głodu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Przypomina o jedzeniu nad paskiem, gdy głód spadnie do progu z Configu (z odstępem między przypomnieniami).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_hunger_alert";
#[derive(Debug)]
pub struct State { pub threshold: f64, pub cooldown_minutes: f64, pub sound: bool, pub last_alert_ms: u64 }
impl Default for State {
    fn default() -> Self { Self { threshold: 6.0, cooldown_minutes: 2.0, sound: true, last_alert_ms: 0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("threshold") { s.threshold = v; }
        if let Some(v) = host.setting_f64("cooldown_minutes") { s.cooldown_minutes = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("threshold", "setting.horizon_plus_hunger_alert.threshold", 0.0, 20.0, 1.0, 6.0)
            .tooltip("setting.horizon_plus_hunger_alert.threshold.tooltip"));
        let _ = r.register_setting(SettingSpec::range("cooldown_minutes", "setting.horizon_plus_hunger_alert.cooldown_minutes", 1.0, 30.0, 1.0, 2.0)
            .tooltip("setting.horizon_plus_hunger_alert.cooldown_minutes.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_hunger_alert.sound", true)
            .tooltip("setting.horizon_plus_hunger_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut alert = false;
        if let Some(player) = host.local_player() {
            if let Some(food) = player.food(host) {
                let mut s = self.state();
                if hunger_alert(food.level, s.threshold)
                    && host.millis().saturating_sub(s.last_alert_ms) >= (s.cooldown_minutes as u64) * 60_000 {
                    s.last_alert_ms = host.millis();
                    alert = true;
                }
            }
        }
        if alert {
            let _ = host.show_action_bar(Text::literal("Jesteś głodny — zjedz coś!"));
            if self.state().sound {
                host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.pling"), 0);
            }
        }
    }
}

pub fn hunger_alert(level: i32, threshold: f64) -> bool {
    (level as f64) <= threshold
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hunger_logic() {
        assert!(hunger_alert(6, 6.0));
        assert!(hunger_alert(0, 6.0));
        assert!(!hunger_alert(7, 6.0));
    }
}

