//! Bez nakładek na ekranie — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{BlockScreenEffect, ClientHost, ExtractBlockScreenEffectEvent, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_no_screen_overlays";
#[derive(Debug)]
pub struct State { pub keep_fire: bool,  }
impl Default for State {
    fn default() -> Self { Self { keep_fire: true,  } }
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
            "keep_fire" => if let Some(v) = host.setting_bool("keep_fire") { s.keep_fire = v; },
            _ => {}
        }
    }
}

pub fn should_hide(effect: BlockScreenEffect, keep_fire: bool) -> bool {
    !(keep_fire && matches!(effect, BlockScreenEffect::Fire))
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("keep_fire", "setting.horizon_plus_no_screen_overlays.keep_fire", true)
            .tooltip("setting.horizon_plus_no_screen_overlays.keep_fire.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn extract_block_screen_effect(&self, host: &dyn ClientHost,
        event: &mut ExtractBlockScreenEffectEvent) -> Flow {
        if host.on(ID) && should_hide(event.effect, self.state().keep_fire) {
            Flow::Cancel
        } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlays_hidden() {
        assert!(should_hide(BlockScreenEffect::Water, true));
        assert!(should_hide(BlockScreenEffect::Block, true));
        assert!(!should_hide(BlockScreenEffect::Fire, true));
        assert!(should_hide(BlockScreenEffect::Fire, false));
    }
}
