//! Kierunek w stopniach — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Wariant HUD w slocie, który nie nachodzi na istniejące
//! mody biblioteki (prawa kolumna / dół ekranu / środek u góry).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_compass_degrees";
#[derive(Debug)]
pub struct State { pub offset_y: f64 }
impl Default for State {
    fn default() -> Self { Self { offset_y: 128.0 } }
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
        let Some(cam) = host.camera() else { return Vec::new() };
        vec![degrees_line(cam.yaw, cam.pitch)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_compass_degrees.offset_y", 0.0, 600.0, 2.0, 128.0)
            .tooltip("setting.horizon_plus_compass_degrees.offset_y.tooltip"));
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

pub fn direction_name(yaw: f32) -> &'static str {
    let y = yaw.rem_euclid(360.0);
    match ((y + 22.5) / 45.0) as i32 % 8 {
        0 => "S", 1 => "SW", 2 => "W", 3 => "NW",
        4 => "N", 5 => "NE", 6 => "E", _ => "SE",
    }
}
pub fn degrees_line(yaw: f32, pitch: f32) -> String {
    format!("Azmut {:.0}° {} · pochylenie {:.0}°",
        yaw.rem_euclid(360.0), direction_name(yaw), pitch)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(degrees_line(270.0, -10.0), "Azmut 270° E · pochylenie -10°"); }
}
