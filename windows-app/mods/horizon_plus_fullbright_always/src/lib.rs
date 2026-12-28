//! Pełna jasność zawsze — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Wariant pełnej jasności: zawsze włączona, gdy mod jest włączony.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    RegistrationContext, Registrar, SettingSpec};
pub const ID: &str = "horizon_plus_fullbright_always";
#[derive(Debug, Default)]
pub struct State { pub applied: Option<bool> }

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn want_fullbright(mod_on: bool, active: bool) -> bool { mod_on && active }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle(
            "enabled", "setting.horizon_plus_fullbright_always.enabled", true)
            .tooltip("setting.horizon_plus_fullbright_always.enabled.tooltip"));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let want = host.on(ID) && host.setting_bool("enabled").unwrap_or(true);
        if self.state().applied != Some(want) && host.set_fullbright(want) {
            self.state().applied = Some(want);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() {
        assert!(want_fullbright(true, true));
        assert!(!want_fullbright(true, false));
        assert!(!want_fullbright(false, true));
    }
}
