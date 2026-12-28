//! Bez wskaźnika ataku — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, HotbarAttackIndicatorProgressEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_attack_indicator_hidden";
#[derive(Debug)]
pub struct State { pub hide: bool,  }
impl Default for State {
    fn default() -> Self { Self { hide: true,  } }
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
            "hide" => if let Some(v) = host.setting_bool("hide") { s.hide = v; },
            _ => {}
        }
    }
}

pub fn indicator_progress(hide: bool, vanilla: f32) -> f32 {
    if hide { 1.0 } else { vanilla.clamp(0.0, 1.0) }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("hide", "setting.horizon_plus_attack_indicator_hidden.hide", true)
            .tooltip("setting.horizon_plus_attack_indicator_hidden.hide.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn hotbar_attack_indicator_progress(&self, host: &dyn ClientHost,
        event: &mut HotbarAttackIndicatorProgressEvent) {
        if host.on(ID) { event.progress = indicator_progress(self.state().hide, event.progress); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indicator_hidden_at_full() {
        assert_eq!(indicator_progress(true, 0.3), 1.0);
        assert_eq!(indicator_progress(false, 0.3), 0.3);
        assert_eq!(indicator_progress(false, 2.0), 1.0);
    }
}
