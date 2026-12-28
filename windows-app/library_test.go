package main

import (
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// Katalog: dokładnie 203 mody (21 dotychczasowych +
// 185 z partii A/B/C − 3 duplikaty), każdy z paczką, uses.json,
// opisem PL i kategorią; embed bez catalog-*.json i packages-*/.
func TestLibraryCatalogComplete(t *testing.T) {
	if len(libraryCatalog) != 203 {
		t.Fatalf("biblioteka ma %d modów, chcę 203", len(libraryCatalog))
	}
	for _, dropped := range []string{
		legacyRemovedModID,
		"horizon_plus_mute_villager_sounds", // duplikat mute_villagers
		"horizon_plus_music_off",            // duplikat no_music
		"horizon_plus_quiet_hostile_mobs",   // duplikat quiet_hostile
	} {
		if _, found := libraryModByID(dropped); found {
			t.Fatalf("mod %s nie powinien być w katalogu", dropped)
		}
	}
	for _, kept := range []string{
		"infinitezoom", "horizon_plus_mute_villagers",
		"horizon_plus_no_music", "horizon_plus_quiet_hostile",
	} {
		if _, found := libraryModByID(kept); !found {
			t.Fatalf("brak moda %s w katalogu", kept)
		}
	}
	wantCats := map[string]int{
		"Zoom": 1, "Lornetka": 5, "HUD": 83, "Alerty": 12,
		"Sieć i sesja": 14, "Czat": 7, "Kamera": 15, "FOV": 5,
		"Sterowanie": 6, "Świat": 18, "Mgła": 5, "Woda": 5,
		"Jasność": 3, "Dźwięk": 13, "Muzyka": 4, "Waypointy": 4,
		"Debug": 3,
	}
	gotCats := libraryCategoryCounts()
	if len(gotCats) != len(wantCats) {
		t.Fatalf("kategorie %v, chcę %v", gotCats, wantCats)
	}
	for cat, n := range wantCats {
		if gotCats[cat] != n {
			t.Fatalf("kategoria %s: %d, chcę %d", cat, gotCats[cat], n)
		}
	}
	seen := map[string]bool{}
	for _, m := range libraryCatalog {
		if seen[m.ID] {
			t.Fatalf("duplikat ID %s", m.ID)
		}
		seen[m.ID] = true
		if m.Name == "" || m.Description == "" || m.Key == "" ||
			m.Version == "" || m.Category == "" || m.Dir == "" {
			t.Fatalf("mod %s ma puste pola katalogu: %+v", m.ID, m)
		}
		pkg, err := libraryPackage(m)
		if err != nil {
			t.Fatalf("paczka %s: %v", m.ID, err)
		}
		if got := packageModID(pkg); got != m.ID {
			t.Fatalf("paczka %s ma ID %q w manifeście", m.ID, got)
		}
		if !isOurLibraryPackage(pkg, m) {
			t.Fatalf("paczka %s nie rozpoznana jako nasza", m.ID)
		}
		// Każda paczka musi nieść uses.json z oficjalnego narzędzia,
		// inaczej Horizon pominie mod na innym buildzie.
		if !strings.Contains(string(pkg), "uses.json") {
			t.Fatalf("paczka %s bez uses.json", m.ID)
		}
		if strings.Contains(string(pkg), "catalog-") ||
			strings.Contains(string(pkg), "packages-") {
			t.Fatalf("paczka %s zawiera catalog/packages", m.ID)
		}
	}
	// Embed: tylko źródła modów, bez catalog-*.json i packages-*/.
	err := fs.WalkDir(libraryModsFS, "mods", func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if strings.Contains(path, "catalog-") || strings.Contains(path, "packages-") {
			t.Fatalf("embed zawiera %s", path)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}

// Sloty HUD: ten sam slot mogą dzielić tylko mody tej samej grupy
// konfliktu (launcher wyłącza pozostałe), inaczej nakładałyby się.
func TestLibraryHudSlotsNoOverlap(t *testing.T) {
	bySlot := map[string][]LibraryMod{}
	for _, m := range libraryCatalog {
		if m.HudSlot != "" {
			bySlot[m.HudSlot] = append(bySlot[m.HudSlot], m)
		}
	}
	if len(bySlot) < 40 {
		t.Fatalf("za mało slotów HUD w katalogu: %d", len(bySlot))
	}
	for slot, mods := range bySlot {
		if len(mods) < 2 {
			continue
		}
		group := mods[0].Conflict
		if group == "" {
			t.Fatalf("slot %s dzielą mody bez grupy konfliktu: %v", slot, mods)
		}
		for _, m := range mods[1:] {
			if m.Conflict != group {
				t.Fatalf("slot %s: %s (%s) vs %s (%s) — nakładanie bez konfliktu",
					slot, mods[0].ID, group, m.ID, m.Conflict)
			}
		}
	}
}

func TestLibraryFilterSearchCategory(t *testing.T) {
	if got := filterLibraryMods("Wszystkie", ""); len(got) != 203 {
		t.Fatalf("filtr pusty: %d, chcę 203", len(got))
	}
	if got := filterLibraryMods("Zoom", ""); len(got) != 1 ||
		libraryCatalog[got[0]].ID != "infinitezoom" {
		t.Fatalf("filtr Zoom: %v", got)
	}
	if got := filterLibraryMods("", "infinitezoom"); len(got) != 1 {
		t.Fatalf("szukaj infinitezoom: %d wyników", len(got))
	}
	// Wyszukiwarka bez polskich znaków i wielkości liter.
	if got := filterLibraryMods("HUD", "WSPOLRZEDNE"); len(got) == 0 {
		t.Fatal("szukaj WSPOLRZEDNE w HUD: brak wyników")
	}
	if got := filterLibraryMods("Dźwięk", "fps"); len(got) != 0 {
		t.Fatalf("filtr Dźwięk+fps: %d wyników, chcę 0", len(got))
	}
}

func TestLibraryInstallEnableDisable(t *testing.T) {
	inst := t.TempDir()
	m, _ := libraryModByID("horizon_plus_fps")
	st := libraryModStatus(inst, m)
	if st.Installed || st.Enabled {
		t.Fatalf("świeża instancja: %+v", st)
	}
	conflict, err := installLibraryMod(inst, m)
	if err != nil || conflict != "" {
		t.Fatalf("instalacja: conflict=%q err=%v", conflict, err)
	}
	st = libraryModStatus(inst, m)
	if !st.Installed || !st.Enabled || !st.UpToDate || st.Foreign {
		t.Fatalf("po instalacji: %+v", st)
	}
	if _, err := os.Stat(filepath.Join(inst, "horizon-native-mods", "horizon_plus_fps.hmod")); err != nil {
		t.Fatalf("brak pliku .hmod: %v", err)
	}
	// Idempotentna ponowna instalacja (sync przy GRAJ).
	if _, err := installLibraryMod(inst, m); err != nil {
		t.Fatalf("ponowna instalacja: %v", err)
	}
	if err := disableLibraryMod(inst, m); err != nil {
		t.Fatalf("wyłączenie: %v", err)
	}
	st = libraryModStatus(inst, m)
	if !st.Installed || st.Enabled {
		t.Fatalf("po wyłączeniu: %+v", st)
	}
}

// Konflikty grup z katalogów: zoom, format zdrowia, format FPS.
func TestLibraryConflictGroupsResolved(t *testing.T) {
	inst := t.TempDir()
	iz, _ := libraryModByID("infinitezoom")
	bino, _ := libraryModByID("horizon_plus_binoculars")
	if _, err := installLibraryMod(inst, iz); err != nil {
		t.Fatal(err)
	}
	if m := enabledZoomLibraryMod(inst); m == nil || m.ID != "infinitezoom" {
		t.Fatalf("zoom biblioteki: %+v", m)
	}
	conflict, err := installLibraryMod(inst, bino)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(conflict, "InfiniteZoom") {
		t.Fatalf("komunikat konfliktu: %q", conflict)
	}
	if enabledModIDs(inst)["infinitezoom"] {
		t.Fatal("InfiniteZoom nadal włączony po włączeniu lornetki")
	}
	// Format zdrowia (partia A) i format FPS (stary + partia C).
	hn, _ := libraryModByID("horizon_plus_health_numbers")
	hb, _ := libraryModByID("horizon_plus_health_bar")
	if _, err := installLibraryMod(inst, hn); err != nil {
		t.Fatal(err)
	}
	conflict, err = installLibraryMod(inst, hb)
	if err != nil || !strings.Contains(conflict, "Zdrowie liczbowe") {
		t.Fatalf("konflikt zdrowia: %q %v", conflict, err)
	}
	if enabledModIDs(inst)[hn.ID] {
		t.Fatal("health_numbers nadal włączony")
	}
	fps, _ := libraryModByID("horizon_plus_fps")
	fpsR, _ := libraryModByID("horizon_plus_fps_right")
	if _, err := installLibraryMod(inst, fps); err != nil {
		t.Fatal(err)
	}
	if _, err := installLibraryMod(inst, fpsR); err != nil {
		t.Fatal(err)
	}
	if enabledModIDs(inst)[fps.ID] || !enabledModIDs(inst)[fpsR.ID] {
		t.Fatal("konflikt formatu FPS nierozwiązany")
	}
}

// GRAJ: sync nie włącza żadnego zooma sam; resztki usuniętego moda
// kasowane po cichu; konflikty z ręcznej edycji też.
func TestPlaySyncNoZoomLegacyCleaned(t *testing.T) {
	inst := t.TempDir()
	fps, _ := libraryModByID("horizon_plus_fps")
	if _, err := installLibraryMod(inst, fps); err != nil {
		t.Fatal(err)
	}
	// Resztka usuniętego moda włączona w instancji (dawne wersje).
	if err := setModEnabled(inst, legacyRemovedModID, true); err != nil {
		t.Fatal(err)
	}
	// Ręczny konflikt: dwa mody grupy zoom naraz.
	if err := setModEnabled(inst, "infinitezoom", true); err != nil {
		t.Fatal(err)
	}
	if err := setModEnabled(inst, "horizon_plus_binoculars", true); err != nil {
		t.Fatal(err)
	}
	cleaned, err := cleanupLegacyInstanceMods(inst)
	if err != nil || !cleaned {
		t.Fatalf("porządkowanie instancji: cleaned=%v err=%v", cleaned, err)
	}
	if _, present := enabledModIDs(inst)[legacyRemovedModID]; present {
		t.Fatal("wpis usuniętego moda nadal w instancji")
	}
	msgs := resolveAllLibraryConflicts(inst)
	if len(msgs) != 1 {
		t.Fatalf("komunikaty konfliktów GRAJ: %v", msgs)
	}
	enabled := enabledModIDs(inst)
	if enabled["infinitezoom"] == enabled["horizon_plus_binoculars"] {
		t.Fatal("po GRAJ nadal dwa mody zoom naraz (albo żaden)")
	}
	synced, warnings := syncLibraryModsForPlay(inst)
	if len(warnings) != 0 {
		t.Fatalf("ostrzeżenia sync: %v", warnings)
	}
	// Sync nie dokłada zooma: włączone tylko to, co było włączone.
	if _, present := enabledModIDs(inst)[legacyRemovedModID]; present {
		t.Fatal("sync przywrócił usunięty mod")
	}
	if len(synced) != len(enabledLibraryMods(inst)) {
		t.Fatalf("sync=%v włączone=%v", synced, enabledLibraryMods(inst))
	}
	// Świeża instancja: GRAJ niczego nie włącza, status mówi prawdę.
	fresh := t.TempDir()
	if synced, _ := syncLibraryModsForPlay(fresh); len(synced) != 0 {
		t.Fatalf("sync świeżej instancji: %v", synced)
	}
	if enabledZoomLibraryMod(fresh) != nil {
		t.Fatal("świeża instancja ma włączony zoom")
	}
	if txt := libraryZoomStatusText(fresh); !strings.Contains(txt, "Zoom: brak") ||
		!strings.Contains(txt, "Biblioteki") {
		t.Fatalf("status zooma świeżej instancji: %q", txt)
	}
	if cleaned, err := cleanupLegacyInstanceMods(fresh); err != nil || cleaned {
		t.Fatalf("porządkowanie świeżej instancji: cleaned=%v err=%v", cleaned, err)
	}
}

func TestInfiniteZoomConfigRoundtrip(t *testing.T) {
	inst := t.TempDir()
	cfg := readInfiniteZoomConfig(inst)
	if cfg.LimitEnabled || cfg.MaxZoom != 0 || !cfg.CameraDolly {
		t.Fatalf("domyślny config: %+v", cfg)
	}
	if err := writeInfiniteZoomConfig(inst, infiniteZoomConfig{
		LimitEnabled: true, MaxZoom: 500, CameraDolly: false,
	}); err != nil {
		t.Fatal(err)
	}
	cfg = readInfiniteZoomConfig(inst)
	if !cfg.LimitEnabled || cfg.MaxZoom != 500 || cfg.CameraDolly {
		t.Fatalf("config po zapisie: %+v", cfg)
	}
	if cfg.label() != "limit 500×" {
		t.Fatalf("label: %q", cfg.label())
	}
	if v, err := parseZoomMax("bez limitu"); err != nil || v != 0 {
		t.Fatalf("parseZoomMax bez limitu: %d %v", v, err)
	}
	if v, err := parseZoomMax("1 000×"); err != nil || v != 1000 {
		t.Fatalf("parseZoomMax 1000: %d %v", v, err)
	}
	if _, err := parseZoomMax("1"); err == nil {
		t.Fatal("parseZoomMax 1 powinien być błędem")
	}
}

func TestLibrarySyncForPlay(t *testing.T) {
	inst := t.TempDir()
	fps, _ := libraryModByID("horizon_plus_fps")
	coords, _ := libraryModByID("horizon_plus_coords")
	if _, err := installLibraryMod(inst, fps); err != nil {
		t.Fatal(err)
	}
	if _, err := installLibraryMod(inst, coords); err != nil {
		t.Fatal(err)
	}
	if err := disableLibraryMod(inst, coords); err != nil {
		t.Fatal(err)
	}
	synced, warnings := syncLibraryModsForPlay(inst)
	if len(warnings) != 0 {
		t.Fatalf("ostrzeżenia: %v", warnings)
	}
	if len(synced) != 1 || synced[0] != fps.Name {
		t.Fatalf("sync=%v, chcę tylko włączony FPS", synced)
	}
	enabled := enabledLibraryMods(inst)
	if len(enabled) != 1 || enabled[0].ID != fps.ID {
		t.Fatalf("enabled=%v", enabled)
	}
	if libraryEnabledCount(inst) != 1 {
		t.Fatalf("licznik włączonych: %d", libraryEnabledCount(inst))
	}
}

func TestLibraryForeignPackageNotOverwritten(t *testing.T) {
	inst := t.TempDir()
	m, _ := libraryModByID("horizon_plus_fps")
	dir := filepath.Join(inst, "horizon-native-mods")
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "horizon_plus_fps.hmod"), []byte("obcy"), 0o644); err != nil {
		t.Fatal(err)
	}
	if _, err := installLibraryMod(inst, m); err != nil {
		t.Fatal(err)
	}
	st := libraryModStatus(inst, m)
	if !st.UpToDate || st.Foreign {
		t.Fatalf("po instalacji na obcym pliku: %+v", st)
	}
}

func TestLibraryModLeftOut(t *testing.T) {
	out := "horizon_plus_fps was left out of this build: doesn't say what it uses"
	if !isLibraryModLeftOut(out, "horizon_plus_fps") {
		t.Fatal("nie rozpoznano pominięcia moda")
	}
	if isLibraryModLeftOut(out, "horizon_plus_coords") {
		t.Fatal("fałszywe rozpoznanie innego moda")
	}
	if !modsLeftOut(out) {
		t.Fatal("modsLeftOut nie rozpoznaje pominięcia")
	}
}
