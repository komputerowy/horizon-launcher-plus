//! Powitanie na serwerze — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Po wejściu do świata pokazuje na lokalnym czacie serwer, brand, ping i twoją pozycję.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientPlayerLoggingInEvent, ClientTickPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, Text};
pub const ID: &str = "horizon_plus_server_welcome";
#[derive(Debug)]
pub struct State { pub delay_seconds: f64, pub pending_until_ms: u64 }
impl Default for State {
    fn default() -> Self { Self { delay_seconds: 2.0, pending_until_ms: 0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("delay_seconds") { s.delay_seconds = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("delay_seconds", "setting.horizon_plus_server_welcome.delay_seconds", 0.0, 15.0, 1.0, 2.0)
            .tooltip("setting.horizon_plus_server_welcome.delay_seconds.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let until = self.state().pending_until_ms;
        if until != 0 && host.millis() >= until {
            self.state().pending_until_ms = 0;
            let session = host.client_session();
            let address = session.client_server().and_then(|s| s.address)
                .unwrap_or_else(|| "gra jednoosobowa".to_string());
            let brand = session.client_server_brand().unwrap_or_else(|| "?".to_string());
            let ping = session.client_latency().map(|p| p.to_string()).unwrap_or_else(|| "?".to_string());
            let pos = host.camera().map(|c| format!("{:.0} / {:.0} / {:.0}", c.position[0], c.position[1], c.position[2]))
                .unwrap_or_else(|| "?".to_string());
            let _ = host.chat_line(Text::literal(welcome_line(&address, &brand, &ping, &pos)));
        }
    }
    fn client_player_logging_in(&self, host: &mut dyn ClientHost, _: &mut ClientPlayerLoggingInEvent) {
        if host.on(ID) {
            self.state().pending_until_ms = host.millis() + (self.state().delay_seconds as u64) * 1000;
        }
    }
}

pub fn welcome_line(address: &str, brand: &str, ping: &str, pos: &str) -> String {
    format!("Serwer: {address} ({brand}), ping {ping} ms, pozycja {pos}")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn welcome_format() {
        assert_eq!(welcome_line("mc.example.pl", "Paper", "37", "10 / 64 / -20"),
                   "Serwer: mc.example.pl (Paper), ping 37 ms, pozycja 10 / 64 / -20");
    }
}

