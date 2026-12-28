//! Licznik śmierci — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Trwale liczy twoje śmierci (zapis w danych moda) i pokazuje licznik na HUD. Zerowanie: włącz opcję w Configu i zaloguj się ponownie.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientPlayerCloneEvent, ClientPlayerLoggingInEvent, ClientTickPostEvent, ConfigPath, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, Text};
pub const ID: &str = "horizon_plus_death_counter";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub reset_on_login: bool, pub count: u32, pub loaded: bool }
impl Default for State {
    fn default() -> Self { Self { offset_x: 412.0, offset_y: 144.0, reset_on_login: false, count: 0, loaded: false } }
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
        if let Some(v) = host.setting_bool("reset_on_login") { s.reset_on_login = v; }
    }
    fn lines(&self, _host: &dyn ClientHost) -> Vec<String> {
        vec![format!("Śmierci: {}", self.state().count)]
    }
    fn load(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if s.loaded { return; }
        s.loaded = true;
        if let Ok(path) = ConfigPath::new("count.txt") {
            if let Ok(bytes) = host.data_files().read(&path) {
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    s.count = text.trim().parse().unwrap_or(0);
                }
            }
        }
    }
    fn save(&self, host: &dyn ClientHost) {
        if let Ok(path) = ConfigPath::new("count.txt") {
            let _ = host.data_files().write(&path, self.state().count.to_string().as_bytes());
        }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_death_counter.offset_x", 0.0, 900.0, 2.0, 412.0)
            .tooltip("setting.horizon_plus_death_counter.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_death_counter.offset_y", 0.0, 600.0, 2.0, 144.0)
            .tooltip("setting.horizon_plus_death_counter.offset_y.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("reset_on_login", "setting.horizon_plus_death_counter.reset_on_login", false)
            .tooltip("setting.horizon_plus_death_counter.reset_on_login.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        self.load(host);
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let lines = self.lines(host);
        if lines.is_empty() { return; }
        let (x, y) = { let s = self.state(); (s.offset_x as f32, s.offset_y as f32) };
        draw_lines(event.batch, x, y, &lines);
    }
    fn client_player_clone(&self, host: &mut dyn ClientHost, event: &mut ClientPlayerCloneEvent) {
        if !host.on(ID) || !event.died { return; }
        self.load(host);
        self.state().count += 1;
        self.save(host);
        let _ = host.chat_line(Text::literal(format!("Licznik śmierci: {}", self.state().count)));
    }
    fn client_player_logging_in(&self, host: &mut dyn ClientHost, _: &mut ClientPlayerLoggingInEvent) {
        self.load(host);
        if self.state().reset_on_login {
            self.state().count = 0;
            self.save(host);
        }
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

pub fn parse_count(text: &str) -> u32 {
    text.trim().parse().unwrap_or(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn count_parse() {
        assert_eq!(parse_count("12"), 12);
        assert_eq!(parse_count(" 3\n"), 3);
        assert_eq!(parse_count("abc"), 0);
    }
}

