package main

import (
	"archive/zip"
	"bytes"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// Regresja: usunięty mod nie zostawia śladu — GRAJ kasuje jego plik
// .hmod, wpis z horizon-mods.txt i config, a InfiniteZoom z
// biblioteki zostaje nietknięty i działa jako jedyny zoom.
func TestCleanupLegacyInstanceModsRemovesAllTraces(t *testing.T) {
	inst := t.TempDir()
	nativeDir := filepath.Join(inst, "horizon-native-mods")
	configDir := filepath.Join(inst, "config")
	for _, dir := range []string{nativeDir, configDir} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	// Plik usuniętego moda pod inną nazwą, ale z jego ID w manifeście.
	var buf bytes.Buffer
	zw := zip.NewWriter(&buf)
	w, err := zw.Create("horizon-mod.toml")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := w.Write([]byte("id = \"" + legacyRemovedModID + "\"\n")); err != nil {
		t.Fatal(err)
	}
	if err := zw.Close(); err != nil {
		t.Fatal(err)
	}
	legacyFile := filepath.Join(nativeDir, "stary-mod.hmod")
	if err := os.WriteFile(legacyFile, buf.Bytes(), 0o644); err != nil {
		t.Fatal(err)
	}
	legacyConfig := filepath.Join(configDir, legacyRemovedModID+"-client.toml")
	if err := os.WriteFile(legacyConfig, []byte("limit_enabled = false\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	modsTxt := "mod." + legacyRemovedModID + ":true\nmod.infinitezoom:true\n"
	if err := os.WriteFile(filepath.Join(inst, "horizon-mods.txt"), []byte(modsTxt), 0o644); err != nil {
		t.Fatal(err)
	}
	// InfiniteZoom zainstalowany z biblioteki i włączony.
	iz, ok := libraryModByID("infinitezoom")
	if !ok {
		t.Fatal("brak InfiniteZoom w bibliotece")
	}
	if _, err := installLibraryMod(inst, iz); err != nil {
		t.Fatal(err)
	}

	cleaned, err := cleanupLegacyInstanceMods(inst)
	if err != nil || !cleaned {
		t.Fatalf("czyszczenie: cleaned=%v err=%v", cleaned, err)
	}
	for _, path := range []string{legacyFile, legacyConfig} {
		if _, err := os.Stat(path); !os.IsNotExist(err) {
			t.Fatalf("ślad usuniętego moda nadal istnieje: %s", path)
		}
	}
	data, err := os.ReadFile(filepath.Join(inst, "horizon-mods.txt"))
	if err != nil {
		t.Fatal(err)
	}
	if strings.Contains(string(data), legacyRemovedModID) {
		t.Fatalf("wpis usuniętego moda nadal w horizon-mods.txt:\n%s", data)
	}
	if !enabledModIDs(inst)["infinitezoom"] {
		t.Fatal("InfiniteZoom wyłączony przez czyszczenie")
	}
	if st := libraryModStatus(inst, iz); !st.Installed || !st.Enabled {
		t.Fatalf("InfiniteZoom po czyszczeniu: %+v", st)
	}
	if m := enabledZoomLibraryMod(inst); m == nil || m.ID != "infinitezoom" {
		t.Fatalf("jedyny zoom po czyszczeniu: %+v", m)
	}
	// Drugie czyszczenie: nic do roboty.
	if cleaned, err := cleanupLegacyInstanceMods(inst); err != nil || cleaned {
		t.Fatalf("drugie czyszczenie: cleaned=%v err=%v", cleaned, err)
	}
}

// Źródła launchera nie zawierają nazwy ani tekstów usuniętego moda.
func TestNoLegacyZoomTracesInSources(t *testing.T) {
	forbidden := []string{
		legacyRemovedModID,
		"zoom" + "mod",
		"wbudowany" + " zoom",
		"wbudowanego" + " zooma",
		"zoom" + "_trust",
	}
	entries, err := os.ReadDir(".")
	if err != nil {
		t.Fatal(err)
	}
	for _, e := range entries {
		if e.IsDir() || !strings.HasSuffix(e.Name(), ".go") {
			continue
		}
		data, err := os.ReadFile(e.Name())
		if err != nil {
			t.Fatal(err)
		}
		for _, bad := range forbidden {
			if strings.Contains(string(data), bad) {
				t.Errorf("%s zawiera ślad usuniętego moda: %q", e.Name(), bad)
			}
		}
	}
}
