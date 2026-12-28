//! Mgła klimatyczna (gęsta) — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Preset hooka render_fog tylko dla mgły Atmospheric.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, RegistrationContext, Registrar,
    RenderFogEvent, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_fog_climate";
pub const PRESET: f64 = 96.0;
#[derive(Debug)]
pub struct State { pub value: f64 }
impl Default for State { fn default() -> Self { Self { value: PRESET } } }

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn pull_fog(start: f32, end: f32, distance: f32) -> (f32, f32) {
    if !distance.is_finite() || distance <= 2.0 { return (start, end); }
    (start.min(distance * 0.35), end.min(distance))
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "value", "setting.horizon_plus_fog_climate.value", 24.0, 256.0, 4.0, PRESET)
            .tooltip("setting.horizon_plus_fog_climate.value.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "value" {
            if let Some(v) = host.setting_f64("value") {
                self.state().value = v.clamp(24.0, 256.0);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if let Some(v) = host.setting_f64("value") {
            self.state().value = v.clamp(24.0, 256.0);
        }
    }
    fn render_fog(&self, host: &dyn ClientHost, event: &mut RenderFogEvent<'_>) {
        if !host.on(ID) { return; }
        if !matches!(event.fog_type, mod_api::client::fog::FogType::Atmospheric) { return; }
        let d = self.state().value as f32;
        let fog = &mut *event.fog;
        (fog.environmental_start, fog.environmental_end) =
            pull_fog(fog.environmental_start, fog.environmental_end, d);
        (fog.render_distance_start, fog.render_distance_end) =
            pull_fog(fog.render_distance_start, fog.render_distance_end, d);
        fog.sky_end = fog.sky_end.min(d);
        fog.cloud_end = fog.cloud_end.min(d);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(pull_fog(10.0, 500.0, 100.0), (10.0, 100.0)); assert_eq!(pull_fog(90.0, 500.0, 100.0), (35.0, 100.0)); }
}
