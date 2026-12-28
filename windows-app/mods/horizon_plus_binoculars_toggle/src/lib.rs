//! Lornetka przełączana 8× — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Preset lornetki: stały factor hooka zoom.
//! Konflikt z InfiniteZoom i lornetką X (ten sam hook zoom) rozwiązuje
//! launcher: włączony może być tylko jeden z nich.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec, ZoomEvent};
pub const ID: &str = "horizon_plus_binoculars_toggle";
pub const PRESET: f64 = 8.0;
#[derive(Debug)]
pub struct State { pub factor: f64, pub active: bool }
impl Default for State { fn default() -> Self { Self { factor: 8.0, active: false } } }

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn binocular_factor(setting: f64) -> f32 {
    if !setting.is_finite() { return PRESET as f32; }
    setting.clamp(1.25, 32.0) as f32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("binoculars", "key.keyboard.unknown")
            .label("key.horizon_plus_binoculars_toggle.binoculars").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::range(
            "factor", "setting.horizon_plus_binoculars_toggle.factor", 1.25, 32.0, 0.25, PRESET)
            .tooltip("setting.horizon_plus_binoculars_toggle.factor.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "factor" {
            if let Some(v) = host.setting_f64("factor") {
                self.state().factor = v.clamp(1.25, 32.0);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if let Some(v) = host.setting_f64("factor") {
            self.state().factor = v.clamp(1.25, 32.0);
        }
        if host.consume_click(ID, "binoculars") {
            let mut s = self.state();
            s.active = !s.active;
        }
    }
    fn zoom(&self, host: &dyn ClientHost, _event: &mut ZoomEvent) -> Option<mod_api::Zoom> {
        if host.on(ID) && host.playing() && self.state().active {
            let factor = binocular_factor(self.state().factor);
            Some(mod_api::Zoom { factor, smooth: true,
                turn: (1.0 / factor).clamp(0.02, 1.0) })
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() {
        assert_eq!(binocular_factor(8.0), 8.0_f32);
        assert_eq!(binocular_factor(100.0), 32.0);
        assert_eq!(binocular_factor(f64::NAN), PRESET as f32);
    }
}
