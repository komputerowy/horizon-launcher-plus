//! Współrzędne XYZ — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pozycja kamery z ClientHost::camera.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, KeyConflictContext,
    KeyRegistration, RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_coords";
#[derive(Debug)]
pub struct State { pub shown: bool, pub offset_y: f64 }
impl Default for State {
    fn default() -> Self { Self { shown: true, offset_y: 38.0 } }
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
        vec![coords_line(cam.position), chunk_line(cam.position)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.f7")
            .label("key.horizon_plus_coords.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_coords.offset_y", 0.0, 600.0, 2.0, 38.0)
            .tooltip("setting.horizon_plus_coords.offset_y.tooltip"));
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

pub fn coords_line(p: [f64; 3]) -> String {
    format!("XYZ: {:.1} / {:.1} / {:.1}", p[0], p[1], p[2])
}
pub fn chunk_line(p: [f64; 3]) -> String {
    format!("Chunk: {} / {}", chunk_of(p[0]), chunk_of(p[2]))
}
pub fn chunk_of(v: f64) -> i64 { (v / 16.0).floor() as i64 }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coords_and_chunk() {
        assert_eq!(coords_line([1.25, 64.0, -3.5]), "XYZ: 1.2 / 64.0 / -3.5");
        assert_eq!(chunk_of(0.0), 0);
        assert_eq!(chunk_of(15.9), 0);
        assert_eq!(chunk_of(16.0), 1);
        assert_eq!(chunk_of(-0.1), -1);
        assert_eq!(chunk_of(-16.0), -1);
        assert_eq!(chunk_line([32.0, 0.0, -17.0]), "Chunk: 2 / -2");
    }
}
