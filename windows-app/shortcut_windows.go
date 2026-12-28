//go:build windows

package main

import (
	"os"
	"path/filepath"
	"runtime"
	"syscall"
	"unsafe"
)

// Automatyczny skrót na pulpicie przy pierwszym uruchomieniu.
// Praca w tle po pokazaniu pierwszego okna: nie blokuje startu,
// błąd trafia tylko do logu. Bez PowerShella — COM IShellLink +
// IPersistFile przez vtable, pulpit z SHGetKnownFolderPath
// (FOLDERID_Desktop, działa też przy przekierowaniu OneDrive).

type guid struct {
	Data1 uint32
	Data2 uint16
	Data3 uint16
	Data4 [8]byte
}

var (
	clsidShellLink  = guid{0x00021401, 0x0000, 0x0000, [8]byte{0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}}
	iidShellLinkW   = guid{0x000214F9, 0x0000, 0x0000, [8]byte{0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}}
	iidPersistFile  = guid{0x0000010B, 0x0000, 0x0000, [8]byte{0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}}
	folderIDDesktop = guid{0xB4BFCC3A, 0xDB2C, 0x424C, [8]byte{0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41}}
)

// Indeksy metod w vtable.
const (
	comRelease            = 2
	comQueryInterface     = 0
	shellLinkGetPath      = 3
	shellLinkSetDesc      = 7
	shellLinkSetWorkDir   = 9
	shellLinkSetIconLoc   = 17
	shellLinkSetPath      = 20
	persistFileLoad       = 5
	persistFileSave       = 6
	coinitApartmentThread = 0x2
	clsctxInprocServer    = 0x1
)

func comCall(obj uintptr, index int, args ...uintptr) uintptr {
	vtbl := *(*uintptr)(unsafe.Pointer(obj))
	fn := *(*uintptr)(unsafe.Pointer(vtbl + uintptr(index)*unsafe.Sizeof(uintptr(0))))
	all := make([]uintptr, 0, len(args)+1)
	all = append(all, obj)
	all = append(all, args...)
	r, _, _ := syscall.SyscallN(fn, all...)
	return r
}

func comReleaseObj(obj uintptr) {
	if obj != 0 {
		comCall(obj, comRelease)
	}
}

func hresultFailed(hr uintptr) bool { return int32(hr) < 0 }

func utf16PtrToString(ptr uintptr) string {
	if ptr == 0 {
		return ""
	}
	var units []uint16
	for i := uintptr(0); ; i++ {
		u := *(*uint16)(unsafe.Pointer(ptr + i*2))
		if u == 0 {
			break
		}
		units = append(units, u)
		if len(units) > 32768 {
			break
		}
	}
	return syscall.UTF16ToString(units)
}

func knownFolderDesktop() string {
	var ptr uintptr
	hr, _, _ := proc(shell32, "SHGetKnownFolderPath").Call(
		uintptr(unsafe.Pointer(&folderIDDesktop)), 0, 0,
		uintptr(unsafe.Pointer(&ptr)))
	if hresultFailed(hr) || ptr == 0 {
		return ""
	}
	defer proc(ole32, "CoTaskMemFree").Call(ptr)
	return utf16PtrToString(ptr)
}

func createShellLink() (uintptr, bool) {
	var link uintptr
	hr, _, _ := proc(ole32, "CoCreateInstance").Call(
		uintptr(unsafe.Pointer(&clsidShellLink)), 0, clsctxInprocServer,
		uintptr(unsafe.Pointer(&iidShellLinkW)),
		uintptr(unsafe.Pointer(&link)))
	if hresultFailed(hr) || link == 0 {
		return 0, false
	}
	return link, true
}

func persistFileOf(link uintptr) (uintptr, bool) {
	var persist uintptr
	hr := comCall(link, comQueryInterface,
		uintptr(unsafe.Pointer(&iidPersistFile)),
		uintptr(unsafe.Pointer(&persist)))
	if hresultFailed(hr) || persist == 0 {
		return 0, false
	}
	return persist, true
}

// writeDesktopShortcut tworzy/nadpisuje .lnk wskazujący exe, z ikoną
// z samego .exe (zasób ikony nr 1, indeks 0).
func writeDesktopShortcut(shortcutPath, exePath string) bool {
	link, ok := createShellLink()
	if !ok {
		return false
	}
	defer comReleaseObj(link)
	if hresultFailed(comCall(link, shellLinkSetPath,
		uintptr(unsafe.Pointer(utf16Ptr(exePath))))) {
		return false
	}
	comCall(link, shellLinkSetWorkDir,
		uintptr(unsafe.Pointer(utf16Ptr(filepath.Dir(exePath)))))
	comCall(link, shellLinkSetIconLoc,
		uintptr(unsafe.Pointer(utf16Ptr(exePath))), 0)
	comCall(link, shellLinkSetDesc,
		uintptr(unsafe.Pointer(utf16Ptr("Horizon Launcher Plus — polski launcher Horizona"))))
	persist, ok := persistFileOf(link)
	if !ok {
		return false
	}
	defer comReleaseObj(persist)
	hr := comCall(persist, persistFileSave,
		uintptr(unsafe.Pointer(utf16Ptr(shortcutPath))), 1)
	return !hresultFailed(hr)
}

// readShortcutTarget zwraca cel istniejącego .lnk ("" gdy nie da się
// odczytać — wtedy traktujemy cel jako nieistniejący).
func readShortcutTarget(shortcutPath string) string {
	link, ok := createShellLink()
	if !ok {
		return ""
	}
	defer comReleaseObj(link)
	persist, ok := persistFileOf(link)
	if !ok {
		return ""
	}
	defer comReleaseObj(persist)
	if hresultFailed(comCall(persist, persistFileLoad,
		uintptr(unsafe.Pointer(utf16Ptr(shortcutPath))), 0)) {
		return ""
	}
	buf := make([]uint16, 1024)
	if hresultFailed(comCall(link, shellLinkGetPath,
		uintptr(unsafe.Pointer(&buf[0])), uintptr(len(buf)), 0, 0)) {
		return ""
	}
	return syscall.UTF16ToString(buf)
}

// ensureDesktopShortcutAsync: jednorazowy skrót na pulpicie w tle.
// Flaga desktop_shortcut_created w settings.json sprawia, że po
// usunięciu skrótu przez użytkownika nie wraca przy każdym starcie.
func (a *launcherApp) ensureDesktopShortcutAsync() {
	flagDone := a.settings.DesktopShortcutDone
	env, home := a.env, a.home
	guardGo("skrot-pulpit", func() {
		runtime.LockOSThread()
		defer runtime.UnlockOSThread()
		hr, _, _ := proc(ole32, "CoInitializeEx").Call(0, coinitApartmentThread)
		if !hresultFailed(hr) {
			defer proc(ole32, "CoUninitialize").Call()
		}
		exePath, err := os.Executable()
		if err != nil || exePath == "" {
			diagWarn("skrot", "nie znam ścieżki .exe: %v", err)
			return
		}
		desktopDir := knownFolderDesktop()
		if desktopDir == "" {
			desktopDir = fallbackDesktopDir(env, home)
		}
		shortcutPath := desktopShortcutPath(desktopDir)
		if shortcutPath == "" {
			diagWarn("skrot", "nie wykryłem katalogu pulpitu")
			return
		}
		_, statErr := os.Stat(shortcutPath)
		exists := statErr == nil
		targetExists := false
		if exists {
			target := readShortcutTarget(shortcutPath)
			if target != "" {
				_, err := os.Stat(target)
				targetExists = err == nil
			}
		}
		action, markFlag := decideDesktopShortcut(flagDone, exists, targetExists)
		switch action {
		case shortcutCreate, shortcutUpdateTarget:
			if !writeDesktopShortcut(shortcutPath, exePath) {
				diagWarn("skrot", "nie udało się zapisać skrótu %s", shortcutPath)
				return // bez flagi: spróbujemy przy następnym starcie
			}
			diagInfo("skrot", "skrót na pulpicie gotowy: %s -> %s", shortcutPath, exePath)
		case shortcutNone:
			if exists {
				diagInfo("skrot", "skrót na pulpicie już istnieje, zostawiam bez zmian")
			}
		}
		if markFlag {
			a.postToUI(func(string, error) {
				if !a.settings.DesktopShortcutDone {
					a.settings.DesktopShortcutDone = true
					a.saveSettings()
				}
			})
		}
	}, nil)
}
