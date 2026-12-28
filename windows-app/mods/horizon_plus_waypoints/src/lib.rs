//! Własne waypointy — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API). Klawisz dodaje punkt w miejscu gracza, znaczniki
//! widać na ekranie z odległością, lista u góry na środku. Punkty zapisują
//! się w pliku danych moda i zostają po restarcie gry.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, ConfigPath, GuiRenderPostEvent, Hooks,
    KeyConflictContext, KeyRegistration, RegistrationContext, Registrar, SettingSpec, Text};
pub const ID: &str = "horizon_plus_waypoints";
#[derive(Debug, Default)]
pub struct State {
    pub points: Vec<Point>, pub loaded: bool, pub color: u32, pub max_distance: f64,
}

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

impl Mod {
    fn load(&self, host: &dyn ClientHost) {
        if self.state().loaded { return; }
        self.state().loaded = true;
        if let Ok(path) = ConfigPath::new("waypoints.txt") {
            if let Ok(bytes) = host.data_files().read(&path) {
                self.state().points = parse(&String::from_utf8_lossy(&bytes));
            }
        }
    }
    fn save(&self, host: &dyn ClientHost) {
        if let Ok(path) = ConfigPath::new("waypoints.txt") {
            let text = serialize(&self.state().points);
            let _ = host.data_files().write(&path, text.as_bytes());
        }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("add", "key.keyboard.unknown")
            .label("key.horizon_plus_waypoints.add").context(KeyConflictContext::InGame));
        r.register_key_mapping(KeyRegistration::new("remove_last", "key.keyboard.unknown")
            .label("key.horizon_plus_waypoints.remove_last").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::color(
            "color", "setting.horizon_plus_waypoints.color", 0xFFD54F)
            .tooltip("setting.horizon_plus_waypoints.color.tooltip"));
        let _ = r.register_setting(SettingSpec::range(
            "max_distance", "setting.horizon_plus_waypoints.max_distance",
            0.0, 10000.0, 50.0, 0.0)
            .tooltip("setting.horizon_plus_waypoints.max_distance.tooltip"));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) { return; }
        self.load(host);
        {
            let mut s = self.state();
            if let Some(c) = host.setting_color("color") { s.color = c; }
            if let Some(v) = host.setting_f64("max_distance") {
                s.max_distance = v.clamp(0.0, 10000.0);
            }
        }
        if host.consume_click(ID, "add") {
            if let Some(cam) = host.camera() {
                let n = self.state().points.len() + 1;
                self.state().points.push(Point {
                    name: format!("Punkt {n}"), pos: cam.position,
                    dimension: cam.dimension.clone(),
                });
                self.save(host);
                let _ = host.show_action_bar(Text::literal(
                    format!("Dodano waypoint: Punkt {n}")));
            }
        }
        if host.consume_click(ID, "remove_last") {
            if let Some(p) = self.state().points.pop() {
                self.save(host);
                let _ = host.show_action_bar(Text::literal(
                    format!("Usunięto waypoint: {}", p.name)));
            }
        }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let Some(cam) = host.camera() else { return };
        let (points, color, max_distance) = {
            let s = self.state();
            (s.points.clone(), s.color, s.max_distance)
        };
        let size = event.batch.size();
        let mut lines: Vec<String> = Vec::new();
        for p in points.iter().filter(|p| p.dimension == cam.dimension) {
            let dist = distance(cam.position, p.pos);
            if max_distance > 0.0 && dist > max_distance { continue; }
            if lines.len() < 6 {
                lines.push(format!("◆ {} · {:.0} m", p.name, dist));
            }
            if let Some(ndc) = host.project([p.pos[0], p.pos[1] + 1.0, p.pos[2]]) {
                let x = ((ndc[0] + 1.0) / 2.0 * size[0]).clamp(24.0, (size[0] - 24.0).max(24.0));
                let y = ((1.0 - ndc[1]) / 2.0 * size[1]).clamp(24.0, (size[1] - 24.0).max(24.0));
                draw_marker(event.batch, x, y,
                    &format!("{} {:.0} m", p.name, dist), color);
            }
        }
        if !lines.is_empty() {
            let w = lines.iter().map(|l| event.batch.text_width(l))
                .fold(0.0f32, f32::max) + 12.0;
            let x = ((size[0] - w) / 2.0).max(0.0);
            let h = lines.len() as f32 * 12.0 + 8.0;
            event.batch.fill([x, 44.0, w, h], 0x7800_0000);
            for (i, line) in lines.iter().enumerate() {
                event.batch.text(line, [x + 6.0, 49.0 + i as f32 * 12.0],
                    0xFFFF_FFFF, true);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_and_load() {
        let pts = vec![Point { name: "Punkt 1".into(), pos: [1.5, 64.0, -2.25],
            dimension: "minecraft:the_nether".into() }];
        assert_eq!(parse(&serialize(&pts)), pts);
        assert!(parse("śmieci\n|1|2|3").is_empty());
        assert_eq!(distance([0.0, 0.0, 0.0], [3.0, 4.0, 0.0]), 5.0);
    }
}
