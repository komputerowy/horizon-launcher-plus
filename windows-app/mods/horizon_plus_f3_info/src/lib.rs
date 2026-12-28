//! Własne linie F3 — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Sekcja biblioteki w ekranie debugowania F3:
//! pozycja, wymiar, godzina i dzień. Wpis włączysz/wyłączysz w opcjach F3.
use mod_api::{ClientHost, DebugEntry, DebugEntryLinesEvent, DebugGroup, Hooks,
    RegisterDebugEntriesEvent, RegistrationContext, Registrar, SettingSpec};
pub const ID: &str = "horizon_plus_f3_info";
pub const ENTRY: &str = "horizon_plus_f3_info:info";
#[derive(Default)]
struct Mod;
pub fn info_lines(position: [f64; 3], dimension: &str, day_time: i64,
                  show_coords: bool, show_time: bool) -> Vec<String> {
    let mut lines = vec!["§dHorizon Launcher Plus".to_string()];
    if show_coords {
        lines.push(format!("XYZ: {:.1} / {:.1} / {:.1} ({})",
            position[0], position[1], position[2], dimension));
    }
    if show_time {
        let day = day_time.div_euclid(24000) + 1;
        let tick = day_time.rem_euclid(24000);
        let minutes = (tick * 1440 / 24000 + 360) % 1440;
        lines.push(format!("Godzina: {:02}:{:02}, dzień {}",
            minutes / 60, minutes % 60, day));
    }
    lines
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle(
            "show_coords", "setting.horizon_plus_f3_info.show_coords", true)
            .tooltip("setting.horizon_plus_f3_info.show_coords.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle(
            "show_time", "setting.horizon_plus_f3_info.show_time", true)
            .tooltip("setting.horizon_plus_f3_info.show_time.tooltip"));
    }
    fn register_debug_entries(&self, _context: &RegistrationContext,
                              event: &mut RegisterDebugEntriesEvent<'_>) {
        event.entries.push(DebugEntry { id: ENTRY.to_string(), group: DebugGroup::Position });
    }
    fn debug_entry_lines(&self, host: &dyn ClientHost,
                         event: &mut DebugEntryLinesEvent<'_>) {
        if event.id != ENTRY || !host.on(ID) { return; }
        let Some(cam) = host.camera() else { return };
        let day_time = host.clock().map(|c| c.day_time).unwrap_or(0);
        let show_coords = host.setting_bool("show_coords").unwrap_or(true);
        let show_time = host.setting_bool("show_time").unwrap_or(true);
        event.lines.extend(info_lines(cam.position, &cam.dimension, day_time,
            show_coords, show_time));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines() {
        let lines = info_lines([1.0, 64.0, -2.0], "minecraft:overworld", 6000, true, true);
        assert_eq!(lines.len(), 3);
        assert!(lines[1].contains("XYZ: 1.0"));
        assert!(lines[2].contains("12:00"));
        assert_eq!(info_lines([0.0; 3], "x", 0, false, false).len(), 1);
    }
}
