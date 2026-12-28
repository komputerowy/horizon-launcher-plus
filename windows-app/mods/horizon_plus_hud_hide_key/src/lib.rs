//! Ukryj cały HUD klawiszem — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, HudMode, KeyConflictContext, KeyRegistration, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_hud_hide_key";
#[derive(Debug)]
pub struct State { pub skip_no_hud: bool,  }
impl Default for State {
    fn default() -> Self { Self { skip_no_hud: false,  } }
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
            "skip_no_hud" => if let Some(v) = host.setting_bool("skip_no_hud") { s.skip_no_hud = v; },
            _ => {}
        }
    }
}

pub fn next_mode(mode: HudMode, skip_no_hud: bool) -> HudMode {
    match (mode, skip_no_hud) {
        (HudMode::AllVisible, false) => HudMode::NoHud,
        (HudMode::AllVisible, true) => HudMode::AllHidden,
        (HudMode::NoHud, _) => HudMode::AllHidden,
        (HudMode::AllHidden, _) => HudMode::AllVisible,
        _ => HudMode::AllVisible,
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("cycle", "key.keyboard.f10")
            .label("key.horizon_plus_hud_hide_key.cycle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("skip_no_hud", "setting.horizon_plus_hud_hide_key.skip_no_hud", false)
            .tooltip("setting.horizon_plus_hud_hide_key.skip_no_hud.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.on(ID) && host.consume_click(ID, "cycle") {
            let next = next_mode(host.hud_mode(), self.state().skip_no_hud);
            host.set_hud_mode(next);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_cycle() {
        assert_eq!(next_mode(HudMode::AllVisible, false), HudMode::NoHud);
        assert_eq!(next_mode(HudMode::NoHud, false), HudMode::AllHidden);
        assert_eq!(next_mode(HudMode::AllHidden, false), HudMode::AllVisible);
        assert_eq!(next_mode(HudMode::AllVisible, true), HudMode::AllHidden);
    }
}
