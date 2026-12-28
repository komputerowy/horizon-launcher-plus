//! Ukryj podpowiedź obserwatora — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Flow, GuiLayerPreEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_hide_spectator_tip";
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

pub const LAYER: &str = "spectator_tooltip";
pub fn is_layer(layer: &str) -> bool { layer == LAYER }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("hide", "setting.horizon_plus_hide_spectator_tip.hide", true)
            .tooltip("setting.horizon_plus_hide_spectator_tip.hide.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn gui_layer_pre(&self, host: &dyn ClientHost, event: &mut GuiLayerPreEvent<'_>) -> Flow {
        if host.on(ID) && self.state().hide && is_layer(event.layer) { Flow::Cancel } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_match() {
        assert!(is_layer(LAYER));
        assert!(!is_layer("minecraft:other"));
        assert!(!is_layer(""));
    }
}
