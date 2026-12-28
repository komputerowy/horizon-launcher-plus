//! Ukryj zbroję na modelu — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, EquipmentRenderPart, EquipmentRenderSlot, Hooks, Registrar, RegistrationContext, RenderWornEquipmentEvent, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_hide_armor";
#[derive(Debug)]
pub struct State { pub players_only: bool, pub hide_elytra: bool,  }
impl Default for State {
    fn default() -> Self { Self { players_only: false, hide_elytra: true,  } }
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
            "players_only" => if let Some(v) = host.setting_bool("players_only") { s.players_only = v; },
            "hide_elytra" => if let Some(v) = host.setting_bool("hide_elytra") { s.hide_elytra = v; },
            _ => {}
        }
    }
}

pub fn should_hide(kind: &str, players_only: bool) -> bool {
    !players_only || kind == "minecraft:player"
}
pub fn armor_slots(hide_elytra: bool) -> Vec<EquipmentRenderSlot> {
    let mut slots = vec![EquipmentRenderSlot::Head, EquipmentRenderSlot::Chest,
        EquipmentRenderSlot::Legs, EquipmentRenderSlot::Feet];
    if hide_elytra { slots.push(EquipmentRenderSlot::Elytra); }
    slots
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("players_only", "setting.horizon_plus_hide_armor.players_only", false)
            .tooltip("setting.horizon_plus_hide_armor.players_only.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("hide_elytra", "setting.horizon_plus_hide_armor.hide_elytra", true)
            .tooltip("setting.horizon_plus_hide_armor.hide_elytra.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn render_worn_equipment(&self, host: &dyn ClientHost, event: &mut RenderWornEquipmentEvent<'_>) {
        if !host.on(ID) || !should_hide(event.entity.kind, self.state().players_only) { return; }
        for slot in armor_slots(self.state().hide_elytra) {
            event.equipment.hide(slot, EquipmentRenderPart::Base);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_scope() {
        assert!(should_hide("minecraft:zombie", false));
        assert!(!should_hide("minecraft:zombie", true));
        assert!(should_hide("minecraft:player", true));
        assert_eq!(armor_slots(true).len(), 5);
        assert_eq!(armor_slots(false).len(), 4);
    }
}
