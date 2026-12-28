//! Bez gwiazd — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Flow, Hooks, Registrar, RegistrationContext, RenderStarsEvent, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_no_stars";
#[derive(Debug)]
pub struct State { pub hide: bool, pub enabled: bool, }
impl Default for State {
    fn default() -> Self { Self { hide: true, enabled: true, } }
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

pub fn stars_visible(enabled: bool, hide: bool) -> bool { !(enabled && hide) }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("hide", "setting.horizon_plus_no_stars.hide", true)
            .tooltip("setting.horizon_plus_no_stars.hide.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.state().enabled = host.on(ID);
    }
    fn render_stars(&self, event: &mut RenderStarsEvent) -> Flow {
        let _ = event;
        if self.state().enabled && self.state().hide { Flow::Cancel } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_hidden() {
        assert!(!stars_visible(true, true));
        assert!(stars_visible(true, false));
        assert!(stars_visible(false, true));
    }
}
