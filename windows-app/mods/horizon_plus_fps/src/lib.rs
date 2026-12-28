//! Licznik FPS — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Klatki liczone w gui_render_post, odświeżanie co 500 ms.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, KeyConflictContext,
    KeyRegistration, RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_fps";
#[derive(Debug)]
pub struct State { pub shown: bool, pub offset_y: f64, pub frames: u32, pub window_start: u64, pub fps: u32 }
impl Default for State {
    fn default() -> Self { Self { shown: true, offset_y: 8.0, frames: 0, window_start: 0, fps: 0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let mut s = self.state();
        if !s.shown { return Vec::new(); }
        s.frames += 1;
        let now = host.millis();
        if s.window_start == 0 { s.window_start = now; }
        let elapsed = now.saturating_sub(s.window_start);
        if elapsed >= 500 {
            s.fps = fps_from_frames(s.frames, elapsed);
            s.frames = 0;
            s.window_start = now;
        }
        vec![format!("FPS: {}", s.fps)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.f6")
            .label("key.horizon_plus_fps.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_fps.offset_y", 0.0, 600.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_fps.offset_y.tooltip"));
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

pub fn fps_from_frames(frames: u32, elapsed_ms: u64) -> u32 {
    if elapsed_ms == 0 { return 0; }
    ((frames as u64 * 1000) / elapsed_ms) as u32
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fps_math() {
        assert_eq!(fps_from_frames(60, 1000), 60);
        assert_eq!(fps_from_frames(30, 500), 60);
        assert_eq!(fps_from_frames(10, 0), 0);
        assert_eq!(fps_from_frames(0, 500), 0);
    }
}
