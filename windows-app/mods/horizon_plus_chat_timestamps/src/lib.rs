//! Znaczniki czasu czatu — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientChatReceivedEvent, ClientHost, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, Text};
pub const ID: &str = "horizon_plus_chat_timestamps";
#[derive(Debug)]
pub struct State { pub utc_offset: f64, pub show_seconds: bool,  }
impl Default for State {
    fn default() -> Self { Self { utc_offset: 1.0, show_seconds: false,  } }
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
            "utc_offset" => if let Some(v) = host.setting_f64("utc_offset") { s.utc_offset = v.clamp(-12.0, 14.0); },
            "show_seconds" => if let Some(v) = host.setting_bool("show_seconds") { s.show_seconds = v; },
            _ => {}
        }
    }
}

pub fn clock_label(unix_secs: i64, utc_offset_h: f64, show_seconds: bool) -> String {
    let local = unix_secs + (utc_offset_h * 3600.0) as i64;
    let day = local.rem_euclid(86_400);
    let (h, m, s) = (day / 3600, (day % 3600) / 60, day % 60);
    if show_seconds { format!("{h:02}:{m:02}:{s:02}") } else { format!("{h:02}:{m:02}") }
}
#[cfg(not(target_arch = "wasm32"))]
fn now_unix_secs() -> Option<i64> {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_secs() as i64)
}
#[cfg(target_arch = "wasm32")]
fn now_unix_secs() -> Option<i64> { None }
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("utc_offset", "setting.horizon_plus_chat_timestamps.utc_offset", -12.0, 14.0, 1.0, 1.0)
            .tooltip("setting.horizon_plus_chat_timestamps.utc_offset.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("show_seconds", "setting.horizon_plus_chat_timestamps.show_seconds", false)
            .tooltip("setting.horizon_plus_chat_timestamps.show_seconds.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_chat_received(&self, host: &mut dyn ClientHost, event: &mut ClientChatReceivedEvent<'_>) -> Flow {
        if !host.on(ID) || event.overlay { return Flow::Continue; }
        let s = self.state();
        if let Some(secs) = now_unix_secs() {
            let prefix = format!("[{}] ", clock_label(secs, s.utc_offset, s.show_seconds));
            let original = event.message.clone();
            *event.message = Text::literal(prefix).append(original);
        }
        Flow::Continue
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_labels() {
        assert_eq!(clock_label(0, 1.0, false), "01:00");
        assert_eq!(clock_label(0, 0.0, true), "00:00:00");
        assert_eq!(clock_label(86_399, 2.0, false), "01:59");
        assert_eq!(clock_label(-3600, 0.0, false), "23:00");
    }
}
