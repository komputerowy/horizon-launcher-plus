//! Wytrzymałość w tooltipie — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, ItemTooltipEvent, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, Text};
pub const ID: &str = "horizon_plus_tooltip_durability";
#[derive(Debug)]
pub struct State { pub show_percent: bool,  }
impl Default for State {
    fn default() -> Self { Self { show_percent: true,  } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn apply_setting(&self, host: &mut dyn ClientHost, event: &SettingChangedEvent<'_>) {
        if event.mod_id != ID { return; }
        let mut s = self.state();
        match event.key {
            "show_percent" => if let Some(v) = host.setting_bool("show_percent") { s.show_percent = v; },
            _ => {}
        }
    }
}

pub fn durability_line(damage: u32, max: u32, show_percent: bool) -> Option<String> {
    if max == 0 { return None; }
    let left = max.saturating_sub(damage.min(max));
    if show_percent {
        Some(format!("Wytrzymałość: {left}/{max} ({}%)", left * 100 / max))
    } else {
        Some(format!("Wytrzymałość: {left}/{max}"))
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("show_percent", "setting.horizon_plus_tooltip_durability.show_percent", true)
            .tooltip("setting.horizon_plus_tooltip_durability.show_percent.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn item_tooltip(&self, host: &dyn ClientHost, event: &mut ItemTooltipEvent<'_>) {
        if !host.on(ID) { return; }
        if let Some(max) = host.max_damage(event.stack.item()) {
            if let Some(line) = durability_line(event.stack.damage(), max, self.state().show_percent) {
                event.lines.push((Text::literal(line), u32::MAX));
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durability_text() {
        assert_eq!(durability_line(127, 250, true).unwrap(), "Wytrzymałość: 123/250 (49%)");
        assert_eq!(durability_line(0, 100, false).unwrap(), "Wytrzymałość: 100/100");
        assert_eq!(durability_line(5, 0, true), None);
    }
}
