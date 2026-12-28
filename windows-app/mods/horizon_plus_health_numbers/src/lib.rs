//! Zdrowie liczbowe — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje zdrowie jako liczby HP/maksimum oraz punkty absorpcji (złote serca). Pozycję ramki ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_health_numbers";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub show_absorption: bool }
impl Default for State {
    fn default() -> Self { Self { offset_x: 8.0, offset_y: 238.0, show_absorption: true } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("offset_x") { s.offset_x = v; }
        if let Some(v) = host.setting_f64("offset_y") { s.offset_y = v; }
        if let Some(v) = host.setting_bool("show_absorption") { s.show_absorption = v; }
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let Some(player) = host.local_player() else { return Vec::new() };
        let Some(living) = host.living(player.entity()) else { return Vec::new() };
        let (Some(hp), Some(max)) = (living.health(host), living.max_health(host)) else { return Vec::new() };
        let abs = living.absorption(host).unwrap_or(0.0);
        let mut out = vec![health_line(hp, max)];
        if self.state().show_absorption && abs > 0.0 { out.push(format!("Absorpcja: +{abs:.0}")); }
        out
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_health_numbers.offset_x", 0.0, 900.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_health_numbers.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_health_numbers.offset_y", 0.0, 600.0, 2.0, 238.0)
            .tooltip("setting.horizon_plus_health_numbers.offset_y.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("show_absorption", "setting.horizon_plus_health_numbers.show_absorption", true)
            .tooltip("setting.horizon_plus_health_numbers.show_absorption.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);

    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let lines = self.lines(host);
        if lines.is_empty() { return; }
        let (x, y) = { let s = self.state(); (s.offset_x as f32, s.offset_y as f32) };
        draw_lines(event.batch, x, y, &lines);
    }
}

fn draw_lines(batch: &mut dyn mod_api::DrawContext, x0: f32, y0: f32, lines: &[String]) {
    if lines.is_empty() { return; }
    let w = lines.iter().map(|l| batch.text_width(l)).fold(0.0f32, f32::max) + 12.0;
    let h = lines.len() as f32 * 12.0 + 8.0;
    batch.fill([x0, y0, w, h], 0x7800_0000);
    for (i, line) in lines.iter().enumerate() {
        batch.text(line, [x0 + 6.0, y0 + 5.0 + i as f32 * 12.0], 0xFFFF_FFFF, true);
    }
}

pub fn health_line(hp: f32, max: f32) -> String {
    format!("HP: {:.0} / {:.0}", hp.max(0.0), max.max(0.0))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn health_format() {
        assert_eq!(health_line(20.0, 20.0), "HP: 20 / 20");
        assert_eq!(health_line(7.4, 20.0), "HP: 7 / 20");
        assert_eq!(health_line(-1.0, 20.0), "HP: 0 / 20");
    }
}

