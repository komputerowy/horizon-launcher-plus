//! Bez cząstek — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, ClientParticleAddedEvent, ClientTickPostEvent, Flow, Hooks, LoopContext, Registrar, RegistrationContext, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_no_particles";
#[derive(Debug)]
pub struct State { pub block_all: bool, pub keep_every_second: bool, pub enabled: bool, pub counter: u64, }
impl Default for State {
    fn default() -> Self { Self { block_all: true, keep_every_second: false, enabled: true, counter: 0, } }
}
#[derive(Default)]
struct Mod { state: Mutex<State> }
impl Mod {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn apply_setting(&self, host: &mut dyn ClientHost, event: &SettingChangedEvent<'_>) {
        if event.mod_id != ID { return; }
        let mut s = self.state();
        match event.key {
            "block_all" => if let Some(v) = host.setting_bool("block_all") { s.block_all = v; },
            "keep_every_second" => if let Some(v) = host.setting_bool("keep_every_second") { s.keep_every_second = v; },
            _ => {}
        }
    }
}

pub fn should_block(counter: u64, keep_every_second: bool) -> bool {
    !keep_every_second || counter % 2 == 0
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("block_all", "setting.horizon_plus_no_particles.block_all", true)
            .tooltip("setting.horizon_plus_no_particles.block_all.tooltip"));
        let _ = r.register_setting(SettingSpec::toggle("keep_every_second", "setting.horizon_plus_no_particles.keep_every_second", false)
            .tooltip("setting.horizon_plus_no_particles.keep_every_second.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.state().enabled = host.on(ID);
    }
    fn client_particle_added(&self, context: &dyn LoopContext,
        _event: &mut ClientParticleAddedEvent<'_>) -> Flow {
        let mut s = self.state();
        let setting_on = context.setting(ID, "block_all").map(|v| v != "false").unwrap_or(true);
        if !s.enabled || !setting_on { return Flow::Continue; }
        s.counter = s.counter.wrapping_add(1);
        if should_block(s.counter, s.keep_every_second) { Flow::Cancel } else { Flow::Continue }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particle_blocking() {
        assert!(should_block(1, false));
        assert!(should_block(2, true));
        assert!(!should_block(3, true));
    }
}
