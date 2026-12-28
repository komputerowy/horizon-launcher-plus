//! Ukryj nicki nad głowami — mod biblioteki Horizon Launcher Plus (implementacja
//! własna, publiczne API modów Horizona).
use std::sync::Mutex;
use mod_api::{ClientHost, Hooks, Registrar, RegistrationContext, RenderNameTagEvent, SettingChangedEvent, SettingSpec};
pub const ID: &str = "horizon_plus_hide_name_tags";
#[derive(Debug)]
pub struct State { pub players_only: bool,  }
impl Default for State {
    fn default() -> Self { Self { players_only: true,  } }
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
            "players_only" => if let Some(v) = host.setting_bool("players_only") { s.players_only = v; },
            _ => {}
        }
    }
}

pub fn should_hide_tag(kind: &str, players_only: bool) -> bool {
    !players_only || kind == "minecraft:player"
}
#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        let _ = r.register_setting(SettingSpec::toggle("players_only", "setting.horizon_plus_hide_name_tags.players_only", true)
            .tooltip("setting.horizon_plus_hide_name_tags.players_only.tooltip"));
    }
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        self.apply_setting(host, event);
    }
    fn render_name_tag(&self, host: &dyn ClientHost, event: &mut RenderNameTagEvent<'_>) {
        if host.on(ID) && should_hide_tag(event.kind, self.state().players_only) {
            event.visible = false;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_scope() {
        assert!(should_hide_tag("minecraft:player", true));
        assert!(!should_hide_tag("minecraft:villager", true));
        assert!(should_hide_tag("minecraft:villager", false));
    }
}
