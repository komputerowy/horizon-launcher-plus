//! Cooldown ataku — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje naładowanie ataku jako pasek; pełny pasek oznacza atak z pełną siłą. Pasek znika, gdy atak jest w pełni naładowany (opcja w Configu).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_attack_cooldown";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub hide_when_full: bool }
impl Default for State {
    fn default() -> Self { Self { offset_x: 8.0, offset_y: 442.0, hide_when_full: true } }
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
        if let Some(v) = host.setting_bool("hide_when_full") { s.hide_when_full = v; }
    }
    fn bar(&self, host: &dyn ClientHost) -> Option<(String, f32, u32)> {
        let scale = host.local_attack_strength_scale(1.0)?;
        if self.state().hide_when_full && scale >= 0.999 { return None; }
        Some((format!("Atak: {:.0}%", scale.clamp(0.0, 1.0) * 100.0), scale, 0xE5_C832))
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_attack_cooldown.offset_x", 0.0, 900.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_attack_cooldown.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_attack_cooldown.offset_y", 0.0, 600.0, 2.0, 442.0)
            .tooltip("setting.horizon_plus_attack_cooldown.offset_y.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("hide_when_full", "setting.horizon_plus_attack_cooldown.hide_when_full", true)
            .tooltip("setting.horizon_plus_attack_cooldown.hide_when_full.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);

    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let Some((label, frac, color)) = self.bar(host) else { return };
        let (x, y) = { let s = self.state(); (s.offset_x as f32, s.offset_y as f32) };
        draw_bar(event.batch, x, y, &label, frac, color);
    }
}

fn draw_bar(batch: &mut dyn mod_api::DrawContext, x0: f32, y0: f32, label: &str, frac: f32, color: u32) {
    let w = 160.0f32;
    batch.fill([x0, y0, w, 30.0], 0x7800_0000);
    batch.text(label, [x0 + 6.0, y0 + 4.0], 0xFFFF_FFFF, true);
    batch.fill([x0 + 6.0, y0 + 18.0, w - 12.0, 6.0], 0xFF33_3333);
    let fw = (w - 12.0) * frac.clamp(0.0, 1.0);
    if fw > 0.0 { batch.fill([x0 + 6.0, y0 + 18.0, fw, 6.0], 0xFF00_0000 | (color & 0xFF_FFFF)); }
}

pub fn attack_percent(scale: f32) -> u32 {
    (scale.clamp(0.0, 1.0) * 100.0).round() as u32
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn attack_math() {
        assert_eq!(attack_percent(1.0), 100);
        assert_eq!(attack_percent(0.5), 50);
        assert_eq!(attack_percent(2.0), 100);
    }
}

