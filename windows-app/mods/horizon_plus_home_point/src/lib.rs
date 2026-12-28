//! Punkt domu — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Jeden zapisany punkt (dom/baza): znacznik na ekranie
//! i odległość na dole. Zapisuje się w pliku danych moda.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, ConfigPath, GuiRenderPostEvent, Hooks,
    KeyConflictContext, KeyRegistration, RegistrationContext, Registrar, SettingSpec, Text};
pub const ID: &str = "horizon_plus_home_point";
#[derive(Debug, Default)]
pub struct State { pub home: Option<Point>, pub loaded: bool, pub color: u32 }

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
        if let Ok(path) = ConfigPath::new("home.txt") {
            if let Ok(bytes) = host.data_files().read(&path) {
                self.state().home = parse(&String::from_utf8_lossy(&bytes)).into_iter().next();
            }
        }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("set_home", "key.keyboard.unknown")
            .label("key.horizon_plus_home_point.set_home").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::color(
            "color", "setting.horizon_plus_home_point.color", 0x69F0AE)
            .tooltip("setting.horizon_plus_home_point.color.tooltip"));
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) { return; }
        self.load(host);
        if let Some(c) = host.setting_color("color") { self.state().color = c; }
        if host.consume_click(ID, "set_home") {
            if let Some(cam) = host.camera() {
                let home = Point { name: "Dom".into(), pos: cam.position,
                    dimension: cam.dimension.clone() };
                if let Ok(path) = ConfigPath::new("home.txt") {
                    let _ = host.data_files().write(&path,
                        serialize(std::slice::from_ref(&home)).as_bytes());
                }
                self.state().home = Some(home);
                let _ = host.show_action_bar(Text::literal("Ustawiono punkt domu"));
            }
        }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let Some(cam) = host.camera() else { return };
        let (home, color) = { let s = self.state(); (s.home.clone(), s.color) };
        let size = event.batch.size();
        let line = match &home {
            None => "Dom: ustaw klawiszem (Opcje > Sterowanie)".to_string(),
            Some(p) if p.dimension != cam.dimension =>
                format!("Dom: inny wymiar ({:.0} / {:.0} / {:.0})",
                    p.pos[0], p.pos[1], p.pos[2]),
            Some(p) => {
                let dist = distance(cam.position, p.pos);
                if let Some(ndc) = host.project([p.pos[0], p.pos[1] + 1.0, p.pos[2]]) {
                    let x = ((ndc[0] + 1.0) / 2.0 * size[0]).clamp(24.0, (size[0] - 24.0).max(24.0));
                    let y = ((1.0 - ndc[1]) / 2.0 * size[1]).clamp(24.0, (size[1] - 24.0).max(24.0));
                    draw_marker(event.batch, x, y, &format!("Dom {:.0} m", dist), color);
                }
                format!("Dom: {:.0} m ({:.0} / {:.0} / {:.0})",
                    dist, p.pos[0], p.pos[1], p.pos[2])
            }
        };
        let w = event.batch.text_width(&line) + 12.0;
        let x = ((size[0] - w) / 2.0).max(0.0);
        let y = (size[1] - 64.0).max(0.0);
        event.batch.fill([x, y, w, 20.0], 0x7800_0000);
        event.batch.text(&line, [x + 6.0, y + 5.0], 0xFFFF_FFFF, true);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn save_and_load() {
        let pts = vec![Point { name: "Dom".into(), pos: [10.0, 70.0, -5.0],
            dimension: "minecraft:overworld".into() }];
        assert_eq!(parse(&serialize(&pts)), pts);
        assert_eq!(distance([0.0, 0.0, 0.0], [0.0, 3.0, 4.0]), 5.0);
    }
}
