//! Wytrzymałość zbroi — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje wytrzymałość każdego kawałka zbroi w procentach; elementy poniżej progu z Configu oznaczone są wykrzyknikiem. Pozycję ramki ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, EquipmentSlot, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_armor_durability";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub warn_percent: f64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 8.0, offset_y: 340.0, warn_percent: 20.0 } }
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
        if let Some(v) = host.setting_f64("warn_percent") { s.warn_percent = v; }
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let Some(player) = host.local_player() else { return Vec::new() };
        let Some(living) = host.living(player.entity()) else { return Vec::new() };
        let warn = self.state().warn_percent as u32;
        let slots = [("Hełm", EquipmentSlot::Head), ("Napierśnik", EquipmentSlot::Chest),
                     ("Spodnie", EquipmentSlot::Legs), ("Buty", EquipmentSlot::Feet)];
        let mut out = Vec::new();
        for (label, slot) in slots {
            if let Some(stack) = living.equipment(host, slot) {
                if let Some(max) = host.max_damage(stack.item()) {
                    if let Some(pct) = durability_percent(stack.damage(), max) {
                        out.push(piece_line(label, pct, warn));
                    }
                }
            }
        }
        out
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_armor_durability.offset_x", 0.0, 900.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_armor_durability.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_armor_durability.offset_y", 0.0, 600.0, 2.0, 340.0)
            .tooltip("setting.horizon_plus_armor_durability.offset_y.tooltip"));
        let _ = r.register_setting(SettingSpec::range("warn_percent", "setting.horizon_plus_armor_durability.warn_percent", 0.0, 100.0, 5.0, 20.0)
            .tooltip("setting.horizon_plus_armor_durability.warn_percent.tooltip"));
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

pub fn durability_percent(damage: u32, max_damage: u32) -> Option<u32> {
    if max_damage == 0 { return None; }
    let left = max_damage.saturating_sub(damage);
    Some((left as u64 * 100 / max_damage as u64) as u32)
}

pub fn piece_line(label: &str, pct: u32, warn: u32) -> String {
    if pct <= warn { format!("{label}: {pct}% !") } else { format!("{label}: {pct}%") }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durability_math() {
        assert_eq!(durability_percent(0, 100), Some(100));
        assert_eq!(durability_percent(90, 100), Some(10));
        assert_eq!(durability_percent(100, 100), Some(0));
        assert_eq!(durability_percent(0, 0), None);
        assert_eq!(piece_line("Hełm", 10, 20), "Hełm: 10% !");
        assert_eq!(piece_line("Hełm", 80, 20), "Hełm: 80%");
    }
}

