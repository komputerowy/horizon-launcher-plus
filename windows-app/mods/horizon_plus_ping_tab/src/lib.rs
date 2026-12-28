//! Ping liczbowy w TAB — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Zastępuje kreski pingu na liście graczy (TAB) dokładną liczbą milisekund. Szerokość kolumny i jednostkę ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Flow, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, TabListLatencyDrawEvent, TabListLatencyWidthEvent};
pub const ID: &str = "horizon_plus_ping_tab";
#[derive(Debug)]
pub struct State { pub column_width: f64, pub show_unit: bool }
impl Default for State {
    fn default() -> Self { Self { column_width: 44.0, show_unit: true } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("column_width") { s.column_width = v; }
        if let Some(v) = host.setting_bool("show_unit") { s.show_unit = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("column_width", "setting.horizon_plus_ping_tab.column_width", 20.0, 128.0, 2.0, 44.0)
            .tooltip("setting.horizon_plus_ping_tab.column_width.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("show_unit", "setting.horizon_plus_ping_tab.show_unit", true)
            .tooltip("setting.horizon_plus_ping_tab.show_unit.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);

    }
    fn tab_list_latency_width(&self, host: &dyn ClientHost, event: &mut TabListLatencyWidthEvent) {
        if host.on(ID) { event.width = self.state().column_width as i32; }
    }
    fn tab_list_latency_draw(&self, host: &dyn ClientHost, event: &mut TabListLatencyDrawEvent<'_>) -> Flow {
        if !host.on(ID) { return Flow::Continue; }
        let text = latency_text(event.latency_ms, self.state().show_unit);
        let w = event.draw.text_width(&text);
        let x = event.bounds[2] as f32 - w;
        let y = event.bounds[1] as f32;
        event.draw.text(&text, [x, y], latency_color(event.latency_ms), true);
        Flow::Cancel
    }
}

pub fn latency_text(ms: i32, show_unit: bool) -> String {
    if ms < 0 { return "?".to_string(); }
    if show_unit { format!("{ms} ms") } else { format!("{ms}") }
}
pub fn latency_color(ms: i32) -> u32 {
    match ms { i32::MIN..=-1 => 0xFFAA_AAAA, 0..=50 => 0xFF55_FF55, 51..=100 => 0xFFAA_FF55,
               101..=200 => 0xFFFF_FF55, _ => 0xFFFF_5555 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latency_format() {
        assert_eq!(latency_text(37, true), "37 ms");
        assert_eq!(latency_text(37, false), "37");
        assert_eq!(latency_text(-1, true), "?");
        assert_eq!(latency_color(37), 0xFF55_FF55);
        assert_eq!(latency_color(500), 0xFFFF_5555);
    }
}

