//! Bez toastów — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, ToastAddEvent, ToastKind};
pub const ID: &str = "horizon_plus_no_toasts";
#[derive(Debug)]
pub struct State { pub recipes_only: bool,  }
impl Default for State {
    fn default() -> Self { Self { recipes_only: false,  } }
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
            "recipes_only" => if let Some(v) = host.setting_bool("recipes_only") { s.recipes_only = v; },
            _ => {}
        }
    }
}

pub fn should_block(kind: ToastKind, recipes_only: bool) -> bool {
    !recipes_only || matches!(kind, ToastKind::Recipe)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("recipes_only", "setting.horizon_plus_no_toasts.recipes_only", false)
            .tooltip("setting.horizon_plus_no_toasts.recipes_only.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn toast_add(&self, host: &dyn ClientHost, event: &mut ToastAddEvent<'_>) -> Flow {
        if host.on(ID) && should_block(event.kind, self.state().recipes_only) {
            Flow::Cancel
        } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toast_scope() {
        assert!(should_block(ToastKind::Advancement, false));
        assert!(should_block(ToastKind::Recipe, true));
        assert!(!should_block(ToastKind::Advancement, true));
    }
}
