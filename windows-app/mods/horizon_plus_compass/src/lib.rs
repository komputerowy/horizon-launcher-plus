//! Kompas — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Kierunek z yaw kamery (konwencja Minecrafta: 0 = południe).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, KeyConflictContext,
    KeyRegistration, RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_compass";
#[derive(Debug)]
pub struct State { pub shown: bool, pub offset_y: f64 }
impl Default for State {
    fn default() -> Self { Self { shown: true, offset_y: 68.0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        if !self.state().shown { return Vec::new(); }
        let Some(cam) = host.camera() else { return Vec::new() };
        vec![compass_line(cam.yaw)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.f8")
            .label("key.horizon_plus_compass.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_compass.offset_y", 0.0, 600.0, 2.0, 68.0)
            .tooltip("setting.horizon_plus_compass.offset_y.tooltip"));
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

/// Kierunek świata z yaw Minecrafta: 0=S, 90=W, 180=N, 270=E.
pub fn direction_name(yaw: f32) -> &'static str {
    let y = yaw.rem_euclid(360.0);
    match ((y + 22.5) / 45.0) as i32 % 8 {
        0 => "S", 1 => "SW", 2 => "W", 3 => "NW",
        4 => "N", 5 => "NE", 6 => "E", _ => "SE",
    }
}
pub fn compass_line(yaw: f32) -> String {
    format!("Kierunek: {} ({:.0}\u{b0})", direction_name(yaw), yaw.rem_euclid(360.0))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directions() {
        assert_eq!(direction_name(0.0), "S");
        assert_eq!(direction_name(90.0), "W");
        assert_eq!(direction_name(180.0), "N");
        assert_eq!(direction_name(270.0), "E");
        assert_eq!(direction_name(-90.0), "E");
        assert_eq!(direction_name(45.0), "SW");
        assert_eq!(direction_name(359.0), "S");
    }
}
