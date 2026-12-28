//! Bez konturu bloku — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{BlockHighlightEvent, ClientHost, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_no_block_highlight";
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

pub fn highlight_visible(enabled: bool, hide: bool) -> bool { !(enabled && hide) }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("hide", "setting.horizon_plus_no_block_highlight.hide", true)
            .tooltip("setting.horizon_plus_no_block_highlight.hide.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn block_highlight(&self, host: &dyn ClientHost, _event: &mut BlockHighlightEvent) -> Flow {
        if host.on(ID) && self.state().hide { Flow::Cancel } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlight_hidden() {
        assert!(!highlight_visible(true, true));
        assert!(highlight_visible(false, true));
    }
}
