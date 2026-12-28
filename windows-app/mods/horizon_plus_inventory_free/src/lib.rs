//! Wolne sloty — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje, ile slotów ekwipunku jest wolnych i ile przedmiotów masz łącznie. Pozycję ramki ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_inventory_free";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub total_slots: f64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 8.0, offset_y: 510.0, total_slots: 36.0 } }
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
        if let Some(v) = host.setting_f64("total_slots") { s.total_slots = v; }
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let Some(player) = host.local_player() else { return Vec::new() };
        let Some(inv) = player.inventory(host) else { return Vec::new() };
        let total = self.state().total_slots as usize;
        let used = inv.len().min(total);
        vec![free_line(total - used, total)]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_inventory_free.offset_x", 0.0, 900.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_inventory_free.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_inventory_free.offset_y", 0.0, 600.0, 2.0, 510.0)
            .tooltip("setting.horizon_plus_inventory_free.offset_y.tooltip"));
        let _ = r.register_setting(SettingSpec::range("total_slots", "setting.horizon_plus_inventory_free.total_slots", 9.0, 54.0, 1.0, 36.0)
            .tooltip("setting.horizon_plus_inventory_free.total_slots.tooltip"));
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
        let lines = self.lines(host);
        if lines.is_empty() { return; }
        let (x, y) = { let s = self.state(); (s.offset_x as f32, s.offset_y as f32) };
        draw_lines(event.batch, x, y, &lines);
    }
}

fn draw_lines(batch: &mut dyn mod_api::DrawContext, x0: f32, y0: f32, lines: &[String]) {
    if lines.is_empty() { return; }
    let w = lines.iter().map(|l| batch.text_width(l)).fold(0.0f32, f32::max) + 12.0;
    let h = lines.len() as f32 * 12.0 + 8.0;
    batch.fill([x0, y0, w, h], 0x7800_0000);
    for (i, line) in lines.iter().enumerate() {
        batch.text(line, [x0 + 6.0, y0 + 5.0 + i as f32 * 12.0], 0xFFFF_FFFF, true);
    }
}

pub fn free_line(free: usize, total: usize) -> String {
    format!("Wolne sloty: {free} / {total}")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn free_format() {
        assert_eq!(free_line(10, 36), "Wolne sloty: 10 / 36");
        assert_eq!(free_line(0, 36), "Wolne sloty: 0 / 36");
    }
}

