//! Jaśniejsze gwiazdy — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Flow, Hooks, Registrar, RegistrationContext, RenderStarsEvent, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_bright_stars";
#[derive(Debug)]
pub struct State { pub brightness: f64, pub enabled: bool, }
impl Default for State {
    fn default() -> Self { Self { brightness: 1.0, enabled: true, } }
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
            "brightness" => if let Some(v) = host.setting_f64("brightness") { s.brightness = v.clamp(0.05, 1.0); },
            _ => {}
        }
    }
}

pub fn star_brightness(vanilla: f32, wanted: f32) -> f32 {
    let w = if wanted.is_finite() { wanted.clamp(0.05, 1.0) } else { 1.0 };
    vanilla.max(w).clamp(0.0, 1.0)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("brightness", "setting.horizon_plus_bright_stars.brightness", 0.05, 1.0, 0.05, 1.0)
            .tooltip("setting.horizon_plus_bright_stars.brightness.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.state().enabled = host.on(ID);
    }
    fn render_stars(&self, event: &mut RenderStarsEvent) -> Flow {
        let s = self.state();
        if s.enabled { event.brightness = star_brightness(event.brightness, s.brightness as f32); }
        Flow::Continue
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_bright() {
        assert_eq!(star_brightness(0.2, 1.0), 1.0);
        assert_eq!(star_brightness(0.9, 0.5), 0.9);
        assert_eq!(star_brightness(0.2, f32::NAN), 1.0);
    }
}
