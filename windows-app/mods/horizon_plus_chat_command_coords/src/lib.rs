//! Komenda /coords — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Command, CommandEvent, Flow, Hooks, RegisterClientCommandsEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, Text};
pub const ID: &str = "horizon_plus_chat_command_coords";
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

pub fn is_coords_command(command: &str) -> bool { command.trim() == "coords" }
pub fn coords_line(p: [f64; 3], dimension: &str, with_dimension: bool) -> String {
    let base = format!("{:.1} {:.1} {:.1}", p[0], p[1], p[2]);
    if with_dimension { format!("{base} ({dimension})") } else { base }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("with_dimension", "setting.horizon_plus_chat_command_coords.with_dimension", false)
            .tooltip("setting.horizon_plus_chat_command_coords.with_dimension.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn register_client_commands(&self, host: &mut dyn ClientHost, event: &mut RegisterClientCommandsEvent<'_>) {
        if host.on(ID) { event.commands.push(Command::new("coords")); }
    }
    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        if !host.on(ID) || !is_coords_command(event.command) { return Flow::Continue; }
        if let Some(cam) = host.camera() {
            let line = coords_line(cam.position, &cam.dimension, self.state().with_dimension);
            let _ = host.chat_line(Text::literal(format!("Twoje współrzędne: {line}")));
        }
        Flow::Cancel
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coords_format() {
        assert!(is_coords_command("coords"));
        assert!(!is_coords_command("coords x"));
        assert_eq!(coords_line([1.25, 64.0, -3.5], "minecraft:overworld", false), "1.2 64.0 -3.5");
        assert_eq!(coords_line([0.0, 0.0, 0.0], "minecraft:the_nether", true),
            "0.0 0.0 0.0 (minecraft:the_nether)");
    }
}
