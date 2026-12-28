//! Wykres pingu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje wykres pingu z ostatniej minuty (słupki co sekundę) oraz wartości bieżącą, minimalną, średnią i maksymalną. Pozycję ramki ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_ping_graph";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub samples: std::collections::VecDeque<u32>, pub last_sample_ms: u64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 412.0, offset_y: 8.0, samples: std::collections::VecDeque::new(), last_sample_ms: 0 } }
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
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_ping_graph.offset_x", 0.0, 900.0, 2.0, 412.0)
            .tooltip("setting.horizon_plus_ping_graph.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_ping_graph.offset_y", 0.0, 600.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_ping_graph.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let now = host.millis();
        let mut s = self.state();
        if now.saturating_sub(s.last_sample_ms) >= 1000 {
            if let Some(ping) = host.client_session().client_latency() {
                s.samples.push_back(ping);
                while s.samples.len() > 60 { s.samples.pop_front(); }
                s.last_sample_ms = now;
            }
        }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let s = self.state();
        if s.samples.is_empty() { return; }
        let (x, y) = (s.offset_x as f32, s.offset_y as f32);
        let label = ping_stats_line(&s.samples.iter().copied().collect::<Vec<_>>());
        event.batch.fill([x, y, 160.0, 44.0], 0x7800_0000);
        event.batch.text(&label, [x + 6.0, y + 4.0], 0xFFFF_FFFF, true);
        let max = (*s.samples.iter().max().unwrap_or(&1)).max(50) as f32;
        for (i, ping) in s.samples.iter().enumerate() {
            let h = (*ping as f32 / max * 22.0).max(1.0);
            event.batch.fill([x + 6.0 + i as f32 * 2.4, y + 40.0 - h, 2.0, h], 0xFF55_C8FF);
        }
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

pub fn ping_stats_line(samples: &[u32]) -> String {
    if samples.is_empty() { return "Ping: brak danych".to_string(); }
    let cur = *samples.last().unwrap();
    let min = *samples.iter().min().unwrap();
    let max = *samples.iter().max().unwrap();
    let avg = samples.iter().sum::<u32>() / samples.len() as u32;
    format!("Ping {cur} ms (min {min}, śr {avg}, max {max})")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stats_format() {
        assert_eq!(ping_stats_line(&[10, 20, 60]), "Ping 60 ms (min 10, śr 30, max 60)");
        assert_eq!(ping_stats_line(&[]), "Ping: brak danych");
    }
}

