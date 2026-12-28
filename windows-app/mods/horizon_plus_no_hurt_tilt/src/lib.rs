//! Bez przechyłu przy obrażeniach — mod biblioteki Horizon Launcher
//! Plus (implementacja własna, publiczne API). Hook hurt_camera anulowany.
use mod_api::{ClientHost, Flow, Hooks, HurtCameraEvent};
pub const ID: &str = "horizon_plus_no_hurt_tilt";
#[derive(Default)]
struct Mod;
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn hurt_camera(&self, host: &dyn ClientHost, _event: &mut HurtCameraEvent) -> Flow {
        if host.on(ID) { Flow::Cancel } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn id_is_stable() { assert_eq!(super::ID, "horizon_plus_no_hurt_tilt"); }
}
