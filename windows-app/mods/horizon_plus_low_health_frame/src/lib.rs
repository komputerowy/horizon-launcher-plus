//! Alarm niskiego HP (ramka) — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API modów Horizona). Czerwona ramka na krawędziach ekranu, gdy zdrowie spadnie poniżej progu z Configu; opcjonalnie dźwięk przy przekroczeniu progu.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, GuiRenderPostEvent, Hooks, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec, SoundPlay};
pub const ID: &str = "horizon_plus_low_health_frame";
#[derive(Debug)]
pub struct State { pub threshold_hp: f64, pub frame_width: f64, pub sound: bool, pub below: bool }
impl Default for State {
    fn default() -> Self { Self { threshold_hp: 6.0, frame_width: 6.0, sound: true, below: false } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn refresh(&self, host: &dyn ClientHost) {
        let mut s = self.state();
        if let Some(v) = host.setting_f64("threshold_hp") { s.threshold_hp = v; }
        if let Some(v) = host.setting_f64("frame_width") { s.frame_width = v; }
        if let Some(v) = host.setting_bool("sound") { s.sound = v; }
    }
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::range("threshold_hp", "setting.horizon_plus_low_health_frame.threshold_hp", 1.0, 20.0, 1.0, 6.0)
            .tooltip("setting.horizon_plus_low_health_frame.threshold_hp.tooltip"));
        let _ = r.register_setting(SettingSpec::range("frame_width", "setting.horizon_plus_low_health_frame.frame_width", 2.0, 30.0, 1.0, 6.0)
            .tooltip("setting.horizon_plus_low_health_frame.frame_width.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("sound", "setting.horizon_plus_low_health_frame.sound", true)
            .tooltip("setting.horizon_plus_low_health_frame.sound.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id == ID { self.refresh(host); }
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.playing() || !host.on(ID) { return; }
        self.refresh(host);
        let mut beep = false;
        if let Some(player) = host.local_player() {
            if let Some(living) = host.living(player.entity()) {
                if let Some(hp) = living.health(host) {
                    let mut s = self.state();
                    let now_below = hp < s.threshold_hp as f32 && hp > 0.0;
                    if now_below && !s.below { beep = s.sound; }
                    s.below = now_below;
                }
            }
        }
        if beep {
            host.play_local_sound(&SoundPlay::ui("minecraft:block.note_block.bass"), 0);
        }
    }
    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if event.gui_hidden || !host.playing() || !host.on(ID) { return; }
        let Some(player) = host.local_player() else { return };
        let Some(living) = host.living(player.entity()) else { return };
        let Some(hp) = living.health(host) else { return };
        let s = self.state();
        if !frame_visible(hp, s.threshold_hp) { return; }
        let size = event.batch.size();
        let w = s.frame_width as f32;
        let color = 0x66E5_3333;
        event.batch.fill([0.0, 0.0, size[0], w], color);
        event.batch.fill([0.0, size[1] - w, size[0], w], color);
        event.batch.fill([0.0, 0.0, w, size[1]], color);
        event.batch.fill([size[0] - w, 0.0, w, size[1]], color);
    }
}

pub fn frame_visible(hp: f32, threshold_hp: f64) -> bool {
    hp > 0.0 && (hp as f64) < threshold_hp
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_logic() {
        assert!(frame_visible(5.0, 6.0));
        assert!(!frame_visible(6.0, 6.0));
        assert!(!frame_visible(0.0, 6.0));
        assert!(!frame_visible(20.0, 6.0));
    }
}

