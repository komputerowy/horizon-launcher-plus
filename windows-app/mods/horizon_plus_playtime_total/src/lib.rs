//! Łączny czas gry — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Liczy łączny czas gry we wszystkich sesjach (zapis w danych moda) i pokazuje go razem z czasem bieżącej sesji.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, ConfigPath, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_playtime_total";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub total_secs: u64, pub loaded: bool, pub session_start_ms: u64, pub last_save_ms: u64 }
impl Default for State {
    fn default() -> Self { Self { offset_x: 412.0, offset_y: 76.0, total_secs: 0, loaded: false, session_start_ms: 0, last_save_ms: 0 } }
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
        let s = self.state();
        let session = if s.session_start_ms == 0 { 0 } else { host.millis().saturating_sub(s.session_start_ms) / 1000 };
        vec![format!("Czas gry: {} (sesja {})", duration_hms(s.total_secs + session), duration_hms(session))]
    }
    fn load(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if s.loaded { return; }
        s.loaded = true;
        if let Ok(path) = ConfigPath::new("playtime.txt") {
            if let Ok(bytes) = host.data_files().read(&path) {
                if let Ok(text) = std::str::from_utf8(&bytes) {
                    s.total_secs = text.trim().parse().unwrap_or(0);
                }
            }
        }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_playtime_total.offset_x", 0.0, 900.0, 2.0, 412.0)
            .tooltip("setting.horizon_plus_playtime_total.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_playtime_total.offset_y", 0.0, 600.0, 2.0, 76.0)
            .tooltip("setting.horizon_plus_playtime_total.offset_y.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        self.load(host);
        let now = host.millis();
        let mut save = None;
        {
            let mut s = self.state();
            if s.session_start_ms == 0 { s.session_start_ms = now; s.last_save_ms = now; }
            if now.saturating_sub(s.last_save_ms) >= 60_000 {
                s.last_save_ms = now;
                save = Some(s.total_secs + (now - s.session_start_ms) / 1000);
            }
        }
        if let Some(total) = save {
            if let Ok(path) = ConfigPath::new("playtime.txt") {
                let _ = host.data_files().write(&path, total.to_string().as_bytes());
            }
        }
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

pub fn duration_hms(total_secs: u64) -> String {
    let (h, m, s) = (total_secs / 3600, (total_secs % 3600) / 60, total_secs % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duration_format() {
        assert_eq!(duration_hms(3600), "1:00:00");
        assert_eq!(duration_hms(59), "0:59");
    }
}

