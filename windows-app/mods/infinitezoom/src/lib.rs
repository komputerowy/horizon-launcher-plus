//! InfiniteZoom — nieoficjalny port zachowania moda InfiniteZoom
//! (Fabric) na natywny mod Horizona. Implementacja własna
//! (clean-room) na publiczne API modów Horizona; zachowanie
//! odtworzone z obserwacji oryginału, bez jego kodu i assetów.
//!
//! Zachowanie jak oryginał: przytrzymaj C — FOV mnoży się przez
//! 0.4 (powiększenie 2.5×). Kółko w górę mnoży modifier FOV przez
//! 0.9, w dół przez 1.1 (liczy się tylko znak/krok, jak w
//! oryginale), modifier przycina się tylko z góry do 1.0, a
//! zwolnienie klawisza resetuje zoom. Dolnego limitu nie ma.
//!
//! Silnik Horizona przycina każdy kanał powiększenia z osobna,
//! więc port używa trzech kanałów, żeby każde kręcenie dalej
//! przybliżało bez odczuwalnej ściany:
//! 1. factor hooka `zoom` — silnik przycina go do 10×,
//! 2. hook `compute_fov_modifier` — modyfikator ustawiamy na
//!    `zoomModifier * factor`, więc łączny mnożnik FOV to dokładnie
//!    modifier oryginału; silnik przyjmuje 0.01..=10, co razem z
//!    kanałem 1 daje do 1000×,
//! 3. hook `camera_pose` — ponad 1000× kamera dosuwa się wzdłuż
//!    kierunku patrzenia ku punktowi pod celownikiem (`view_hit`,
//!    do 1024 bloków); każde kręcenie skraca pozostały dystans,
//!    aż kamera stanie MIN_REMAIN bloków przed celem.
//! Praktyczny sufit to ok. 1000 × dystans celu / MIN_REMAIN
//! (cel 100 bloków ≈ 2 000 000×, niebo ≈ 20 000 000×). Prawdziwej
//! nieskończoności API nie daje — kamera nie może minąć celu —
//! ale do sufitu są dziesiątki kręceń i każdy krok powiększa.
//! Gracz, celowanie, kolizje i chunki zostają na miejscu; rusza
//! się tylko obraz. Zoom powiększa tylko teren już rysowany;
//! daleki widok daje LOD. Na serwerach obowiązują zasady serwera.
//!
//! Opcjonalny config (domyślnie nie zmienia zachowania):
//! `config/infinitezoom-client.toml` w folderze instancji albo
//! Opcje > Mody > InfiniteZoom > Config: limit_enabled (domyślnie
//! false = bez limitu jak oryginał), max_zoom, camera_dolly.
use std::sync::Mutex;
use mod_api::{
    CameraPoseEvent, ClientHost, ClientTickPostEvent, ComputeFovModifierEvent, Config,
    ConfigKind, ConfigLoadingEvent, ConfigReloadingEvent, Flow, HostSide, Hooks,
    KeyConflictContext, KeyRegistration, MouseScrollingEvent, RegisterConfigsEvent,
    RegistrationContext, Registrar, SettingChangedEvent, SettingSpec, ZoomEvent,
};
pub const ID: &str = "infinitezoom";
pub const KEY: &str = "zoom";
/// Ten sam domyślny klawisz co oryginał (GLFW 67 = C).
pub const DEFAULT_KEY: &str = "key.keyboard.c";
/// Startowy modifier FOV oryginału: 0.4, czyli powiększenie 2.5×.
pub const START_MODIFIER: f64 = 0.4;
/// Krok kółka w górę (przybliżanie): modifier ×0.9, jak oryginał.
pub const STEP_IN: f64 = 0.9;
/// Krok kółka w dół (oddalanie): modifier ×1.1, jak oryginał.
/// Asymetria 0.9/1.1 jest wierna oryginałowi (iloczyn 0.99).
pub const STEP_OUT: f64 = 1.1;
/// Jedyny clamp oryginału: modifier nie rośnie ponad 1.0.
pub const MAX_MODIFIER: f64 = 1.0;
/// Silnik przycina factor hooka zoom do 10×.
pub const ENGINE_FACTOR_MAX: f64 = 10.0;
/// Modyfikator FOV poza 0.01..=10 silnik odrzuca (wraca do base).
pub const MODIFIER_MIN: f64 = 0.01;
pub const MODIFIER_MAX: f64 = 10.0;
/// Sufit kanałów FOV: factor 10 × (1 / 0.01) = 1000×.
pub const FOV_CEILING: f64 = 1000.0;
/// Kamera nie podchodzi bliżej niż tyle bloków do celu (near plane).
pub const MIN_REMAIN: f64 = 0.35;
/// Granica raycasta view_hit. Brak trafienia NIE jest zastępowany tą
/// wartością (kamera nie zgaduje celu przez ścianę).
pub const SKY_DISTANCE: f64 = 1024.0;
/// Kamera nie podróżuje dalej niż 128 bloków (8 chunków) od oka:
/// dalej teren bywa niewyrenderowany i kamera przenikałaby przez
/// bloki spoza raycasta (jak w zoomie wbudowanym, zgłoszenie 1.4.5).
pub const MAX_DOLLY_TRAVEL: f64 = 128.0;

/// Opcjonalny config. Domyślnie limit WYŁĄCZONY (jak oryginał).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomConfig {
    pub limit_enabled: bool,
    pub max_zoom: f64,
    pub camera_dolly: bool,
}
impl Default for ZoomConfig {
    fn default() -> Self {
        Self {
            limit_enabled: false,
            max_zoom: 10_000.0,
            camera_dolly: true,
        }
    }
}
impl ZoomConfig {
    /// Wartości spoza sensownych zakresów wracają do bezpiecznych.
    pub fn sanitized(mut self) -> Self {
        if !self.max_zoom.is_finite() || self.max_zoom < 2.0 {
            self.max_zoom = 10_000.0;
        }
        self
    }
    /// Efektywny limit powiększenia: None = bez limitu (domyślnie).
    pub fn limit(&self) -> Option<f64> {
        self.limit_enabled.then_some(self.max_zoom)
    }
    /// Tekst domyślnego pliku configu (gra pisze go, gdy go brak).
    pub fn default_toml() -> String {
        let d = Self::default();
        format!(
            "# InfiniteZoom (port na Horizon) — config.\n\
             # Domyślnie zachowanie jak oryginał: przytrzymaj C, kółko\n\
             # przybliża bez limitu. Zmiany wczytują się na żywo.\n\
             # Te same opcje są w grze: Opcje > Mody > InfiniteZoom > Config.\n\
             \n\
             # Limit przybliżenia: false = BEZ LIMITU (domyślnie, jak oryginał).\n\
             limit_enabled = {}\n\
             \n\
             # Maksymalne przybliżenie (x), działa tylko przy limit_enabled = true.\n\
             max_zoom = {}\n\
             \n\
             # Ponad 1000x kamera dosuwa się do celu, żeby obraz rósł dalej\n\
             # bez ściany. false = zatrzymaj się na granicy pola widzenia (1000x).\n\
             camera_dolly = {}\n",
            d.limit_enabled, d.max_zoom, d.camera_dolly
        )
    }
    /// Parser configu: proste `klucz = wartość`, komentarze `#`.
    /// Nieznane klucze i błędne wartości są ignorowane (zostaje
    /// poprzednia/domyślna wartość), nigdy nie wywalają gry.
    pub fn parse_toml(text: &str, base: ZoomConfig) -> ZoomConfig {
        let mut cfg = base;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim().trim_matches('"'));
            match key {
                "limit_enabled" => {
                    if let Ok(v) = value.parse::<bool>() {
                        cfg.limit_enabled = v;
                    }
                }
                "camera_dolly" => {
                    if let Ok(v) = value.parse::<bool>() {
                        cfg.camera_dolly = v;
                    }
                }
                "max_zoom" => {
                    if let Ok(v) = value.replace('_', "").parse::<f64>() {
                        cfg.max_zoom = v;
                    }
                }
                _ => {}
            }
        }
        cfg.sanitized()
    }
}

/// Logarytm modifiera po krokach kółka. `steps > 0` = kółko w górę
/// (przybliżanie, ×0.9 na krok), `steps < 0` = w dół (×1.1 na
/// krok) — dokładnie rekurencja oryginału, tylko w przestrzeni
/// logarytmicznej, żeby tysiące kroków nie underflowowały.
/// Clamp tylko z góry (modifier ≤ 1.0); dolny limit wyłącznie
/// z configu, gdy użytkownik go włączy.
pub fn log_modifier_after_scroll(log_modifier: f64, steps: i32, cfg: &ZoomConfig) -> f64 {
    if !log_modifier.is_finite() {
        return START_MODIFIER.ln();
    }
    let delta = if steps > 0 {
        f64::from(steps) * STEP_IN.ln()
    } else {
        f64::from(-steps) * STEP_OUT.ln()
    };
    let mut next = (log_modifier + delta).min(MAX_MODIFIER.ln());
    if let Some(max) = cfg.limit() {
        next = next.max(-max.ln());
    }
    next
}
/// Powiększenie (1 / modifier) dla danego stanu.
pub fn magnification(log_modifier: f64) -> f64 {
    (-log_modifier).exp()
}
/// Factor dla hooka zoom: pierwsze 10× powiększenia. Silnik i tak
/// przycina factor do 10, więc więcej nie wysyłamy.
pub fn zoom_factor(log_modifier: f64) -> f32 {
    let m = magnification(log_modifier);
    if !m.is_finite() {
        return ENGINE_FACTOR_MAX as f32;
    }
    m.clamp(1.0, ENGINE_FACTOR_MAX) as f32
}
/// Modyfikator FOV ustawiany w compute_fov_modifier:
/// `modifier * factor`, więc łączny mnożnik FOV (modyfikator /
/// factor) to dokładnie modifier oryginału, niezależnie od bazy
/// (oryginał też zastępował bazę w całości). Wynik zawsze
/// w zakresie 0.01..=10, który silnik przyjmuje; poniżej 0.01
/// (powiększenie ponad 1000×) dalszy wzrost daje camera dolly.
pub fn fov_modifier(log_modifier: f64) -> f32 {
    let modifier = log_modifier.exp() * f64::from(zoom_factor(log_modifier));
    if !modifier.is_finite() {
        return MODIFIER_MIN as f32;
    }
    modifier.clamp(MODIFIER_MIN, MODIFIER_MAX) as f32
}
/// Ile bloków kamera dosuwa się ku celowi. 0 do sufitu FOV
/// (1000×) i przy wyłączonym camera_dolly; ponad sufitem
/// pozostały dystans maleje o krok scrolla, aż do MIN_REMAIN
/// przed celem.
pub fn dolly_distance(log_modifier: f64, target_distance: f64, cfg: &ZoomConfig) -> f64 {
    let m = magnification(log_modifier);
    if !cfg.camera_dolly || m.is_nan() {
        return 0.0;
    }
    if m <= FOV_CEILING {
        return 0.0;
    }
    if !target_distance.is_finite() || target_distance <= MIN_REMAIN {
        return 0.0;
    }
    let d = target_distance.min(SKY_DISTANCE);
    let extra = m / FOV_CEILING; // > 1
    let remain = (d / extra).max(MIN_REMAIN);
    (d - remain).max(0.0).min(MAX_DOLLY_TRAVEL)
}
/// Efektywne powiększenie, które zobaczy gracz: kanały FOV razy
/// dosunięcie kamery (dystans celu / pozostały dystans). Rośnie
/// monotonicznie daleko za 1000×, aż kamera stanie MIN_REMAIN
/// przed celem.
pub fn effective_magnification(log_modifier: f64, target_distance: f64, cfg: &ZoomConfig) -> f64 {
    let fov = f64::from(zoom_factor(log_modifier)) / f64::from(fov_modifier(log_modifier));
    let moved = dolly_distance(log_modifier, target_distance, cfg);
    if moved <= 0.0 {
        return fov;
    }
    let d = target_distance.min(SKY_DISTANCE);
    fov * d / (d - moved)
}
/// Kierunek patrzenia z yaw/pitch w stopniach (konwencja
/// Minecrafta: yaw 0 = +Z, pitch dodatni w dół).
pub fn look_direction(yaw_deg: f32, pitch_deg: f32) -> [f64; 3] {
    let yaw = f64::from(yaw_deg).to_radians();
    let pitch = f64::from(pitch_deg).to_radians();
    [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ]
}

#[derive(Debug, Default)]
pub struct State {
    held: Option<f64>, // logarytm modifiera FOV
    pub config: ZoomConfig,
}
impl State {
    pub fn idle(&self) -> bool {
        self.held.is_none()
    }
    /// Przytrzymanie w grze startuje zoom od modifiera 0.4,
    /// puszczenie resetuje (jak oryginał).
    pub fn key(&mut self, down: bool, may_start: bool) {
        if !down {
            self.held = None;
        } else if self.held.is_none() && may_start {
            let mut log = START_MODIFIER.ln();
            if let Some(max) = self.config.limit() {
                log = log.max(-max.ln());
            }
            self.held = Some(log);
        }
    }
    /// Krok kółka podczas zooma; true = scroll zużyty (hotbar stoi).
    pub fn wheel(&mut self, steps: i32) -> bool {
        let Some(log) = &mut self.held else { return false };
        *log = log_modifier_after_scroll(*log, steps, &self.config);
        true
    }
    pub fn view(&self) -> Option<mod_api::Zoom> {
        let log = self.held?;
        Some(mod_api::Zoom {
            factor: zoom_factor(log),
            // Wygładzanie silnika zamiast lerpu 0.5/tick
            // i smoothCamera oryginału.
            smooth: true,
            // Oryginał nie skaluje obracania myszą.
            turn: 1.0,
        })
    }
    /// Drugi kanał powiększenia (patrz nagłówek pliku).
    pub fn fov_modifier(&self) -> Option<f32> {
        Some(fov_modifier(self.held?))
    }
    /// Trzeci kanał: dosunięcie kamery ponad 1000×.
    pub fn dolly(&self, target_distance: f64) -> f64 {
        match self.held {
            Some(log) => dolly_distance(log, target_distance, &self.config),
            None => 0.0,
        }
    }
}

#[derive(Default)]
struct InfiniteZoom {
    state: Mutex<State>,
}

impl InfiniteZoom {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn follow_key(&self, host: &dyn ClientHost) {
        let down = host.is_down(ID, KEY);
        let idle = self.state().idle();
        let may_start = down && idle && host.playing() && host.on(ID);
        self.state().key(down, may_start);
    }

    fn apply_config_text(&self, text: &str) {
        let mut state = self.state();
        state.config = ZoomConfig::parse_toml(text, state.config);
    }
}

#[mod_api::horizon_mod]
impl Hooks for InfiniteZoom {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        r.register_key_mapping(
            KeyRegistration::new(KEY, DEFAULT_KEY)
                .label("key.infinitezoom.zoom")
                .context(KeyConflictContext::InGame),
        );
        // Te same opcje co w pliku configu, w grze pod przyciskiem
        // Config (Opcje > Mody). Limit domyślnie wyłączony.
        let d = ZoomConfig::default();
        let _ = r.register_setting(
            SettingSpec::toggle("limit_enabled", "setting.infinitezoom.limit_enabled", d.limit_enabled)
                .tooltip("setting.infinitezoom.limit_enabled.tooltip"),
        );
        let _ = r.register_setting(
            SettingSpec::range("max_zoom", "setting.infinitezoom.max_zoom", 10.0, 1_000_000.0, 10.0, d.max_zoom)
                .tooltip("setting.infinitezoom.max_zoom.tooltip"),
        );
        let _ = r.register_setting(
            SettingSpec::toggle("camera_dolly", "setting.infinitezoom.camera_dolly", d.camera_dolly)
                .tooltip("setting.infinitezoom.camera_dolly.tooltip"),
        );
    }

    fn register_configs(&self, _: HostSide, event: &mut RegisterConfigsEvent<'_>) {
        event.configs.push(Config::new(
            ID,
            ConfigKind::Client,
            &ZoomConfig::default_toml(),
        ));
    }

    fn config_loading(&self, _: HostSide, event: &mut ConfigLoadingEvent<'_>) {
        if event.config.mod_id == ID {
            self.apply_config_text(&event.config.text);
        }
    }

    fn config_reloading(&self, _: HostSide, event: &mut ConfigReloadingEvent<'_>) {
        if event.config.mod_id == ID {
            self.apply_config_text(&event.config.text);
        }
    }

    /// Zmiana w grze (Opcje > Mody > Config) działa od razu.
    fn setting_changed(&self, host: &mut dyn ClientHost, event: &mut SettingChangedEvent<'_>) {
        if event.mod_id != ID {
            return;
        }
        let mut cfg = self.state().config;
        match event.key {
            "limit_enabled" => {
                if let Some(v) = host.setting_bool("limit_enabled") {
                    cfg.limit_enabled = v;
                }
            }
            "camera_dolly" => {
                if let Some(v) = host.setting_bool("camera_dolly") {
                    cfg.camera_dolly = v;
                }
            }
            "max_zoom" => {
                if let Some(v) = host.setting_f64("max_zoom") {
                    cfg.max_zoom = v;
                }
            }
            _ => return,
        }
        self.state().config = cfg.sanitized();
    }

    fn client_tick_post(&self, host: &mut dyn ClientHost, _: &mut ClientTickPostEvent) {
        self.follow_key(host);
    }

    fn zoom(&self, host: &dyn ClientHost, _: &mut ZoomEvent) -> Option<mod_api::Zoom> {
        self.follow_key(host);
        self.state().view()
    }

    /// Modyfikator FOV jak w oryginale zastępuje bazę: ustawiamy
    /// modifier * factor, więc łączny mnożnik FOV to modifier
    /// oryginału (sprint/fovEffectScale ignorowane podczas zooma).
    fn compute_fov_modifier(&self, host: &dyn ClientHost, event: &mut ComputeFovModifierEvent) {
        self.follow_key(host);
        if let Some(modifier) = self.state().fov_modifier() {
            event.modifier = modifier;
        }
    }

    /// Ponad 1000× FOV nie zejdzie niżej, więc kamera dosuwa się
    /// ku punktowi pod celownikiem. Dystans celu bierzemy z
    /// view_hit (od oka gracza, stabilny mimo ruchu kamery);
    /// brak trafienia (niebo) = granica raycasta.
    fn camera_pose(&self, host: &dyn ClientHost, event: &mut CameraPoseEvent<'_>) {
        self.follow_key(host);
        if self.state().idle() {
            return;
        }
        let Some(target) = host.view_hit().map(|(distance, _)| f64::from(distance)) else {
            return;
        };
        let moved = self.state().dolly(target);
        if moved <= 0.0 {
            return;
        }
        let dir = look_direction(event.yaw, event.pitch);
        for i in 0..3 {
            event.position[i] += dir[i] * moved;
        }
    }

    /// Przy przytrzymanym C kółko zoomuje zamiast zmieniać hotbar.
    /// Oryginał reagował na znak każdego callbacka scrolla; tu
    /// bierzemy całe kroki `accumulated`, a gdy ich nie ma
    /// (np. gładki scroll touchpada), jeden krok wg znaku.
    fn mouse_scrolling(&self, host: &mut dyn ClientHost, event: &mut MouseScrollingEvent) -> Flow {
        self.follow_key(host);
        let steps = if event.accumulated[1] != 0 {
            event.accumulated[1]
        } else if event.scroll[1] > 0.0 {
            1
        } else if event.scroll[1] < 0.0 {
            -1
        } else {
            0
        };
        if steps != 0 && self.state().wheel(steps) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> ZoomConfig {
        ZoomConfig::default()
    }

    #[test]
    fn matches_original_recurrence() {
        // Oryginał: modifier start 0.4; scroll w górę ×0.9, w dół
        // ×1.1, clamp z góry do 1.0. Port ma dawać to samo.
        let mut original = START_MODIFIER;
        let mut log = START_MODIFIER.ln();
        for steps in [1, 1, 1, -1, 1, -1, -1, 5, -3, 1] {
            if steps > 0 {
                for _ in 0..steps {
                    original *= STEP_IN;
                }
            } else {
                for _ in 0..-steps {
                    original *= STEP_OUT;
                }
            }
            original = original.min(MAX_MODIFIER);
            log = log_modifier_after_scroll(log, steps, &cfg());
            assert!(
                (log.exp() - original).abs() < 1e-12,
                "steps {steps}: port {} vs oryginał {original}",
                log.exp()
            );
        }
        // Asymetria: krok w górę i w dół daje ×0.99, nie wraca.
        let log = log_modifier_after_scroll(START_MODIFIER.ln(), 1, &cfg());
        let log = log_modifier_after_scroll(log, -1, &cfg());
        assert!((log.exp() - START_MODIFIER * 0.99).abs() < 1e-12);
    }

    #[test]
    fn start_release_and_clamp_like_original() {
        let mut s = State::default();
        s.key(true, false);
        assert_eq!(s.view(), None, "poza grą zoom nie startuje");
        s.key(true, true);
        // Start: modifier 0.4 = powiększenie 2.5×, factor 2.5,
        // modyfikator FOV 1.0 (0.4 * 2.5), łączny mnożnik 0.4.
        assert_eq!(s.view().map(|v| v.factor), Some(2.5));
        assert_eq!(s.fov_modifier(), Some(1.0));
        // Odkręcanie zatrzymuje się na modifierze 1.0 (brak zooma),
        // ale stan zooma trwa (scroll nadal zużywany).
        for _ in 0..50 {
            assert!(s.wheel(-1));
        }
        assert_eq!(s.view().map(|v| v.factor), Some(1.0));
        assert_eq!(s.fov_modifier(), Some(1.0));
        // Zwolnienie resetuje; następne wciśnięcie znów od 2.5×.
        s.key(false, false);
        assert_eq!(s.view(), None);
        assert_eq!(s.fov_modifier(), None);
        assert!(!s.wheel(1));
        s.key(true, true);
        assert_eq!(s.view().map(|v| v.factor), Some(2.5));
    }

    #[test]
    fn no_lower_limit_by_default() {
        // Domyślnie każdy krok w górę dalej zmniejsza modifier,
        // także po tysiącach kroków (bez underflow f32 oryginału).
        let mut log = START_MODIFIER.ln();
        for _ in 0..10_000 {
            let next = log_modifier_after_scroll(log, 1, &cfg());
            assert!(next < log && next.is_finite());
            log = next;
        }
        assert!(magnification(log) > 1e100);
        // I da się odkręcić z powrotem do startu.
        for _ in 0..10_000 {
            log = log_modifier_after_scroll(log, -1, &cfg());
        }
        assert!(log.exp() <= MAX_MODIFIER);
    }

    #[test]
    fn magnification_grows_far_past_1000x_via_camera_dolly() {
        for target in [5.0, 100.0] {
            let mut log = START_MODIFIER.ln();
            let mut prev = effective_magnification(log, target, &cfg());
            assert!((prev - 2.5).abs() < 1e-6, "start {prev}");
            let mut growing_steps = 0;
            for step in 1..=300 {
                log = log_modifier_after_scroll(log, 1, &cfg());
                let now = effective_magnification(log, target, &cfg());
                assert!(now >= prev, "cel {target} krok {step}: {now} < {prev}");
                if now > prev * 1.001 {
                    growing_steps = step;
                }
                prev = now;
            }
            // Sufit praktyczny: 1000 × dystans / MIN_REMAIN.
            let ceiling = FOV_CEILING * target / MIN_REMAIN;
            assert!(prev > ceiling * 0.99 && prev <= ceiling * 1.01, "cel {target} sufit {prev}");
            assert!(prev > 10_000.0, "cel {target}: daleko za 1000×, jest {prev}");
            assert!(growing_steps >= 60, "cel {target}: rośnie do kroku {growing_steps}");
        }
        // Po drodze bez zatrzymywania (cel 100 bloków): 10× po
        // ~14 krokach, 1000× po ~57, 100 000× po ~101.
        let at = |steps: u32| {
            let mut l = START_MODIFIER.ln();
            for _ in 0..steps {
                l = log_modifier_after_scroll(l, 1, &cfg());
            }
            effective_magnification(l, 100.0, &cfg())
        };
        assert!(at(14) > 10.0, "14 kroków: {}", at(14));
        assert!(at(57) > 1_000.0, "57 kroków: {}", at(57));
        assert!(at(101) > 100_000.0, "101 kroków: {}", at(101));
    }

    #[test]
    fn dolly_never_passes_the_target() {
        for target in [0.1, 1.0, 5.0, 100.0, 1024.0, f64::NAN, -3.0] {
            let d = if target.is_finite() && target > MIN_REMAIN { target.min(SKY_DISTANCE) } else { MIN_REMAIN };
            let mut log = START_MODIFIER.ln();
            for _ in 0..5_000 {
                log = log_modifier_after_scroll(log, 1, &cfg());
                let moved = dolly_distance(log, target, &cfg());
                assert!(moved >= 0.0 && moved <= (d - MIN_REMAIN).max(0.0) + 1e-9, "cel {target} moved {moved}");
                assert!(moved <= MAX_DOLLY_TRAVEL, "cel {target}: podróż {moved}");
            }
        }
        // Do sufitu FOV kamera stoi w miejscu; wyłączony dolly też.
        let log_999 = -(999f64).ln();
        assert_eq!(dolly_distance(log_999, 100.0, &cfg()), 0.0);
        let mut off = cfg();
        off.camera_dolly = false;
        assert_eq!(dolly_distance(-20.0, 100.0, &off), 0.0);
        assert!(effective_magnification(-20.0, 100.0, &off) <= 1000.1);
    }

    #[test]
    fn channels_stay_inside_engine_ranges() {
        let mut log = START_MODIFIER.ln();
        for _ in 0..500 {
            log = log_modifier_after_scroll(log, 1, &cfg());
            let factor = zoom_factor(log);
            assert!((1.0..=10.0).contains(&factor), "factor {factor}");
            let modifier = fov_modifier(log);
            assert!((0.01..=10.0).contains(&modifier), "modifier {modifier}");
            // Łączny mnożnik FOV = modifier oryginału (do sufitu).
            let combined = f64::from(modifier) / f64::from(factor);
            let original = log.exp().max(0.001);
            assert!((combined - original).abs() < 1e-6, "combined {combined} vs {original}");
        }
    }

    #[test]
    fn scroll_back_and_release_reset_camera() {
        let mut s = State::default();
        s.key(true, true);
        for _ in 0..120 {
            assert!(s.wheel(1));
        }
        assert!(s.dolly(100.0) > 90.0, "kamera dosunięta: {}", s.dolly(100.0));
        let mut prev = s.dolly(100.0);
        for _ in 0..120 {
            assert!(s.wheel(-1));
            let now = s.dolly(100.0);
            assert!(now <= prev, "odkręcanie: {now} > {prev}");
            prev = now;
        }
        assert_eq!(prev, 0.0);
        for _ in 0..120 {
            s.wheel(1);
        }
        s.key(false, false);
        assert_eq!(s.view(), None);
        assert_eq!(s.dolly(100.0), 0.0);
    }

    #[test]
    fn config_defaults_have_no_limit() {
        let c = cfg();
        assert!(!c.limit_enabled, "limit domyślnie wyłączony");
        assert_eq!(c.limit(), None);
        assert!(c.camera_dolly);
        assert_eq!(ZoomConfig::parse_toml(&ZoomConfig::default_toml(), c), c);
        let on = ZoomConfig::parse_toml(
            "limit_enabled = true\nmax_zoom = 50\ncamera_dolly = false\n",
            c,
        );
        assert_eq!(on.limit(), Some(50.0));
        assert!(!on.camera_dolly);
        // Limit działa tylko, gdy włączony.
        let capped = magnification(log_modifier_after_scroll(START_MODIFIER.ln(), 10_000, &on));
        assert!((capped - 50.0).abs() < 1e-9, "limit 50×: {capped}");
        let off = ZoomConfig::parse_toml("limit_enabled = false\nmax_zoom = 50\n", on);
        assert_eq!(off.limit(), None);
        assert!(magnification(log_modifier_after_scroll(START_MODIFIER.ln(), 10_000, &off)) > 50.0);
        // Śmieci nie wywalają parsera; złe wartości wracają do bezpiecznych.
        let messy = ZoomConfig::parse_toml("# x\nfoo = bar\nmax_zoom = abc\n", c);
        assert_eq!(messy, c);
        let bad = ZoomConfig::parse_toml("max_zoom = 1\n", c);
        assert_eq!(bad.max_zoom, 10_000.0);
    }

    #[test]
    fn look_direction_matches_minecraft_convention() {
        let d = look_direction(0.0, 0.0);
        assert!(d[0].abs() < 1e-9 && d[1].abs() < 1e-9 && (d[2] - 1.0).abs() < 1e-9);
        let d = look_direction(90.0, 0.0);
        assert!((d[0] + 1.0).abs() < 1e-9 && d[2].abs() < 1e-9);
        let d = look_direction(0.0, 90.0);
        assert!((d[1] + 1.0).abs() < 1e-9);
        let d = look_direction(37.0, -20.0);
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-9);
    }
}
