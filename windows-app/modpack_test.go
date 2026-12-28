package main

import (
	"archive/zip"
	"bytes"
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// zipBytes buduje archiwum w pamięci (osadzony .jar/.zip w paczce).
func zipBytes(t *testing.T, files map[string][]byte) []byte {
	t.Helper()
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	for name, data := range files {
		w, err := zw.Create(name)
		if err != nil {
			t.Fatal(err)
		}
		if _, err := w.Write(data); err != nil {
			t.Fatal(err)
		}
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

func syntheticJar(t *testing.T, id string, code bool, content bool) []byte {
	t.Helper()
	files := map[string][]byte{
		"fabric.mod.json": []byte(`{"schemaVersion":1,"id":"` + id +
			`","version":"1.0.0","name":"Mod ` + id + `","license":"MIT"}`),
	}
	if code {
		files["com/example/Main.class"] = []byte{0xca, 0xfe, 0xba, 0xbe}
		files[id+".mixins.json"] = []byte(`{"package":"com.example.mixin"}`)
	}
	if content {
		files["assets/"+id+"/lang/pl_pl.json"] = []byte(`{"x":"y"}`)
		files["data/"+id+"/recipes/x.json"] = []byte(`{"type":"minecraft:crafting_shaped"}`)
	}
	return zipBytes(t, files)
}

// syntheticMrpack: paczka z modami o różnej zgodności — osadzone
// w overrides (całości/częściowo/port/niepotrzebny), pozycje tylko
// w manifeście, resource/shader pack, configi i options.txt.
func syntheticMrpack(t *testing.T, dir string) string {
	t.Helper()
	index, _ := json.Marshal(map[string]interface{}{
		"formatVersion": 1, "game": "minecraft", "versionId": "2.0",
		"name": "Testowa Paczka",
		"dependencies": map[string]string{
			"minecraft": "26.3", "fabric-loader": "0.16.0"},
		"files": []interface{}{
			map[string]interface{}{"path": "mods/zdalny-mod-1.0.jar",
				"hashes":    map[string]string{},
				"downloads": []string{"https://example.invalid/zdalny.jar"}},
			map[string]interface{}{"path": "mods/sodium-fabric-0.6.jar",
				"hashes":    map[string]string{},
				"downloads": []string{"https://example.invalid/sodium.jar"}},
			map[string]interface{}{"path": "resourcepacks/ladne-tekstury.zip",
				"hashes":    map[string]string{},
				"downloads": []string{"https://example.invalid/rp.zip"}},
			map[string]interface{}{"path": "mods/serwerowy-1.0.jar",
				"hashes":    map[string]string{},
				"env":       map[string]string{"client": "unsupported", "server": "required"},
				"downloads": []string{"https://example.invalid/srv.jar"}},
		},
	})
	resourcePack := zipBytes(t, map[string][]byte{
		"pack.mcmeta":                   []byte(`{"pack":{"pack_format":34,"description":"rp"}}`),
		"assets/minecraft/lang/pl.json": []byte(`{}`),
	})
	shaderPack := zipBytes(t, map[string][]byte{
		"shaders/composite.fsh": []byte("void main(){}"),
	})
	return makeZip(t, filepath.Join(dir, "testowa.mrpack"), map[string][]byte{
		"modrinth.index.json":                       index,
		"overrides/mods/contentmod-1.0.jar":         syntheticJar(t, "contentmod", false, true),
		"overrides/mods/mieszanymod-1.0.jar":        syntheticJar(t, "mieszanymod", true, true),
		"overrides/mods/kodowymod-1.0.jar":          syntheticJar(t, "kodowymod", true, false),
		"overrides/mods/sodium-fabric-0.6.jar":      syntheticJar(t, "sodium", true, false),
		"overrides/resourcepacks/osadzony-rp.zip":   resourcePack,
		"overrides/shaderpacks/osadzony-shader.zip": shaderPack,
		"overrides/config/testowa.toml":             []byte("x=1\n"),
		"overrides/config/pod/folder.json":          []byte(`{"a":1}`),
		"overrides/options.txt":                     []byte("renderDistance:2\n"),
		"server-overrides/config/serwer.toml":       []byte("s=1\n"),
	})
}

func TestModpackMrpackReportCounts(t *testing.T) {
	dir := t.TempDir()
	pack := syntheticMrpack(t, dir)
	analysis, err := analyzeFile(pack)
	if err != nil {
		t.Fatal(err)
	}
	rep := analysis.Pack
	if rep == nil || analysis.Kind != "mrpack" {
		t.Fatalf("analysis: %+v", analysis)
	}
	// w całości: contentmod, osadzony RP, configi, RP z manifestu = 4
	// częściowo: mieszanymod, shader = 2
	// wymaga portu: kodowymod, zdalny-mod = 2
	// niepotrzebny: sodium (osadzony = ten sam wpis manifestu, liczony
	//               raz), serwerowy, options.txt = 3
	want := map[string]int{"dziala": 4, "czesciowo": 2,
		"wymaga_portu": 2, "niepotrzebny": 3}
	for verdict, n := range want {
		if rep.count(verdict) != n {
			t.Errorf("%s: mam %d, chcę %d\n%s", verdict, rep.count(verdict), n,
				analysis.ReportText)
		}
	}
	if rep.Downloadable != 2 {
		t.Errorf("downloadable: %d, chcę 2 (sodium osadzony, serwerowy pominięty)", rep.Downloadable)
	}
	if rep.Installable != 5 {
		t.Errorf("installable: %d, chcę 5", rep.Installable)
	}
	for _, fragment := range []string{
		"Podsumowanie: w całości: 4 • częściowo: 2 • wymaga portu: 2 • niepotrzebny: 3",
		"[W CAŁOŚCI] Mod contentmod",
		"[CZĘŚCIOWO] Mod mieszanymod",
		"[WYMAGA PORTU] Mod kodowymod",
		"[NIEPOTRZEBNY] Mod sodium",
		"tylko wpis w manifeście",
		"server-overrides",
	} {
		if !strings.Contains(analysis.ReportText, fragment) {
			t.Errorf("raport bez %q:\n%s", fragment, analysis.ReportText)
		}
	}
	if !strings.Contains(analysis.VerdictLabel, "w całości: 4") {
		t.Errorf("verdict label bez licznika: %s", analysis.VerdictLabel)
	}
}

func TestModpackMrpackLocalInstallAndCache(t *testing.T) {
	dir := t.TempDir()
	instance := makeInstance(t, dir)
	// Istniejący config: instalacja ma zrobić kopię zapasową.
	if err := os.MkdirAll(filepath.Join(instance, "config"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(instance, "config", "testowa.toml"),
		[]byte("stary=1\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	pack := syntheticMrpack(t, dir)
	confirm := func(title, body string) bool { return true }
	outcome := installFile(instance, pack, confirm, false, "", nil)
	if outcome.Status != "zainstalowano" {
		t.Fatalf("install: %+v", outcome)
	}
	for _, rel := range []string{
		"horizon-mods/contentmod.hmod",
		"horizon-mods/mieszanymod.hmod",
		"resourcepacks/osadzony-rp.zip",
		"shaderpacks/osadzony-shader.zip",
		"config/testowa.toml",
		"config/pod/folder.json",
	} {
		if _, err := os.Stat(filepath.Join(instance, rel)); err != nil {
			t.Errorf("brak %s: %v", rel, err)
		}
	}
	// Kodowy i sodium nie instalują się; options.txt nietknięte.
	for _, rel := range []string{"horizon-mods/kodowymod.hmod",
		"horizon-mods/sodium.hmod"} {
		if _, err := os.Stat(filepath.Join(instance, rel)); err == nil {
			t.Errorf("nie powinno być %s", rel)
		}
	}
	options, _ := os.ReadFile(filepath.Join(instance, "options.txt"))
	if !strings.Contains(string(options), "renderDistance:12") {
		t.Errorf("options.txt nadpisane przez paczkę: %s", options)
	}
	config, _ := os.ReadFile(filepath.Join(instance, "config", "testowa.toml"))
	if string(config) != "x=1\n" {
		t.Errorf("config: %q", config)
	}
	backups, _ := filepath.Glob(filepath.Join(instance, backupDirName,
		"*", "config", "testowa.toml"))
	if len(backups) == 0 {
		t.Error("brak kopii zapasowej nadpisanego configa")
	}
	mods := listInstalled(instance)
	enabled := map[string]bool{}
	for _, m := range mods {
		enabled[m.ID] = m.Wlaczony
	}
	if !enabled["contentmod"] || !enabled["mieszanymod"] {
		t.Errorf("mody z paczki nie włączone: %+v", mods)
	}
	if !strings.Contains(outcome.Message, "wymaga pobrania") {
		t.Errorf("komunikat bez informacji o manifeście: %s", outcome.Message)
	}
	// Drugi import tej samej paczki: cache SHA-256.
	outcome2 := installFile(instance, pack, confirm, false, "", nil)
	if outcome2.Status != "zainstalowano" ||
		!strings.Contains(outcome2.Message+outcome2.Details, "cache") {
		t.Fatalf("drugi import bez cache: %+v", outcome2)
	}
	staged, _ := filepath.Glob(filepath.Join(instance,
		".horizon-mody-cache", "modpack-files", "*", "*.jar"))
	if len(staged) == 0 {
		t.Error("brak plików w cache modpack-files (klucz SHA-256)")
	}
}

func TestModpackZipWithMods(t *testing.T) {
	dir := t.TempDir()
	instance := makeInstance(t, dir)
	pack := makeZip(t, filepath.Join(dir, "mody.zip"), map[string][]byte{
		"mods/contentmod-1.0.jar":    syntheticJar(t, "contentmod", false, true),
		"mods/kodowymod-1.0.jar":     syntheticJar(t, "kodowymod", true, false),
		"config/mody.toml":           []byte("y=2\n"),
		"resourcepacks/rp.zip":       zipBytes(t, map[string][]byte{"pack.mcmeta": []byte(`{}`)}),
		"kubejs/server_scripts/x.js": []byte("// skrypt"),
		"notatka.txt":                []byte("hej"),
	})
	if !zipHasModpackMarkers(pack) {
		t.Fatal("zip z modami nie rozpoznany jako modpack")
	}
	analysis, err := analyzeFile(pack)
	if err != nil {
		t.Fatal(err)
	}
	if analysis.Kind != "zip" || analysis.Pack.count("dziala") != 3 ||
		analysis.Pack.count("wymaga_portu") != 1 {
		t.Fatalf("zip analysis: %s\n%s", analysis.VerdictLabel, analysis.ReportText)
	}
	outcome := installFile(instance, pack,
		func(title, body string) bool { return true }, false, "", nil)
	if outcome.Status != "zainstalowano" {
		t.Fatalf("zip install: %+v", outcome)
	}
	for _, rel := range []string{"horizon-mods/contentmod.hmod",
		"config/mody.toml", "resourcepacks/rp.zip"} {
		if _, err := os.Stat(filepath.Join(instance, rel)); err != nil {
			t.Errorf("brak %s", rel)
		}
	}
	if _, err := os.Stat(filepath.Join(instance, "kubejs")); err == nil {
		t.Error("skrypty KubeJS nie powinny być instalowane")
	}
}

func TestModpackZipSlipRejected(t *testing.T) {
	dir := t.TempDir()
	instance := makeInstance(t, dir)
	pack := makeZip(t, filepath.Join(dir, "zla.zip"), map[string][]byte{
		"overrides/config/ok.toml": []byte("x=1"),
		"../ucieczka.txt":          []byte("zlo"),
	})
	analysis, err := analyzeFile(pack)
	if err != nil {
		t.Fatal(err)
	}
	if analysis.Verdict != "odrzucony" || analysis.Installable {
		t.Fatalf("zip-slip nie odrzucony: %+v", analysis)
	}
	outcome := installFile(instance, pack,
		func(title, body string) bool { return true }, false, "", nil)
	if outcome.Status != "blad" {
		t.Fatalf("instalacja złej paczki: %+v", outcome)
	}
	if _, err := os.Stat(filepath.Join(dir, "ucieczka.txt")); err == nil {
		t.Fatal("zip-slip zapisał plik poza instancją")
	}
	if _, err := os.Stat(filepath.Join(instance, "config", "ok.toml")); err == nil {
		t.Fatal("z niebezpiecznej paczki nic nie powinno się zainstalować")
	}
}

func TestModpackManifestTraversalRejected(t *testing.T) {
	dir := t.TempDir()
	index, _ := json.Marshal(map[string]interface{}{
		"formatVersion": 1, "game": "minecraft", "versionId": "1.0",
		"name": "Zla", "dependencies": map[string]string{"minecraft": "26.3"},
		"files": []interface{}{map[string]interface{}{
			"path":      "../ucieczka.jar",
			"hashes":    map[string]string{},
			"downloads": []string{"https://example.invalid/x.jar"}}},
	})
	pack := makeZip(t, filepath.Join(dir, "zla.mrpack"),
		map[string][]byte{"modrinth.index.json": index})
	rep, err := analyzeMrpack(pack)
	if err != nil {
		t.Fatal(err)
	}
	if len(rep.SecurityErrors) == 0 || rep.count("odrzucony") != 1 {
		t.Fatalf("traversal w manifeście: %+v", rep)
	}
}

func TestModpackCLIFallbackToLocal(t *testing.T) {
	dir := t.TempDir()
	instance := makeInstance(t, dir)
	pack := syntheticMrpack(t, dir)
	runner := func(name string, args ...string) (string, error) {
		return "boom", errTestCLI
	}
	outcome := installFile(instance, pack,
		func(title, body string) bool { return true }, false,
		"horizon-launcher.exe", runner)
	if outcome.Status != "zainstalowano" ||
		!strings.Contains(outcome.Message, "osadzoną część") {
		t.Fatalf("fallback po błędzie CLI: %+v", outcome)
	}
	if _, err := os.Stat(filepath.Join(instance,
		"horizon-mods", "contentmod.hmod")); err != nil {
		t.Fatal("fallback nie zainstalował osadzonych modów")
	}
}

var errTestCLI = &testCLIError{}

type testCLIError struct{}

func (*testCLIError) Error() string { return "cli padło" }

// Geometria sekcji Mody i paczki: raport i licznik nie nachodzą na
// sąsiednie kontrolki i mieszczą się w treści (nic ucięte).
func TestModsSectionReportGeometry(t *testing.T) {
	if modsVerdictY+modsVerdictH > modsReportY {
		t.Fatal("licznik nachodzi na raport")
	}
	if modsReportY+modsReportH > modsForceY {
		t.Fatal("raport nachodzi na checkbox force")
	}
	if modsForceY+26 > modsSearchLabelY {
		t.Fatal("checkbox nachodzi na wyszukiwarkę")
	}
	if modsReportH < 150 {
		t.Fatalf("raport za niski: %d", modsReportH)
	}
	if modsVerdictH < 36 {
		t.Fatalf("licznik/werykt za niski na 2 linie: %d", modsVerdictH)
	}
	if modsPacksBottom > contentBottom {
		t.Fatalf("dół sekcji paczek %d poza treścią %d",
			modsPacksBottom, contentBottom)
	}
}
