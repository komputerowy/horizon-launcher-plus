//! Szacowany TPS — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Szacuje TPS serwera z przyrostu czasu gry względem czasu rzeczywistego (to przybliżenie — klient nie dostaje prawdziwego TPS). Pozycję ramki ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_tps_estimate";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub last_game_time: i64, pub last_ms: u64, pub tps: f64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 412.0, offset_y: 178.0, last_game_time: 0, last_ms: 0, tps: 20.0 } }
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
    }
    fn lines(&self, _host: &dyn ClientHost) -> Vec<String> {
        vec![format!("TPS (szac.): {:.1}", self.state().tps)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_tps_estimate.offset_x", 0.0, 900.0, 2.0, 412.0)
            .tooltip("setting.horizon_plus_tps_estimate.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_tps_estimate.offset_y", 0.0, 600.0, 2.0, 178.0)
            .tooltip("setting.horizon_plus_tps_estimate.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        if let Some(clock) = host.clock() {
            let now = host.millis();
            let mut s = self.state();
            if s.last_ms == 0 {
                s.last_game_time = clock.game_time;
                s.last_ms = now;
            } else if now.saturating_sub(s.last_ms) >= 1000 {
                s.tps = estimate_tps(clock.game_time - s.last_game_time, now - s.last_ms);
                s.last_game_time = clock.game_time;
                s.last_ms = now;
            }
        }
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

pub fn estimate_tps(ticks: i64, elapsed_ms: u64) -> f64 {
    if elapsed_ms == 0 || ticks < 0 { return 20.0; }
    (ticks as f64 * 1000.0 / elapsed_ms as f64).clamp(0.0, 20.0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tps_math() {
        assert_eq!(estimate_tps(20, 1000), 20.0);
        assert_eq!(estimate_tps(10, 1000), 10.0);
        assert_eq!(estimate_tps(0, 0), 20.0);
        assert_eq!(estimate_tps(100, 1000), 20.0);
    }
}

