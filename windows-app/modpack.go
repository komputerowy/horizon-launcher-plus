// Obsługa modpacków .mrpack (Modrinth) i .zip z modami.
//
// Raport mod po modzie po polsku: przetłumaczony w całości / częściowo
// (dane i assety) / wymaga portu (kod Java, mixiny) / niepotrzebny
// w Horizonie. Lokalnie instalujemy to, co fizycznie jest w paczce:
// osadzone mody .jar (konwersja danych/assetów do .hmod z cache
// SHA-256), resource/shader/data packi, configi i overrides (z kopią
// zapasową nadpisywanych plików). Pliki wymienione tylko w manifeście
// .mrpack (linki do pobrania) pobiera i konwertuje oficjalny launcher
// Horizona przez CLI — tego nie dublujemy i nie pobieramy sami plików
// z dowolnych adresów z manifestu.
package main

import (
	"archive/zip"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"
)

// Limity modpacka (ponad limity archiwum z checkArchive).
const (
	maxModpackJars  = 1000 // osadzonych .jar analizowanych pojedynczo
	maxModpackItems = 4000 // pozycji w raporcie
)

// ModpackItem to jedna pozycja raportu paczki (mod, paczka, configi...).
type ModpackItem struct {
	Name        string // nazwa wyświetlana
	Source      string // ścieżka w paczce albo w manifeście
	Kind        string // mod | hmod | resourcepack | shaderpack | datapack | config | inne
	Verdict     string // dziala | czesciowo | wymaga_portu | niepotrzebny | odrzucony
	Reason      string // powód po polsku
	Embedded    bool   // plik fizycznie jest w paczce
	Installable bool   // da się zainstalować lokalnie, bez pobierania
	Native      bool   // osadzony mod natywny .hmod (wymaga zgody)

	entry      string   // wpis zip do instalacji (Embedded)
	target     string   // docelowa ścieżka względna w instancji (slash)
	groupFiles []string // wpisy zip dla pozycji grupowej (configi)
	Jar        *JarReport
}

type MrpackReport struct {
	Path           string
	SHA256         string
	Kind           string // mrpack | zip
	Name           string
	VersionID      string
	Minecraft      string
	Loader         string
	FilesTotal     int // plików w manifeście (mrpack) / wpisów (zip)
	ByCategory     map[string]int
	OverridesFiles int
	SecurityErrors []string
	Warnings       []string
	Sample         map[string][]string

	Items         []ModpackItem
	Counts        map[string]int // verdict -> liczba pozycji
	Downloadable  int            // pozycji tylko w manifeście (do pobrania przez CLI)
	Installable   int            // pozycji do zainstalowania lokalnie
	HasNative     bool           // osadzony mod natywny .hmod
	ServerSkipped int            // plików server-overrides (pominięte na kliencie)
}

func (rep *MrpackReport) count(verdict string) int {
	if rep == nil {
		return 0
	}
	return rep.Counts[verdict]
}

// SummaryLine to licznik do nagłówka sekcji Mody i paczki.
func (rep *MrpackReport) SummaryLine() string {
	return fmt.Sprintf("w całości: %d • częściowo: %d • wymaga portu: %d • niepotrzebny: %d",
		rep.count("dziala"), rep.count("czesciowo"),
		rep.count("wymaga_portu"), rep.count("niepotrzebny"))
}

var modpackVerdictOrder = map[string]int{
	"dziala": 0, "czesciowo": 1, "wymaga_portu": 2,
	"niepotrzebny": 3, "odrzucony": 4,
}

var modpackVerdictTag = map[string]string{
	"dziala":       "W CAŁOŚCI",
	"czesciowo":    "CZĘŚCIOWO",
	"wymaga_portu": "WYMAGA PORTU",
	"niepotrzebny": "NIEPOTRZEBNY",
	"odrzucony":    "ODRZUCONY",
}

// ---------- pomocnicze: staging osadzonych plików z cache SHA-256 ----------

// stageEntryToCache wypakowuje wpis zip strumieniowo do
// <cacheDir>/<sha256>/<nazwa>. Nazwa folderu jest hashem treści, więc
// ten sam plik z kolejnej paczki trafia w cache i nie jest wypakowywany
// ani konwertowany drugi raz. Zwraca ścieżkę, hash i czy był cache hit.
func stageEntryToCache(f *zip.File, cacheDir string) (string, string, bool, error) {
	if err := os.MkdirAll(cacheDir, 0o755); err != nil {
		return "", "", false, err
	}
	tmp, err := os.CreateTemp(cacheDir, "stage-*")
	if err != nil {
		return "", "", false, err
	}
	tmpName := tmp.Name()
	defer os.Remove(tmpName)
	rc, err := f.Open()
	if err != nil {
		tmp.Close()
		return "", "", false, err
	}
	h := sha256.New()
	written, copyErr := io.Copy(io.MultiWriter(tmp, h),
		io.LimitReader(rc, maxSingleFile+1))
	rc.Close()
	if closeErr := tmp.Close(); copyErr == nil {
		copyErr = closeErr
	}
	if copyErr != nil {
		return "", "", false, copyErr
	}
	if written > maxSingleFile {
		return "", "", false, fmt.Errorf("plik %s przekracza limit %d B", f.Name, maxSingleFile)
	}
	if int64(f.UncompressedSize64) != written {
		return "", "", false, fmt.Errorf("plik %s: rozmiar po rozpakowaniu nie zgadza się z nagłówkiem zip", f.Name)
	}
	hash := hex.EncodeToString(h.Sum(nil))
	base := filepath.Base(filepath.FromSlash(f.Name))
	if base == "." || base == string(filepath.Separator) || base == "" {
		base = "plik"
	}
	dest := filepath.Join(cacheDir, hash, base)
	if _, err := os.Stat(dest); err == nil {
		return dest, hash, true, nil
	}
	if err := os.MkdirAll(filepath.Dir(dest), 0o755); err != nil {
		return "", "", false, err
	}
	if err := os.Rename(tmpName, dest); err != nil {
		// Inny wolumen / wyścig: kopiuj.
		data, readErr := os.ReadFile(tmpName)
		if readErr != nil {
			return "", "", false, readErr
		}
		if err := os.WriteFile(dest, data, 0o644); err != nil {
			return "", "", false, err
		}
	}
	return dest, hash, false, nil
}

// stageEntryToTemp wypakowuje wpis do pliku tymczasowego (analiza bez
// instancji). Wywołujący usuwa plik.
func stageEntryToTemp(f *zip.File) (string, error) {
	dir, err := os.MkdirTemp("", "hlp-modpack-")
	if err != nil {
		return "", err
	}
	path, _, _, err := stageEntryToCache(f, dir)
	if err != nil {
		os.RemoveAll(dir)
		return "", err
	}
	// Zostawiamy sam plik; folder sprząta wywołujący przez RemoveAll
	// katalogu nadrzędnego hasha — prościej: zwracamy ścieżkę i kasujemy
	// cały dir po analizie w miejscu wywołania przez defer na dir.
	_ = dir
	return path, nil
}

func removeStagedTemp(path string) {
	// path = <tmp>/hlp-modpack-XXX/<hash>/<plik>
	dir := filepath.Dir(filepath.Dir(path))
	if strings.HasPrefix(filepath.Base(dir), "hlp-modpack-") {
		os.RemoveAll(dir)
	}
}

// writeEntryToInstance zapisuje wpis zip pod instancją (ścieżka względna
// ze slashami), strumieniowo, z limitem i kontrolą zip-slip. Jeśli plik
// docelowy ma już ten sam SHA-256, nic nie nadpisuje (cache).
func writeEntryToInstance(f *zip.File, instance, relSlash string) (bool, error) {
	if problem := entryPathProblem(relSlash); problem != "" {
		return false, fmt.Errorf("niebezpieczna ścieżka docelowa: %s", problem)
	}
	dest := filepath.Join(instance, filepath.FromSlash(relSlash))
	cleanInstance := filepath.Clean(instance)
	if dest != cleanInstance &&
		!strings.HasPrefix(dest, cleanInstance+string(filepath.Separator)) {
		return false, fmt.Errorf("ścieżka docelowa wychodzi poza instancję: %s", relSlash)
	}
	if err := os.MkdirAll(filepath.Dir(dest), 0o755); err != nil {
		return false, err
	}
	tmp, err := os.CreateTemp(filepath.Dir(dest), ".hlp-*")
	if err != nil {
		return false, err
	}
	tmpName := tmp.Name()
	defer os.Remove(tmpName)
	rc, err := f.Open()
	if err != nil {
		tmp.Close()
		return false, err
	}
	h := sha256.New()
	written, copyErr := io.Copy(io.MultiWriter(tmp, h),
		io.LimitReader(rc, maxSingleFile+1))
	rc.Close()
	if closeErr := tmp.Close(); copyErr == nil {
		copyErr = closeErr
	}
	if copyErr != nil {
		return false, copyErr
	}
	if written > maxSingleFile {
		return false, fmt.Errorf("plik %s przekracza limit %d B", f.Name, maxSingleFile)
	}
	if existing, err := sha256File(dest); err == nil &&
		existing == hex.EncodeToString(h.Sum(nil)) {
		return true, nil // ten sam plik już jest (cache)
	}
	if err := os.Rename(tmpName, dest); err != nil {
		data, readErr := os.ReadFile(tmpName)
		if readErr != nil {
			return false, readErr
		}
		return false, os.WriteFile(dest, data, 0o644)
	}
	return false, nil
}

// ---------- analiza paczki ----------

type modpackEntry struct {
	rel   string // ścieżka docelowa w instancji (slash), bez overrides/
	entry string // nazwa wpisu w zipie
	file  *zip.File
}

func analyzeMrpack(path string) (*MrpackReport, error) {
	return analyzeModpack(path, "mrpack")
}

func analyzeZipPack(path string) (*MrpackReport, error) {
	return analyzeModpack(path, "zip")
}

// zipHasModpackMarkers: czy .zip wygląda na paczkę z modami (a nie
// pojedynczy resource/shader/data pack obsługiwany osobno w GUI).
func zipHasModpackMarkers(path string) bool {
	zrc, err := openZip(path)
	if err != nil {
		return false
	}
	defer zrc.Close()
	for _, name := range entryNames(&zrc.Reader) {
		lower := strings.ToLower(name)
		switch {
		case name == "modrinth.index.json" || name == "manifest.json":
			return true
		case strings.HasPrefix(lower, "overrides/"),
			strings.HasPrefix(lower, "client-overrides/"),
			strings.HasPrefix(lower, "mods/"),
			strings.HasPrefix(lower, "config/"),
			strings.HasPrefix(lower, "resourcepacks/"),
			strings.HasPrefix(lower, "shaderpacks/"):
			return true
		case strings.HasSuffix(lower, ".jar") || strings.HasSuffix(lower, ".hmod"):
			return true
		}
	}
	return false
}

func analyzeModpack(path, kind string) (*MrpackReport, error) {
	hash, err := sha256File(path)
	if err != nil {
		return nil, fmt.Errorf("Nie ma takiego pliku: %s", path)
	}
	rep := &MrpackReport{Path: path, SHA256: hash, Kind: kind,
		ByCategory: map[string]int{}, Sample: map[string][]string{},
		Counts: map[string]int{}}
	zrc, err := openZip(path)
	if err != nil {
		return nil, err
	}
	defer zrc.Close()
	zr := &zrc.Reader
	chk := checkArchive(zr)
	rep.SecurityErrors = append(rep.SecurityErrors, chk.errors...)
	for _, w := range chk.warnings {
		// Osadzone .jar to normalna zawartość modpacka, nie ostrzeżenie.
		if strings.Contains(w, "plik wykonywalny/kod") &&
			strings.Contains(strings.ToLower(w), ".jar —") {
			continue
		}
		rep.Warnings = append(rep.Warnings, w)
	}
	names := entryNames(zr)
	byName := map[string]*zip.File{}
	for _, f := range zr.File {
		if !strings.HasSuffix(f.Name, "/") {
			byName[f.Name] = f
		}
	}
	if len(rep.SecurityErrors) > 0 {
		// Niebezpieczne archiwum: nie wypakowujemy ani nie analizujemy
		// wnętrza — raport pokazuje tylko błędy walidacji.
		return rep, nil
	}

	// Manifest Modrinth (w .mrpack obowiązkowy, w .zip opcjonalny).
	var manifestFiles []map[string]interface{}
	if raw := readEntry(zr, "modrinth.index.json", maxMetadataBytes); raw != nil {
		var index map[string]interface{}
		if err := json.Unmarshal(raw, &index); err != nil {
			return nil, fmt.Errorf("modrinth.index.json nie jest poprawnym JSON-em.")
		}
		rep.Name = jsonString(index, "name")
		rep.VersionID = jsonString(index, "versionId")
		if deps, ok := index["dependencies"].(map[string]interface{}); ok {
			rep.Minecraft = jsonString(deps, "minecraft")
			for _, key := range []string{"fabric-loader", "quilt-loader", "forge", "neoforge"} {
				if v := jsonString(deps, key); v != "" {
					rep.Loader = key + " " + v
				}
			}
		}
		if files, ok := index["files"].([]interface{}); ok {
			for _, f := range files {
				if m, ok := f.(map[string]interface{}); ok {
					manifestFiles = append(manifestFiles, m)
				}
			}
		}
	} else if kind == "mrpack" {
		return nil, fmt.Errorf("To nie wygląda na .mrpack: brak modrinth.index.json w archiwum.")
	}
	// Manifest CurseForge (manifest.json w .zip): tylko id projektów.
	curseFiles := 0
	if raw := readEntry(zr, "manifest.json", maxMetadataBytes); raw != nil {
		var index map[string]interface{}
		if err := json.Unmarshal(raw, &index); err == nil {
			if rep.Name == "" {
				rep.Name = jsonString(index, "name")
			}
			if rep.VersionID == "" {
				rep.VersionID = jsonString(index, "version")
			}
			if mc, ok := index["minecraft"].(map[string]interface{}); ok {
				rep.Minecraft = jsonString(mc, "version")
				if loaders, ok := mc["modLoaders"].([]interface{}); ok && len(loaders) > 0 {
					if first, ok := loaders[0].(map[string]interface{}); ok {
						rep.Loader = jsonString(first, "id")
					}
				}
			}
			if files, ok := index["files"].([]interface{}); ok {
				curseFiles = len(files)
			}
		}
	}
	if rep.Name == "" {
		base := filepath.Base(path)
		rep.Name = strings.TrimSuffix(base, filepath.Ext(base))
	}

	// Osadzone pliki: overrides/client-overrides zdejmujemy prefiks,
	// reszta wpisów to ścieżki docelowe wprost (zip z modami).
	var embedded []modpackEntry
	embeddedRel := map[string]bool{}
	for _, name := range names {
		if name == "modrinth.index.json" || name == "manifest.json" {
			continue
		}
		rel := name
		switch {
		case strings.HasPrefix(name, "overrides/"):
			rel = strings.TrimPrefix(name, "overrides/")
			rep.OverridesFiles++
		case strings.HasPrefix(name, "client-overrides/"):
			rel = strings.TrimPrefix(name, "client-overrides/")
			rep.OverridesFiles++
		case strings.HasPrefix(name, "server-overrides/"):
			rep.OverridesFiles++
			rep.ServerSkipped++
			continue
		}
		if rel == "" {
			continue
		}
		embedded = append(embedded, modpackEntry{rel: rel, entry: name, file: byName[name]})
		embeddedRel[rel] = true
	}
	sort.Slice(embedded, func(i, j int) bool { return embedded[i].rel < embedded[j].rel })

	// Pojedynczy resource/shader/data pack w .zip (pack.mcmeta w korzeniu,
	// bez modów): jedna pozycja, instalacja do właściwego folderu paczek.
	if kind == "zip" && len(manifestFiles) == 0 && curseFiles == 0 &&
		hasEntry(names, "pack.mcmeta") && !zipHasModpackMarkers(path) {
		packKind := detectPackKind(path)
		base := filepath.Base(path)
		item := ModpackItem{Name: base, Source: base, Embedded: true,
			Installable: true, entry: "file:" + path, target: packFolderName(packKind) + "/" + base}
		switch packKind {
		case "shader":
			item.Kind, item.Verdict = "shaderpack", "czesciowo"
			item.Reason = "Shader pack w formacie Iris/OptiFine — Horizon obsługuje go częściowo."
		case "datapack":
			item.Kind, item.Verdict = "datapack", "dziala"
			item.Reason = "Data pack (same dane) — działa w Horizonie; po instalacji dodaj go do wybranego świata."
		default:
			item.Kind, item.Verdict = "resourcepack", "dziala"
			item.Reason = "Resource pack (assety) — działa w Horizonie w całości."
		}
		rep.Items = append(rep.Items, item)
		rep.FilesTotal = len(names)
		finalizeModpackReport(rep)
		return rep, nil
	}

	classifyEmbedded(rep, embedded)

	// Pozycje tylko z manifestu Modrinth (pliku nie ma w paczce).
	seenManifest := map[string]bool{}
	for _, m := range manifestFiles {
		fpath := jsonString(m, "path")
		if fpath == "" || seenManifest[fpath] {
			continue
		}
		seenManifest[fpath] = true
		legacyCategory(rep, fpath)
		if embeddedRel[fpath] {
			continue // osadzony — już sklasyfikowany wyżej
		}
		rep.Items = append(rep.Items, classifyManifestFile(rep, m, fpath))
	}
	rep.FilesTotal = len(manifestFiles)
	if kind == "zip" {
		rep.FilesTotal = len(names)
	}
	if curseFiles > 0 {
		rep.Downloadable += curseFiles
		rep.Items = append(rep.Items, ModpackItem{
			Name:    fmt.Sprintf("Mody z manifestu CurseForge (%d)", curseFiles),
			Source:  "manifest.json",
			Kind:    "mod",
			Verdict: "wymaga_portu",
			Reason: "Manifest CurseForge zawiera tylko numery projektów, bez plików i nazw. " +
				"Bez pobrania nie da się wyciągnąć danych/assetów, a kod Java wymaga portu; " +
				"pobranie i konwersję robi oficjalny launcher Horizona.",
		})
	}
	if rep.ServerSkipped > 0 {
		rep.Warnings = append(rep.Warnings, fmt.Sprintf(
			"Pominięto %d %s server-overrides — to ustawienia serwera, nie klienta.",
			rep.ServerSkipped, pliki(rep.ServerSkipped)))
	}
	finalizeModpackReport(rep)
	return rep, nil
}

func packFolderName(kind string) string {
	switch kind {
	case "shader":
		return "shaderpacks"
	case "datapack":
		return "datapacks"
	default:
		return "resourcepacks"
	}
}

// legacyCategory utrzymuje dawne pola ByCategory/Sample (zgodność raportów).
func legacyCategory(rep *MrpackReport, fpath string) {
	base := filepath.Base(filepath.FromSlash(fpath))
	var cat string
	switch {
	case strings.HasPrefix(fpath, "resourcepacks/"):
		cat = "resourcepacki (działają w Horizonie)"
	case strings.HasPrefix(fpath, "shaderpacks/"):
		cat = "shaderpacki (format Iris/OptiFine obsługiwany częściowo)"
	case strings.HasPrefix(fpath, "mods/"):
		switch knownCategory("", base) {
		case "perf":
			cat = "mody wydajnościowe (niepotrzebne)"
		case "zoom":
			cat = "zoom Java (zastąpiony)"
		case "library":
			cat = "biblioteki (niepotrzebne same w sobie)"
		default:
			cat = "mody do analizy pojedynczo (jar)"
		}
	default:
		cat = "inne pliki"
	}
	rep.ByCategory[cat]++
	if len(rep.Sample[cat]) < 5 {
		rep.Sample[cat] = append(rep.Sample[cat], base)
	}
}

func finalizeModpackReport(rep *MrpackReport) {
	sort.SliceStable(rep.Items, func(i, j int) bool {
		oi, oj := modpackVerdictOrder[rep.Items[i].Verdict], modpackVerdictOrder[rep.Items[j].Verdict]
		if oi != oj {
			return oi < oj
		}
		return strings.ToLower(rep.Items[i].Name) < strings.ToLower(rep.Items[j].Name)
	})
	if len(rep.Items) > maxModpackItems {
		rep.Warnings = append(rep.Warnings, fmt.Sprintf(
			"Raport skrócono do %d pozycji (paczka ma ich %d).",
			maxModpackItems, len(rep.Items)))
		rep.Items = rep.Items[:maxModpackItems]
	}
	rep.Counts = map[string]int{}
	rep.Installable = 0
	for _, item := range rep.Items {
		rep.Counts[item.Verdict]++
		if item.Installable {
			rep.Installable++
		}
		if item.Native {
			rep.HasNative = true
		}
	}
}

// classifyEmbedded klasyfikuje pliki fizycznie obecne w paczce.
func classifyEmbedded(rep *MrpackReport, embedded []modpackEntry) {
	var configFiles []string
	var otherFiles []string
	var settingsFiles []string
	jars := 0
	for _, e := range embedded {
		rel := e.rel
		lower := strings.ToLower(rel)
		base := filepath.Base(filepath.FromSlash(rel))
		switch {
		case isModJarRel(lower):
			jars++
			if jars > maxModpackJars {
				otherFiles = append(otherFiles, rel)
				continue
			}
			rep.Items = append(rep.Items, classifyEmbeddedJar(e))
		case strings.HasSuffix(lower, ".hmod"):
			rep.Items = append(rep.Items, classifyEmbeddedHmod(e))
		case strings.HasPrefix(lower, "resourcepacks/") && strings.HasSuffix(lower, ".zip"):
			rep.Items = append(rep.Items, ModpackItem{
				Name: base, Source: rel, Kind: "resourcepack", Verdict: "dziala",
				Reason:   "Resource pack (assety) — działa w Horizonie w całości.",
				Embedded: true, Installable: true, entry: e.entry, target: rel})
		case strings.HasPrefix(lower, "shaderpacks/") &&
			(strings.HasSuffix(lower, ".zip") || strings.HasSuffix(lower, ".hshader")):
			rep.Items = append(rep.Items, ModpackItem{
				Name: base, Source: rel, Kind: "shaderpack", Verdict: "czesciowo",
				Reason:   "Shader pack w formacie Iris/OptiFine — Horizon obsługuje go częściowo.",
				Embedded: true, Installable: true, entry: e.entry, target: rel})
		case strings.HasPrefix(lower, "datapacks/") && strings.HasSuffix(lower, ".zip"):
			rep.Items = append(rep.Items, ModpackItem{
				Name: base, Source: rel, Kind: "datapack", Verdict: "dziala",
				Reason:   "Data pack (same dane) — działa w Horizonie; po instalacji dodaj go do wybranego świata.",
				Embedded: true, Installable: true, entry: e.entry, target: rel})
		case strings.HasPrefix(lower, "config/") || strings.HasPrefix(lower, "defaultconfigs/"):
			if executableSuffixes[strings.ToLower(filepath.Ext(rel))] {
				otherFiles = append(otherFiles, rel)
			} else {
				configFiles = append(configFiles, e.entry)
			}
		case strings.HasPrefix(lower, "kubejs/") || strings.HasPrefix(lower, "scripts/"):
			otherFiles = append(otherFiles, rel+" (skrypty)")
		case isLauncherOwnedRel(lower):
			settingsFiles = append(settingsFiles, rel)
		default:
			// Luźny .zip w korzeniu może być resource/shader/data packiem.
			if strings.HasSuffix(lower, ".zip") && !strings.Contains(rel, "/") {
				if item, ok := classifyLoosePackZip(e); ok {
					rep.Items = append(rep.Items, item)
					continue
				}
			}
			otherFiles = append(otherFiles, rel)
		}
	}
	if jars > maxModpackJars {
		rep.Warnings = append(rep.Warnings, fmt.Sprintf(
			"Paczka ma %d osadzonych modów .jar; pojedynczo przeanalizowano pierwsze %d.",
			jars, maxModpackJars))
	}
	if len(configFiles) > 0 {
		rep.Items = append(rep.Items, ModpackItem{
			Name:    fmt.Sprintf("Konfiguracje paczki (config/, %d %s)", len(configFiles), pliki(len(configFiles))),
			Source:  "config/",
			Kind:    "config",
			Verdict: "dziala",
			Reason: "Pliki konfiguracyjne kopiujemy do instancji w całości " +
				"(nadpisywane pliki dostają kopię zapasową). Configi modów wymagających " +
				"portu zadziałają dopiero po porcie tych modów.",
			Embedded: true, Installable: true, groupFiles: configFiles})
	}
	if len(settingsFiles) > 0 {
		rep.Items = append(rep.Items, ModpackItem{
			Name:    fmt.Sprintf("Ustawienia gry z paczki (%s)", strings.Join(settingsFiles, ", ")),
			Source:  strings.Join(settingsFiles, ", "),
			Kind:    "inne",
			Verdict: "niepotrzebny",
			Reason: "Nie nadpisujemy Twoich ustawień gry i launchera plikami z paczki — " +
				"render distance, LOD i zoom ustawisz w sekcji Ustawienia gry.",
			Embedded: true})
	}
	if len(otherFiles) > 0 {
		sample := otherFiles
		if len(sample) > 5 {
			sample = sample[:5]
		}
		rep.Items = append(rep.Items, ModpackItem{
			Name:    fmt.Sprintf("Pozostałe pliki paczki (%d)", len(otherFiles)),
			Source:  strings.Join(sample, ", "),
			Kind:    "inne",
			Verdict: "niepotrzebny",
			Reason: "Pliki spoza znanych folderów (m.in. skrypty KubeJS, pliki wykonywalne, " +
				"notatki) — nie instalujemy ich; skrypty i kod Java nie działają w Horizonie.",
			Embedded: true})
	}
}

func isModJarRel(lower string) bool {
	if !strings.HasSuffix(lower, ".jar") {
		return false
	}
	return strings.HasPrefix(lower, "mods/") || !strings.Contains(lower, "/")
}

// isLauncherOwnedRel: pliki, których paczka nie może nadpisać.
func isLauncherOwnedRel(lower string) bool {
	switch lower {
	case "options.txt", "horizon-mods.txt", "horizon-graphics.txt",
		"horizon-preset.json", "servers.dat":
		return true
	}
	return false
}

func classifyEmbeddedJar(e modpackEntry) ModpackItem {
	base := filepath.Base(filepath.FromSlash(e.rel))
	item := ModpackItem{Name: base, Source: e.rel, Kind: "mod",
		Embedded: true, entry: e.entry}
	staged, err := stageEntryToTemp(e.file)
	if err != nil {
		item.Verdict = "odrzucony"
		item.Reason = "Nie udało się odczytać moda z paczki: " + err.Error()
		return item
	}
	defer removeStagedTemp(staged)
	jar, err := analyzeJar(staged)
	if err != nil {
		item.Verdict = "odrzucony"
		item.Reason = "Mod nie jest poprawnym archiwum .jar: " + err.Error()
		return item
	}
	item.Jar = jar
	item.Name = jar.Name
	item.Verdict = jar.Verdict
	item.Reason = strings.Join(jar.Reasons, " ")
	item.Installable = (jar.Verdict == "dziala" || jar.Verdict == "czesciowo") &&
		jar.ContentFiles > 0
	return item
}

func classifyEmbeddedHmod(e modpackEntry) ModpackItem {
	base := filepath.Base(filepath.FromSlash(e.rel))
	item := ModpackItem{Name: base, Source: e.rel, Kind: "hmod",
		Embedded: true, entry: e.entry}
	staged, err := stageEntryToTemp(e.file)
	if err != nil {
		item.Verdict = "odrzucony"
		item.Reason = "Nie udało się odczytać moda z paczki: " + err.Error()
		return item
	}
	defer removeStagedTemp(staged)
	hmod, err := analyzeHmod(staged)
	if err != nil {
		item.Verdict = "odrzucony"
		item.Reason = "Plik .hmod jest niepoprawny: " + err.Error()
		return item
	}
	item.Name = hmod.Name
	item.Native = hmod.Kind == "native"
	if hmod.Verdict == "odrzucony" {
		item.Verdict = "odrzucony"
		item.Reason = strings.Join(hmod.SecurityErrors, "; ")
		return item
	}
	item.Verdict = "dziala"
	item.Installable = true
	item.Reason = "Mod Horizona (" + hmod.Kind + ") — działa w całości."
	if item.Native {
		item.Reason += " UWAGA: mod natywny (kod Rust bez piaskownicy) — instalacja wymaga osobnej zgody."
	}
	return item
}

func classifyLoosePackZip(e modpackEntry) (ModpackItem, bool) {
	staged, err := stageEntryToTemp(e.file)
	if err != nil {
		return ModpackItem{}, false
	}
	defer removeStagedTemp(staged)
	kind := detectPackKind(staged)
	if kind == "" {
		return ModpackItem{}, false
	}
	base := filepath.Base(filepath.FromSlash(e.rel))
	item := ModpackItem{Name: base, Source: e.rel, Embedded: true,
		Installable: true, entry: e.entry,
		target: packFolderName(kind) + "/" + base}
	switch kind {
	case "shader":
		item.Kind, item.Verdict = "shaderpack", "czesciowo"
		item.Reason = "Shader pack w formacie Iris/OptiFine — Horizon obsługuje go częściowo."
	case "datapack":
		item.Kind, item.Verdict = "datapack", "dziala"
		item.Reason = "Data pack (same dane) — działa w Horizonie; po instalacji dodaj go do wybranego świata."
	default:
		item.Kind, item.Verdict = "resourcepack", "dziala"
		item.Reason = "Resource pack (assety) — działa w Horizonie w całości."
	}
	return item, true
}

// classifyManifestFile: pozycja z manifestu .mrpack bez pliku w paczce.
func classifyManifestFile(rep *MrpackReport, m map[string]interface{}, fpath string) ModpackItem {
	base := filepath.Base(filepath.FromSlash(fpath))
	item := ModpackItem{Name: base, Source: fpath}
	if problem := entryPathProblem(fpath); problem != "" {
		item.Kind, item.Verdict = "inne", "odrzucony"
		item.Reason = "Niebezpieczna ścieżka w manifeście: " + problem
		rep.SecurityErrors = append(rep.SecurityErrors,
			"ścieżka w manifeście .mrpack: "+problem)
		return item
	}
	envClient := ""
	if env, ok := m["env"].(map[string]interface{}); ok {
		envClient = jsonString(env, "client")
	}
	if envClient == "unsupported" {
		item.Kind, item.Verdict = "mod", "niepotrzebny"
		item.Reason = "Manifest oznacza ten plik jako tylko serwerowy (client: unsupported) — na kliencie nie jest potrzebny."
		return item
	}
	downloads, _ := m["downloads"].([]interface{})
	if len(downloads) > 0 {
		rep.Downloadable++
	}
	brak := "Pliku nie ma w paczce (tylko wpis w manifeście) — pobranie i konwersję robi oficjalny launcher Horizona."
	switch {
	case strings.HasPrefix(fpath, "resourcepacks/"):
		item.Kind, item.Verdict = "resourcepack", "dziala"
		item.Reason = "Resource pack (assety) działa w Horizonie w całości. " + brak
	case strings.HasPrefix(fpath, "shaderpacks/"):
		item.Kind, item.Verdict = "shaderpack", "czesciowo"
		item.Reason = "Shader pack w formacie Iris/OptiFine — Horizon obsługuje go częściowo. " + brak
	case strings.HasPrefix(fpath, "mods/") && strings.HasSuffix(strings.ToLower(fpath), ".jar"):
		item.Kind = "mod"
		switch knownCategory("", base) {
		case "perf":
			item.Verdict = "niepotrzebny"
			item.Reason = "Mod wydajnościowy pod Javę — Horizon sam jest zamiennikiem, ten mod nie jest potrzebny."
		case "zoom":
			item.Verdict = "niepotrzebny"
			item.Reason = "Zoom w Javie jest niepotrzebny — zoom dodasz z Biblioteki modów launchera: InfiniteZoom (C + kółko, bez limitu)."
		case "library":
			item.Verdict = "niepotrzebny"
			item.Reason = "Biblioteka/API dla innych modów Java — sama nie dodaje treści i nie jest potrzebna w Horizonie."
		default:
			item.Verdict = "wymaga_portu"
			item.Reason = "Mod Java: kod i mixiny nie wykonają się w Horizonie, a bez pliku nie da się " +
				"wyciągnąć nawet danych/assetów. " + brak +
				" Po pobraniu część danych/assetów może przenieść launcher; zachowanie z kodu wymaga portu."
		}
	case strings.HasPrefix(fpath, "config/"):
		item.Kind, item.Verdict = "config", "dziala"
		item.Reason = "Plik konfiguracyjny — kopiowany w całości. " + brak
	default:
		item.Kind, item.Verdict = "inne", "czesciowo"
		item.Reason = "Plik spoza znanych folderów modów/paczek. " + brak
	}
	return item
}

// ---------- raport tekstowy ----------

func formatModpackReport(rep *MrpackReport) string {
	var lines []string
	lines = append(lines,
		"Plik: "+rep.Path,
		"SHA-256: "+rep.SHA256)
	title := rep.Name
	if rep.VersionID != "" {
		title += " " + rep.VersionID
	}
	meta := []string{}
	if rep.Minecraft != "" {
		meta = append(meta, "Minecraft "+rep.Minecraft)
	}
	if rep.Loader != "" {
		meta = append(meta, rep.Loader)
	}
	if len(meta) > 0 {
		title += " (" + strings.Join(meta, ", ") + ")"
	}
	lines = append(lines, "Modpack: "+title)
	if rep.Kind == "mrpack" {
		lines = append(lines, fmt.Sprintf("Plików w manifeście: %d; overrides: %d",
			rep.FilesTotal, rep.OverridesFiles))
	}
	lines = append(lines,
		"Podsumowanie: "+rep.SummaryLine()+
			fmt.Sprintf(" (razem %d pozycji)", len(rep.Items)))
	if rep.Installable > 0 {
		lines = append(lines, fmt.Sprintf(
			"Do zainstalowania od razu z tej paczki (bez pobierania): %d pozycji.",
			rep.Installable))
	}
	if rep.Downloadable > 0 {
		lines = append(lines, fmt.Sprintf(
			"Tylko w manifeście, do pobrania przez oficjalny launcher Horizona: %d pozycji.",
			rep.Downloadable))
	}
	if len(rep.Items) > 0 {
		lines = append(lines, "", "Pozycje (mod po modzie):")
		for _, item := range rep.Items {
			lines = append(lines, fmt.Sprintf("  [%s] %s — %s",
				modpackVerdictTag[item.Verdict], item.Name, item.Reason))
			where := "tylko wpis w manifeście"
			if item.Embedded {
				where = "plik jest w paczce"
			}
			if item.Source != "" && item.Source != item.Name {
				lines = append(lines, fmt.Sprintf("      %s (%s)", item.Source, where))
			}
		}
	}
	lines = append(lines, "",
		"Jak to działa: dane i assety przenosimy do .hmod, resourcepacki/configi/overrides "+
			"kopiujemy do instancji (z kopią zapasową). Kod Java i mixiny nie wykonują się "+
			"w Horizonie — takie mody wymagają ręcznego portu na mod natywny Rust / WebAssembly.")
	for _, w := range rep.Warnings {
		lines = append(lines, "  ! "+w)
	}
	for _, e := range rep.SecurityErrors {
		lines = append(lines, "  !! BŁĄD BEZPIECZEŃSTWA: "+e)
	}
	return strings.Join(lines, "\n")
}

func formatMrpackReport(rep *MrpackReport) string {
	return formatModpackReport(rep)
}

// ---------- instalacja lokalna osadzonej części ----------

type modpackInstallResult struct {
	Installed int
	FromCache bool
	Details   []string
}

// installModpackLocal instaluje do instancji to, co fizycznie jest
// w paczce. Pozycje manifestowe (do pobrania) pomija z adnotacją.
func installModpackLocal(instance, path string, rep *MrpackReport,
	confirm confirmFn, force bool) (*modpackInstallResult, error) {
	if len(rep.SecurityErrors) > 0 {
		return nil, fmt.Errorf("Instalacja wstrzymana — paczka nie przeszła walidacji: %s",
			strings.Join(rep.SecurityErrors, "; "))
	}
	zrc, err := openZip(path)
	if err != nil {
		return nil, err
	}
	defer zrc.Close()
	byName := map[string]*zip.File{}
	for _, f := range zrc.File {
		if !strings.HasSuffix(f.Name, "/") {
			byName[f.Name] = f
		}
	}
	work := filepath.Join(instance, ".horizon-mody-cache")
	stageCache := filepath.Join(work, "modpack-files")

	// Kopia zapasowa plików nadpisywanych przez configi/paczki.
	var backupRels []string
	for _, item := range rep.Items {
		if !item.Installable {
			continue
		}
		if item.target != "" {
			backupRels = append(backupRels, filepath.FromSlash(item.target))
		}
		for _, entry := range item.groupFiles {
			backupRels = append(backupRels,
				filepath.FromSlash(embeddedRelOf(entry)))
		}
	}
	backup, err := backupConfigFiles(instance, backupRels, time.Now())
	if err != nil {
		return nil, err
	}

	result := &modpackInstallResult{}
	if backup != "" {
		result.Details = append(result.Details,
			"Poprzednie pliki zapisano w kopii: "+backup)
	}
	for _, item := range rep.Items {
		if !item.Installable {
			continue
		}
		note, cached, err := installModpackItem(instance, work, stageCache,
			byName, item, confirm, force)
		if err != nil {
			result.Details = append(result.Details,
				fmt.Sprintf("[BŁĄD] %s: %v", item.Name, err))
			continue
		}
		if note != "" {
			result.Details = append(result.Details, note)
		}
		if cached {
			result.FromCache = true
		}
		result.Installed++
	}
	return result, nil
}

func embeddedRelOf(entry string) string {
	rel := entry
	rel = strings.TrimPrefix(rel, "overrides/")
	rel = strings.TrimPrefix(rel, "client-overrides/")
	return rel
}

func installModpackItem(instance, work, stageCache string,
	byName map[string]*zip.File, item ModpackItem,
	confirm confirmFn, force bool) (string, bool, error) {
	switch item.Kind {
	case "mod":
		f := byName[item.entry]
		if f == nil {
			return "", false, fmt.Errorf("brak wpisu %s w paczce", item.entry)
		}
		staged, _, stageHit, err := stageEntryToCache(f, stageCache)
		if err != nil {
			return "", false, err
		}
		converted, err := convertJar(staged, filepath.Join(work, "converted"),
			filepath.Join(work, "cache"), force)
		if err != nil {
			return "", stageHit, err
		}
		if _, err := installHmod(instance, converted.HmodPath, true, false); err != nil {
			return "", stageHit, err
		}
		note := fmt.Sprintf("[OK] %s: zainstalowano i włączono (%s).",
			item.Name, modpackVerdictTag[item.Verdict])
		if stageHit || converted.FromCache {
			note += " Wynik z cache SHA-256."
		}
		return note, stageHit || converted.FromCache, nil
	case "hmod":
		if item.Native && (confirm == nil || !confirm("Mod natywny w paczce — wymagane potwierdzenie",
			fmt.Sprintf("„%s” z paczki to mod NATYWNY. Launcher Horizona skompiluje jego kod Rust na Twoim komputerze, bez piaskownicy. Instaluj tylko, jeśli ufasz autorowi. Zainstalować?", item.Name))) {
			return fmt.Sprintf("[POMINIĘTO] %s: mod natywny bez osobnej zgody.", item.Name), false, nil
		}
		f := byName[item.entry]
		if f == nil {
			return "", false, fmt.Errorf("brak wpisu %s w paczce", item.entry)
		}
		staged, _, stageHit, err := stageEntryToCache(f, stageCache)
		if err != nil {
			return "", false, err
		}
		if _, err := installHmod(instance, staged, true, item.Native); err != nil {
			return "", stageHit, err
		}
		return fmt.Sprintf("[OK] %s: zainstalowano i włączono (mod Horizona).", item.Name),
			stageHit, nil
	case "config":
		copied, cached := 0, 0
		for _, entry := range item.groupFiles {
			f := byName[entry]
			if f == nil {
				continue
			}
			hit, err := writeEntryToInstance(f, instance, embeddedRelOf(entry))
			if err != nil {
				return "", false, err
			}
			copied++
			if hit {
				cached++
			}
		}
		note := fmt.Sprintf("[OK] %s: skopiowano %d %s.", item.Name, copied, pliki(copied))
		if cached > 0 {
			note += fmt.Sprintf(" Bez zmian (ten sam SHA-256): %d.", cached)
		}
		return note, cached == copied && copied > 0, nil
	default: // resourcepack | shaderpack | datapack
		if item.entry == "" {
			// Pojedyncza paczka .zip: kopiujemy cały plik źródłowy.
			return installLoosePackFile(instance, item)
		}
		f := byName[item.entry]
		if f == nil {
			return "", false, fmt.Errorf("brak wpisu %s w paczce", item.entry)
		}
		hit, err := writeEntryToInstance(f, instance, item.target)
		if err != nil {
			return "", false, err
		}
		note := fmt.Sprintf("[OK] %s: zapisano w %s.", item.Name, item.target)
		if hit {
			note += " Ten sam plik już był (cache SHA-256)."
		}
		return note, hit, nil
	}
}

// installLoosePackFile: item z pojedynczego .zip — źródłem jest sam
// plik paczki, ścieżka w item.Source, cel w item.target. Plik źródłowy
// znamy z raportu, więc przekazujemy go przez item.entry jako ścieżkę
// dyskową oznaczoną prefiksem "file:".
func installLoosePackFile(instance string, item ModpackItem) (string, bool, error) {
	src := strings.TrimPrefix(item.entry, "file:")
	if src == "" || src == item.entry {
		return "", false, fmt.Errorf("brak pliku źródłowego paczki %s", item.Name)
	}
	dest := filepath.Join(instance, filepath.FromSlash(item.target))
	if existing, err := sha256File(dest); err == nil {
		if srcHash, err := sha256File(src); err == nil && existing == srcHash {
			return fmt.Sprintf("[OK] %s: ten sam plik już jest w %s (cache SHA-256).",
				item.Name, item.target), true, nil
		}
	}
	if err := copyFile(src, dest); err != nil {
		return "", false, err
	}
	return fmt.Sprintf("[OK] %s: zapisano w %s.", item.Name, item.target), false, nil
}
