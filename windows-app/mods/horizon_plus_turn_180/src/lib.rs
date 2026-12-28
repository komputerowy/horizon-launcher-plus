//! Obrót o 180 stopni — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_turn_180";
#[derive(Debug)]
pub struct State { pub level_pitch: bool,  }
impl Default for State {
    fn default() -> Self { Self { level_pitch: false,  } }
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
            "level_pitch" => if let Some(v) = host.setting_bool("level_pitch") { s.level_pitch = v; },
            _ => {}
        }
    }
}

pub fn turned_yaw(yaw: f32) -> f32 {
    let y = (yaw + 180.0) % 360.0;
    if y > 180.0 { y - 360.0 } else if y <= -180.0 { y + 360.0 } else { y }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("turn", "key.keyboard.r")
            .label("key.horizon_plus_turn_180.turn").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("level_pitch", "setting.horizon_plus_turn_180.level_pitch", false)
            .tooltip("setting.horizon_plus_turn_180.level_pitch.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.on(ID) && host.playing() && host.consume_click(ID, "turn") {
            if let Some(cam) = host.camera() {
                let pitch = if self.state().level_pitch { 0.0 } else { cam.pitch };
                let _ = host.set_local_rotation(turned_yaw(cam.yaw), pitch);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_flips() {
        assert_eq!(turned_yaw(0.0), 180.0);
        assert_eq!(turned_yaw(90.0), -90.0);
        assert_eq!(turned_yaw(-170.0), 10.0);
    }
}
