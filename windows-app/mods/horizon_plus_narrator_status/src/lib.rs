//! Czytnik stanu (narrator) — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Klawisz F10 czyta głosem narratora twoje zdrowie, współrzędne i ping (wymaga włączonego narratora w opcjach gry).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration, Narration, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, Text};
pub const ID: &str = "horizon_plus_narrator_status";
#[derive(Debug)]
pub struct State { pub read_ping: bool }
impl Default for State {
    fn default() -> Self { Self { read_ping: true } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_bool("read_ping") { s.read_ping = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("read_status", "key.keyboard.f10")
            .label("key.horizon_plus_narrator_status.read_status").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::toggle("read_ping", "setting.horizon_plus_narrator_status.read_ping", true)
            .tooltip("setting.horizon_plus_narrator_status.read_ping.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        if host.consume_click(ID, "read_status") {
            let mut parts = Vec::new();
            if let Some(player) = host.local_player() {
                if let Some(living) = host.living(player.entity()) {
                    if let (Some(hp), Some(max)) = (living.health(host), living.max_health(host)) {
                        parts.push(format!("Zdrowie {hp:.0} na {max:.0}"));
                    }
                }
                if let Some(food) = player.food(host) {
                    parts.push(format!("głód {} na 20", food.level));
                }
            }
            if let Some(cam) = host.camera() {
                parts.push(format!("pozycja {:.0}, {:.0}, {:.0}", cam.position[0], cam.position[1], cam.position[2]));
            }
            if self.state().read_ping {
                if let Some(ping) = host.client_session().client_latency() {
                    parts.push(format!("ping {ping} milisekund"));
                }
            }
            if !parts.is_empty() {
                let _ = host.narrate(&Text::literal(join_parts(&parts)), Narration::Now);
            }
        }
    }
}

pub fn join_parts(parts: &[String]) -> String {
    parts.join(", ")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn join_format() {
        assert_eq!(join_parts(&["a".to_string(), "b".to_string()]), "a, b");
        assert_eq!(join_parts(&[]), "");
    }
}

