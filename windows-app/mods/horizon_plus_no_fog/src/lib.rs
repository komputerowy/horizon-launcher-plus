//! Bez mgły — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Hook render_fog odsuwa mgłę atmosferyczną;
//! mgła w wodzie/lawie zostaje (od tego jest mod Czysta woda).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, RegistrationContext, Registrar, RenderFogEvent,
    SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_no_fog";
#[derive(Debug)]
pub struct State { pub distance: f64 }
impl Default for State { fn default() -> Self { Self { distance: 4096.0 } } }
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
pub fn push_fog(start: f32, end: f32, distance: f32) -> (f32, f32) {
    if !distance.is_finite() || distance <= 0.0 { return (start, end); }
    (start.max(distance), end.max(distance + 1.0))
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "distance", "setting.horizon_plus_no_fog.distance", 256.0, 16384.0, 256.0, 4096.0)
            .tooltip("setting.horizon_plus_no_fog.distance.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "distance" {
            if let Some(v) = host.setting_f64("distance") {
                self.state().distance = v.clamp(256.0, 16384.0);
            }
        }
    }
    fn render_fog(&self, host: &dyn ClientHost, event: &mut RenderFogEvent<'_>) {
        if !host.on(ID) { return; }
        if !matches!(event.fog_type, mod_api::client::fog::FogType::Atmospheric) { return; }
        let d = self.state().distance as f32;
        let fog = &mut *event.fog;
        (fog.environmental_start, fog.environmental_end) =
            push_fog(fog.environmental_start, fog.environmental_end, d);
        (fog.render_distance_start, fog.render_distance_end) =
            push_fog(fog.render_distance_start, fog.render_distance_end, d);
        fog.sky_end = fog.sky_end.max(d);
        fog.cloud_end = fog.cloud_end.max(d);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fog_pushed() {
        assert_eq!(push_fog(10.0, 100.0, 4096.0), (4096.0, 4097.0));
        assert_eq!(push_fog(5000.0, 6000.0, 4096.0), (5000.0, 6000.0));
        assert_eq!(push_fog(10.0, 100.0, f32::NAN), (10.0, 100.0));
    }
}
