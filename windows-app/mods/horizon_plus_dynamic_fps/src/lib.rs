//! Dynamiczne FPS — mod biblioteki Horizon Launcher Plus
//! (implementacja własna, publiczne API). Hook framerate_limit obniża
//! limit tylko bez fokusu/minimalizacji; w grze nic nie zmienia.
use std::sync::Mutex;
use mod_api::{ClientHost, FramerateLimitEvent, Hooks, RegistrationContext, Registrar,
    SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_dynamic_fps";
#[derive(Debug)]
pub struct State { pub background_fps: f64 }
impl Default for State { fn default() -> Self { Self { background_fps: 10.0 } } }
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
pub fn limit_for(focused: bool, minimized: bool, current: i32, background: i32) -> i32 {
    if minimized { return current.min(1).max(1); }
    if !focused { return current.min(background.max(1)); }
    current
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "background_fps", "setting.horizon_plus_dynamic_fps.background_fps", 1.0, 60.0, 1.0, 10.0)
            .tooltip("setting.horizon_plus_dynamic_fps.background_fps.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "background_fps" {
            if let Some(v) = host.setting_f64("background_fps") {
                self.state().background_fps = v.clamp(1.0, 60.0);
            }
        }
    }
    fn framerate_limit(&self, host: &dyn ClientHost, event: &mut FramerateLimitEvent) {
        if host.on(ID) {
            event.limit = limit_for(event.focused, event.minimized, event.limit,
                self.state().background_fps as i32);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        assert_eq!(limit_for(true, false, 260, 10), 260);
        assert_eq!(limit_for(false, false, 260, 10), 10);
        assert_eq!(limit_for(false, true, 260, 10), 1);
        assert_eq!(limit_for(false, false, 5, 10), 5);
    }
}
