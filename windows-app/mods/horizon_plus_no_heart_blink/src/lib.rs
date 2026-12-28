//! Bez migania serc — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, HeartBlinkEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_no_heart_blink";
#[derive(Debug)]
pub struct State { pub no_blink: bool,  }
impl Default for State {
    fn default() -> Self { Self { no_blink: true,  } }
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
            "no_blink" => if let Some(v) = host.setting_bool("no_blink") { s.no_blink = v; },
            _ => {}
        }
    }
}

pub fn blink_value(no_blink: bool, vanilla: bool) -> bool { vanilla && !no_blink }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("no_blink", "setting.horizon_plus_no_heart_blink.no_blink", true)
            .tooltip("setting.horizon_plus_no_heart_blink.no_blink.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn heart_blink(&self, host: &mut dyn ClientHost, event: &mut HeartBlinkEvent) {
        if host.on(ID) { event.blink = blink_value(self.state().no_blink, event.blink); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blink_off() {
        assert!(!blink_value(true, true));
        assert!(blink_value(false, true));
        assert!(!blink_value(false, false));
    }
}
