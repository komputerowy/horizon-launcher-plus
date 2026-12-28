//! Alert utraty HP — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Ostrzega nad paskiem, gdy w krótkim czasie stracisz co najmniej tyle HP, ile ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_health_drop_alert";
#[derive(Debug)]
pub struct State { pub drop_hp: f64, pub cooldown_seconds: f64, pub sound: bool, pub prev_hp: f32, pub last_alert_ms: u64 }
impl Default for State {
    fn default() -> Self { Self { drop_hp: 4.0, cooldown_seconds: 5.0, sound: true, prev_hp: -1.0, last_alert_ms: 0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("drop_hp") { s.drop_hp = v; }
        if let Some(v) = host.setting_f64("cooldown_seconds") { s.cooldown_seconds = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("drop_hp", "setting.horizon_plus_health_drop_alert.drop_hp", 1.0, 20.0, 1.0, 4.0)
            .tooltip("setting.horizon_plus_health_drop_alert.drop_hp.tooltip"));
        let _ = r.register_setting(SettingSpec::range("cooldown_seconds", "setting.horizon_plus_health_drop_alert.cooldown_seconds", 0.0, 60.0, 1.0, 5.0)
            .tooltip("setting.horizon_plus_health_drop_alert.cooldown_seconds.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_health_drop_alert.sound", true)
            .tooltip("setting.horizon_plus_health_drop_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut alert = None;
        if let Some(player) = host.local_player() {
            if let Some(living) = host.living(player.entity()) {
                if let Some(hp) = living.health(host) {
                    let mut s = self.state();
                    if s.prev_hp >= 0.0 && drop_alert(s.prev_hp, hp, s.drop_hp)
                        && host.millis().saturating_sub(s.last_alert_ms) >= (s.cooldown_seconds as u64) * 1000 {
                        s.last_alert_ms = host.millis();
                        alert = Some((s.prev_hp - hp, hp, s.sound));
                    }
                    s.prev_hp = hp;
                }
            }
        }
        if let Some((lost, hp, sound)) = alert {
            let _ = host.show_action_bar(Text::literal(format!("Straciłeś {lost:.0} HP! Zostało {hp:.0} HP")));
            if sound { host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.bass"), 0); }
        }
    }
}

pub fn drop_alert(prev_hp: f32, hp: f32, drop_hp: f64) -> bool {
    hp > 0.0 && (prev_hp - hp) as f64 >= drop_hp
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn drop_logic() {
        assert!(drop_alert(20.0, 15.0, 4.0));
        assert!(!drop_alert(20.0, 18.0, 4.0));
        assert!(!drop_alert(20.0, 0.0, 4.0));
        assert!(!drop_alert(10.0, 12.0, 4.0));
    }
}

