//! FPS i czas klatki — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Wariant HUD w slocie, który nie nachodzi na istniejące
//! mody biblioteki (prawa kolumna / dół ekranu / środek u góry).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_fps_frametime";
#[derive(Debug)]
pub struct State { pub offset_y: f64, pub frames: u32, pub window_start: u64, pub fps: u32 }
impl Default for State {
    fn default() -> Self { Self { offset_y: 38.0, frames: 0, window_start: 0, fps: 0 } }
}

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Mod {
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let mut s = self.state();
        s.frames += 1;
        let now = host.millis();
        if s.window_start == 0 { s.window_start = now; }
        let elapsed = now.saturating_sub(s.window_start);
        if elapsed >= 500 {
            s.fps = fps_from_frames(s.frames, elapsed);
            s.frames = 0;
            s.window_start = now;
        }
        vec![format!("{} FPS · {:.1} ms", s.fps, frame_ms(s.fps))]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_fps_frametime.offset_y", 0.0, 600.0, 2.0, 38.0)
            .tooltip("setting.horizon_plus_fps_frametime.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "offset_y" {
            if let Some(v) = host.setting_f64("offset_y") {
                self.state().offset_y = v.clamp(0.0, 600.0);
            }
        }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if let Some(v) = host.setting_f64("offset_y") {
            self.state().offset_y = v.clamp(0.0, 600.0);
        }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let lines = self.lines(host);
        if lines.is_empty() { return; }
        let y = self.state().offset_y as f32;
        let size = event.batch.size();
        let w = box_width(event.batch, &lines);
        let x = (size[0] - w - 8.0).max(0.0);
        draw_box(event.batch, x, y, &lines);
    }
}

fn draw_box(batch: &mut dyn mod_api::DrawContext, x: f32, y: f32, lines: &[String]) {
    if lines.is_empty() { return; }
    let w = lines.iter().map(|l| batch.text_width(l)).fold(0.0f32, f32::max) + 12.0;
    let h = lines.len() as f32 * 12.0 + 8.0;
    batch.fill([x, y, w, h], 0x7800_0000);
    for (i, line) in lines.iter().enumerate() {
        batch.text(line, [x + 6.0, y + 5.0 + i as f32 * 12.0], 0xFFFF_FFFF, true);
    }
}
fn box_width(batch: &mut dyn mod_api::DrawContext, lines: &[String]) -> f32 {
    lines.iter().map(|l| batch.text_width(l)).fold(0.0f32, f32::max) + 12.0
}

pub fn fps_from_frames(frames: u32, elapsed_ms: u64) -> u32 {
    if elapsed_ms == 0 { return 0; }
    ((frames as u64 * 1000) / elapsed_ms) as u32
}
pub fn frame_ms(fps: u32) -> f64 {
    if fps == 0 { 0.0 } else { 1000.0 / fps as f64 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(fps_from_frames(30, 500), 60); assert!((frame_ms(50) - 20.0).abs() < 1e-9); assert_eq!(frame_ms(0), 0.0); }
}
