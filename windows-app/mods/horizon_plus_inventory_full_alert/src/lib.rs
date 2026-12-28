//! Alert pełnego ekwipunku — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Ostrzega nad paskiem, gdy ekwipunek stanie się pełny (brak wolnych slotów).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_inventory_full_alert";
#[derive(Debug)]
pub struct State { pub total_slots: f64, pub sound: bool, pub was_full: bool }
impl Default for State {
    fn default() -> Self { Self { total_slots: 36.0, sound: true, was_full: false } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("total_slots") { s.total_slots = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("total_slots", "setting.horizon_plus_inventory_full_alert.total_slots", 9.0, 54.0, 1.0, 36.0)
            .tooltip("setting.horizon_plus_inventory_full_alert.total_slots.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_inventory_full_alert.sound", true)
            .tooltip("setting.horizon_plus_inventory_full_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut alert = false;
        if let Some(player) = host.local_player() {
            if let Some(inv) = player.inventory(host) {
                let mut s = self.state();
                let full = is_full(inv.len(), s.total_slots as usize);
                if full && !s.was_full { alert = true; }
                s.was_full = full;
            }
        }
        if alert {
            let _ = host.show_action_bar(Text::literal("Ekwipunek jest pełny!"));
            if self.state().sound {
                host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.bass"), 0);
            }
        }
    }
}

pub fn is_full(used: usize, total: usize) -> bool {
    total > 0 && used >= total
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_logic() {
        assert!(is_full(36, 36));
        assert!(!is_full(35, 36));
        assert!(!is_full(0, 0));
    }
}

