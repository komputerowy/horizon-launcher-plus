# Przegląd API modów Horizon — kandydaci do biblioteki Horizon Launcher Plus

Data: 2026-12-28. Zakres: tylko proste mody klienckie (side = client / both), bez kopiowania cudzych modów.

## Źródła i wersja SDK (ważne)

- Istniejące mody: `windows-app/mods/*`, `windows-app/zoommod` — `horizon-mod.toml`: `api = "0.2"`,
  `horizon = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"`, `uses.json`: `made_for` ten sam commit.
- Definicje hooków i hosta czytano z tego commita upstream (`crates/horizon-mod-vocab/src/hooks/*.rs`,
  `.../src/host/*.rs`, typy w `.../src/client/`, `entity/`, `game.rs`) oraz dokumentacji
  `upstream-horizon/docs/modding/src/` (how-to/client, concepts, reference).
- Uwaga o rozjeździe wersji: lokalny checkout zależności w `.toolchain` i bieżący upstream HEAD są
  NOWSZE niż pinned `7ec3f5b` (232 vs 267 hooków klienckich). Kilka rzeczy istnieje dopiero w nowszym
  SDK i NIE zadziała w obecnej bibliotece — są oznaczone w sekcji „Niemożliwe w pinned SDK".
  Przed budową każdego kandydata warto potwierdzić sygnaturę w SDK wstrzykiwanym przy budowie
  (`.horizon/sdk/api/crates/horizon-mod-api`), bo eventy są generowane z deklaracji hooków.
- Wzorzec sygnatury hooka: `fn <hook>(&self, host: &dyn ClientHost, event: &mut <Hook>Event)`
  (część hooków ma `host: &mut dyn ClientHost`, hooki `contract = "cancel"` zwracają `Flow`
  albo ustawiają pole `canceled`/`cancel` w evencie — jak w istniejących modach, np. `hurt_camera`).
- Odczyty stanu gracza/świata idą przez backendy (Side: both) wywoływane na uchwytach:
  `host.local_player() -> Option<PlayerRef>`, `host.living(entity) -> Option<LivingRef>`,
  `host.client_session().client_level() -> Option<LevelRef>` / `host.level(dimension) -> Option<LevelRef>`.
  W tabelach podano dokładne nazwy i sygnatury backendów z plików SDK (np. `player_food`).
- Wspólny szkielet HUD (jak istniejące mody): `register` (klawisz przez
  `Registrar::register_key_mapping(KeyRegistration::new(..))`, ustawienia przez
  `Registrar::register_setting(SettingSpec::toggle/range/choice/color(..))`),
  `client_tick_post` + `host.consume_click(ID, "toggle")`, `gui_render_post` +
  `event.batch: &mut dyn DrawContext` (`fill`, `fill_gradient`, `text`, `text_width`, `item_stack`, `sprite`).
  Każdy mod powinien sprawdzać `host.on(ID)` (i zwykle `host.playing()`), jak obecne 22.

## Istniejące 22 mody — użyte hooki (nie dublować)

| Mod | Hooki | Kluczowe wywołania hosta |
|---|---|---|
| zoom (zoommod) | `zoom`, `compute_fov_modifier`, `camera_pose`, `input_key`, `mouse_scrolling`, `client_tick_post`, `setting_changed` | `is_down`, `mod_key`, `view_hit`, `setting_bool/f64` |
| InfiniteZoom | `zoom`, `compute_fov_modifier`, `camera_pose`, `mouse_scrolling`, `client_tick_post`, `setting_changed` | `is_down`, `view_hit` |
| lornetka (binoculars) | `zoom`, `setting_changed` | `is_down` |
| licznik FPS | `gui_render_post`, `client_tick_post`, `setting_changed` | `millis`, `consume_click` |
| współrzędne | `gui_render_post`, `client_tick_post`, `setting_changed` | `camera()` → `Camera.position` |
| kompas | `gui_render_post`, `client_tick_post`, `setting_changed` | `camera()` → yaw |
| zegar | `gui_render_post`, `client_tick_post`, `setting_changed` | `clock()` → `Clock.day_time` |
| prędkościomierz | `gui_render_post`, `setting_changed` | `camera()`, `millis` (prędkość pozioma z delt pozycji) |
| odległość celu | `gui_render_post`, `setting_changed` | `view_hit() -> Option<(f32, Hit)>` |
| keystrokes | `gui_render_post`, `setting_changed` | `mapping(name)` |
| CPS | `mouse_button_pre`, `gui_render_post`, `setting_changed` | `millis`, `event.button/pressed` |
| fullbright | `client_tick_post`, `setting_changed` | `set_fullbright(on)`, `setting_bool` |
| toggle sprint | `movement_input`, `setting_changed` | `event.forward/forward_key/sprint/sneak` |
| toggle sneak | `movement_input`, `client_tick_post` | `event.sneak/sprint`, `consume_click` |
| brak przechyłu obrażeń | `hurt_camera` | `Flow::Cancel` |
| ukryj rękę | `render_hand`, `client_tick_post` | `consume_click` |
| stabilne FOV | `compute_fov`, `setting_changed` | `graphics_options()`, `event.degrees` |
| bez mgły | `render_fog`, `setting_changed` | `event.fog`, `event.fog_type` |
| czysta woda | `render_fog` | `event.fog`, `event.fog_type` |
| dynamiczne FPS w tle | `framerate_limit`, `setting_changed` | `event.limit/focused/minimized` |
| dalsza kamera F5 | `camera_distance`, `setting_changed` | `event.distance` |
| F5 bez przodu | `camera_type_cycle` | `event.next: &mut CameraType` |

Wniosek: biblioteka używa dziś tylko ok. 15 różnych hooków i garści metod hosta. Poniżej kandydaci
na prawdziwych, nieużywanych jeszcze hookach/odczytach pinned SDK. Trudność: Ł = łatwy (szkielet HUD
albo jeden hook), Ś = średni (stan, zapis, przeliczenia, kilka hooków), T = trudniejszy/niepewny.

## A. HUD — informacje o graczu (szkielet gui_render_post)

| # | Nazwa | Funkcja | Hooki / API (dokładne nazwy i sygnatury) | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 1 | Zdrowie liczbowe | HP/max + absorpcja jako liczby i pasek | `gui_render_post`; `living_health(&self, living: LivingRef) -> Option<f32>`, `living_max_health(..) -> Option<f32>`, `living_absorption(..) -> Option<f32>` (Side: both, host/living.rs); uchwyt: `host.living(host.local_player()?.entity())` | offset_y; klawisz opcjonalny | Ł |
| 2 | Głód i nasycenie | poziom głodu, saturacja, wyczerpanie | `player_food(&self, player: PlayerRef) -> Option<PlayerFood>` — `PlayerFood { level: i32, saturation: f32, exhaustion: f32 }`; `player_needs_food`, `player_has_enough_food` | offset_y | Ł |
| 3 | Punkty pancerza | suma armor + toughness z atrybutów | `living_attribute_value(&self, living: LivingRef, id: &str) -> Option<f64>` (id atrybutu do potwierdzenia w SDK, np. armor); alternatywnie `living_equipment(&self, living, slot: EquipmentSlot) -> Option<ItemStack>` | offset_y | Ł/Ś |
| 4 | Wytrzymałość zbroi i narzędzi | durability każdego kawałka + ręki, % i liczby | `living_equipment(..)`, `local_held_stack(&self, hand: Hand) -> Option<ItemStack>`, `ItemStack::damage(&self) -> u32`, `max_damage(&self, item: ItemKey) -> Option<u32>` (host, Side: both; nadpisania komponentów stacka sprawdzać osobno); rysowanie ikon: `DrawContext::item_stack` | offset_y, próg % | Ś |
| 5 | Doświadczenie XP | poziom, % do następnego, suma, ile brakuje | `player_experience(&self, player) -> Option<PlayerExperience>` — `{ level: i32, progress: f32, total: i32 }`; `player_xp_needed_for_next_level(&self, player) -> Option<i32>` | offset_y | Ł |
| 6 | Aktywne efekty | lista mikstur z poziomem i czasem do końca | `living_effects(&self, living) -> Option<Vec<ActiveEffect>>` — `ActiveEffect { id: EffectKey, duration: i32, amplifier: i32, ambient, visible }`; nazwa: `effect_key_id(&self, key: EffectKey) -> String` | offset_y | Ł |
| 7 | Tryb gry i slot | gamemode, wybrany slot, przedmiot w ręce, cooldown ataku | `player_game_mode(&self, player) -> Option<GameMode>`, `player_selected_slot`, `local_held_item_translation_key(&self, hand) -> Option<String>`, `local_attack_strength_scale(&self, partial: f32) -> Option<f32>`, `local_held_cooldown_percent` | offset_y | Ł |
| 8 | Postęp kopania | % zniszczenia bloku + etap pęknięć | `player_block_breaking(&self, player) -> Option<BlockBreakingState>` (`Idle` / `Breaking { position, progress: f32, stage: Option<u8> }`, PlayersClientBackend) | offset_y | Ł |
| 9 | Używany przedmiot | łuk/jedzenie: ticki użycia i pozostałe | `local_item_use(&self) -> Option<ItemUse>` — `{ hand, ticks_used: i32, ticks_remaining: i32 }`; `local_item_in_use() -> Option<ItemStack>` | offset_y | Ł |
| 10 | Wolne sloty i zapas | wolne miejsca w ekwipunku, łączna liczba trzymanego przedmiotu | `player_inventory(&self, player) -> Option<Vec<ItemStack>>` (Side: both), `ItemStack::count(&self) -> u32`, `item_key` | offset_y | Ś |
| 11 | Cel pod celownikiem | nazwa bloku/encji, pozycja bloku (bez HP obcych encji — patrz niemożliwe) | `crosshair_target(&self) -> Option<CrosshairTarget>` (`Block { pos, state, hit }` / `Entity { entity, point }`), `entity_kind`, `block_state_id` | offset_y | Ś |

## B. HUD — świat i pozycja

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 12 | Biom | nazwa biomu, w którym stoisz | `level_client_biome(&self, level: LevelRef, pos: [i32; 3]) -> Option<String>` (LevelsBackend, client); poziom: `host.client_session().client_level()`, pozycja z `host.camera()` | offset_y | Ł |
| 13 | Wymiar | overworld/nether/end (ładna nazwa) | `camera() -> Option<Camera>` — `Camera.dimension: String`; też `player_dimension(&self, player) -> Option<Identifier>` | offset_y | Ł |
| 14 | Pogoda | deszcz/burza jako % | `level_weather(&self, level) -> Option<(f32, f32)>` (rain, thunder 0..1, Side: both) | offset_y | Ł |
| 15 | Kąty patrzenia | yaw/pitch w stopniach (do budowania/rzutów) | `Camera.yaw: f32`, `Camera.pitch: f32`, `Camera.fov_degrees: f32` | offset_y | Ł |
| 16 | Prędkość pionowa | vy w bl/s, ostrzeżenie o upadku | `entity_velocity(&self, entity: EntityRef) -> Option<[f64; 3]>` (bloki/tick × 20) albo delta `Camera.position[1]` + `millis()` jak prędkościomierz | offset_y, próg | Ł |
| 17 | Wysokość nad ziemią | ile bloków do powierzchni pod tobą | `client_surface_heights(&self, columns: &[(i32, i32)], heightmap: Heightmap) -> Result<Vec<Option<i32>>, String>` albo `level_block_floor_height(&self, level, pos) -> Option<f64>` (Side: both) | offset_y | Ł |
| 18 | Poziom światła | światło bloków i nieba 0–15 (spawn mobów) | `level_brightness(&self, level, layer: LightLayer, pos: [i32; 3]) -> Option<i32>`, `LightLayer::{Block, Sky}` | offset_y | Ł |
| 19 | Pozycja w chunku | x/z modulo 16, odległość do granicy chunku | czysta matematyka na `Camera.position` (współrzędne pokazują tylko numer chunku) | offset_y | Ł |
| 20 | Przelicznik Netheru | odpowiednik pozycji overworld ↔ nether (÷8 / ×8) | `Camera.position` + `Camera.dimension` | offset_y | Ł |
| 21 | Odliczanie do nocy/dnia | ile minut gry do zachodu/wschodu, faza dnia | `clock() -> Option<Clock>` — `{ game_time: i64, day_time: i64 }` (zegar pokazuje tylko godzinę) | offset_y | Ł |
| 22 | Liczba cząstek i chunków | obciążenie klienta: cząstki, załadowane chunki | `particle_count(&self) -> u32`, `level_loaded_chunks(&self, level) -> Option<Vec<ChunkRef>>` | offset_y | Ł |
| 23 | Serwer i brand | adres serwera, brand (Paper/vanilla), język | `host.client_session()` → `client_server() -> Option<ClientServer>`, `client_server_brand() -> Option<String>`, `client_language() -> Option<String>` | offset_y | Ł |

## C. Sieć, gracze, sesja

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 24 | Ping | własny ping w ms na HUD | `client_session().client_latency() -> Option<u32>` | offset_y | Ł |
| 25 | Ping liczbowy w TAB | zamiast kresek: „37 ms" przy każdym graczu | hooki `tab_list_latency_width` (`event.width`, domyślnie 13, max 128) + `tab_list_latency_draw` (`event.player_uuid`, `player_name`, `latency_ms: i32`, `bounds`, `draw`; zwraca `Flow::Cancel`, by ukryć kreski) | szerokość | Ł |
| 26 | Lista graczy na HUD | liczba graczy + nazwy z pingiem i trybem | `client_session().client_tab_list() -> Option<ClientTabList>` — `entries: Vec<ClientTabListEntry { name, uuid, game_mode, latency: i32, display }>`, `header`, `footer` | offset_y, limit wierszy | Ł |
| 27 | Stoper sesji | czas od wejścia do świata / od startu gry | `millis() -> u64`, start w `client_player_logging_in` / `client_level_load` (`dimension` w evencie) | klawisz resetu | Ł |
| 28 | Timer AFK | ile czasu bez ruchu i bez wejścia; ostrzeżenie przed kickiem | `client_tick_post` + porównanie `Camera.position/yaw/pitch` i `mapping("key.forward")` itd.; próg w configu; alert `show_action_bar(&mut self, line: Text)` / `play_local_sound` | próg minut | Ś |
| 29 | Koordynaty ostatniej śmierci | wymiar + pozycja śmierci na HUD i w czacie po respawnie | `player_last_death_location(&self, player) -> Option<GlobalPos>` (Side: both); wykrycie respawnu: hook `client_player_clone`; komunikat: `chat_line(&mut self, line: Text)` | offset_y | Ł |
| 30 | Licznik śmierci | trwały licznik zgonów (per serwer/świat) | wykrywanie: `client_player_clone` + spadek `living_health` do 0 / zmiana wymiaru trzeba odróżnić; zapis: `host.data_files()` (`horizon-mod-data/<mod id>/`, ConfigFiles read/write) | reset w configu | Ś |
| 31 | Pozycja przed wyjściem | zapisz pozycję przy rozłączeniu, pokaż po powrocie | hooki `client_player_logging_out`, `client_player_logging_in`; `data_files()`; `chat_line(Text::literal(..))` | — | Ś |
| 32 | Powitanie na serwerze | po wejściu: serwer, brand, ping, pozycja w czacie lokalnym | `client_player_logging_in` (`player_id`), `client_server()`, `client_server_brand()`, `client_latency()`, `chat_line` | toggle | Ł |
| 33 | Szacowany TPS | przybliżony TPS z przyrostu `game_time` względem czasu rzeczywistego | `clock().game_time` + `millis()` w `client_tick_post`; to ESTYMACJA (prawdziwego TPS klient nie dostaje — patrz niemożliwe) | offset_y | Ś |

## D. Ostrzeżenia i alerty

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 34 | Alarm niskiego HP | czerwona ramka ekranu + dźwięk poniżej progu | `gui_render_post` (`DrawContext::fill` na krawędziach, `event.batch.size()`), `living_health`, `play_local_sound(&self, sound: &SoundPlay, after: u32) -> Option<SoundRef>` | próg HP, dźwięk on/off | Ł |
| 35 | Alarm głodu | przypomnienie o jedzeniu poniżej progu | `player_food().level`, `show_action_bar`, opcjonalnie dźwięk jak wyżej | próg | Ł |
| 36 | Alarm durability | ostrzeżenie, gdy narzędzie/zbroja prawie pęknie | jak #4 (`damage`/`max_damage`), próg % w configu, `chat_line`/`show_action_bar` | próg % | Ł |
| 37 | Zmiana biomu/wymiaru | krótki komunikat przy wejściu w nowy biom/wymiar | `level_client_biome` / `Camera.dimension` porównywane co tick, `show_action_bar` | toggle | Ł |
| 38 | Alert totemu | komunikat/dźwięk, gdy totem cię uratuje | hook `entity_event_received` (entity event 35 = totem; sprawdzić, czy entity to lokalny gracz) | toggle | Ś |
| 39 | Czytnik stanu (narrator) | klawisz czyta HP/koordynaty/ping głosem narratora | `narrate(&mut self, text: &Text, when: Narration) -> Result<(), NarrateError>`, `consume_click` | klawisz | Ł |

## E. Czat

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 40 | Znaczniki czasu czatu | `[12:34]` przed każdą wiadomością | hook `client_chat_received` (cancellable): `system: bool`, `overlay: bool`, `sender: u128`, `message: &mut Text`, `cancel: &mut bool` — podmienić `message`; czas z `millis()`/zegara systemowego moda. Uwaga: zachowanie stylów/kolorów oryginału wymaga pracy na `Text` (średnie) | format | Ś |
| 41 | Filtr czatu | ukrywanie wiadomości systemowych / zawierających frazy | `client_chat_received` + `*cancel = true`; tekst do porównania: `text_string(&self, text: &Text) -> Result<String, TextFormError>` | lista fraz (config file) | Ś |
| 42 | Dłuższa historia czatu | np. 1000 linii zamiast 100 | hook `chat_history_capacity` (replace): `vanilla = 100`, odpowiedź `Some(n)`, clamp 100..=16384; działa raz przy starcie klienta | wartość | Ł |
| 43 | Przesunięcie czatu | czat wyżej/niżej, np. nad hotbarem z modami | hook `customize_chat_overlay`: `x`, `y` (lewy-dolny róg, domyślnie 0 i wysokość−40) | offset x/y | Ł |
| 44 | Makra czatu | klawisz wysyła gotową wiadomość/komendę | `send_chat(&mut self, message: &str) -> Result<(), String>`, `consume_click`. Uwaga: spam na serwerach — tylko ręczne makro | klawisz + treść (config) | Ł |
| 45 | Komendy klienckie | własne `/coords`, `/waypoint`, `/ping` w czacie | hooki `register_client_commands` (push `Command`) + `command` (komenda lokalnego gracza, `ran`); `set_clipboard_text(&self, text: &str) -> bool` do kopiowania koordynatów | — | Ś |

## F. Ukrywanie i porządkowanie HUD

Wspólny mechanizm: hook `gui_layer_pre` (cancel) — `event.layer` to id warstwy, ustawienie
`canceled` ukrywa warstwę. Warstwy pinned SDK: `minecraft:crosshair`, `hotbar`, `effects`,
`boss_overlay`, `vehicle_health`, `contextual_info_bar`, `player_health`, `selected_item_name`,
`spectator_tooltip`, `sleep_overlay`, `overlay_message` (action bar), `title`, `scoreboard_sidebar`,
`subtitle_overlay`, `chat` (tylko linie bez fokusu), `tab_list`. Dopełnienie: `gui_layer_post`,
`register_gui_layers`, `hud_layer_bounds(&self, layer: &str) -> Option<[f32; 4]>`.

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 46 | Czysty HUD | przełączniki ukrywania każdej warstwy z osobna (scoreboard, bossbar, hotbar, efekty, tytuł, action bar, nazwa przedmiotu, tab, czat) | `gui_layer_pre` + `event.canceled`; ustawienia `SettingSpec::toggle` per warstwa | toggles | Ł |
| 47 | Ukryj cały HUD klawiszem | jak F1, ale z zachowaniem ręki albo bez | `set_hud_mode(&mut self, mode: HudMode)` — `HudMode::{AllVisible, NoHud, AllHidden}`; `hud_mode() -> HudMode`; klawisz + `client_tick_post` | klawisz | Ł |
| 48 | Własny celownik | ukryj vanilla crosshair i rysuj własny (kropka/krzyż, kolor, rozmiar) | `gui_layer_pre` cancel `minecraft:crosshair` + `gui_render_post` (`fill`, `size()`) | kolor, rozmiar | Ł |
| 49 | Przesuwalny bossbar | bossbar niżej/na bok albo ukryty | hook `customize_boss_event_progress` (cancel): `bar`, `x`, `y` (lewy-górny róg) | offset x/y, ukryj | Ł |
| 50 | Bez migania serc | serca nie migają po obrażeniach | hook `heart_blink`: ustaw `blink = false` | toggle | Ł |
| 51 | Zwykłe serca zawsze | bez serc trucizny/withera/mrozu | hook `player_heart_type`: `kind` przychodzi jako wybór vanilla, nadpisać na normalny | toggle | Ł |
| 52 | Wskaźnik ataku | zawsze pełny / ukryty / własna wartość | hook `hotbar_attack_indicator_progress`: `progress` 0..1 (1 ukrywa wskaźnik); odczyt `local_attack_strength_scale` | tryb | Ł |
| 53 | Bez animacji re-equip | przedmiot nie „podskakuje" przy zmianie NBT/durability | hooki `should_cause_reequip_animation`, `should_cause_reequip_animation_in_slot` (`slot`, `stack`, `old`, `hand`) — odpowiedź false | toggle | Ł |
| 54 | Ukryj zbroję na modelu | czysty skin w F5 (tylko u siebie / u wszystkich) | hook `render_worn_equipment`: `equipment.hide(slot, part)`, `equipment.tint(slot, rgb)`; sloty armor/body/elytra/hands | zakres | Ś |
| 55 | Nicki: ukryj/pokaż | wymuś widoczność lub ukrycie name tagów, własny tekst | hook `render_name_tag`: `entity_id`, `kind`, `vanilla_visible`, `visible`, `text` | tryb | Ł |
| 56 | Bez toastów | blokuj toasty (osiągnięcia/receptury/muzyka) | hook `toast_add` (cancel, zwraca `Flow::Cancel`): `kind`, `title`, `description` | rodzaje | Ł |
| 57 | Cichy screenshot | własna nazwa pliku / komunikat / blokada F2 | hook `screenshot` (cancel): `image` (RGBA8), `width`, `height`, `file_name`, `message`; `Flow::Cancel` = brak plików | tryb | Ł |
| 58 | Własny ekran ładowania | kolor tła/paska/logo przy starcie i reloadzie | hook `loading_overlay_style`: `event.style.background/bar_background/bar_fill/bar_border/logo` | kolory | Ł |

## G. Świat wizualnie (tylko obraz, serwer widzi normalnie)

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 59 | Bez deszczu i śniegu | czyste niebo mimo pogody na serwerze | hook `sky_environment`: `partial`, `day_time`, `rain`, `thunder` — ustawić `rain = 0.0`, `thunder = 0.0` (wpływa też na światło nieba/chmury) | toggle/klawisz | Ł |
| 60 | Stała pora dnia | zawsze południe (budowanie) albo zawsze noc | `sky_environment`: nadpisać `day_time` (np. dzień×24000+6000) | tryb | Ł |
| 61 | Bez cząstek | wyłącz wszystkie albo wybrane typy cząstek | hook `client_particle_added` (cancel): `options`, `position`, `velocity`; awaryjnie `clear_particles(&self) -> bool` | typy | Ł/Ś |
| 62 | Kolory biomu | własny tint trawy/liści/wody | hook `biome_colors`: `biome`, tinty grass/foliage/dry foliage/water 0xRRGGBB; odświeżenie `refresh_biome_colors(&mut self)` | kolory | Ś |
| 63 | Kolor mgły | własny kolor mgły atmosferycznej | hook `compute_fog_color`: RGB 0..1 (bez zmiany odległości; odległości robi istniejący `render_fog`) | kolor | Ł |
| 64 | Bez gwiazd / jaśniejsze gwiazdy | ukryj lub wzmocnij gwiazdy | hook `render_stars` (cancel): `angle_degrees`, `brightness`; `build_stars` do własnego układu (trudniejsze) | tryb | Ł |
| 65 | Bez overlayów ekranu | brak wody/lawy/proszku śnieżnego/bloku przed oczami | hook `extract_block_screen_effect` (cancel): warianty `Block { state, pos }`, `Water` itd.; dopełnienie `camera_submersion`: ustawić `fog_type` na brak zanurzenia (jak freecam) | toggle | Ł |
| 66 | Kontur bloku wyłączony | brak białej ramki na celowanym bloku | hook `block_highlight` (cancel) | toggle | Ł |
| 67 | Podświetlenie encji (glow) | obrys graczy/mobów/przedmiotów w kolorze wg typu | hook `entity_outline`: `outline: Option<0xRRGGBB>` wejście/wyjście, pytany co klatkę dla każdej rysowanej encji. UWAGA: na serwerach PvP może być traktowane jak cheat — domyślnie tylko przedmioty/zwierzęta albo wyraźne ostrzeżenie | typy, kolory | Ś |
| 68 | Tooltip durability | dokładna wytrzymałość i % w tooltipie przedmiotu | hook `item_tooltip`: `stack`, `lines` (dopisać linię); `damage`/`max_damage` | toggle | Ł |
| 69 | Nazwa przedmiotu dłużej | własny tekst nad hotbarem po zmianie slotu | hook `highlight_tip`: `stack`, `name` (tekst rysowany nad hotbarem) | format | Ł |
| 70 | Pasek przedmiotu własny | np. pasek zawsze zielony / ukryty | hook `item_bar`: `bar` przychodzi z wartością vanilla (damage/bundle), można podmienić | tryb | Ł |

## H. Kamera i sterowanie

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 71 | Kamera kinowa | płynne rozglądanie jak w F8 (cinematic) przełączane klawiszem | hook `calculate_player_turn`: czułość myszy i opcja cinematic na tę klatkę (opcje gracza bez zmian) | klawisz, siła | Ł |
| 72 | Przełącznik czułości | dwie czułości myszy pod klawiszem (np. do PvP / budowania) | `calculate_player_turn` — skalowanie sensitivity; `input_options() -> ClientInputOptions` do odczytu bazowej | mnożnik | Ł |
| 73 | Płynna kamera (wygładzanie) | damping obrotu myszy niezależny od cinematic | hook `player_turn` (cancel): `xo`, `yo` w jednostkach 0.15° — skalować/rozłożyć na klatki; stan w modzie | siła | Ś |
| 74 | Obrót o 180° | klawisz odwraca widok (ucieczka/PvP) | `set_local_rotation(&mut self, yaw: f32, pitch: f32) -> Result<(), LocalRotationError>` + `Camera.yaw/pitch`, `consume_click` | klawisz | Ł |
| 75 | Rozglądanie strzałkami | obrót klawiaturą ze stałą prędkością | `set_local_rotation` co tick + `is_key_down(&self, key: &str) -> bool` / własne key mappingi | prędkość | Ł |
| 76 | Przechył kamery (strafe tilt) | lekki roll przy A/D albo stały roll do screenshotów | hook `camera_roll`: roll w stopniach, startuje od 0 co klatkę, po `camera_pose`; kierunek z `mapping("key.left"/"key.right")` | kąt | Ł |
| 77 | Auto-walk | postać idzie sama do przodu (toggle) | hook `movement_input`: pola `forward: &mut f32`, `strafe`, `jump`, `sneak`, `forward_key` itd. — ustawić `forward_key = true`; alternatywnie `set_mapping_down("key.forward", true)` | klawisz | Ł |
| 78 | Auto-skok | ciągłe skakanie (bunny hop) toggle | `movement_input.jump = true` albo `set_mapping_down("key.jump", ..)` | klawisz | Ł |
| 79 | Toggle ataku/użycia | trzymanie LPM/PPM bez trzymania myszy | `set_mapping_down("key.attack"/"key.use", down) -> Result<(), MappingError>`, `click_mapping(key)`; UWAGA: auto-clicker może łamać regulaminy serwerów | klawisze | Ł |
| 80 | Odwrócone sterowanie | zamiana A↔D / W↔S (żart, wyzwania) | `movement_input`: zamienić `left_key/right_key`, znak `strafe/forward` | tryb | Ł |
| 81 | Blokada wyrzucania (Q) | przypadkowe Q nie wyrzuca przedmiotu (opcjonalnie podwójne Q) | hook `key_mapping_pre` (cancel): `mapping` (`key.drop`), `pressed` — anulowanie wciśnięcia; `input_key` NIE jest cancellable, więc tylko ta droga | tryb | Ł |
| 82 | Szybkie sloty i swap | klawisz: slot X + zamiana rąk / drop | `select_hotbar_slot(&mut self, slot: u8)`, `click_mapping("key.swapOffhand"/"key.drop"/"key.hotbar.1".."key.hotbar.9")` | klawisze | Ł |
| 83 | Kopiuj koordynaty | klawisz kopiuje XYZ (i wymiar) do schowka | `set_clipboard_text`, `Camera.position/dimension`, `consume_click`. Uwaga z docs: clipboard działa tylko przy obsłudze eventu klawisza/myszy | klawisz, format | Ł |

## I. Dźwięk i muzyka

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 84 | Wycisz wybrane dźwięki | mute po identyfikatorze lub źródle (np. kroki, portale, wieśniacy) | hook `play_sound`: `original`, `sound` (volume/pitch/source/position/identifier/looping/delay/attenuation) — `sound = None` gra nic; pytany dla każdego dźwięku, odpowiadać szybko | lista id/źródeł | Ś |
| 85 | Cichsze kategorie | skala głośności źródła (pogoda, bloki, wrogowie…) | `play_sound` — mnożyć `sound.volume` wg `sound.source`; źródła: `SoundSource::{Master, Music, Records, Weather, Blocks, Hostile, Neutral, Players, …}` | suwaki per źródło | Ł |
| 86 | Bez muzyki / własna muzyka | cisza albo wybrany utwór w pętli | hook `music`: `music`, `volume` (None = cisza; własny `Music::new(id, min_delay, max_delay, replace)`); `music_layers`: push `MusicLayer` (event, loop, volume 0..1) | tryb, utwór | Ł/Ś |
| 87 | Pauza źródła dźwięku | np. pauza muzyki klawiszem, stop pogody | `sound_source_pause(&self, source: SoundSource, paused: bool) -> bool`, `sound_source_stop(&self, source) -> bool` (współdzielone między modami, bez liczenia pauz) | klawisz, źródło | Ł |
| 88 | Przytłumienie (muffle) | efekt „zatkanych uszu" pod klawiszem / po wybuchu | `muffle_sounds(&mut self, amount: f32, lowpass: f32, ticks: u32, exempt: &[&str]) -> bool` (fade liniowy, ticks=0 kończy) | klawisz, siła | Ł |

## J. Waypointy i znaczniki

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 89 | Własne waypointy | zapis punktów, znacznik na ekranie + odległość, lista | rysowanie: `gui_render_post` + `project(&self, at: [f64; 3]) -> Option<[f32; 3]>` (NDC → piksele GUI przez `DrawContext::size()`); zapis: `data_files()`; dodawanie: klawisz / komendy klienckie (#45); wymiar z `Camera.dimension` | klawisze, kolory | Ś |
| 90 | Znacznik miejsca śmierci | strzałka/znacznik do ostatniej śmierci z odległością | `player_last_death_location` + `project` + `gui_render_post` (jak #89, jeden punkt) | toggle | Ś |
| 91 | Waypointy serwera (locator) | lista śledzonych waypointów z paska lokatora | `client_session().client_waypoints() -> Option<ClientWaypoints>` (id, cel, ikona, kolor) na HUD | offset_y | Ł |

## K. Różne proste

| # | Nazwa | Funkcja | Hooki / API | Config/klawisz | Trud. |
|---|---|---|---|---|---|
| 92 | Własne linie F3 | sekcja biblioteki w ekranie debugowania | hooki `register_debug_entries` (push `DebugEntry`, id `<mod id>:<path>`) + `debug_entry_lines` (`id`, push do `lines`, kody § działają) | toggle | Ł |
| 93 | Licznik sesji w F3/HUD | czas gry świata, dzień, ticki | `clock().game_time/day_time` | offset_y | Ł |

Razem: 93 kandydatów (cel „wyraźnie więcej niż 22 łącznie" spełniony już po wdrożeniu ok. 1/3 listy).
Najtańsze serie do wdrożenia partiami: A+B (HUD z tego samego szkieletu), F46–F49 (jeden hook
`gui_layer_pre`), G59–G61, I84–I86.

## Warunkowe / niepewne w pinned SDK (zweryfikować przed obietnicą)

- **Minimapa** — hook `minimap` (replace): „set `minimap` when it is none yet". Typ wartości i koszt
  rysowania mapy nie wynikają z deklaracji; prawdopodobnie wymaga własnego renderowania chunków
  (`client_surface_columns`, `level_block_state` itd.). Traktować jako trudny, nie „prosty".
- **Panorama 360° klawiszem** — `panorama(PanoramaRequest) -> Result<u64, PanoramaRefusal>` istnieje,
  ale wg dokumentacji działa tylko przy włączonym Agent Control (`PanoramaRefusal::AgentControlOff`),
  więc dla zwykłego gracza niedostępna.
- **Licznik zabójstw** — brak klienckiego hooka śmierci/zabójstwa (`living_death`, `player_died`,
  `mob_killed` są `side = "server"`). Wnioskowanie z `client_attack_target` + znikania encji jest
  zawodne; nie obiecywać dokładnego licznika.
- **HP obcych graczy/mobów pod celownikiem** — `living()` na kliencie działa tylko dla lokalnego
  gracza (docs host/living.rs: klient trzyma cudze zdrowie tylko w zakresie rysowania).
  Nazwa/typ celu tak (#11), liczby HP nie.
- **Punkty pancerza z atrybutu** (#3) — dokładny id atrybutu do potwierdzenia w SDK przy budowie;
  fallback: durability kawałków (#4) działa na pewno.

## Niemożliwe w pinned SDK `7ec3f5b` (brakujący hook/metoda)

| Pomysł | Dlaczego nie / czego brakuje |
|---|---|
| Gamma / jasność suwakiem | brak `set_client_option` (jest dopiero w nowszym SDK: `ClientOption::Brightness` 0..1); `graphics_options().brightness` jest tylko do odczytu. Fullbright już istnieje jako osobny mod |
| Nasycenie / kontrast / post-processing | brak hooka post-efektów (`mod_post_effects` jest w nowszym SDK); `shader_params` pisze tylko parametry własnego shader packa moda |
| Ukrycie chmur | brak `compute_cloud_color` (nowsze SDK: alpha 0 ukrywa chmury); `sky_environment` nie rusza chmur poza pogodą |
| Wyłączenie cieni / smooth lighting / cząstek opcją gry | brak `set_client_option` (`Particles`, `SmoothLighting`, `ViewBobbing`, `ChatVisibility`… w nowszym SDK). Cząstki da się ciąć hookiem (#61), cieni nie |
| Bez kołysania widoku (view bobbing) | jak wyżej — brak settera opcji; żaden hook nie rusza bobbing |
| Prawdziwe TPS serwera | klient nie dostaje TPS; `tick_rate()` (nowsze SDK) to docelowy tickrate, nie zmierzony. Tylko estymacja #33 |
| Powietrze (bąbelki) liczbowo na HUD | `entity_air_supply` jest `side = "server"` w pinned SDK (w nowszym: both). Częściowo: `health_hud` dostaje `inputs` z air, ale to hook zastępujący całe rzędy HUD |
| Dokładny licznik zabójstw / śmierci innych | hooki śmierci są serwerowe (patrz warunkowe) |
| Ukrycie czatu także po otwarciu (fokus) | warstwa `minecraft:chat` w `gui_layer_pre` to tylko linie bez fokusu; ekran czatu rysuje się sam. Brak settera `ChatVisibility` w pinned |
| Auto-pauza przy utracie fokusu (multiplayer) | `window_focused()` i `client_pause_change` istnieją, ale brak metody wymuszenia pauzy; w MP gra i tak nie pauzuje |
| Zmiana głośności kategorii opcją gry | brak `set_client_option` dla audio (poza master w nowszym); obejście: skalowanie w `play_sound` (#85) |
| Renderowanie własnej minimapy „za darmo" | patrz warunkowe — hook `minimap` nie daje gotowej mapy |
| Blokada rozłączenia / potwierdzenie wyjścia | `disconnect(reason)` istnieje jako wywołanie, ale brak hooka veto na wyjście gracza |
| Zmiana skina/cape lokalnie | `player_skin(entity)` tylko odczyt; `resolve_player_skin` jest w nowszym SDK i też nie jest setterem własnego skina |

## Notatki wdrożeniowe

- Klawisze: biblioteka używa już F6 (FPS), F7 (koordynaty), F9 (zegar) i klawiszy zoomu/lornetki;
  nowe mody HUD lepiej domyślnie bez klawisza (sam toggle w Options > Mods przez `host.on(ID)`)
  albo z klawiszem nieprzypisanym, żeby nie mnożyć konfliktów.
- Offsety HUD: istniejące mody mają `offset_y` 8/38/98/128/158 — nowe wiersze trzeba układać
  w tej samej kolumnie albo dać wspólny układ; inaczej boxy będą na siebie nachodzić.
- Mody zmieniające wejście/dźwięk/obrys encji (#67, #79, #84) mogą kolidować z regulaminami
  serwerów — w opisach biblioteki warto to nazwać wprost.
- Nic z powyższego nie wymaga serwera ani modów po stronie serwera; wszystko side = client/both
  w pinned SDK, o ile przy budowie potwierdzi się sygnatury eventów generowanych z deklaracji.
