//! Prędkościomierz — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Prędkość pozioma z różnicy pozycji kamery między klatkami.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, KeyConflictContext,
    KeyRegistration, RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_speed";
#[derive(Debug)]
pub struct State { pub shown: bool, pub offset_y: f64, pub last_pos: Option<[f64; 3]>, pub last_ms: u64, pub speed: f64 }
impl Default for State {
    fn default() -> Self { Self { shown: true, offset_y: 128.0, last_pos: None, last_ms: 0, speed: 0.0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let Some(cam) = host.camera() else { return Vec::new() };
        let now = host.millis();
        let mut s = self.state();
        if let Some(prev) = s.last_pos {
            let dt = now.saturating_sub(s.last_ms);
            if dt >= 100 {
                s.speed = speed_bps(prev, cam.position, dt);
                s.last_pos = Some(cam.position);
                s.last_ms = now;
            }
        } else {
            s.last_pos = Some(cam.position);
            s.last_ms = now;
        }
        vec![format!("Prędkość: {:.1} bl/s", s.speed)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_speed.offset_y", 0.0, 600.0, 2.0, 128.0)
            .tooltip("setting.horizon_plus_speed.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "offset_y" {
            if let Some(v) = host.setting_f64("offset_y") {
                self.state().offset_y = v.clamp(0.0, 600.0);
            }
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

pub fn speed_bps(a: [f64; 3], b: [f64; 3], dt_ms: u64) -> f64 {
    if dt_ms == 0 { return 0.0; }
    let dx = b[0] - a[0];
    let dz = b[2] - a[2];
    (dx * dx + dz * dz).sqrt() * 1000.0 / dt_ms as f64
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn speed_math() {
        assert!((speed_bps([0.0,0.0,0.0],[3.0,99.0,4.0],1000) - 5.0).abs() < 1e-9);
        assert_eq!(speed_bps([0.0,0.0,0.0],[1.0,0.0,0.0],0), 0.0);
    }
}
