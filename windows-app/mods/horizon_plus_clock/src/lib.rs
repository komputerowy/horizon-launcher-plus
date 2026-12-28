//! Zegar w grze — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Czas dnia z ClientHost::clock (0 = wschód słońca, 24000 = doba).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, KeyConflictContext,
    KeyRegistration, RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_clock";
#[derive(Debug)]
pub struct State { pub shown: bool, pub offset_y: f64 }
impl Default for State {
    fn default() -> Self { Self { shown: true, offset_y: 98.0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        if !self.state().shown { return Vec::new(); }
        let Some(clock) = host.clock() else { return Vec::new() };
        vec![clock_line(clock.day_time)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.f9")
            .label("key.horizon_plus_clock.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_clock.offset_y", 0.0, 600.0, 2.0, 98.0)
            .tooltip("setting.horizon_plus_clock.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "offset_y" {
            if let Some(v) = host.setting_f64("offset_y") {
                self.state().offset_y = v.clamp(0.0, 600.0);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if host.consume_click(ID, "toggle") {
            let mut s = self.state();
            s.shown = !s.shown;
        }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let lines = self.lines(host);
        if lines.is_empty() { return; }
        let y = self.state().offset_y as f32;
        draw_lines(event.batch, y, &lines);
    }
}

fn draw_lines(batch: &mut dyn mod_api::DrawContext, y0: f32, lines: &[String]) {
    if lines.is_empty() { return; }
    let w = lines.iter().map(|l| batch.text_width(l)).fold(0.0f32, f32::max) + 12.0;
    let h = lines.len() as f32 * 12.0 + 8.0;
    batch.fill([8.0, y0, w, h], 0x7800_0000);
    for (i, line) in lines.iter().enumerate() {
        batch.text(line, [14.0, y0 + 5.0 + i as f32 * 12.0], 0xFFFF_FFFF, true);
    }
}

/// Godzina gry: tick 0 = 06:00, 6000 = 12:00, 12000 = 18:00, 18000 = 00:00.
pub fn clock_line(day_time: i64) -> String {
    let day = day_time.div_euclid(24000) + 1;
    let tick = day_time.rem_euclid(24000);
    let minutes = (tick * 1440 / 24000 + 360) % 1440;
    format!("Godzina: {:02}:{:02} (dzień {})", minutes / 60, minutes % 60, day)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clock_math() {
        assert_eq!(clock_line(0), "Godzina: 06:00 (dzień 1)");
        assert_eq!(clock_line(6000), "Godzina: 12:00 (dzień 1)");
        assert_eq!(clock_line(12000), "Godzina: 18:00 (dzień 1)");
        assert_eq!(clock_line(18000), "Godzina: 00:00 (dzień 1)");
        assert_eq!(clock_line(24000), "Godzina: 06:00 (dzień 2)");
        assert_eq!(clock_line(-6000), "Godzina: 00:00 (dzień 0)");
    }
}
