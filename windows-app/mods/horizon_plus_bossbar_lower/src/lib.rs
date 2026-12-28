//! Pasek bossa niżej — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, CustomizeBossEventProgressEvent, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_bossbar_lower";
#[derive(Debug)]
pub struct State { pub offset_y: f64,  }
impl Default for State {
    fn default() -> Self { Self { offset_y: 30.0,  } }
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
            "offset_y" => if let Some(v) = host.setting_f64("offset_y") { s.offset_y = v.clamp(0.0, 300.0); },
            _ => {}
        }
    }
}

pub fn shifted_y(y: i32, offset_y: f64) -> i32 {
    let off = if offset_y.is_finite() { offset_y.round() as i32 } else { 0 };
    (y + off.clamp(0, 300)).max(0)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_bossbar_lower.offset_y", 0.0, 300.0, 2.0, 30.0)
            .tooltip("setting.horizon_plus_bossbar_lower.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn customize_boss_event_progress(&self, host: &dyn ClientHost,
        event: &mut CustomizeBossEventProgressEvent<'_>) -> Flow {
        if host.on(ID) { event.y = shifted_y(event.y, self.state().offset_y); }
        Flow::Continue
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bossbar_shift() {
        assert_eq!(shifted_y(12, 30.0), 42);
        assert_eq!(shifted_y(12, 0.0), 12);
        assert_eq!(shifted_y(12, f64::NAN), 12);
    }
}
