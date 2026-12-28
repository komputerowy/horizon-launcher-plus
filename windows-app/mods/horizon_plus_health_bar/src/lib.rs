//! Pasek zdrowia — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje zdrowie jako kolorowy pasek (zielony, żółty albo czerwony zależnie od poziomu) z liczbami HP. Pozycję i kolor tła paska ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_health_bar";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 8.0, offset_y: 238.0 } }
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
    }
    fn bar(&self, host: &dyn ClientHost) -> Option<(String, f32, u32)> {
        let player = host.local_player()?;
        let living = host.living(player.entity())?;
        let hp = living.health(host)?;
        let max = living.max_health(host)?;
        let frac = health_frac(hp, max);
        Some((format!("HP: {hp:.0} / {max:.0}"), frac, health_color(frac)))
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_health_bar.offset_x", 0.0, 900.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_health_bar.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_health_bar.offset_y", 0.0, 600.0, 2.0, 238.0)
            .tooltip("setting.horizon_plus_health_bar.offset_y.tooltip"));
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

pub fn health_frac(hp: f32, max: f32) -> f32 {
    if max <= 0.0 { return 0.0; }
    (hp / max).clamp(0.0, 1.0)
}
pub fn health_color(frac: f32) -> u32 {
    if frac > 0.5 { 0x3DDC_54 } else if frac > 0.25 { 0xFFC0_28 } else { 0xE5_3333 }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frac_and_color() {
        assert_eq!(health_frac(10.0, 20.0), 0.5);
        assert_eq!(health_frac(30.0, 20.0), 1.0);
        assert_eq!(health_frac(5.0, 0.0), 0.0);
        assert_eq!(health_color(0.9), 0x3DDC_54);
        assert_eq!(health_color(0.4), 0xFFC0_28);
        assert_eq!(health_color(0.1), 0xE5_3333);
    }
}

