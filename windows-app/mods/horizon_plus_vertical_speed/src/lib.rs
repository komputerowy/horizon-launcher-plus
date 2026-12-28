//! Prędkość pionowa — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje prędkość pionową w blokach na sekundę; spadanie szybsze niż próg z Configu oznaczone jest wykrzyknikiem. Pozycję ramki ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_vertical_speed";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub warn_fall: f64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 210.0, offset_y: 178.0, warn_fall: 15.0 } }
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
        if let Some(v) = host.setting_f64("warn_fall") { s.warn_fall = v; }
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let Some(player) = host.local_player() else { return Vec::new() };
        let Some(v) = player.entity().velocity(host) else { return Vec::new() };
        vec![vy_line(v[1] * 20.0, self.state().warn_fall)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_vertical_speed.offset_x", 0.0, 900.0, 2.0, 210.0)
            .tooltip("setting.horizon_plus_vertical_speed.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_vertical_speed.offset_y", 0.0, 600.0, 2.0, 178.0)
            .tooltip("setting.horizon_plus_vertical_speed.offset_y.tooltip"));
        let _ = r.register_setting(SettingSpec::range("warn_fall", "setting.horizon_plus_vertical_speed.warn_fall", 1.0, 60.0, 1.0, 15.0)
            .tooltip("setting.horizon_plus_vertical_speed.warn_fall.tooltip"));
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

pub fn vy_line(vy: f64, warn_fall: f64) -> String {
    if vy < -warn_fall { format!("Pionowo: {vy:.1} bl/s !") }
    else { format!("Pionowo: {vy:+.1} bl/s") }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vy_format() {
        assert_eq!(vy_line(4.2, 15.0), "Pionowo: +4.2 bl/s");
        assert_eq!(vy_line(-20.0, 15.0), "Pionowo: -20.0 bl/s !");
        assert_eq!(vy_line(0.0, 15.0), "Pionowo: +0.0 bl/s");
    }
}

