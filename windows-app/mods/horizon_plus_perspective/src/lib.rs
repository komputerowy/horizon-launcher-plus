//! F5 bez widoku z przodu — mod biblioteki Horizon Launcher Plus
//! (implementacja własna, publiczne API). Hook camera_type_cycle
//! zamienia widok z przodu na pierwszą osobę.
use mod_api::{CameraType, CameraTypeCycleEvent, ClientHost, Hooks};
pub const ID: &str = "horizon_plus_perspective";
#[derive(Default)]
struct Mod;
pub fn next_without_front(next: CameraType) -> CameraType {
    match next {
        CameraType::ThirdPersonFront => CameraType::FirstPerson,
        other => other,
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn camera_type_cycle(&self, host: &mut dyn ClientHost, event: &mut CameraTypeCycleEvent<'_>) {
        if host.on(ID) {
            *event.next = next_without_front(*event.next);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skips_front() {
        assert_eq!(next_without_front(CameraType::ThirdPersonFront), CameraType::FirstPerson);
        assert_eq!(next_without_front(CameraType::ThirdPersonBack), CameraType::ThirdPersonBack);
        assert_eq!(next_without_front(CameraType::FirstPerson), CameraType::FirstPerson);
    }
}
