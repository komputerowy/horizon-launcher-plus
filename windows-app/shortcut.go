package main

import (
	"path/filepath"
	"strings"
)

// Skrót na pulpicie tworzony automatycznie przy pierwszym uruchomieniu.
// Czysta logika decyzji (bez WinAPI) — testowalna na każdej platformie;
// samo tworzenie .lnk przez COM jest w shortcut_windows.go.

const desktopShortcutName = "Horizon Launcher Plus.lnk"

type shortcutAction int

const (
	shortcutNone shortcutAction = iota
	// shortcutCreate: skrótu nie ma i jeszcze go nie tworzyliśmy.
	shortcutCreate
	// shortcutUpdateTarget: skrót istnieje, ale wskazuje nieistniejący
	// plik (np. launcher przeniesiony) — wolno poprawić cel.
	shortcutUpdateTarget
)

// decideDesktopShortcut rozstrzyga jednorazowość: flaga w settings.json
// oznacza, że skrót już raz powstał, więc po usunięciu go przez
// użytkownika nie wraca przy kolejnych startach. Istniejący skrót
// z działającym celem zostaje nietknięty (cudze zmiany szanujemy).
// Zwraca akcję oraz czy ustawić flagę desktop_shortcut_created.
func decideDesktopShortcut(flagDone, shortcutExists, targetExists bool) (shortcutAction, bool) {
	if !shortcutExists {
		if flagDone {
			return shortcutNone, false // użytkownik usunął — nie wraca
		}
		return shortcutCreate, true
	}
	if !targetExists {
		return shortcutUpdateTarget, true
	}
	return shortcutNone, !flagDone // jest i działa: tylko zapamiętaj flagę
}

func desktopShortcutPath(desktopDir string) string {
	if strings.TrimSpace(desktopDir) == "" {
		return ""
	}
	return filepath.Join(desktopDir, desktopShortcutName)
}

// fallbackDesktopDir: gdy SHGetKnownFolderPath zawiedzie. Uwaga: przy
// OneDrive pulpit bywa przekierowany, dlatego to tylko fallback —
// główną drogą jest FOLDERID_Desktop w shortcut_windows.go.
func fallbackDesktopDir(env map[string]string, home string) string {
	if profile := strings.TrimSpace(env["USERPROFILE"]); profile != "" {
		return filepath.Join(profile, "Desktop")
	}
	if strings.TrimSpace(home) != "" {
		return filepath.Join(home, "Desktop")
	}
	return ""
}
