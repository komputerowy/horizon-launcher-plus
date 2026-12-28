//! Najsłabszy element — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje tylko jeden, najbardziej zużyty element ekwipunku (zbroja i ręce) z jego procentem wytrzymałości. Pozycję ramki ustawisz w Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, EquipmentSlot, GuiRenderPostEvent, Hand, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_durability_lowest";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 8.0, offset_y: 340.0 } }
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
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let Some(player) = host.local_player() else { return Vec::new() };
        let Some(living) = host.living(player.entity()) else { return Vec::new() };
        let mut worst: Option<(&str, u32)> = None;
        let slots = [("Hełm", EquipmentSlot::Head), ("Napierśnik", EquipmentSlot::Chest),
                     ("Spodnie", EquipmentSlot::Legs), ("Buty", EquipmentSlot::Feet)];
        for (label, slot) in slots {
            if let Some(stack) = living.equipment(host, slot) {
                if let Some(pct) = host.max_damage(stack.item())
                    .and_then(|max| durability_percent(stack.damage(), max)) {
                    if worst.map(|(_, w)| pct < w).unwrap_or(true) { worst = Some((label, pct)); }
                }
            }
        }
        for (label, hand) in [("Główna ręka", Hand::Main), ("Druga ręka", Hand::Off)] {
            if let Some(stack) = host.local_held_stack(hand) {
                if let Some(pct) = host.max_damage(stack.item())
                    .and_then(|max| durability_percent(stack.damage(), max)) {
                    if worst.map(|(_, w)| pct < w).unwrap_or(true) { worst = Some((label, pct)); }
                }
            }
        }
        match worst { Some((label, pct)) => vec![lowest_line(label, pct)], None => Vec::new() }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_durability_lowest.offset_x", 0.0, 900.0, 2.0, 8.0)
            .tooltip("setting.horizon_plus_durability_lowest.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_durability_lowest.offset_y", 0.0, 600.0, 2.0, 340.0)
            .tooltip("setting.horizon_plus_durability_lowest.offset_y.tooltip"));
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

pub fn lowest_line(label: &str, pct: u32) -> String {
    format!("Najsłabszy: {label} {pct}%")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lowest_format() {
        assert_eq!(lowest_line("Buty", 5), "Najsłabszy: Buty 5%");
        assert_eq!(durability_percent(95, 100), Some(5));
    }
}

