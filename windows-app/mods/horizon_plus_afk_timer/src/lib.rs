//! Timer AFK — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Pokazuje, jak długo jesteś bez ruchu; po przekroczeniu progu z Configu pokazuje ostrzeżenie nad paskiem (przydatne przed kickiem za AFK).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay, Text};
pub const ID: &str = "horizon_plus_afk_timer";
#[derive(Debug)]
pub struct State { pub offset_x: f64, pub offset_y: f64, pub warn_minutes: f64, pub sound: bool, pub last_pos: [f64; 3], pub last_yaw: f32, pub last_pitch: f32, pub last_active_ms: u64, pub alerted: bool }
impl Default for State {
    fn default() -> Self { Self { offset_x: 412.0, offset_y: 110.0, warn_minutes: 5.0, sound: false, last_pos: [0.0; 3], last_yaw: 0.0, last_pitch: 0.0, last_active_ms: 0, alerted: false } }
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
        if let Some(v) = host.setting_f64("warn_minutes") { s.warn_minutes = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
    fn lines(&self, host: &dyn ClientHost) -> Vec<String> {
        let s = self.state();
        if s.last_active_ms == 0 { return Vec::new(); }
        vec![format!("AFK: {}", duration_hms(afk_seconds(host.millis(), s.last_active_ms)))]
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("offset_x", "setting.horizon_plus_afk_timer.offset_x", 0.0, 900.0, 2.0, 412.0)
            .tooltip("setting.horizon_plus_afk_timer.offset_x.tooltip"));
        let _ = r.register_setting(SettingSpec::range("offset_y", "setting.horizon_plus_afk_timer.offset_y", 0.0, 600.0, 2.0, 110.0)
            .tooltip("setting.horizon_plus_afk_timer.offset_y.tooltip"));
        let _ = r.register_setting(SettingSpec::range("warn_minutes", "setting.horizon_plus_afk_timer.warn_minutes", 1.0, 60.0, 1.0, 5.0)
            .tooltip("setting.horizon_plus_afk_timer.warn_minutes.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_afk_timer.sound", false)
            .tooltip("setting.horizon_plus_afk_timer.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let now = host.millis();
        let mut warn = false;
        {
            let mut s = self.state();
            if s.last_active_ms == 0 { s.last_active_ms = now; }
            let moved = host.camera().map(|cam| {
                let d = (cam.position[0] - s.last_pos[0]).abs()
                    + (cam.position[1] - s.last_pos[1]).abs()
                    + (cam.position[2] - s.last_pos[2]).abs();
                let turned = (cam.yaw - s.last_yaw).abs() + (cam.pitch - s.last_pitch).abs();
                if d > 0.01 || turned > 0.1 {
                    s.last_pos = cam.position; s.last_yaw = cam.yaw; s.last_pitch = cam.pitch;
                    true
                } else { false }
            }).unwrap_or(false);
            let keys = ["key.forward", "key.back", "key.left", "key.right", "key.jump", "key.attack", "key.use"]
                .iter().any(|k| host.mapping(k).ok().flatten().map(|m| m.down).unwrap_or(false));
            if moved || keys {
                s.last_active_ms = now;
                s.alerted = false;
            } else if !s.alerted && afk_seconds(now, s.last_active_ms) >= (s.warn_minutes as u64) * 60 {
                s.alerted = true;
                warn = true;
            }
        }
        if warn {
            let _ = host.show_action_bar(Text::literal("AFK: długo bez ruchu — serwer może cię wyrzucić!"));
            if self.state().sound {
                host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.pling"), 0);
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

pub fn afk_seconds(now_ms: u64, last_active_ms: u64) -> u64 {
    now_ms.saturating_sub(last_active_ms) / 1000
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn afk_math() {
        assert_eq!(afk_seconds(61_000, 1_000), 60);
        assert_eq!(afk_seconds(500, 1_000), 0);
        assert_eq!(duration_hms(300), "5:00");
    }
}

