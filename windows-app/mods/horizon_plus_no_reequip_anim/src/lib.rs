//! Bez animacji zmiany przedmiotu — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, ShouldCauseReequipAnimationInSlotEvent};
pub const ID: &str = "horizon_plus_no_reequip_anim";
#[derive(Debug)]
pub struct State { pub instant: bool,  }
impl Default for State {
    fn default() -> Self { Self { instant: true,  } }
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
            "instant" => if let Some(v) = host.setting_bool("instant") { s.instant = v; },
            _ => {}
        }
    }
}

pub fn reequip_value(instant: bool, vanilla: bool, slot_changed: bool) -> bool {
    if instant && !slot_changed { false } else { vanilla }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("instant", "setting.horizon_plus_no_reequip_anim.instant", true)
            .tooltip("setting.horizon_plus_no_reequip_anim.instant.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn should_cause_reequip_animation_in_slot(&self, host: &dyn ClientHost,
        event: &mut ShouldCauseReequipAnimationInSlotEvent<'_>) {
        if host.on(ID) { event.reequip = reequip_value(self.state().instant, event.reequip, event.slot_changed); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instant_swap() {
        assert!(!reequip_value(true, true, false));
        assert!(reequip_value(true, true, true));
        assert!(reequip_value(false, true, false));
    }
}
