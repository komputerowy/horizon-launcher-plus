//! Odległość celu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Dystans z view_hit (raycast celownika).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, KeyConflictContext,
    KeyRegistration, RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_target";
#[derive(Debug)]
pub struct State { pub shown: bool, pub offset_y: f64 }
impl Default for State {
    fn default() -> Self { Self { shown: true, offset_y: 158.0 } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        match host.view_hit() {
            Some((distance, _)) => vec![target_line(distance)],
            None => vec!["Cel: —".to_string()],
        }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_target.offset_y", 0.0, 600.0, 2.0, 158.0)
            .tooltip("setting.horizon_plus_target.offset_y.tooltip"));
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

pub fn target_line(distance: f32) -> String {
    if distance.is_finite() && distance >= 0.0 {
        format!("Cel: {:.1} bl", distance)
    } else {
        "Cel: —".to_string()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target_math() {
        assert_eq!(target_line(5.25), "Cel: 5.2 bl");
        assert_eq!(target_line(f32::NAN), "Cel: —");
        assert_eq!(target_line(-1.0), "Cel: —");
    }
}
