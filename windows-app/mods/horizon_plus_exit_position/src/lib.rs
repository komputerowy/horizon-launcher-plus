//! Pozycja przed wyjściem — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Zapisuje twoją pozycję przy rozłączeniu i pokazuje ją na czacie po powrocie do gry.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientPlayerLoggingInEvent, ClientPlayerLoggingOutEvent, ClientTickPostEvent, ConfigPath, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, Text};
pub const ID: &str = "horizon_plus_exit_position";
#[derive(Debug)]
pub struct State { pub show_on_login: bool }
impl Default for State {
    fn default() -> Self { Self { show_on_login: true } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_bool("show_on_login") { s.show_on_login = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("show_on_login", "setting.horizon_plus_exit_position.show_on_login", true)
            .tooltip("setting.horizon_plus_exit_position.show_on_login.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);

    }
    fn client_player_logging_out(&self, host: &mut dyn ClientHost, _: &mut ClientPlayerLoggingOutEvent) {
        if !host.on(ID) { return; }
        if let Some(cam) = host.camera() {
            if let Ok(path) = ConfigPath::new("exit.txt") {
                let _ = host.data_files().write(&path,
                    format!("{} {:.1} {:.1} {:.1}", cam.dimension, cam.position[0], cam.position[1], cam.position[2]).as_bytes());
            }
        }
    }
    fn client_player_logging_in(&self, host: &mut dyn ClientHost, _: &mut ClientPlayerLoggingInEvent) {
        if !host.on(ID) || !self.state().show_on_login { return; }
        if let Ok(path) = ConfigPath::new("exit.txt") {
            if let Ok(bytes) = host.data_files().read(&path) {
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    if let Some(line) = exit_line(text.trim()) {
                        let _ = host.chat_line(Text::literal(line));
                    }
                }
            }
        }
    }
}

pub fn exit_line(saved: &str) -> Option<String> {
    let mut parts = saved.split_whitespace();
    let dim = parts.next()?;
    let (x, y, z) = (parts.next()?, parts.next()?, parts.next()?);
    let dim_name = match dim {
        "minecraft:overworld" => "Overworld",
        "minecraft:the_nether" => "Nether",
        "minecraft:the_end" => "End",
        other => other,
    };
    Some(format!("Poprzednie wyjście: {dim_name} {x} / {y} / {z}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exit_format() {
        assert_eq!(exit_line("minecraft:overworld 10.0 64.0 -20.0").unwrap(),
                   "Poprzednie wyjście: Overworld 10.0 / 64.0 / -20.0");
        assert_eq!(exit_line(""), None);
        assert_eq!(exit_line("minecraft:overworld 1"), None);
    }
}

