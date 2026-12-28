//! Znacznik miejsca śmierci — mod biblioteki Horizon Launcher Plus
//! (implementacja własna, publiczne API). Ostatnie miejsce śmierci gracza
//! jako znacznik na ekranie z odległością, żeby odzyskać przedmioty.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks,
    RegistrationContext, Registrar, SettingSpec};
pub const ID: &str = "horizon_plus_death_marker";
#[derive(Debug, Default)]
pub struct State { pub color: u32, pub show_distance: bool }

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}


#[derive(Debug, Clone, PartialEq)]
pub struct Point { pub name: String, pub pos: [f64; 3], pub dimension: String }
pub fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    (dx * dx + dy * dy + dz * dz).sqrt()
}
pub fn serialize(points: &[Point]) -> String {
    points.iter()
        .map(|p| format!("{}|{:.2}|{:.2}|{:.2}|{}", p.name, p.pos[0], p.pos[1], p.pos[2], p.dimension))
        .collect::<Vec<_>>().join("\n")
}
pub fn parse(text: &str) -> Vec<Point> {
    text.lines().filter_map(|line| {
        let mut it = line.split('|');
        let name = it.next()?.to_string();
        let pos: [f64; 3] = [it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?];
        let dimension = it.next().unwrap_or("minecraft:overworld").to_string();
        if name.is_empty() || !pos.iter().all(|v| v.is_finite()) { return None; }
        Some(Point { name, pos, dimension })
    }).collect()
}
fn draw_marker(batch: &mut dyn mod_api::DrawContext, x: f32, y: f32, label: &str, color: u32) {
    let argb = 0xFF00_0000 | (color & 0x00FF_FFFF);
    batch.fill([x - 3.0, y - 3.0, 6.0, 6.0], argb);
    let w = batch.text_width(label);
    batch.fill([x - w / 2.0 - 3.0, y - 18.0, w + 6.0, 12.0], 0x7800_0000);
    batch.text(label, [x - w / 2.0, y - 15.0], 0xFFFF_FFFF, true);
}

pub fn dimension_id(dimension: &mod_api::Identifier) -> String {
    format!("{}:{}", dimension.namespace(), dimension.path())
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::color(
            "color", "setting.horizon_plus_death_marker.color", 0xFF5252)
            .tooltip("setting.horizon_plus_death_marker.color.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle(
            "show_distance", "setting.horizon_plus_death_marker.show_distance", true)
            .tooltip("setting.horizon_plus_death_marker.show_distance.tooltip"));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        let mut s = self.state();
        if let Some(c) = host.setting_color("color") { s.color = c; }
        if let Some(v) = host.setting_bool("show_distance") { s.show_distance = v; }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let Some(cam) = host.camera() else { return };
        let Some(player) = host.local_player() else { return };
        let Some(death) = player.last_death_location(host) else { return };
        let pos = death.pos();
        let at = [pos.x as f64 + 0.5, pos.y as f64 + 0.5, pos.z as f64 + 0.5];
        let (color, show_distance) = { let s = self.state(); (s.color, s.show_distance) };
        let size = event.batch.size();
        let same_dimension = dimension_id(death.dimension()) == cam.dimension;
        let dist = distance(cam.position, at);
        if same_dimension {
            if let Some(ndc) = host.project([at[0], at[1] + 1.0, at[2]]) {
                let x = ((ndc[0] + 1.0) / 2.0 * size[0]).clamp(24.0, (size[0] - 24.0).max(24.0));
                let y = ((1.0 - ndc[1]) / 2.0 * size[1]).clamp(24.0, (size[1] - 24.0).max(24.0));
                let label = if show_distance {
                    format!("☠ {:.0} m", dist)
                } else {
                    "☠".to_string()
                };
                draw_marker(event.batch, x, y, &label, color);
            }
        }
        let line = if same_dimension {
            format!("Śmierć: {} / {} / {} · {:.0} m", pos.x, pos.y, pos.z, dist)
        } else {
            format!("Śmierć: {} / {} / {} (inny wymiar)", pos.x, pos.y, pos.z)
        };
        let w = event.batch.text_width(&line) + 12.0;
        let x = ((size[0] - w) / 2.0).max(0.0);
        let y = (size[1] - 88.0).max(0.0);
        event.batch.fill([x, y, w, 20.0], 0x7800_0000);
        event.batch.text(&line, [x + 6.0, y + 5.0], 0xFFFF_FFFF, true);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() {
        assert_eq!(distance([0.0, 0.0, 0.0], [6.0, 8.0, 0.0]), 10.0);
        let pts = parse("Punkt 1|1|2|3|minecraft:overworld");
        assert_eq!(pts.len(), 1);
    }
}
