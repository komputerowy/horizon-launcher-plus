//! Alarm wytrzymałości — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Ostrzega, gdy zbroja albo przedmiot w ręce ma wytrzymałość równą lub niższą niż próg procentowy z Configu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, EquipmentSlot, Hand, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_durability_alert";
#[derive(Debug)]
pub struct State { pub threshold_percent: f64, pub cooldown_minutes: f64, pub sound: bool, pub last_alert_ms: u64, pub last_label: String }
impl Default for State {
    fn default() -> Self { Self { threshold_percent: 10.0, cooldown_minutes: 3.0, sound: true, last_alert_ms: 0, last_label: String::new() } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("threshold_percent") { s.threshold_percent = v; }
        if let Some(v) = host.setting_f64("cooldown_minutes") { s.cooldown_minutes = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("threshold_percent", "setting.horizon_plus_durability_alert.threshold_percent", 1.0, 90.0, 1.0, 10.0)
            .tooltip("setting.horizon_plus_durability_alert.threshold_percent.tooltip"));
        let _ = r.register_setting(SettingSpec::range("cooldown_minutes", "setting.horizon_plus_durability_alert.cooldown_minutes", 1.0, 30.0, 1.0, 3.0)
            .tooltip("setting.horizon_plus_durability_alert.cooldown_minutes.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_durability_alert.sound", true)
            .tooltip("setting.horizon_plus_durability_alert.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut alert: Option<(String, u32, bool)> = None;
        if let Some(player) = host.local_player() {
            if let Some(living) = host.living(player.entity()) {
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
                if let Some((label, pct)) = worst {
                    let mut s = self.state();
                    if (pct as f64) <= s.threshold_percent
                        && (s.last_label != label
                            || host.millis().saturating_sub(s.last_alert_ms) >= (s.cooldown_minutes as u64) * 60_000) {
                        s.last_alert_ms = host.millis();
                        s.last_label = label.to_string();
                        alert = Some((label.to_string(), pct, s.sound));
                    }
                }
            }
        }
        if let Some((label, pct, sound)) = alert {
            let _ = host.show_action_bar(Text::literal(format!("{label}: tylko {pct}% wytrzymałości!")));
            if sound { host.play_local_sound(&SoundPlay::ui("minecraft:block.anvil.land"), 0); }
        }
    }
}

pub fn durability_percent(damage: u32, max_damage: u32) -> Option<u32> {
    if max_damage == 0 { return None; }
    let left = max_damage.saturating_sub(damage);
    Some((left as u64 * 100 / max_damage as u64) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn durability_math() {
        assert_eq!(durability_percent(95, 100), Some(5));
        assert_eq!(durability_percent(0, 0), None);
    }
}

