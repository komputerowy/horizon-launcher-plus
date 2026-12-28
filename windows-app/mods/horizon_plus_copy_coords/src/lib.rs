//! Kopiuj współrzędne — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, InputKeyEvent, KeyAction, KeyConflictContext, KeyRegistration, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_copy_coords";
#[derive(Debug)]
pub struct State { pub with_dimension: bool,  }
impl Default for State {
    fn default() -> Self { Self { with_dimension: false,  } }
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
            "with_dimension" => if let Some(v) = host.setting_bool("with_dimension") { s.with_dimension = v; },
            _ => {}
        }
    }
}

pub fn coords_line(p: [f64; 3], dimension: &str, with_dimension: bool) -> String {
    let base = format!("{:.1} {:.1} {:.1}", p[0], p[1], p[2]);
    if with_dimension { format!("{base} ({dimension})") } else { base }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("copy", "key.keyboard.j")
            .label("key.horizon_plus_copy_coords.copy").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("with_dimension", "setting.horizon_plus_copy_coords.with_dimension", false)
            .tooltip("setting.horizon_plus_copy_coords.with_dimension.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn input_key(&self, host: &mut dyn ClientHost, event: &mut InputKeyEvent<'_>) {
        if !host.on(ID) || !host.playing() || !matches!(event.action, KeyAction::Press) { return; }
        let Some((bound, _)) = host.mod_key(ID, "copy") else { return };
        if event.key != bound { return; }
        if let Some(cam) = host.camera() {
            let line = coords_line(cam.position, &cam.dimension, self.state().with_dimension);
            #[cfg(not(target_arch = "wasm32"))]
            host.set_clipboard_text(&line);
            #[cfg(target_arch = "wasm32")]
            let _ = line;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coords_format() {
        assert_eq!(coords_line([10.04, 64.0, -2.26], "minecraft:overworld", false), "10.0 64.0 -2.3");
        assert!(coords_line([0.0; 3], "minecraft:the_end", true).ends_with("(minecraft:the_end)"));
    }
}
