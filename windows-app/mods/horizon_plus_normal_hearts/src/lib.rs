//! Zwykłe serca zawsze — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, PlayerHeartTypeEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, client::hud_layout::HeartKind};
pub const ID: &str = "horizon_plus_normal_hearts";
#[derive(Debug)]
pub struct State { pub normal: bool,  }
impl Default for State {
    fn default() -> Self { Self { normal: true,  } }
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
            "normal" => if let Some(v) = host.setting_bool("normal") { s.normal = v; },
            _ => {}
        }
    }
}

pub fn heart_kind(normal: bool, vanilla: HeartKind) -> HeartKind {
    if normal { HeartKind::Normal } else { vanilla }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("normal", "setting.horizon_plus_normal_hearts.normal", true)
            .tooltip("setting.horizon_plus_normal_hearts.normal.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn player_heart_type(&self, host: &mut dyn ClientHost, event: &mut PlayerHeartTypeEvent<'_>) {
        if host.on(ID) && self.state().normal { *event.kind = HeartKind::Normal; }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hearts_normal() {
        assert_eq!(heart_kind(true, HeartKind::Poisoned), HeartKind::Normal);
        assert_eq!(heart_kind(false, HeartKind::Withered), HeartKind::Withered);
    }
}
