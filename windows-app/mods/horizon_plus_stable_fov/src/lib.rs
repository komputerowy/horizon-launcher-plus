//! Stabilne FOV — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Hook compute_fov przycina FOV do wartości
//! z ustawień gry; zoom (mniejsze FOV) przechodzi bez zmian.
use mod_api::{ClientHost, ComputeFovEvent, Hooks};
pub const ID: &str = "horizon_plus_stable_fov";
#[derive(Default)]
struct Mod;
pub fn stable_degrees(degrees: f32, base_fov: f32) -> f32 {
    if !degrees.is_finite() || !base_fov.is_finite() || base_fov <= 0.0 {
        return degrees;
    }
    degrees.min(base_fov)
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn compute_fov(&self, host: &dyn ClientHost, event: &mut ComputeFovEvent) {
        if host.on(ID) {
            event.degrees = stable_degrees(event.degrees, host.graphics_options().fov);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clamps_only_up() {
        assert_eq!(stable_degrees(90.0, 75.0), 75.0);
        assert_eq!(stable_degrees(20.0, 75.0), 20.0);
        assert_eq!(stable_degrees(f32::NAN, 75.0).is_nan(), true);
    }
}
