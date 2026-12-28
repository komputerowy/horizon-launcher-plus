//! Czat wyżej — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, CustomizeChatOverlayEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_chat_raised";
#[derive(Debug)]
pub struct State { pub raise_px: f64,  }
impl Default for State {
    fn default() -> Self { Self { raise_px: 24.0,  } }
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
            "raise_px" => if let Some(v) = host.setting_f64("raise_px") { s.raise_px = v.clamp(0.0, 200.0); },
            _ => {}
        }
    }
}

pub fn raised_y(y: i32, raise_px: f64, gui_height: i32) -> i32 {
    let raise = if raise_px.is_finite() { raise_px.round() as i32 } else { 0 };
    (y - raise.clamp(0, 200)).clamp(0, gui_height.max(0))
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("raise_px", "setting.horizon_plus_chat_raised.raise_px", 0.0, 200.0, 2.0, 24.0)
            .tooltip("setting.horizon_plus_chat_raised.raise_px.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn customize_chat_overlay(&self, host: &mut dyn ClientHost, event: &mut CustomizeChatOverlayEvent) {
        if host.on(ID) {
            event.y = raised_y(event.y, self.state().raise_px, event.gui_height);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raises_chat() {
        assert_eq!(raised_y(400, 24.0, 480), 376);
        assert_eq!(raised_y(10, 50.0, 480), 0);
        assert_eq!(raised_y(400, f64::NAN, 480), 400);
    }
}
