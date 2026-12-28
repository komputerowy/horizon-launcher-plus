//! Waypointy serwera — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Lista waypointów z paska lokatora (te, które
//! wysyła serwer) w lewym dolnym rogu, z odległością do celów blokowych.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, ClientWaypointId, ClientWaypointTarget,
    GuiRenderPostEvent, Hooks, RegistrationContext, Registrar, SettingSpec};
pub const ID: &str = "horizon_plus_server_waypoints";
#[derive(Debug)]
pub struct State { pub max_lines: f64 }
impl Default for State { fn default() -> Self { Self { max_lines: 6.0 } } }

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}
pub fn id_label(id: &ClientWaypointId) -> String {
    match id {
        ClientWaypointId::Name(name) => name.clone(),
        ClientWaypointId::Uuid(uuid) => format!("Gracz {:08x}", (uuid >> 96) as u32),
        _ => "Waypoint".to_string(),
    }
}
pub fn target_label(target: &ClientWaypointTarget, camera: Option<[f64; 3]>) -> String {
    match target {
        &ClientWaypointTarget::Empty => "bez celu".to_string(),
        &ClientWaypointTarget::Block(pos) => match camera {
            Some(cam) => format!("{} / {} / {} · {:.0} m", pos.x, pos.y, pos.z,
                distance(cam, [pos.x as f64, pos.y as f64, pos.z as f64])),
            None => format!("{} / {} / {}", pos.x, pos.y, pos.z),
        },
        &ClientWaypointTarget::Chunk([cx, cz]) => format!("chunk {cx} / {cz}"),
        &ClientWaypointTarget::Azimuth(rad) =>
            format!("azmut {:.0}°", (rad.to_degrees()).rem_euclid(360.0)),
        &_ => "cel".to_string(),
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range(
            "max_lines", "setting.horizon_plus_server_waypoints.max_lines",
            1.0, 12.0, 1.0, 6.0)
            .tooltip("setting.horizon_plus_server_waypoints.max_lines.tooltip"));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if let Some(v) = host.setting_f64("max_lines") {
            self.state().max_lines = v.clamp(1.0, 12.0);
        }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let Some(waypoints) = host.client_session().client_waypoints() else { return };
        if waypoints.entries.is_empty() { return; }
        let camera = host.camera().map(|c| c.position);
        let max = self.state().max_lines as usize;
        let mut lines = vec![format!("Waypointy serwera ({})", waypoints.entries.len())];
        for entry in waypoints.entries.iter().take(max) {
            lines.push(format!("◆ {} · {}", id_label(&entry.id),
                target_label(&entry.target, camera)));
        }
        let size = event.batch.size();
        let w = lines.iter().map(|l| event.batch.text_width(l))
            .fold(0.0f32, f32::max) + 12.0;
        let h = lines.len() as f32 * 12.0 + 8.0;
        let y = (size[1] - 64.0 - h).max(0.0);
        event.batch.fill([8.0, y, w, h], 0x7800_0000);
        for (i, line) in lines.iter().enumerate() {
            event.batch.text(line, [14.0, y + 5.0 + i as f32 * 12.0],
                0xFFFF_FFFF, true);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels() {
        assert_eq!(id_label(&ClientWaypointId::Name("Baza".into())), "Baza");
        assert_eq!(target_label(&ClientWaypointTarget::Chunk([2, -3]), None),
            "chunk 2 / -3");
        assert_eq!(distance([0.0, 0.0, 0.0], [3.0, 4.0, 0.0]), 5.0);
    }
}
