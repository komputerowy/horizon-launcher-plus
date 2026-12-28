//! Przytłumienie dźwięku klawiszem — mod biblioteki Horizon Launcher Plus (implementacja własna,
//! publiczne API). Klawisz do przypisania w Opcje > Sterowanie.
use std::sync::Mutex;
use mod_api::{ClientHost, ClientTickPostEvent, Hooks, KeyConflictContext, KeyRegistration,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec, SoundSource};
pub const ID: &str = "horizon_plus_muffle_key";
#[derive(Debug)]
pub struct State { pub until_ms: u64 }
impl Default for State {
    fn default() -> Self { Self { until_ms: 0 } }
}

#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

pub fn seconds_to_ticks(seconds: f64) -> u32 {
    if !seconds.is_finite() { return 200; }
    (seconds.clamp(1.0, 60.0) * 20.0) as u32
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(KeyRegistration::new("toggle", "key.keyboard.unknown")
            .label("key.horizon_plus_muffle_key.toggle").context(KeyConflictContext::InGame));
        let _ = r.register_setting(SettingSpec::range(
            "amount", "setting.horizon_plus_muffle_key.amount", 0.0, 1.0, 0.05, 0.8)
            .tooltip("setting.horizon_plus_muffle_key.amount.tooltip"));
        let _ = r.register_setting(SettingSpec::range(
            "seconds", "setting.horizon_plus_muffle_key.seconds", 1.0, 60.0, 1.0, 10.0)
            .tooltip("setting.horizon_plus_muffle_key.seconds.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        let _ = event;
        let _ = host;
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        if !host.on(ID) { return; }
        if host.consume_click(ID, "toggle") {
            let now = host.millis();
            if self.state().until_ms > now {
                host.muffle_sounds(0.0, 0.0, 0, &[]);
                self.state().until_ms = 0;
            } else {
                let amount = host.setting_f64("amount").unwrap_or(0.8) as f32;
                let ticks = host.setting_f64("seconds").unwrap_or(10.0);
                let ticks = seconds_to_ticks(ticks);
                if host.muffle_sounds(amount.clamp(0.0, 1.0), 0.7, ticks, &[]) {
                    self.state().until_ms = now + ticks as u64 * 50;
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logic() { assert_eq!(seconds_to_ticks(10.0), 200); assert_eq!(seconds_to_ticks(0.0), 20); assert_eq!(seconds_to_ticks(f64::NAN), 200); }
}
