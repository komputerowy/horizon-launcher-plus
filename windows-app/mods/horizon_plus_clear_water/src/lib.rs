//! Czysta woda — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Hook render_fog tylko dla mgły wodnej.
use mod_api::{ClientHost, Hooks, RenderFogEvent};
pub const ID: &str = "horizon_plus_clear_water";
pub const WATER_FOG_DISTANCE: f32 = 512.0;
#[derive(Default)]
struct Mod;
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn render_fog(&self, host: &dyn ClientHost, event: &mut RenderFogEvent<'_>) {
        if !host.on(ID) { return; }
        if !matches!(event.fog_type, mod_api::client::fog::FogType::Water) { return; }
        let fog = &mut *event.fog;
        fog.environmental_start = fog.environmental_start.max(WATER_FOG_DISTANCE);
        fog.environmental_end = fog.environmental_end.max(WATER_FOG_DISTANCE + 1.0);
        fog.render_distance_start = fog.render_distance_start.max(WATER_FOG_DISTANCE);
        fog.render_distance_end = fog.render_distance_end.max(WATER_FOG_DISTANCE + 1.0);
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn distance_sane() { assert!(super::WATER_FOG_DISTANCE > 64.0); }
}
