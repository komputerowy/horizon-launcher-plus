//! Toggle sneak — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Klawisz V zatrzaskuje sneak w movement_input.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    MovementInputEvent, RegistrationContext, Registrar};
pub const ID: &str = "horizon_plus_toggle_sneak";
#[derive(Debug, Default)]
pub struct State { pub latched: bool }
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.v")
            .label("key.horizon_plus_toggle_sneak.toggle").context(KeyConflictContext::InGame));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.consume_click(ID, "toggle") {
            let mut s = self.state();
            s.latched = !s.latched;
        }
        if !host.playing() { self.state().latched = false; }
    }
    fn movement_input(&self, host: &dyn ClientHost, event: &mut MovementInputEvent) {
        if host.on(ID) && self.state().latched {
            event.sneak = true;
            event.sprint = false;
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn latch_default_off() { assert!(!super::State::default().latched); }
}
