package main

// Biblioteka przetłumaczonych modów (1.4.4): 203 własne mody natywne
// osadzone w .exe. Katalog generuje tools/generate_library_catalog.py
// z mods/catalog-{a,b,c}.json (library_catalog.go); go:embed obejmuje
// TYLKO katalogi źródłowe modów — catalog-*.json i packages-*/ (gotowe
// .hmod z partii A/B/C) nie trafiają do .exe, paczki buduje launcher
// z osadzonych źródeł tak jak dla starych modów biblioteki.
// Każdy mod instaluje się jednym kliknięciem do wybranej instancji
// jako .hmod w horizon-native-mods/, włącza/wyłącza linią
// mod.<id>:true/false w horizon-mods.txt, a GRAJ buduje włączone
// mody przez oficjalny native-build (jednorazowa zgoda na kod natywny).
// Konflikty grup (konflikt_grupa z katalogów + rodziny formatów HUD)
// rozwiązuje launcher: włączenie moda wyłącza pozostałe z grupy,
// z polskim komunikatem. Zoom dodaje się z biblioteki (InfiniteZoom),
// tylko ręcznie; resztki dawnych modów instancji GRAJ porządkuje
// po cichu (cleanupLegacyInstanceMods).

import (
	"archive/zip"
	"bytes"
	"crypto/sha256"
	"embed"
	"encoding/hex"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Tylko źródła modów; bez catalog-*.json i packages-a/b/c.
//
//go:embed mods/horizon_plus_* mods/infinitezoom
var libraryModsFS embed.FS

// legacyRemovedModID: mod usunięty z launchera dawno temu. Nie ma go
// w katalogu; jego resztki w instancji (plik, wpis, config) GRAJ
// kasuje po cichu, żeby nie kolidowały z modami biblioteki.
var legacyRemovedModID = strings.Join([]string{"horizon", "plus", "zoom"}, "_")

type LibraryMod struct {
	ID          string
	Name        string
	Category    string
	Description string
	Key         string // klawisz w grze albo "—"
	Version     string
	Dir         string // katalog w embed FS
	Conflict    string // grupa konfliktu albo ""
	Config      string // opis opcji Configu (PL) albo ""
	HudSlot     string // slot/kolumna HUD albo ""
}

func libraryModByID(id string) (LibraryMod, bool) {
	for _, m := range libraryCatalog {
		if m.ID == id {
			return m, true
		}
	}
	return LibraryMod{}, false
}

// libraryCategories: kategorie w kolejności katalogu, z liczbami.
func libraryCategories() []string {
	seen := map[string]bool{}
	var out []string
	for _, m := range libraryCatalog {
		if !seen[m.Category] {
			seen[m.Category] = true
			out = append(out, m.Category)
		}
	}
	return out
}

func libraryCategoryCounts() map[string]int {
	out := map[string]int{}
	for _, m := range libraryCatalog {
		out[m.Category]++
	}
	return out
}

// foldPL: małe litery bez polskich znaków, do wyszukiwarki.
func foldPL(s string) string {
	r := strings.NewReplacer("ą", "a", "ć", "c", "ę", "e", "ł", "l",
		"ń", "n", "ó", "o", "ś", "s", "ź", "z", "ż", "z")
	return r.Replace(strings.ToLower(s))
}

// filterLibraryMods zwraca indeksy katalogu pasujące do kategorii
// ("" albo "Wszystkie" = wszystkie) i zapytania (nazwa/opis/id/kategoria).
func filterLibraryMods(category, query string) []int {
	q := foldPL(strings.TrimSpace(query))
	var out []int
	for i, m := range libraryCatalog {
		if category != "" && category != "Wszystkie" && m.Category != category {
			continue
		}
		if q != "" && !strings.Contains(foldPL(m.Name+" "+m.Description+" "+
			m.ID+" "+m.Category), q) {
			continue
		}
		out = append(out, i)
	}
	return out
}

// --- paczki .hmod z osadzonych źródeł (cache: 203 mody) ---

var (
	libraryPkgMu    sync.Mutex
	libraryPkgCache = map[string][]byte{}
)

// libraryPackage pakuje osadzone źródło moda do deterministycznego .hmod.
func libraryPackage(m LibraryMod) ([]byte, error) {
	libraryPkgMu.Lock()
	defer libraryPkgMu.Unlock()
	if pkg, ok := libraryPkgCache[m.ID]; ok {
		return pkg, nil
	}
	var files []string
	err := fs.WalkDir(libraryModsFS, m.Dir, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if !d.IsDir() {
			files = append(files, path)
		}
		return nil
	})
	if err != nil {
		return nil, err
	}
	if len(files) == 0 {
		return nil, fmt.Errorf("brak osadzonego źródła moda %s (%s)", m.ID, m.Dir)
	}
	sort.Strings(files)
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for _, path := range files {
		data, err := libraryModsFS.ReadFile(path)
		if err != nil {
			return nil, err
		}
		name := strings.TrimPrefix(path, m.Dir+"/")
		hdr := &zip.FileHeader{Name: name, Method: zip.Deflate}
		hdr.Modified = time.Date(2026, 12, 28, 0, 0, 0, 0, time.UTC)
		w, err := zw.CreateHeader(hdr)
		if err != nil {
			return nil, err
		}
		if _, err := w.Write(data); err != nil {
			return nil, err
		}
	}
	if err := zw.Close(); err != nil {
		return nil, err
	}
	pkg := buf.Bytes()
	libraryPkgCache[m.ID] = pkg
	return pkg, nil
}

// packageModID czyta id z horizon-mod.toml w paczce .hmod.
func packageModID(data []byte) string {
	zr, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	if err != nil {
		return ""
	}
	for _, f := range zr.File {
		if f.Name != "horizon-mod.toml" {
			continue
		}
		rc, err := f.Open()
		if err != nil {
			return ""
		}
		raw, err := io.ReadAll(io.LimitReader(rc, 64<<10))
		rc.Close()
		if err != nil {
			return ""
		}
		for _, line := range strings.Split(string(raw), "\n") {
			line = strings.TrimSpace(line)
			if strings.HasPrefix(line, "id = ") {
				return strings.ToLower(strings.Trim(strings.TrimPrefix(line, "id = "), `"`))
			}
		}
		return ""
	}
	return ""
}

func isOurLibraryPackage(data []byte, m LibraryMod) bool {
	if packageModID(data) != m.ID {
		return false
	}
	zr, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	if err != nil {
		return false
	}
	for _, f := range zr.File {
		if f.Name != "horizon-mod.toml" {
			continue
		}
		rc, err := f.Open()
		if err != nil {
			return false
		}
		raw, err := io.ReadAll(io.LimitReader(rc, 64<<10))
		rc.Close()
		if err != nil {
			return false
		}
		text := string(raw)
		return strings.Contains(text, "Horizon Launcher Plus") ||
			strings.Contains(text, "Horizon Plus")
	}
	return false
}

// enabledModIDs: wpisy mod.<id>:true/false z horizon-mods.txt.
func enabledModIDs(instance string) map[string]bool {
	result := map[string]bool{}
	data, err := os.ReadFile(filepath.Join(instance, "horizon-mods.txt"))
	if err != nil {
		return result
	}
	for _, line := range strings.Split(string(data), "\n") {
		line = strings.TrimSpace(line)
		if len(line) < 4 || !strings.EqualFold(line[:4], "mod.") {
			continue
		}
		rest := line[4:]
		idx := strings.LastIndex(rest, ":")
		if idx <= 0 {
			continue
		}
		id := strings.ToLower(strings.TrimSpace(rest[:idx]))
		result[id] = strings.EqualFold(strings.TrimSpace(rest[idx+1:]), "true")
	}
	return result
}

type LibraryModStatus struct {
	Mod       LibraryMod
	Installed bool
	Enabled   bool
	UpToDate  bool
	Foreign   bool
	Path      string
}

func (s LibraryModStatus) Label() string {
	switch {
	case s.Foreign:
		return "obcy plik — nie nadpisuję"
	case s.Installed && s.Enabled && s.UpToDate:
		return "zainstalowany i włączony"
	case s.Installed && s.Enabled:
		return "włączony (zaktualizuje się przy GRAJ)"
	case s.Installed:
		return "zainstalowany, wyłączony"
	default:
		return "niezainstalowany"
	}
}

// libraryInstanceIndex: jeden skan horizon-native-mods/ na odświeżenie
// listy (203 mody — bez skanu katalogu osobno dla każdego moda).
type libraryInstanceIndex struct {
	byID    map[string]string // id moda -> ścieżka .hmod
	data    map[string][]byte // ścieżka -> treść
	enabled map[string]bool
}

func scanLibraryInstance(instance string) libraryInstanceIndex {
	idx := libraryInstanceIndex{
		byID: map[string]string{}, data: map[string][]byte{},
		enabled: enabledModIDs(instance),
	}
	dir := filepath.Join(instance, "horizon-native-mods")
	entries, err := os.ReadDir(dir)
	if err != nil {
		return idx
	}
	for _, e := range entries {
		if e.IsDir() || !strings.HasSuffix(strings.ToLower(e.Name()), ".hmod") {
			continue
		}
		path := filepath.Join(dir, e.Name())
		data, err := os.ReadFile(path)
		if err != nil {
			continue
		}
		idx.data[path] = data
		if id := packageModID(data); id != "" {
			if _, dup := idx.byID[id]; !dup {
				idx.byID[id] = path
			}
		}
	}
	return idx
}

func (idx libraryInstanceIndex) status(instance string, m LibraryMod) LibraryModStatus {
	st := LibraryModStatus{Mod: m,
		Path: filepath.Join(instance, "horizon-native-mods", m.ID+".hmod")}
	if existing, ok := idx.byID[m.ID]; ok {
		st.Path = existing
		st.Installed = true
		data := idx.data[existing]
		if pkg, err := libraryPackage(m); err == nil {
			sum := sha256.Sum256(data)
			ours := sha256.Sum256(pkg)
			st.UpToDate = hex.EncodeToString(sum[:]) == hex.EncodeToString(ours[:])
		}
		st.Foreign = !st.UpToDate && !isOurLibraryPackage(data, m)
	}
	st.Enabled = idx.enabled[m.ID]
	return st
}

func libraryModStatus(instance string, m LibraryMod) LibraryModStatus {
	// Szybka ścieżka: mody biblioteki leżą jako <id>.hmod; pełny skan
	// katalogu tylko, gdy pliku o tej nazwie nie ma (np. ręcznie
	// wrzucony InfiniteZoom-Horizon-26.3.hmod).
	def := filepath.Join(instance, "horizon-native-mods", m.ID+".hmod")
	if data, err := os.ReadFile(def); err == nil && packageModID(data) == m.ID {
		idx := libraryInstanceIndex{
			byID:    map[string]string{m.ID: def},
			data:    map[string][]byte{def: data},
			enabled: enabledModIDs(instance),
		}
		return idx.status(instance, m)
	}
	return scanLibraryInstance(instance).status(instance, m)
}

func libraryStatuses(instance string) []LibraryModStatus {
	idx := scanLibraryInstance(instance)
	out := make([]LibraryModStatus, 0, len(libraryCatalog))
	for _, m := range libraryCatalog {
		out = append(out, idx.status(instance, m))
	}
	return out
}

// libraryEnabledCount: ile modów biblioteki jest włączonych.
func libraryEnabledCount(instance string) int {
	enabled := enabledModIDs(instance)
	n := 0
	for _, m := range libraryCatalog {
		if enabled[m.ID] {
			n++
		}
	}
	return n
}

// installLibraryMod instaluje/aktualizuje paczkę i włącza mod.
// Konflikty rozwiązuje sam: włączenie moda z grupy konfliktu wyłącza
// pozostałe z tej grupy. Zwraca polski komunikat o konflikcie albo "".
func installLibraryMod(instance string, m LibraryMod) (string, error) {
	if strings.TrimSpace(instance) == "" {
		return "", fmt.Errorf("Brak wybranej instancji — nie mam gdzie zainstalować moda %s.", m.Name)
	}
	st := libraryModStatus(instance, m)
	if st.Foreign {
		return "", fmt.Errorf("W instancji jest inny plik %s, który nie jest modem z biblioteki launchera. Nie nadpisuję cudzych modów — usuń go ręcznie albo zmień nazwę.", st.Path)
	}
	pkg, err := libraryPackage(m)
	if err != nil {
		return "", err
	}
	if !st.UpToDate {
		if err := os.MkdirAll(filepath.Dir(st.Path), 0o755); err != nil {
			return "", err
		}
		if _, err := backupConfigFiles(instance,
			[]string{"horizon-mods.txt", filepath.Join("horizon-native-mods", filepath.Base(st.Path))},
			time.Now()); err != nil {
			return "", err
		}
		tmp := st.Path + ".tmp"
		if err := os.WriteFile(tmp, pkg, 0o644); err != nil {
			return "", err
		}
		if err := os.Rename(tmp, st.Path); err != nil {
			return "", err
		}
	}
	if err := setModEnabledBackup(instance, m.ID, true, false); err != nil {
		return "", err
	}
	conflict := resolveLibraryConflict(instance, m)
	diagInfo("biblioteka", "zainstalowano/włączono %s (%s) konflikt=%q", m.ID, m.Name, conflict)
	return conflict, nil
}

// resolveLibraryConflict wyłącza inne włączone mody z tej samej grupy
// konfliktu co m i zwraca polski komunikat (albo "").
func resolveLibraryConflict(instance string, m LibraryMod) string {
	if m.Conflict == "" {
		return ""
	}
	enabled := enabledModIDs(instance)
	var disabled []string
	for _, other := range libraryCatalog {
		if other.ID == m.ID || other.Conflict != m.Conflict {
			continue
		}
		if enabled[other.ID] {
			if err := setModEnabled(instance, other.ID, false); err == nil {
				disabled = append(disabled, other.Name)
			}
		}
	}
	if len(disabled) == 0 {
		return ""
	}
	reason := "należą do tej samej grupy konfliktu, więc naraz działa tylko jeden z nich"
	if m.Conflict == "zoom" {
		reason = "używają tego samego hooka zoom, więc naraz działa tylko jeden z nich"
	}
	return fmt.Sprintf("Wyłączyłem %s — %s i te mody %s.",
		strings.Join(disabled, ", "), m.Name, reason)
}

// resolveAllLibraryConflicts przy GRAJ: w każdej grupie zostaje pierwszy
// włączony mod katalogu, reszta wyłączana. Zwraca polskie komunikaty.
// Chroni przed ręczną edycją horizon-mods.txt i starymi wpisami.
func resolveAllLibraryConflicts(instance string) []string {
	enabled := enabledModIDs(instance)
	kept := map[string]LibraryMod{}
	var msgs []string
	for _, m := range libraryCatalog {
		if m.Conflict == "" || !enabled[m.ID] {
			continue
		}
		if first, ok := kept[m.Conflict]; ok {
			if err := setModEnabled(instance, m.ID, false); err == nil {
				msgs = append(msgs, fmt.Sprintf(
					"Wyłączyłem %s — konflikt z %s (ta sama grupa), zostaje jeden.",
					m.Name, first.Name))
			}
			continue
		}
		kept[m.Conflict] = m
	}
	return msgs
}

func disableLibraryMod(instance string, m LibraryMod) error {
	return setModEnabledBackup(instance, m.ID, false, false)
}

// enabledLibraryMods: włączone mody biblioteki w instancji.
func enabledLibraryMods(instance string) []LibraryMod {
	enabled := enabledModIDs(instance)
	var out []LibraryMod
	for _, m := range libraryCatalog {
		if enabled[m.ID] {
			out = append(out, m)
		}
	}
	return out
}

// syncLibraryModsForPlay aktualizuje paczki włączonych modów biblioteki
// przed GRAJ (native-build buduje je potem razem z grą). Mod z obcym
// plikiem pomija z komunikatem, nie blokuje gry.
func syncLibraryModsForPlay(instance string) (synced []string, warnings []string) {
	for _, m := range enabledLibraryMods(instance) {
		if _, err := installLibraryMod(instance, m); err != nil {
			warnings = append(warnings, m.Name+": "+err.Error())
			continue
		}
		synced = append(synced, m.Name)
	}
	return synced, warnings
}

// isLibraryModLeftOut rozpoznaje komunikat Horizona o pominięciu moda
// biblioteki w buildzie gry.
func isLibraryModLeftOut(output, id string) bool {
	low := strings.ToLower(output)
	if !strings.Contains(low, strings.ToLower(id)) {
		return false
	}
	for _, marker := range []string{
		"left out of this build",
		"doesn't say what it uses",
		"does not say what it uses",
		"made by an older tool",
		"works on another horizon version only",
		"works on another version only",
		"not built into this game",
		"installed, not built",
	} {
		if strings.Contains(low, marker) {
			return true
		}
	}
	return false
}

// cleanupLegacyInstanceMods kasuje po cichu resztki usuniętego moda
// z instancji: plik .hmod (po ID z manifestu albo nazwie pliku) z
// horizon-native-mods/ i horizon-mods/, wpis mod.<id>:... z
// horizon-mods.txt oraz config config/<id>-client.toml i <id>.toml.
// Zwraca true, gdy coś usunięto (GRAJ przebuduje wtedy mody).
func cleanupLegacyInstanceMods(instance string) (bool, error) {
	if strings.TrimSpace(instance) == "" {
		return false, nil
	}
	changed := false
	for _, sub := range []string{"horizon-native-mods", "horizon-mods"} {
		dir := filepath.Join(instance, sub)
		entries, err := os.ReadDir(dir)
		if err != nil {
			continue
		}
		for _, e := range entries {
			if e.IsDir() || !strings.HasSuffix(strings.ToLower(e.Name()), ".hmod") {
				continue
			}
			path := filepath.Join(dir, e.Name())
			match := strings.EqualFold(e.Name(), legacyRemovedModID+".hmod")
			if !match {
				if data, err := os.ReadFile(path); err == nil {
					match = packageModID(data) == legacyRemovedModID
				}
			}
			if match {
				if err := os.Remove(path); err != nil {
					return changed, err
				}
				changed = true
			}
		}
	}
	txtPath := filepath.Join(instance, "horizon-mods.txt")
	if data, err := os.ReadFile(txtPath); err == nil {
		var kept []string
		removed := false
		for _, line := range strings.Split(string(data), "\n") {
			trimmed := strings.TrimSpace(line)
			if len(trimmed) > 4 && strings.EqualFold(trimmed[:4], "mod.") {
				rest := trimmed[4:]
				if idx := strings.LastIndex(rest, ":"); idx > 0 &&
					strings.EqualFold(strings.TrimSpace(rest[:idx]), legacyRemovedModID) {
					removed = true
					continue
				}
			}
			kept = append(kept, line)
		}
		if removed {
			if err := os.WriteFile(txtPath, []byte(strings.Join(kept, "\n")), 0o644); err != nil {
				return changed, err
			}
			changed = true
		}
	}
	for _, name := range []string{legacyRemovedModID + "-client.toml", legacyRemovedModID + ".toml"} {
		if err := os.Remove(filepath.Join(instance, "config", name)); err == nil {
			changed = true
		} else if !os.IsNotExist(err) {
			return changed, err
		}
	}
	if changed {
		diagInfo("biblioteka", "uporządkowano mody instancji")
	}
	return changed, nil
}

// enabledZoomLibraryMod: włączony mod z grupy zoom (InfiniteZoom albo
// lornetka) obecny w instancji, albo nil. Prawdziwy stan zooma —
// launcher sam żadnego zooma nie włącza.
func enabledZoomLibraryMod(instance string) *LibraryMod {
	enabled := enabledModIDs(instance)
	idx := scanLibraryInstance(instance)
	for i, m := range libraryCatalog {
		if m.Conflict == "zoom" && enabled[m.ID] {
			if _, installed := idx.byID[m.ID]; installed {
				return &libraryCatalog[i]
			}
		}
	}
	return nil
}

// libraryZoomStatusText: status zooma do Startu/Ustawień gry.
func libraryZoomStatusText(instance string) string {
	if strings.TrimSpace(instance) == "" {
		return "Zoom: dodaj go z Biblioteki modów (InfiniteZoom, C + kółko). Launcher nie włącza zooma sam."
	}
	if m := enabledZoomLibraryMod(instance); m != nil {
		return fmt.Sprintf("Zoom: %s włączony z Biblioteki (klawisz: %s).", m.Name, m.Key)
	}
	return "Zoom: brak — dodaj InfiniteZoom z Biblioteki (C + kółko). Launcher nie włącza go sam."
}

// --- config InfiniteZoom (Ustawienia gry) ---

type infiniteZoomConfig struct {
	LimitEnabled bool
	MaxZoom      int // 0 = bez limitu
	CameraDolly  bool
}

func infiniteZoomConfigPath(instance string) string {
	return filepath.Join(instance, "config", "infinitezoom-client.toml")
}

// readInfiniteZoomConfig czyta config/infinitezoom-client.toml;
// brak pliku = domyślnie bez limitu, dosuwanie kamery włączone.
func readInfiniteZoomConfig(instance string) infiniteZoomConfig {
	cfg := infiniteZoomConfig{MaxZoom: 0, CameraDolly: true}
	data, err := os.ReadFile(infiniteZoomConfigPath(instance))
	if err != nil {
		return cfg
	}
	for _, line := range strings.Split(string(data), "\n") {
		line = strings.TrimSpace(strings.Split(line, "#")[0])
		key, value, ok := strings.Cut(line, "=")
		if !ok {
			continue
		}
		key, value = strings.TrimSpace(key), strings.TrimSpace(value)
		switch key {
		case "limit_enabled":
			cfg.LimitEnabled = value == "true"
		case "camera_dolly":
			cfg.CameraDolly = value != "false"
		case "max_zoom":
			if v, err := strconv.ParseFloat(value, 64); err == nil && v >= 2 {
				cfg.MaxZoom = int(v)
			}
		}
	}
	if !cfg.LimitEnabled {
		cfg.MaxZoom = 0
	}
	return cfg
}

// writeInfiniteZoomConfig zapisuje config InfiniteZoom (z kopią zapasową
// istniejącego pliku przez backupConfigFiles).
func writeInfiniteZoomConfig(instance string, cfg infiniteZoomConfig) error {
	if strings.TrimSpace(instance) == "" {
		return fmt.Errorf("Brak wybranej instancji — nie mam gdzie zapisać configu InfiniteZoom.")
	}
	if _, err := backupConfigFiles(instance,
		[]string{filepath.Join("config", "infinitezoom-client.toml")},
		time.Now()); err != nil {
		return err
	}
	maxZoom := cfg.MaxZoom
	if maxZoom < 2 {
		maxZoom = 10000
	}
	text := "# InfiniteZoom (port na Horizon) — config.\n" +
		"# Domyślnie: przytrzymaj C, kółko przybliża bez limitu.\n" +
		"# Te same opcje są w grze: Opcje > Mody > InfiniteZoom > Config.\n\n" +
		"# Limit przybliżenia: false = BEZ LIMITU (domyślnie).\n" +
		fmt.Sprintf("limit_enabled = %v\n\n", cfg.LimitEnabled) +
		"# Maksymalne przybliżenie (x), działa tylko przy limit_enabled = true.\n" +
		fmt.Sprintf("max_zoom = %d.0\n\n", maxZoom) +
		"# Ponad 1000x kamera dosuwa się do celu. false = granica 1000x.\n" +
		fmt.Sprintf("camera_dolly = %v\n", cfg.CameraDolly)
	path := infiniteZoomConfigPath(instance)
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		return err
	}
	return os.WriteFile(path, []byte(text), 0o644)
}

func (c infiniteZoomConfig) label() string {
	if !c.LimitEnabled || c.MaxZoom == 0 {
		return "bez limitu — każde kręcenie przybliża bardziej"
	}
	return fmt.Sprintf("limit %d×", c.MaxZoom)
}

// Presety opcjonalnego limitu InfiniteZoom; 0 = bez limitu (domyślnie).
var zoomMaxPresets = []int{0, 10, 50, 100, 500, 1000, 10000}

func zoomMaxPresetLabel(value int) string {
	if value == 0 {
		return "Bez limitu"
	}
	return fmt.Sprintf("%d×", value)
}

func zoomMaxEditText(value int) string {
	if value == 0 {
		return ""
	}
	return strconv.Itoa(value)
}

func zoomMaxLabel(value int) string {
	if value == 0 {
		return "bez limitu — każde kręcenie przybliża bardziej"
	}
	return fmt.Sprintf("limit %d×", value)
}

// parseZoomMax: puste/„bez limitu” = 0; inaczej liczba >= 2 (opcj. ×).
func parseZoomMax(text string) (int, error) {
	cleaned := strings.TrimSpace(strings.ToLower(text))
	if cleaned == "" || cleaned == "bez limitu" || cleaned == "brak limitu" ||
		cleaned == "brak" || cleaned == "inf" || cleaned == "∞" {
		return 0, nil
	}
	cleaned = strings.TrimSuffix(cleaned, "×")
	cleaned = strings.TrimSuffix(cleaned, "x")
	cleaned = strings.NewReplacer(" ", "", "\u00a0", "", "_", "").Replace(cleaned)
	value, err := strconv.Atoi(cleaned)
	if err != nil || value < 2 || value > 1_000_000_000 {
		return 0, fmt.Errorf("Opcjonalny limit musi być liczbą całkowitą od 2× w górę albo „bez limitu”.")
	}
	return value, nil
}

func normalizeZoomMax(value int) int {
	if value == 0 || (value >= 2 && value <= 1_000_000_000) {
		return value
	}
	return 0
}

// nativeBuildFailureMessage: krótki polski komunikat z wyjścia
// native-build (bez potrójnego angielskiego logu).
func nativeBuildFailureMessage(output string) string {
	seen := map[string]bool{}
	var lines []string
	for _, line := range strings.Split(strings.ReplaceAll(output, "\r\n", "\n"), "\n") {
		line = strings.TrimSpace(line)
		if line == "" || seen[line] {
			continue
		}
		seen[line] = true
		lines = append(lines, line)
	}
	if len(lines) > 6 {
		lines = lines[len(lines)-6:]
	}
	detail := strings.Join(lines, "\n")
	if len(detail) > 700 {
		detail = detail[len(detail)-700:]
	}
	if detail == "" {
		return "Oficjalny launcher nie zbudował modów instancji."
	}
	return "Oficjalny launcher nie zbudował modów instancji.\n\nSzczegóły (skrót):\n" + detail
}
