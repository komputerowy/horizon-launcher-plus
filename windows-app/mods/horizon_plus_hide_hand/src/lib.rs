//! Ukryj rękę — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Klawisz H, hook render_hand anulowany.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Flow, Hooks, KeyConflictContext,
    KeyRegistration, RegistrationContext, Registrar, RenderHandEvent};
pub const ID: &str = "horizon_plus_hide_hand";
#[derive(Debug, Default)]
pub struct State { pub hidden: bool }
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
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.h")
            .label("key.horizon_plus_hide_hand.toggle").context(KeyConflictContext::InGame));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.consume_click(ID, "toggle") {
            let mut s = self.state();
            s.hidden = !s.hidden;
        }
    }
    fn render_hand(&self, host: &dyn ClientHost, _event: &mut RenderHandEvent<'_, '_>) -> Flow {
        if host.on(ID) && self.state().hidden { Flow::Cancel } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn hidden_default_off() { assert!(!super::State::default().hidden); }
}
