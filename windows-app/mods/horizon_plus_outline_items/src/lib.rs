//! Podświetlenie przedmiotów — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, EntityOutlineEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_outline_items";
#[derive(Debug)]
pub struct State { pub color: u32,  }
impl Default for State {
    fn default() -> Self { Self { color: 0xffd23f,  } }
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
            "color" => if let Some(v) = host.setting_color("color") { s.color = v & 0xFF_FFFF; },
            _ => {}
        }
    }
}

pub fn is_item(kind: &str) -> bool { kind == "minecraft:item" }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::color("color", "setting.horizon_plus_outline_items.color", 0xffd23f)
            .tooltip("setting.horizon_plus_outline_items.color.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn entity_outline(&self, host: &dyn ClientHost, event: &mut EntityOutlineEvent<'_>) {
        if host.on(ID) && is_item(event.kind) {
            *event.outline = Some(self.state().color & 0xFF_FFFF);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_items() {
        assert!(is_item("minecraft:item"));
        assert!(!is_item("minecraft:player"));
        assert!(!is_item("minecraft:zombie"));
    }
}
