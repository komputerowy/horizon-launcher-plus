//! Licznik CPS — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Kliki lewego/prawego przycisku myszy z
//! ostatniej sekundy (hook mouse_button_pre, tylko w grze).
use std::collections::VecDeque;
use std::sync::Mutex;
use mod_api::{ClientHost, Flow, GuiRenderPostEvent, Hooks, MouseButtonPreEvent,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_cps";
#[derive(Debug, Default)]
pub struct State { pub left: VecDeque<u64>, pub right: VecDeque<u64>, pub offset_y: f64 }
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}
pub fn prune(clicks: &mut VecDeque<u64>, now: u64) {
    while clicks.front().is_some_and(|t| now.saturating_sub(*t) >= 1000) {
        clicks.pop_front();
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "offset_y", "setting.horizon_plus_cps.offset_y", 0.0, 600.0, 2.0, 218.0)
            .tooltip("setting.horizon_plus_cps.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID && event.key == "offset_y" {
            if let Some(v) = host.setting_f64("offset_y") {
                self.state().offset_y = v.clamp(0.0, 600.0);
            }
        }
    }
    fn mouse_button_pre(&self, host: &mut dyn ClientHost, event: &mut MouseButtonPreEvent) -> Flow {
        if event.pressed && host.playing() {
            let now = host.millis();
            let mut s = self.state();
            match event.button {
                0 => { s.left.push_back(now); prune(&mut s.left, now); }
                1 => { s.right.push_back(now); prune(&mut s.right, now); }
                _ => {}
            }
        }
        Flow::Continue
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let now = host.millis();
        let mut s = self.state();
        prune(&mut s.left, now);
        prune(&mut s.right, now);
        let line = format!("CPS: {} | {}", s.left.len(), s.right.len());
        let y = if s.offset_y > 0.0 { s.offset_y as f32 } else { 218.0 };
        draw_lines(event.batch, y, &[line]);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prune_window() {
        let mut clicks: VecDeque<u64> = [0, 500, 999, 1000].into();
        prune(&mut clicks, 1000);
        assert_eq!(clicks.len(), 3);
        prune(&mut clicks, 2000);
        assert_eq!(clicks.len(), 0);
    }
}
