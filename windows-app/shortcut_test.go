package main

import (
	"encoding/json"
	"path/filepath"
	"strings"
	"testing"
)

// Jednorazowość skrótu: po usunięciu przez użytkownika nie wraca,
// istniejący z działającym celem zostaje nietknięty, zepsuty cel
// wolno poprawić.
func TestDesktopShortcutOneTimeDecision(t *testing.T) {
	cases := []struct {
		flag, exists, target bool
		action               shortcutAction
		mark                 bool
	}{
		{false, false, false, shortcutCreate, true},      // pierwszy start
		{true, false, false, shortcutNone, false},        // usunięty przez użytkownika
		{false, true, true, shortcutNone, true},          // już jest i działa
		{true, true, true, shortcutNone, false},          // jest, flaga już ustawiona
		{false, true, false, shortcutUpdateTarget, true}, // zepsuty cel
		{true, true, false, shortcutUpdateTarget, true},  // launcher przeniesiony
	}
	for _, c := range cases {
		action, mark := decideDesktopShortcut(c.flag, c.exists, c.target)
		if action != c.action || mark != c.mark {
			t.Fatalf("flag=%v exists=%v target=%v: got (%v,%v), want (%v,%v)",
				c.flag, c.exists, c.target, action, mark, c.action, c.mark)
		}
	}
}

func TestDesktopShortcutPathAndFallback(t *testing.T) {
	got := desktopShortcutPath(filepath.Join("C:", "Users", "jakub", "Desktop"))
	if !strings.HasSuffix(got, desktopShortcutName) {
		t.Fatalf("ścieżka skrótu: %q", got)
	}
	if desktopShortcutPath("") != "" || desktopShortcutPath("  ") != "" {
		t.Fatal("pusty katalog pulpitu ma dawać pustą ścieżkę")
	}
	env := map[string]string{"USERPROFILE": filepath.Join("C:", "Users", "jakub")}
	want := filepath.Join("C:", "Users", "jakub", "Desktop")
	if got := fallbackDesktopDir(env, "/home/inny"); got != want {
		t.Fatalf("fallback USERPROFILE: got %q want %q", got, want)
	}
	if got := fallbackDesktopDir(nil, "/home/jakub"); got != filepath.Join("/home/jakub", "Desktop") {
		t.Fatalf("fallback home: %q", got)
	}
	if got := fallbackDesktopDir(nil, ""); got != "" {
		t.Fatalf("brak danych ma dawać pusty fallback, got %q", got)
	}
}

// Flaga jednorazowości zapisuje się w settings.json pod ustaloną nazwą
// i wraca po wczytaniu; stare ustawienia bez pola = false.
func TestDesktopShortcutFlagInSettingsJSON(t *testing.T) {
	settings := defaultLauncherSettings()
	if settings.DesktopShortcutDone {
		t.Fatal("domyślnie flaga skrótu ma być false")
	}
	settings.DesktopShortcutDone = true
	raw, err := json.Marshal(settings)
	if err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(string(raw), `"desktop_shortcut_created":true`) {
		t.Fatalf("brak desktop_shortcut_created w JSON: %s", raw)
	}
	var back LauncherSettings
	if err := json.Unmarshal(raw, &back); err != nil || !back.DesktopShortcutDone {
		t.Fatalf("flaga nie wróciła z JSON: %+v err=%v", back, err)
	}
	var old LauncherSettings
	if err := json.Unmarshal([]byte(`{"preset":"zbalansowany"}`), &old); err != nil {
		t.Fatal(err)
	}
	if old.DesktopShortcutDone {
		t.Fatal("stare ustawienia bez pola mają dawać false")
	}
}
