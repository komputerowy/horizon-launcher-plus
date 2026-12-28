//! Ostrzeżenie o upadku — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Ostrzega nad paskiem, gdy spadasz szybko i wysoko nad ziemią (prędkość i wysokość progowe w Configu).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_fall_alert";
#[derive(Debug)]
pub struct State { pub min_fall_speed: f64, pub min_height: f64, pub cooldown_seconds: f64, pub sound: bool, pub last_alert_ms: u64 }
impl Default for State {
    fn default() -> Self { Self { min_fall_speed: 18.0, min_height: 12.0, cooldown_seconds: 4.0, sound: true, last_alert_ms: 0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("min_fall_speed") { s.min_fall_speed = v; }
        if let Some(v) = host.setting_f64("min_height") { s.min_height = v; }
        if let Some(v) = host.setting_f64("cooldown_seconds") { s.cooldown_seconds = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("min_fall_speed", "setting.horizon_plus_fall_alert.min_fall_speed", 5.0, 60.0, 1.0, 18.0)
            .tooltip("setting.horizon_plus_fall_alert.min_fall_speed.tooltip"));
        let _ = r.register_setting(SettingSpec::range("min_height", "setting.horizon_plus_fall_alert.min_height", 3.0, 100.0, 1.0, 12.0)
            .tooltip("setting.horizon_plus_fall_alert.min_height.tooltip"));
        let _ = r.register_setting(SettingSpec::range("cooldown_seconds", "setting.horizon_plus_fall_alert.cooldown_seconds", 0.0, 60.0, 1.0, 4.0)
            .tooltip("setting.horizon_plus_fall_alert.cooldown_seconds.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_fall_alert.sound", true)
            .tooltip("setting.horizon_plus_fall_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut alert = false;
        if let (Some(player), Some(cam)) = (host.local_player(), host.camera()) {
            if let (Some(v), Some(level)) = (player.entity().velocity(host), player.level(host)) {
                let pos = [cam.position[0].floor() as i32, cam.position[1].floor() as i32, cam.position[2].floor() as i32];
                if let Some(floor) = level.block_floor_height(host, pos) {
                    let height = cam.position[1] - floor;
                    let mut s = self.state();
                    if fall_alert(v[1] * 20.0, height, s.min_fall_speed, s.min_height)
                        && host.millis().saturating_sub(s.last_alert_ms) >= (s.cooldown_seconds as u64) * 1000 {
                        s.last_alert_ms = host.millis();
                        alert = true;
                    }
                }
            }
        }
        if alert {
            let _ = host.show_action_bar(Text::literal("Uwaga, upadek! Przygotuj wiadro wody albo elytrę."));
            if self.state().sound {
                host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.bass"), 0);
            }
        }
    }
}

pub fn fall_alert(vy: f64, height: f64, min_fall_speed: f64, min_height: f64) -> bool {
    vy < -min_fall_speed && height > min_height
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fall_logic() {
        assert!(fall_alert(-25.0, 30.0, 18.0, 12.0));
        assert!(!fall_alert(-10.0, 30.0, 18.0, 12.0));
        assert!(!fall_alert(-25.0, 5.0, 18.0, 12.0));
        assert!(!fall_alert(5.0, 30.0, 18.0, 12.0));
    }
}

