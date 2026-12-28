//go:build windows

package main

import (
	"fmt"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"time"
	"unsafe"
)

// ---------- dialogi i pomocnicze akcje systemowe ----------

type openFileName struct {
	StructSize    uint32
	Owner         uintptr
	Instance      uintptr
	Filter        *uint16
	CustomFilter  *uint16
	MaxCustFilter uint32
	FilterIndex   uint32
	File          *uint16
	MaxFile       uint32
	FileTitle     *uint16
	MaxFileTitle  uint32
	InitialDir    *uint16
	Title         *uint16
	Flags         uint32
	FileOffset    uint16
	FileExtension uint16
	DefExt        *uint16
	CustData      uintptr
	FnHook        uintptr
	TemplateName  *uint16
	PvReserved    uintptr
	DwReserved    uint32
	FlagsEx       uint32
}

func pickFile(parent uintptr, title, filter string) string {
	filterZ := utf16z(filter)
	buf := make([]uint16, 32768)
	ofn := openFileName{
		Owner: parent, Filter: &filterZ[0], File: &buf[0],
		MaxFile: uint32(len(buf)), Title: utf16Ptr(title),
		Flags: 0x00001000 | 0x00000800 | 0x00000004,
	}
	ofn.StructSize = uint32(unsafe.Sizeof(ofn))
	r, _, _ := proc(comdlg32, "GetOpenFileNameW").Call(uintptr(unsafe.Pointer(&ofn)))
	if r == 0 {
		return ""
	}
	return syscall.UTF16ToString(buf)
}

type browseInfo struct {
	Owner       uintptr
	Root        uintptr
	DisplayName *uint16
	Title       *uint16
	Flags       uint32
	Fn          uintptr
	Param       uintptr
	Image       int32
}

func pickFolder(parent uintptr, title string) string {
	display := make([]uint16, 260)
	bi := browseInfo{
		Owner: parent, DisplayName: &display[0],
		Title: utf16Ptr(title), Flags: 0x00000001 | 0x00000040,
	}
	pidl, _, _ := proc(shell32, "SHBrowseForFolderW").Call(uintptr(unsafe.Pointer(&bi)))
	if pidl == 0 {
		return ""
	}
	defer proc(ole32, "CoTaskMemFree").Call(pidl)
	buf := make([]uint16, 32768)
	r, _, _ := proc(shell32, "SHGetPathFromIDListW").Call(pidl,
		uintptr(unsafe.Pointer(&buf[0])))
	if r == 0 {
		return ""
	}
	return syscall.UTF16ToString(buf)
}

func openPath(path string) {
	proc(shell32, "ShellExecuteW").Call(0,
		uintptr(unsafe.Pointer(utf16Ptr("open"))),
		uintptr(unsafe.Pointer(utf16Ptr(path))), 0, 0, swShow)
}

func openURL(url string) { openPath(url) }

func copyToClipboard(text string) bool {
	if r, _, _ := proc(user32, "OpenClipboard").Call(app.hwnd); r == 0 {
		return false
	}
	defer proc(user32, "CloseClipboard").Call()
	proc(user32, "EmptyClipboard").Call()
	encoded := utf16z(text)
	size := uintptr(len(encoded) * 2)
	mem, _, _ := proc(kernel32, "GlobalAlloc").Call(0x0002, size) // GMEM_MOVEABLE
	if mem == 0 {
		return false
	}
	ptr, _, _ := proc(kernel32, "GlobalLock").Call(mem)
	if ptr == 0 {
		return false
	}
	proc(kernel32, "RtlMoveMemory").Call(ptr,
		uintptr(unsafe.Pointer(&encoded[0])), size)
	proc(kernel32, "GlobalUnlock").Call(mem)
	r, _, _ := proc(user32, "SetClipboardData").Call(13, mem) // CF_UNICODETEXT
	return r != 0
}

// ---------- Start / Graj ----------

// confirmNativeCodeTrust: jednorazowa zgoda na kod natywny modów
// biblioteki, pytana na wątku UI.
func (a *launcherApp) confirmNativeCodeTrust() bool {
	if a.settings.NativeCodeTrustGranted {
		return true
	}
	if !confirmBox(a.hwnd, "Mody launchera — jednorazowa zgoda",
		"Mody z Biblioteki modów (203, w tym InfiniteZoom) są wbudowane w ten launcher.\n\n"+
			"Żeby działały w grze, oficjalny launcher Horizona musi raz skompilować ich kod natywny na Twoim komputerze. "+
			"Kod natywny działa bez piaskownicy, z Twoimi uprawnieniami — źródła są w repozytorium launchera (windows-app/mods).\n\n"+
			"Zgadzasz się na zbudowanie modów launchera?") {
		return false
	}
	a.settings.NativeCodeTrustGranted = true
	a.saveSettings()
	return true
}

type playRequest struct {
	cli       string
	inst      InstanceCandidate
	instances []InstanceCandidate
	version   string
	account   string
	server    string
	joinCode  string
	// zoomName: nazwa włączonego moda zoom z biblioteki (np.
	// InfiniteZoom), tylko do statusu. GRAJ żadnego zooma nie włącza.
	zoomName string
	// instanceVersion: graj wersję wybraną dla instancji przez
	// native-build (mod build), bez --version omijającego mody.
	instanceVersion bool
	// noLibrary: brak zgody na kod natywny — GRAJ wyłącza mody
	// biblioteki i buduje grę bez nich.
	noLibrary bool
}

// play runs entirely off the UI thread: authoritative instance check,
// library mods sync, native-build, then the game itself.
func (a *launcherApp) play(server, joinCode string) {
	if a.gameRunning {
		a.setStatus("Gra już się uruchamia…")
		return
	}
	if a.cli == "" {
		messageBox(a.hwnd,
			"Najpierw zainstaluj oficjalny launcher Horizona (sekcja „Instalacja i aktualizacje”).",
			"Brak Horizona", mbOK|mbIconWarning)
		a.switchSection(secInstall)
		return
	}
	inst, ok := a.selectedInstance()
	if !ok {
		messageBox(a.hwnd,
			"Brak instancji. Otwórz oficjalny Horizon, utwórz instancję, a potem kliknij „Odśwież status”.",
			"Brak instancji", mbOK|mbIconWarning)
		return
	}
	version := a.settings.SelectedVersion
	if idx := comboSel(a.homeVersionCombo); idx > 0 && idx-1 < len(a.versions) {
		version = a.versions[idx-1]
	} else if idx == 0 {
		version = ""
	}
	account := ""
	if idx := comboSel(a.homeAccountCombo); idx >= 0 && idx < len(a.accounts) {
		account = a.accounts[idx].Name
	}
	libraryEnabled := enabledLibraryMods(inst.Path)
	noLibrary := false
	if len(libraryEnabled) > 0 && !a.confirmNativeCodeTrust() {
		if !confirmBox(a.hwnd, "Mody biblioteki",
			"Nie wyrażono zgody na zbudowanie modów launchera.\n\nUruchomić grę mimo to, bez modów biblioteki?") {
			return
		}
		noLibrary = true // wyłączymy je w tle (noLibrary w req poniżej)
	}
	zoomName := ""
	if m := enabledZoomLibraryMod(inst.Path); m != nil {
		zoomName = m.Name
	}
	diagInfo("graj", "GRAJ: instancja=%s (CLI: %s) wersja=%s konto=%s serwer=%s kod=%s modów_biblioteki=%d zoom=%s",
		inst.DisplayName(), inst.CLIArgName(), firstNonEmpty(version, "latest"),
		firstNonEmpty(account, "(domyślne)"), server,
		map[bool]string{true: "***", false: ""}[joinCode != ""],
		len(libraryEnabled), firstNonEmpty(zoomName, "(brak)"))
	req := playRequest{
		cli: a.cli, inst: inst,
		instances: append([]InstanceCandidate(nil), a.instances...),
		version:   version, account: account,
		server: server, joinCode: joinCode, zoomName: zoomName,
		noLibrary: noLibrary,
	}
	a.gameRunning = true
	a.updateBusyUI()
	setText(a.gameStatus, "Status gry: uruchamianie…")
	a.setStatus("Uruchamianie gry przez oficjalny Horizon…")
	if a.settings.WhilePlaying == "minimize" {
		proc(user32, "ShowWindow").Call(a.hwnd, 6) // SW_MINIMIZE
	}
	guardGo("graj", func() { a.playInBackground(req) }, func(err error) {
		a.playFailed("Gra nie wystartowała", err.Error())
	})
}

func (a *launcherApp) playFailed(title, message string) {
	diagError("graj", "niepowodzenie: %s — %s", title, truncateForLog(message, 1000))
	a.postToUI(func(string, error) {
		a.gameRunning = false
		a.updateBusyUI()
		setText(a.gameStatus, "Status gry: nie uruchomiono.")
		a.setStatus(message)
		if a.settings.WhilePlaying == "minimize" {
			proc(user32, "ShowWindow").Call(a.hwnd, 9) // SW_RESTORE
		}
		messageBox(a.hwnd, message, title, mbOK|mbIconWarning)
	})
}

func (a *launcherApp) playInBackground(req playRequest) {
	playStarted := time.Now()
	defer diagTimed("graj:przygotowanie", playStarted, nil)
	diagInfo("graj", "etap 1/4: weryfikacja instancji w oficjalnym CLI")
	// 1) Authoritative instance list — never send a GUI label to the CLI.
	inst := req.inst
	res := runHorizonCLI(req.cli, 15*time.Second, horizonCLIArgs("instance-list", nil)...)
	cliInstances := parseCLIInstances(res.Output)
	if len(cliInstances) == 0 && res.Err != nil && needsInstanceListFallback(res.Output) {
		res = runHorizonCLI(req.cli, 8*time.Second, "instance", "list")
		cliInstances = parseCLIInstances(res.Output)
	}
	if len(cliInstances) > 0 {
		reconciled := reconcileInstances(req.instances, cliInstances)
		found := false
		for _, candidate := range reconciled {
			if sameInstancePath(candidate.Path, inst.Path) ||
				strings.EqualFold(candidate.CLIArgName(), inst.CLIArgName()) {
				if candidate.CLIResolved {
					inst = candidate
					found = true
				}
				break
			}
		}
		if !found {
			a.playFailed("Gra nie wystartowała",
				missingInstanceMessage(inst.CLIArgName(), cliInstances))
			return
		}
		// Keep the GUI in sync with the authoritative names.
		a.postToUI(func(string, error) {
			a.cliInstances = cliInstances
			a.instances = reconciled
			a.settings.SelectedInstancePath = inst.Path
			a.settings.SelectedInstanceName = inst.DisplayName()
			a.settings.SelectedInstanceCLI = inst.CLIArgName()
			a.saveSettings()
			a.refreshInstanceControls()
			a.updateHomeStatus()
		})
	}
	// If the CLI list is unavailable, inst.CLIArgName() is already the safe
	// fallback ("Horizon" for the main instance, folder name otherwise).

	// 2) Mody biblioteki. GRAJ NIE instaluje ani nie włącza żadnego
	// zooma — zoom działa tylko, gdy użytkownik sam włączył
	// InfiniteZoom/lornetkę w Bibliotece. Resztki dawnych modów
	// instancji porządkujemy po cichu, konflikty grup rozwiązujemy
	// automatycznie, paczki włączonych
	// modów aktualizujemy, a native-build poniżej zbuduje je z grą.
	// Obcy plik jednego moda nie blokuje gry — zgłaszamy go w statusie.
	buildMods := false
	if inst.Path != "" {
		if cleaned, err := cleanupLegacyInstanceMods(inst.Path); err != nil {
			a.playFailed("Gra nie wystartowała",
				"Nie udało się uporządkować modów instancji: "+err.Error())
			return
		} else if cleaned {
			buildMods = true
			a.postToUI(func(string, error) { a.setStatus("Uporządkowano mody instancji.") })
		}
	}
	if req.noLibrary && inst.Path != "" {
		for _, m := range enabledLibraryMods(inst.Path) {
			if err := disableLibraryMod(inst.Path, m); err == nil {
				buildMods = true
			}
		}
		diagInfo("biblioteka", "GRAJ bez zgody na kod natywny: mody biblioteki wyłączone")
	} else if inst.Path != "" {
		for _, msg := range resolveAllLibraryConflicts(inst.Path) {
			buildMods = true
			diagInfo("biblioteka", "GRAJ konflikt: %s", msg)
			m := msg
			a.postToUI(func(string, error) { a.setStatus(m) })
		}
		synced, warnings := syncLibraryModsForPlay(inst.Path)
		if len(synced) > 0 {
			buildMods = true
			diagInfo("biblioteka", "GRAJ: mody biblioteki do zbudowania: %s", strings.Join(synced, ", "))
		}
		for _, warning := range warnings {
			diagWarn("biblioteka", "GRAJ: pominięto mod biblioteki: %s", warning)
		}
		if len(warnings) > 0 {
			msg := "Pominięto mod biblioteki: " + strings.Join(warnings, "; ")
			a.postToUI(func(string, error) { a.setStatus(msg) })
		}
	}
	a.launchGame(req, inst, buildMods, cliInstances)
}

func (a *launcherApp) launchGame(req playRequest, inst InstanceCandidate,
	buildMods bool, cliInstances []CLIInstance) {
	if buildMods {
		diagInfo("graj", "etap 3/4: budowa modów (native-build) przez oficjalny Horizon")
		a.postToUI(func(string, error) {
			setText(a.gameStatus, "Status gry: buduję mody biblioteki…")
			a.setStatus("Buduję włączone mody biblioteki… pierwsza budowa może pobierać SDK i potrwać.")
		})
		build := runHorizonCLI(req.cli, 20*time.Minute,
			horizonCLIArgs("native-build", map[string]string{
				"instance": inst.CLIArgName(), "version": req.version})...)
		diagInfo("biblioteka", "native-build: err=%v wyjście: %s", build.Err,
			truncateForLog(build.Output, 2000))
		if build.Err != nil && isNoInstanceError(build.Output) {
			a.playFailed("Gra nie wystartowała",
				missingInstanceMessage(inst.CLIArgName(), cliInstances))
			return
		}
		if build.Err != nil || modsLeftOut(build.Output) {
			// Horizon nie zbudował/pominął mod biblioteki. Nie blokujemy
			// całej gry bez wyboru i nie pokazujemy angielskiego logu.
			out := build.Output
			a.postToUI(func(string, error) {
				if confirmBox(a.hwnd, "Mody biblioteki",
					nativeBuildFailureMessage(out)+
						"\n\nUruchomić grę mimo to, bez modów biblioteki?") {
					guardGo("graj", func() { a.playWithoutLibraryMods(req, inst, cliInstances) },
						func(err error) { a.playFailed("Gra nie wystartowała", err.Error()) })
				} else {
					a.gameRunning = false
					a.updateBusyUI()
					setText(a.gameStatus, "Status gry: nie uruchomiono.")
					a.setStatus("Nie uruchomiono gry — mod biblioteki nie został zbudowany.")
					if a.settings.WhilePlaying == "minimize" {
						proc(user32, "ShowWindow").Call(a.hwnd, 9) // SW_RESTORE
					}
				}
			})
			return
		}
	}
	// Po native-build instancja gra build z modami wybrany przez
	// oficjalny launcher; play --version <nightly> omijałby go i gra
	// startowała bez modów biblioteki. Dlatego wersji nie podajemy.
	playVersion := playVersionAfterNativeBuild(req.version,
		buildMods || req.instanceVersion)
	args := playArgs(inst.CLIArgName(), playVersion, req.account, req.server, req.joinCode, "")
	diagInfo("graj", "etap 4/4: start gry: horizon-launcher %s", strings.Join(args, " "))
	runPlay := func() (string, error) {
		diagSetOp("graj:start-procesu")
		playProcStarted := time.Now()
		cmd := exec.Command(req.cli, args...)
		stdout, stderr := configureCLICommand(cmd)
		err := cmd.Start()
		if err == nil && cmd.Process != nil {
			diagInfo("graj", "proces oficjalnego launchera uruchomiony (pid=%d) po %s",
				cmd.Process.Pid, time.Since(playProcStarted).Round(time.Millisecond))
			err = cmd.Wait()
		}
		diagTimed("graj:proces-launchera", playProcStarted, err)
		output := combineCLIOutput(stdout.String(), stderr.String())
		if output != "" {
			diagInfo("graj", "wyjście oficjalnego launchera: %s", truncateForLog(output, 2000))
		}
		return output, err
	}
	// Build zainstalowany ≠ przygotowany: gdy play zgłosi „is not
	// prepared yet”, sami uruchamiamy oficjalne prepare (pobiera pliki
	// Minecrafta dla zalogowanego konta właściciela) i raz ponawiamy
	// play. Użytkownik nie musi iść do sekcji Instalacja.
	var rebuildFn rebuildMods
	if buildMods {
		rebuildFn = func() (string, error) {
			// Po prepare build gry jest nowy — mody zbudowane przed
			// prepare nie jest w niego wbudowany. Budujemy jeszcze raz.
			diagInfo("graj", "po prepare: ponowna budowa modów biblioteki (native-build)")
			diagSetOp("graj:native-build-po-prepare")
			res := runHorizonCLI(req.cli, 20*time.Minute,
				horizonCLIArgs("native-build", map[string]string{
					"instance": inst.CLIArgName(), "version": req.version})...)
			return res.Output, res.Err
		}
	}
	output, err, prepareErr, rebuildErr := playWithAutoPrepareAndRebuild(runPlay,
		func(version string) (string, error) {
			params := map[string]string{}
			if version != "" {
				params["version"] = version
			}
			diagInfo("graj", "build nieprzygotowany — automatyczne prepare wersji %s",
				firstNonEmpty(version, "(wybrana)"))
			diagSetOp("graj:prepare")
			res := runHorizonCLI(req.cli, 30*time.Minute,
				horizonCLIArgs("prepare", params)...)
			if res.Err == nil {
				diagInfo("graj", "prepare zakończone — ponawiam start gry")
			}
			return res.Output, res.Err
		}, rebuildFn, req.version,
		func(version string) {
			a.postToUI(func(string, error) {
				if a.settings.WhilePlaying == "minimize" {
					proc(user32, "ShowWindow").Call(a.hwnd, 9) // SW_RESTORE
				}
				setText(a.gameStatus, "Status gry: przygotowuję grę…")
				a.setStatus("Przygotowuję grę… pobieram pliki Minecrafta, to może chwilę potrwać.")
			})
		},
		func() {
			a.postToUI(func(string, error) {
				setText(a.gameStatus, "Status gry: buduję mody biblioteki…")
				a.setStatus("Gra przygotowana. Buduję włączone mody biblioteki… to może chwilę potrwać.")
			})
		})
	if rebuildErr != nil {
		// Mody nie zbudowały się w przygotowanym buildzie: nie gramy
		// po cichu bez nich — pytamy jak przy pierwszym native-build.
		diagError("graj", "native-build po prepare nieudane: %v wyjście: %s",
			rebuildErr, truncateForLog(output, 2000))
		if isNoInstanceError(output) {
			a.playFailed("Gra nie wystartowała",
				missingInstanceMessage(inst.CLIArgName(), cliInstances))
			return
		}
		out := output
		a.postToUI(func(string, error) {
			if confirmBox(a.hwnd, "Mody biblioteki",
				nativeBuildFailureMessage(out)+
					"\n\nUruchomić grę mimo to, bez modów biblioteki?") {
				guardGo("graj", func() { a.playWithoutLibraryMods(req, inst, cliInstances) },
					func(err error) { a.playFailed("Gra nie wystartowała", err.Error()) })
			} else {
				a.gameRunning = false
				a.updateBusyUI()
				setText(a.gameStatus, "Status gry: nie uruchomiono.")
				a.setStatus("Nie uruchomiono gry — mody biblioteki nie zostały zbudowane.")
				if a.settings.WhilePlaying == "minimize" {
					proc(user32, "ShowWindow").Call(a.hwnd, 9) // SW_RESTORE
				}
			}
		})
		return
	}
	if prepareErr != nil {
		diagError("graj", "prepare nieudane: %v wyjście: %s",
			prepareErr, truncateForLog(output, 2000))
		a.playFailed("Gra nie wystartowała", prepareFailureMessage(output))
		return
	}
	if err != nil && isNoInstanceError(output) {
		if len(cliInstances) == 0 {
			res := runHorizonCLI(req.cli, 15*time.Second, horizonCLIArgs("instance-list", nil)...)
			cliInstances = parseCLIInstances(res.Output)
		}
		a.playFailed("Gra nie wystartowała",
			missingInstanceMessage(inst.CLIArgName(), cliInstances))
		return
	}
	a.postToUI(func(string, error) {
		a.gameRunning = false
		a.updateBusyUI()
		if a.settings.WhilePlaying == "minimize" {
			proc(user32, "ShowWindow").Call(a.hwnd, 9) // SW_RESTORE
		}
		if err != nil {
			setText(a.gameStatus, "Status gry: błąd startu.")
			a.setStatus("Nie udało się uruchomić gry.")
			if isNotPreparedError(output) {
				// Prepare przeszło, a play nadal zgłasza brak
				// przygotowania — polski komunikat zamiast surowego dumpu.
				messageBox(a.hwnd, prepareFailureMessage(output),
					"Gra nie wystartowała", mbOK|mbIconWarning)
				return
			}
			detail := output
			if detail == "" {
				detail = err.Error()
			}
			messageBox(a.hwnd,
				"Oficjalny launcher nie uruchomił gry.\n\n"+detail+"\n\n"+
					"Sprawdź zalogowane konto Microsoft z Minecraft Java i kliknij GRAJ jeszcze raz.",
				"Gra nie wystartowała", mbOK|mbIconWarning)
			return
		}
		// Gra ruszyła — baner poprzedniej sesji jest nieaktualny.
		a.prevCrash = false
		if a.crashBanner {
			a.setCrashBannerVisible(false)
		}
		a.settings.LastPlayed = time.Now().Format("2006-01-02 15:04")
		a.settings.LastInstancePlayed = inst.DisplayName()
		a.saveSettings()
		setText(a.lastPlayed, "Ostatnie uruchomienie: "+a.settings.LastPlayed)
		setText(a.gameStatus, "Status gry: uruchomiona.")
		if req.zoomName != "" {
			a.setStatus("Gra uruchomiona. Miłej gry!\nZoom: " + req.zoomName + " (C + kółko myszy).")
		} else {
			a.setStatus("Gra uruchomiona. Miłej gry!")
		}
	})
}

// playWithoutLibraryMods wyłącza włączone mody biblioteki (wybór
// użytkownika po nieudanej budowie), przebudowuje instancję oficjalnym
// CLI i dopiero wtedy gra.
func (a *launcherApp) playWithoutLibraryMods(req playRequest, inst InstanceCandidate,
	cliInstances []CLIInstance) {
	diagWarn("graj", "kontynuacja bez modów biblioteki (wyłączam je i przebudowuję)")
	req.zoomName = ""
	if inst.Path != "" {
		for _, m := range enabledLibraryMods(inst.Path) {
			if err := disableLibraryMod(inst.Path, m); err != nil {
				a.playFailed("Mody biblioteki",
					"Nie udało się wyłączyć moda "+m.Name+": "+err.Error())
				return
			}
		}
	}
	build := runHorizonCLI(req.cli, 20*time.Minute,
		horizonCLIArgs("native-build", map[string]string{
			"instance": inst.CLIArgName(), "version": req.version})...)
	if build.Err != nil {
		if isNoInstanceError(build.Output) {
			a.playFailed("Gra nie wystartowała",
				missingInstanceMessage(inst.CLIArgName(), cliInstances))
			return
		}
		a.playFailed("Gra nie wystartowała", nativeBuildFailureMessage(build.Output))
		return
	}
	req.instanceVersion = true
	a.launchGame(req, inst, false, cliInstances)
}

func (a *launcherApp) signIn() {
	a.cliAsync("Logowanie Microsoft: oficjalny launcher pokaże kod do wpisania na microsoft.com/link…",
		10*time.Minute, horizonCLIArgs("account-sign-in", nil),
		func(output string, err error) {
			if err != nil {
				a.setStatus("Logowanie nie ukończone: " + err.Error())
				setText(a.homeStatus, crlf(output+"\n\n"+err.Error()))
				return
			}
			a.setStatus("Zalogowano. Odświeżam status konta…")
			a.fetchAccountsAndVersions()
		})
}

func (a *launcherApp) accountAction(command string) {
	idx := comboSel(a.homeAccountCombo)
	if idx < 0 || idx >= len(a.accounts) {
		messageBox(a.hwnd, "Brak wybranego konta. Najpierw zaloguj się przyciskiem „Zaloguj się (Microsoft)”.",
			"Konto", mbOK|mbIconInformation)
		return
	}
	account := a.accounts[idx].Name
	if command == "account-sign-out" && !confirmBox(a.hwnd, "Wylogować konto?",
		"Wylogować konto „"+account+"” z oficjalnego launchera Horizona? Tokeny zostaną usunięte z Credential Manager.") {
		return
	}
	a.cliAsync("Wykonuję operację na koncie przez oficjalny launcher…",
		2*time.Minute,
		horizonCLIArgs(command, map[string]string{"account": account}),
		func(output string, err error) {
			if err != nil {
				a.setStatus("Błąd konta: " + err.Error())
				return
			}
			if command == "account-select" {
				a.settings.SelectedAccount = account
				a.saveSettings()
			}
			a.setStatus("Gotowe. Odświeżam status konta…")
			a.fetchAccountsAndVersions()
		})
}

// ---------- Instalacja i aktualizacje ----------

func (a *launcherApp) installHorizon() {
	if !confirmBox(a.hwnd, "Pobrać oficjalny Horizon?",
		"Pobierzę instalator horizon-launcher-setup.exe wyłącznie z oficjalnych wydań horizon-rust/horizon na GitHubie, "+
			"zweryfikuję rozmiar i SHA-256 (jeśli wydanie go podaje), a potem zapytam przed uruchomieniem instalatora.\n\nKontynuować?") {
		return
	}
	destDir := filepath.Join(launcherDataDir(a.env, a.home), "downloads")
	a.runAsync("Szukam oficjalnego instalatora Horizona…", func() (string, error) {
		client := &http.Client{Timeout: 30 * time.Second}
		info, err := findOfficialInstaller(client, "")
		if err != nil {
			return "", err
		}
		path, err := downloadInstaller(
			&http.Client{Timeout: 10 * time.Minute}, info, destDir)
		if err != nil {
			return "", err
		}
		verified := "rozmiar zgodny z wydaniem"
		if info.SHA256 != "" {
			verified += ", SHA-256 zgodne z wydaniem"
		}
		return fmt.Sprintf("%s\n%s (%s, %s)", path, info.Tag, verified, info.ReleasePage), nil
	}, func(msg string, err error) {
		if err != nil {
			a.setStatus("Nie udało się pobrać Horizona: " + err.Error())
			messageBox(a.hwnd, err.Error()+"\n\nMożesz też pobrać ręcznie z "+officialDownloadPage,
				"Pobieranie nieudane", mbOK|mbIconError)
			return
		}
		lines := strings.SplitN(msg, "\n", 2)
		path := lines[0]
		detail := ""
		if len(lines) > 1 {
			detail = lines[1]
		}
		a.setStatus("Pobrano i zweryfikowano instalator: " + detail)
		if confirmBox(a.hwnd, "Uruchomić instalator Horizona?",
			"Pobrano oficjalny instalator:\n"+path+"\n"+detail+
				"\n\nInstalacja jest per-user (bez administratora). Uruchomić teraz?") {
			cmd := exec.Command(path)
			if err := cmd.Start(); err != nil {
				messageBox(a.hwnd, "Nie udało się uruchomić instalatora: "+err.Error(),
					"Błąd", mbOK|mbIconError)
				return
			}
			a.setStatus("Instalator Horizona uruchomiony. Po instalacji wróć tutaj i kliknij „Odśwież status”.")
		}
	})
}

func (a *launcherApp) checkUpdates(announce bool) {
	if a.cli == "" || a.updateCheck {
		return
	}
	a.updateCheck = true
	cli := a.cli
	if announce {
		a.setStatus("Sprawdzam aktualizacje Horizona…")
	}
	guardGo("aktualizacje", func() {
		res := runHorizonCLI(cli, time.Minute, horizonCLIArgs("update-check", nil)...)
		a.postToUI(func(string, error) {
			a.updateCheck = false
			if res.Err != nil {
				if announce {
					a.setStatus("Sprawdzanie aktualizacji: " + res.Err.Error())
				}
				return
			}
			setText(a.installStatus, crlf("Wynik sprawdzania aktualizacji:\n"+res.Output))
			a.setStatus("Sprawdzono aktualizacje Horizona.")
			if announce {
				messageBox(a.hwnd, res.Output, "Aktualizacje Horizona",
					mbOK|mbIconInformation)
			}
		})
	}, func(err error) {
		a.postToUI(func(string, error) { a.updateCheck = false })
	})
}

func (a *launcherApp) cliSimple(label string, timeout time.Duration,
	args []string, success string, refresh bool) {
	a.cliAsync(label, timeout, args, func(output string, err error) {
		if err != nil {
			a.setStatus("Błąd: " + err.Error())
			setText(a.installStatus, crlf(output+"\n\n"+err.Error()))
			messageBox(a.hwnd, err.Error(), "Nie udało się", mbOK|mbIconWarning)
			return
		}
		a.setStatus(success)
		if output != "" {
			setText(a.installStatus, crlf(output))
		}
		if refresh {
			a.refreshAll(true)
		}
	})
}

// ---------- Instancje ----------

func (a *launcherApp) instanceAction(id int) {
	name := strings.TrimSpace(getText(a.instNameEdit))
	idx := listSel(a.instList)
	var selected *InstanceCandidate
	if idx >= 0 && idx < len(a.instances) {
		selected = &a.instances[idx]
	}
	needSelected := func() bool {
		if selected == nil {
			messageBox(a.hwnd, "Zaznacz instancję na liście.", "Instancje",
				mbOK|mbIconInformation)
			return false
		}
		return true
	}
	switch id {
	case idInstRefresh:
		a.refreshAll(false)
		a.setStatus("Odświeżono listę instancji.")
	case idInstPickFolder:
		if folder := pickFolder(a.hwnd, "Wybierz folder instancji Horizona (ten z options.txt)"); folder != "" {
			a.settings.SelectedInstancePath = folder
			a.settings.SelectedInstanceName = filepath.Base(folder)
			a.settings.SelectedInstanceCLI = sanitizeCLIInstanceName(filepath.Base(folder))
			if strings.EqualFold(filepath.Base(folder), "horizon") {
				a.settings.SelectedInstanceName = fakeMainInstanceName
				a.settings.SelectedInstanceCLI = "Horizon"
			}
			a.saveSettings()
			known := false
			for _, inst := range a.instances {
				if inst.Path == folder {
					known = true
				}
			}
			if !known {
				a.instances = append(a.instances, InstanceCandidate{
					Path: folder, Name: a.settings.SelectedInstanceName,
					CLIName: a.settings.SelectedInstanceCLI,
					IsMain:  a.settings.SelectedInstanceCLI == "Horizon",
					Source:  "wybrana ręcznie"})
			}
			a.refreshInstanceControls()
			a.updateHomeStatus()
			a.requestScan()
			a.setStatus("Wybrano instancję: " + a.settings.SelectedInstanceName)
		}
	case idInstSelect:
		if !needSelected() {
			return
		}
		a.settings.SelectedInstancePath = selected.Path
		a.settings.SelectedInstanceName = selected.DisplayName()
		a.settings.SelectedInstanceCLI = selected.CLIArgName()
		a.saveSettings()
		if a.cli != "" {
			a.cliSimple("Ustawiam aktywną instancję w oficjalnym launcherze…",
				time.Minute, horizonCLIArgs("instance-select",
					map[string]string{"instance": selected.CLIArgName()}),
				"Aktywna instancja: "+selected.Name, false)
		} else {
			a.setStatus("Aktywna instancja: " + selected.Name)
		}
		a.refreshInstanceControls()
		a.updateHomeStatus()
		a.modsDirty = true
		a.gameDirty = true
		a.requestScan()
	case idInstOpenFolder:
		if needSelected() {
			openPath(selected.Path)
		}
	case idInstCreate, idInstClone:
		if name == "" {
			messageBox(a.hwnd, "Wpisz nazwę nowej instancji.", "Instancje",
				mbOK|mbIconInformation)
			return
		}
		copyFrom := ""
		if id == idInstClone {
			if !needSelected() {
				return
			}
			copyFrom = selected.CLIArgName()
		}
		if a.cli != "" {
			a.cliSimple("Tworzę instancję przez oficjalny launcher…", 2*time.Minute,
				horizonCLIArgs("instance-create",
					map[string]string{"name": name, "copy": copyFrom}),
				"Utworzono instancję „"+name+"”.", true)
		} else {
			home := horizonHomeDir(a.env, a.home)
			copyPath := ""
			if selected != nil && id == idInstClone {
				copyPath = selected.Path
			}
			a.runAsync("Tworzę instancję lokalnie…", func() (string, error) {
				return createLocalInstance(home, name, copyPath)
			}, func(path string, err error) {
				if err != nil {
					messageBox(a.hwnd, err.Error(), "Instancje", mbOK|mbIconError)
					return
				}
				a.settings.SelectedInstancePath = path
				a.settings.SelectedInstanceName = name
				a.settings.SelectedInstanceCLI = sanitizeCLIInstanceName(name)
				a.saveSettings()
				a.refreshAll(false)
				a.setStatus("Utworzono instancję lokalnie: " + path)
			})
		}
	case idInstRename:
		if !needSelected() {
			return
		}
		if name == "" {
			messageBox(a.hwnd, "Wpisz nową nazwę instancji.", "Instancje",
				mbOK|mbIconInformation)
			return
		}
		if a.cli != "" {
			a.cliSimple("Zmieniam nazwę instancji…", time.Minute,
				horizonCLIArgs("instance-rename", map[string]string{
					"instance": selected.CLIArgName(), "name": name}),
				"Zmieniono nazwę na „"+name+"”.", true)
		} else {
			messageBox(a.hwnd,
				"Zmiana nazwy bez oficjalnego launchera nie jest bezpieczna (nazwy trzyma launcher w instances.json). Zainstaluj Horizon albo zmień nazwę w jego GUI.",
				"Instancje", mbOK|mbIconInformation)
		}
	case idInstDelete:
		if !needSelected() {
			return
		}
		if !confirmBox(a.hwnd, "Usunąć instancję?",
			"Usunąć instancję „"+selected.Name+"” ("+selected.Path+")?\n\n"+
				"Oficjalny launcher przeniesie ją do kosza; tryb lokalny do kopii zapasowej. Światy znikną z listy instancji.") {
			return
		}
		if a.cli != "" {
			a.cliSimple("Usuwam instancję przez oficjalny launcher…", 2*time.Minute,
				horizonCLIArgs("instance-delete",
					map[string]string{"instance": selected.CLIArgName()}),
				"Usunięto instancję „"+selected.Name+"” (kosz).", true)
		} else {
			backupRoot := filepath.Join(launcherDataDir(a.env, a.home), "usuniete-instancje")
			path := selected.Path
			a.runAsync("Przenoszę instancję do kopii zapasowej…", func() (string, error) {
				return deleteLocalInstance(path, backupRoot)
			}, func(backup string, err error) {
				if err != nil {
					messageBox(a.hwnd, err.Error(), "Instancje", mbOK|mbIconError)
					return
				}
				a.refreshAll(false)
				a.setStatus("Instancję przeniesiono do kopii zapasowej: " + backup)
			})
		}
	case idInstExport:
		if !needSelected() {
			return
		}
		outDir := filepath.Join(launcherDataDir(a.env, a.home), "eksporty")
		_ = os.MkdirAll(outDir, 0o755)
		out := filepath.Join(outDir, slugifyInstanceName(selected.Name)+".zip")
		if a.cli != "" {
			a.cliSimple("Eksportuję instancję przez oficjalny launcher…", 5*time.Minute,
				horizonCLIArgs("instance-export", map[string]string{
					"instance": selected.CLIArgName(), "format": "zip", "out": out}),
				"Wyeksportowano do "+out, false)
		} else {
			path := selected.Path
			a.runAsync("Eksportuję instancję…", func() (string, error) {
				return out, exportInstanceZip(path, out)
			}, func(msg string, err error) {
				if err != nil {
					messageBox(a.hwnd, err.Error(), "Eksport", mbOK|mbIconError)
					return
				}
				a.setStatus("Wyeksportowano instancję do " + msg)
				openPath(outDir)
			})
		}
	case idInstImport:
		path := pickFile(a.hwnd, "Importuj instancję / modpack",
			"Instancje i paczki (*.zip;*.mrpack)\x00*.zip;*.mrpack\x00Wszystkie pliki (*.*)\x00*.*\x00")
		if path == "" {
			return
		}
		if a.cli != "" {
			a.cliSimple("Importuję przez oficjalny launcher…", 10*time.Minute,
				horizonCLIArgs("instance-import", map[string]string{"file": path}),
				"Zaimportowano: "+filepath.Base(path), true)
		} else if strings.HasSuffix(strings.ToLower(path), ".zip") {
			home := horizonHomeDir(a.env, a.home)
			a.runAsync("Importuję instancję lokalnie…", func() (string, error) {
				return importInstanceZip(path, home, "")
			}, func(target string, err error) {
				if err != nil {
					messageBox(a.hwnd, err.Error(), "Import", mbOK|mbIconError)
					return
				}
				a.refreshAll(false)
				a.setStatus("Zaimportowano instancję lokalnie: " + target)
			})
		} else {
			messageBox(a.hwnd,
				"Bez oficjalnego launchera Horizona .mrpack nie utworzy nowej instancji. "+
					"Możliwą część paczki (osadzone mody, resourcepacki, configi) zainstalujesz "+
					"do aktywnej instancji w sekcji „Mody i paczki” — tam też zobaczysz raport mod po modzie.",
				"Import", mbOK|mbIconInformation)
		}
	}
}

// ---------- Wersje ----------

func (a *launcherApp) versionAction(id int) {
	idx := listSel(a.verList)
	selected := ""
	if idx >= 0 && idx < len(a.versions) {
		selected = a.versions[idx]
	}
	switch id {
	case idVerRefreshInst, idVerRefreshAvail:
		command := "versions-installed"
		label := "Pobieram zainstalowane buildy…"
		if id == idVerRefreshAvail {
			command = "versions"
			label = "Pobieram listę dostępnych buildów (internet)…"
		}
		a.cliAsync(label, 2*time.Minute, horizonCLIArgs(command, nil),
			func(output string, err error) {
				if err != nil {
					a.setStatus("Błąd wersji: " + err.Error())
					return
				}
				a.versions = parseVersions(output)
				a.refreshAccountVersionControls()
				setText(a.verInfo, crlf(output))
				a.setStatus(fmt.Sprintf("Znaleziono buildów: %d.", len(a.versions)))
			})
	case idVerInstall:
		tag := selected
		if tag == "" {
			tag = "latest"
		}
		if !confirmBox(a.hwnd, "Zainstalować build?",
			"Oficjalny launcher pobierze i zweryfikuje build „"+tag+"” (podpisane wydanie). Kontynuować?") {
			return
		}
		a.cliSimple("Instaluję build "+tag+" przez oficjalny launcher…",
			15*time.Minute, horizonCLIArgs("install", map[string]string{"tag": tag}),
			"Zainstalowano build "+tag+".", true)
	case idVerRemove:
		if selected == "" {
			messageBox(a.hwnd, "Zaznacz build na liście.", "Wersje", mbOK|mbIconInformation)
			return
		}
		if !confirmBox(a.hwnd, "Usunąć build?",
			"Usunąć zainstalowany build „"+selected+"”? Światy i instancje zostaną.") {
			return
		}
		a.cliSimple("Usuwam build "+selected+"…", 5*time.Minute,
			horizonCLIArgs("remove-version", map[string]string{"tag": selected}),
			"Usunięto build "+selected+".", true)
	case idVerSetInstance:
		inst, ok := a.selectedInstance()
		if !ok {
			messageBox(a.hwnd, "Brak aktywnej instancji.", "Wersje", mbOK|mbIconInformation)
			return
		}
		version := selected
		if version == "" {
			version = "latest"
		}
		a.settings.SelectedVersion = version
		if version == "latest" {
			a.settings.SelectedVersion = ""
		}
		a.saveSettings()
		a.cliSimple("Przypinam build do instancji…", time.Minute,
			horizonCLIArgs("instance-version", map[string]string{
				"instance": inst.CLIArgName(), "version": version}),
			"Instancja „"+inst.Name+"” gra na buildzie: "+version, false)
		a.refreshAccountVersionControls()
		a.updateHomeStatus()
	case idVerPrepare:
		params := map[string]string{}
		if selected != "" {
			params["version"] = selected
		}
		a.cliSimple("Przygotowuję zasoby gry z Twojej kopii Minecrafta…",
			15*time.Minute, horizonCLIArgs("prepare", params),
			"Przygotowano zasoby gry.", true)
	}
}

// ---------- Mody i paczki ----------

func (a *launcherApp) analyzePath(path string) {
	a.currentFile = path
	a.packKind = ""
	setText(a.modFileEdit, path)
	a.setStatus("Analizuję plik…")
	a.runAsync("Analizuję plik (offline)…", func() (string, error) {
		if strings.HasSuffix(strings.ToLower(path), ".zip") &&
			!zipHasModpackMarkers(path) {
			// Pojedynczy resource/shader/data pack — osobny przepływ.
			// .zip z modami idzie do raportu modpacka mod po modzie.
			if kind := detectPackKind(path); kind != "" {
				return "pack:" + kind, nil
			}
		}
		analysis, err := analyzeFile(path)
		if err != nil {
			return "", err
		}
		a.analysis = analysis
		return analysis.VerdictLabel, nil
	}, func(msg string, err error) {
		if err != nil {
			setText(a.modVerdict, "BŁĄD ANALIZY")
			setText(a.modReport, crlf(err.Error()))
			a.analysis = nil
			return
		}
		if strings.HasPrefix(msg, "pack:") {
			kind := strings.TrimPrefix(msg, "pack:")
			a.packKind = kind
			a.analysis = nil
			kindPL := map[string]string{"resource": "resource pack",
				"shader": "shader pack", "datapack": "data pack"}[kind]
			setText(a.modVerdict, "WYKRYTO PACZKĘ — "+kindPL+": "+filepath.Base(path))
			suffix := "."
			if kind == "datapack" {
				suffix = " (wybrany świat poniżej)."
			}
			setText(a.modReport, crlf("Plik rozpoznano jako "+kindPL+".\n"+
				"Kliknij „Zainstaluj”, aby dodać go do aktywnej instancji"+suffix))
			a.setStatus("Wykryto paczkę: " + kindPL + ".")
			return
		}
		setText(a.modVerdict, a.analysis.VerdictLabel+" — "+a.analysis.Title)
		setText(a.modReport, crlf(a.analysis.ReportText))
		a.setStatus("Analiza gotowa: " + a.analysis.VerdictLabel)
	})
}

func (a *launcherApp) installCurrentFile() {
	inst, ok := a.selectedInstance()
	if !ok {
		messageBox(a.hwnd, "Brak aktywnej instancji.", "Mody", mbOK|mbIconInformation)
		return
	}
	if a.currentFile == "" {
		messageBox(a.hwnd, "Najpierw wybierz plik moda albo paczki.", "Mody",
			mbOK|mbIconInformation)
		return
	}
	// Paczka zip: resource/shader/data.
	if a.packKind != "" {
		kind := a.packKind
		path := a.currentFile
		a.runAsync("Instaluję paczkę…", func() (string, error) {
			if kind == "datapack" {
				if len(a.worlds) == 0 {
					return "", fmt.Errorf("Brak świata dla data packa — utwórz świat w grze albo wybierz inną instancję.")
				}
				idx := 0
				// comboSel wołamy na GUI przed async — tu używamy pierwszego świata,
				// jeśli GUI nie przekazało wyboru; właściwy wybór ustawia akcja poniżej.
				_ = idx
				return addWorldDatapack(inst.Path, a.worlds[0], path)
			}
			return addLocalPack(inst.Path, kind, path)
		}, func(msg string, err error) {
			if err != nil {
				messageBox(a.hwnd, err.Error(), "Paczka", mbOK|mbIconError)
				return
			}
			a.setStatus("Zainstalowano paczkę: " + msg)
			a.refreshModsAndPacks()
		})
		return
	}
	if a.analysis == nil {
		messageBox(a.hwnd, "Poczekaj na zakończenie analizy pliku.", "Mody",
			mbOK|mbIconInformation)
		return
	}
	analysis := a.analysis
	if analysis.Kind == "jar" && analysis.Verdict == "czesciowo" {
		if !confirmBox(a.hwnd, "Mod zadziała częściowo",
			"„"+analysis.Jar.Name+"” zadziała tylko częściowo: przeniesiemy dane i assety, ale kod Java nie wykona się w Horizonie. Zainstalować mimo to?") {
			return
		}
	}
	if analysis.NeedsNativeConfirm {
		name := analysis.Title
		if analysis.Hmod != nil {
			name = analysis.Hmod.Name
		}
		if !confirmBox(a.hwnd, "Mod natywny — wymagane potwierdzenie",
			"„"+name+"” zawiera mod NATYWNY (kod Rust kompilowany na Twoim komputerze, bez piaskownicy). Instaluj tylko od zaufanych autorów. Zainstalować?") {
			return
		}
	}
	if analysis.Pack != nil && analysis.Pack.Downloadable > 0 && a.cli != "" {
		if !confirmBox(a.hwnd, "Import modpacka",
			"Paczka „"+analysis.Pack.Name+"”: "+analysis.Pack.SummaryLine()+
				". Pozycje tylko z manifestu pobierze i skonwertuje oficjalne CLI Horizona (może wymagać internetu). Kontynuować?") {
			return
		}
	} else if analysis.Pack != nil &&
		(analysis.Pack.count("czesciowo") > 0 || analysis.Pack.count("wymaga_portu") > 0) {
		if !confirmBox(a.hwnd, "Modpack zadziała częściowo",
			"Paczka „"+analysis.Pack.Name+"”: "+analysis.Pack.SummaryLine()+
				". Zainstalujemy to, co się da (dane/assety, resourcepacki, configi); kod Java modów wymagających portu nie zadziała. Kontynuować?") {
			return
		}
	}
	force := isChecked(a.modForceCheck)
	path, cli := a.currentFile, a.cli
	a.runAsync("Instaluję… (konwersja raz, wynik w cache — gra nie traci FPS)",
		func() (string, error) {
			outcome := installFile(inst.Path, path,
				func(title, body string) bool { return true }, force, cli, nil)
			if outcome.Status == "zainstalowano" {
				return outcome.Message + "\n" + outcome.Details, nil
			}
			return outcome.Message + "\n" + outcome.Details,
				fmt.Errorf("%s", outcome.Message)
		}, func(msg string, err error) {
			setText(a.modReport, crlf(msg))
			if err != nil {
				a.setStatus("Nie zainstalowano: " + err.Error())
				messageBox(a.hwnd, err.Error(), "Mody", mbOK|mbIconWarning)
				return
			}
			a.setStatus(strings.SplitN(msg, "\n", 2)[0])
			a.refreshModsAndPacks()
			a.updateHomeStatus()
		})
}

func (a *launcherApp) modsAction(id int) {
	inst, _ := a.selectedInstance()
	switch id {
	case idModPickFile:
		if path := pickFile(a.hwnd, "Wybierz mod / modpack / paczkę",
			"Mody i paczki (*.jar;*.mrpack;*.hmod;*.zip;*.hshader)\x00*.jar;*.mrpack;*.hmod;*.zip;*.hshader\x00Wszystkie pliki (*.*)\x00*.*\x00"); path != "" {
			a.analyzePath(path)
		}
	case idModInstall:
		// Dla data packa respektuj wybrany świat: podmieniamy listę światów
		// tak, aby wybrany był pierwszy (logika instalacji bierze worlds[0]).
		if a.packKind == "datapack" && len(a.worlds) > 0 {
			idx := comboSel(a.worldCombo)
			if idx > 0 && idx < len(a.worlds) {
				a.worlds[0], a.worlds[idx] = a.worlds[idx], a.worlds[0]
			}
		}
		a.installCurrentFile()
	case idModEnable, idModDisable:
		idx := listSel(a.modsList)
		if idx < 0 || idx >= len(a.mods) {
			messageBox(a.hwnd, "Zaznacz mod na liście.", "Mody", mbOK|mbIconInformation)
			return
		}
		msg, err := toggleMod(inst.Path, a.mods[idx].ID, id == idModEnable)
		if err != nil {
			messageBox(a.hwnd, err.Error(), "Mody", mbOK|mbIconError)
			return
		}
		a.setStatus(msg)
		a.refreshModsAndPacks()
	case idModsRefresh, idPacksRefresh:
		a.refreshModsAndPacks()
		a.setStatus("Odświeżono mody i paczki.")
	case idModSearch:
		text := strings.TrimSpace(getText(a.modSearchEdit))
		a.cliAsync("Szukam w rejestrze Horizona / Modrinth…", 2*time.Minute,
			horizonCLIArgs("mods-search", map[string]string{
				"text": text, "instance": inst.CLIArgName()}),
			func(output string, err error) {
				if err != nil {
					a.setStatus("Wyszukiwanie: " + err.Error())
					return
				}
				setText(a.modReport, crlf(output))
				a.setStatus("Wyniki wyszukiwania w raporcie. Wpisz id/slug projektu i kliknij „Zainstaluj projekt”.")
			})
	case idModInstallProj:
		project := strings.TrimSpace(getText(a.modSearchEdit))
		if project == "" {
			messageBox(a.hwnd, "Wpisz id albo slug projektu (np. z wyników wyszukiwania).",
				"Mody", mbOK|mbIconInformation)
			return
		}
		if !confirmBox(a.hwnd, "Zainstalować projekt?",
			"Oficjalny launcher zainstaluje „"+project+"” wraz z zależnościami (sumy kontrolne weryfikowane). Mody Java zostaną przeniesione w zakresie danych/assetów. Kontynuować?") {
			return
		}
		a.cliSimple("Instaluję projekt "+project+"…", 10*time.Minute,
			horizonCLIArgs("mods-install", map[string]string{
				"project": project, "instance": inst.CLIArgName()}),
			"Zainstalowano projekt "+project+".", true)
	case idModsUpdateCheck:
		a.cliAsync("Sprawdzam aktualizacje modów…", 2*time.Minute,
			horizonCLIArgs("mods-update-check", map[string]string{"instance": inst.CLIArgName()}),
			func(output string, err error) {
				if err != nil {
					a.setStatus("Aktualizacje modów: " + err.Error())
					return
				}
				setText(a.modReport, crlf(output))
				a.setStatus("Sprawdzono aktualizacje modów.")
			})
	case idModsUpdate:
		if !confirmBox(a.hwnd, "Aktualizować mody?",
			"Oficjalny launcher zaktualizuje mody zainstalowane z rejestru/Modrinth w aktywnej instancji. Kontynuować?") {
			return
		}
		a.cliSimple("Aktualizuję mody…", 10*time.Minute,
			horizonCLIArgs("mods-update", map[string]string{"instance": inst.CLIArgName()}),
			"Mody zaktualizowane.", true)
	case idPackAdd:
		path := pickFile(a.hwnd, "Wybierz paczkę (resource/shader/data)",
			"Paczki (*.zip;*.hshader)\x00*.zip;*.hshader\x00Wszystkie pliki (*.*)\x00*.*\x00")
		if path != "" {
			a.analyzePath(path)
		}
	case idPackOn, idPackOff, idPackRemove:
		idx := listSel(a.packsList)
		if idx < 0 || idx >= len(a.packs) {
			messageBox(a.hwnd, "Zaznacz paczkę na liście.", "Paczki", mbOK|mbIconInformation)
			return
		}
		pack := a.packs[idx]
		if id == idPackRemove && !confirmBox(a.hwnd, "Usunąć paczkę?",
			"Usunąć paczkę „"+pack.Name+"”? Zostanie przeniesiona do kopii zapasowej / kosza.") {
			return
		}
		if a.cli != "" {
			command := map[int]string{idPackOn: "packs-on", idPackOff: "packs-off",
				idPackRemove: "packs-remove"}[id]
			a.cliSimple("Zmieniam paczkę przez oficjalny launcher…", time.Minute,
				horizonCLIArgs(command, map[string]string{
					"pack": pack.Name, "kind": pack.Kind, "instance": inst.CLIArgName()}),
				"Gotowe: "+pack.Name, false)
			a.refreshModsAndPacks()
		} else if id == idPackRemove {
			if _, err := removeLocalPack(inst.Path, pack.Path); err != nil {
				messageBox(a.hwnd, err.Error(), "Paczki", mbOK|mbIconError)
				return
			}
			a.refreshModsAndPacks()
			a.setStatus("Paczka przeniesiona do kopii zapasowej.")
		} else {
			messageBox(a.hwnd,
				"Włączanie/wyłączanie paczek wymaga oficjalnego launchera (wybór paczek trzyma gra/launcher). Zainstaluj Horizon w sekcji Instalacja.",
				"Paczki", mbOK|mbIconInformation)
		}
	case idDatapackAdd:
		path := pickFile(a.hwnd, "Wybierz data pack (.zip)",
			"Data packi (*.zip)\x00*.zip\x00Wszystkie pliki (*.*)\x00*.*\x00")
		if path != "" {
			a.packKind = "datapack"
			a.currentFile = path
			setText(a.modFileEdit, path)
			setText(a.modVerdict, "DATA PACK — "+filepath.Base(path))
			a.installCurrentFile()
		}
	case idDatapackRemove:
		idx := listSel(a.datapacksList)
		if idx < 0 || idx >= len(a.datapacks) {
			messageBox(a.hwnd, "Zaznacz data pack na liście.", "Data packi",
				mbOK|mbIconInformation)
			return
		}
		pack := a.datapacks[idx]
		if !confirmBox(a.hwnd, "Usunąć data pack?",
			"Usunąć „"+pack.Name+"” ze świata? Plik trafi do kopii zapasowej.") {
			return
		}
		if _, err := removeLocalPack(inst.Path, pack.Path); err != nil {
			messageBox(a.hwnd, err.Error(), "Data packi", mbOK|mbIconError)
			return
		}
		a.refreshModsAndPacks()
		a.setStatus("Data pack przeniesiony do kopii zapasowej.")
	}
}

// ---------- Ustawienia gry ----------

func (a *launcherApp) applyPresetByIndex(idx int) {
	inst, ok := a.selectedInstance()
	if !ok || idx < 0 || idx >= len(presets) {
		messageBox(a.hwnd, "Brak aktywnej instancji albo presetu.", "Ustawienia gry",
			mbOK|mbIconInformation)
		return
	}
	preset := presets[idx]
	outcome := applyPresetGUI(inst.Path, preset.Key)
	a.setStatus(outcome.Message)
	a.settings.Preset = preset.Key
	a.saveSettings()
	a.refreshPresetControls()
	a.refreshGameSettings()
	a.updateHomeStatus()
	if outcome.Status != "zainstalowano" {
		messageBox(a.hwnd, outcome.Message, "Preset", mbOK|mbIconWarning)
	}
}

// installInfiniteZoomAsync instaluje/włącza InfiniteZoom z Biblioteki
// (tylko na wyraźne kliknięcie użytkownika — GRAJ zooma nie włącza),
// zapisuje jego config i buduje mody oficjalnym CLI w tle.
func (a *launcherApp) installInfiniteZoomAsync(inst InstanceCandidate) {
	cli := a.cli
	cfg := infiniteZoomConfig{
		LimitEnabled: a.settings.InfiniteZoomMax > 0,
		MaxZoom:      a.settings.InfiniteZoomMax,
		CameraDolly:  !a.settings.InfiniteZoomNoCameraDolly,
	}
	baseVersion := a.settings.SelectedVersion
	a.runAsync("Instaluję InfiniteZoom z Biblioteki…", func() (string, error) {
		iz, _ := libraryModByID("infinitezoom")
		conflict, err := installLibraryMod(inst.Path, iz)
		if err != nil {
			return "", err
		}
		if err := writeInfiniteZoomConfig(inst.Path, cfg); err != nil {
			return "", err
		}
		msg := "InfiniteZoom zainstalowany i włączony (" + cfg.label() +
			"). W grze przytrzymaj C i kręć kółkiem myszy."
		if conflict != "" {
			msg += " " + conflict
		}
		if cli == "" {
			return msg + " Zbuduje go oficjalny Horizon przy GRAJ.", nil
		}
		build := runHorizonCLI(cli, 20*time.Minute,
			horizonCLIArgs("native-build", map[string]string{
				"instance": inst.CLIArgName(), "version": baseVersion})...)
		if build.Err != nil || modsLeftOut(build.Output) {
			err := build.Err
			if err == nil {
				err = errModsLeftOut
			}
			return nativeBuildFailureMessage(build.Output), err
		}
		return msg, nil
	}, func(msg string, err error) {
		a.refreshGameSettings()
		a.modsDirty = true
		if err != nil {
			a.setStatus("Budowa InfiniteZoom nie powiodła się.")
			messageBox(a.hwnd, msg+"\n\nGra uruchomi się normalnie przyciskiem GRAJ.",
				"InfiniteZoom", mbOK|mbIconError)
			return
		}
		a.setStatus(msg)
	})
}

// applyZoomSetting zapisuje config InfiniteZoom (0 = bez limitu,
// domyślnie) do config/infinitezoom-client.toml aktywnej instancji.
// Nie instaluje ani nie włącza zooma — to robi osobny przycisk.
// Błędna wartość z pola nie zmienia poprzedniego ustawienia.
func (a *launcherApp) applyZoomSetting(value int) {
	if value != 0 && (value < 2 || value > 1_000_000_000) {
		messageBox(a.hwnd, "Opcjonalny limit musi być liczbą od 2× w górę albo „bez limitu”.",
			"InfiniteZoom", mbOK|mbIconWarning)
		return
	}
	a.settings.InfiniteZoomMax = value
	if a.zoomDollyCheck != 0 {
		a.settings.InfiniteZoomNoCameraDolly = !isChecked(a.zoomDollyCheck)
	}
	a.saveSettings()
	if a.zoomMaxEdit != 0 {
		setText(a.zoomMaxEdit, zoomMaxEditText(value))
	}
	inst, ok := a.selectedInstance()
	if !ok || inst.Path == "" {
		a.setStatus("Zapisano config InfiniteZoom: " + zoomMaxLabel(value) +
			". Do instancji trafi po jej wybraniu.")
		return
	}
	cfg := infiniteZoomConfig{
		LimitEnabled: value > 0, MaxZoom: value,
		CameraDolly: !a.settings.InfiniteZoomNoCameraDolly,
	}
	if err := writeInfiniteZoomConfig(inst.Path, cfg); err != nil {
		messageBox(a.hwnd, err.Error(), "InfiniteZoom", mbOK|mbIconError)
		return
	}
	a.setStatus("Zapisano config InfiniteZoom: " + cfg.label() +
		" (config/infinitezoom-client.toml). Sam zoom włączysz w Bibliotece modów.")
	a.refreshGameSettings()
}

func (a *launcherApp) gameSettingsAction(id int) {
	inst, ok := a.selectedInstance()
	switch id {
	case idGameApplyPreset:
		a.applyPresetByIndex(comboSel(a.gamePresetCombo))
	case idGameApplyCustom:
		if !ok {
			return
		}
		render, err := strconv.Atoi(strings.TrimSpace(getText(a.renderEdit)))
		if err != nil {
			messageBox(a.hwnd, "Render distance musi być liczbą chunków (2–64).",
				"Ustawienia gry", mbOK|mbIconWarning)
			return
		}
		lodOptions := []int{0, 64, 128, 256, 512, 1024}
		lod := 256
		if idx := comboSel(a.lodCombo); idx >= 0 && idx < len(lodOptions) {
			lod = lodOptions[idx]
		}
		if err := applyCustomView(inst.Path, render, lod); err != nil {
			messageBox(a.hwnd, err.Error(), "Ustawienia gry", mbOK|mbIconError)
			return
		}
		a.setStatus(fmt.Sprintf("Zapisano render %d, LOD %d (z kopią zapasową). Uruchom grę ponownie.", render, lod))
		a.refreshGameSettings()
		a.updateHomeStatus()
	case idBackupRestore:
		if !ok {
			return
		}
		idx := listSel(a.backupsList)
		if idx < 0 || idx >= len(a.backups) {
			messageBox(a.hwnd, "Zaznacz kopię zapasową na liście.", "Kopie",
				mbOK|mbIconInformation)
			return
		}
		if !confirmBox(a.hwnd, "Przywrócić konfigurację?",
			"Przywrócić ustawienia z kopii „"+a.backups[idx]+"”? Bieżące ustawienia najpierw skopiuję, więc da się wrócić.") {
			return
		}
		if err := restoreConfigBackup(inst.Path, a.backups[idx]); err != nil {
			messageBox(a.hwnd, err.Error(), "Kopie", mbOK|mbIconError)
			return
		}
		a.setStatus("Przywrócono konfigurację z kopii " + a.backups[idx] + ".")
		a.refreshGameSettings()
		a.updateHomeStatus()
	case idGameZoomApply:
		value, err := parseZoomMax(getText(a.zoomMaxEdit))
		if err != nil {
			messageBox(a.hwnd, err.Error(), "InfiniteZoom", mbOK|mbIconWarning)
			return
		}
		a.applyZoomSetting(value)
	case idGameZoomPreset0, idGameZoomPreset0 + 1, idGameZoomPreset0 + 2,
		idGameZoomPreset0 + 3, idGameZoomPreset0 + 4, idGameZoomPreset0 + 5,
		idGameZoomPreset0 + 6:
		idx := id - idGameZoomPreset0
		if idx >= 0 && idx < len(zoomMaxPresets) {
			a.applyZoomSetting(zoomMaxPresets[idx])
		}
	case idGameZoomInstall:
		if !ok {
			messageBox(a.hwnd, "Brak aktywnej instancji.", "InfiniteZoom", mbOK|mbIconInformation)
			return
		}
		if !a.confirmNativeCodeTrust() {
			a.setStatus("Nie wyrażono zgody na zbudowanie InfiniteZoom.")
			return
		}
		a.installInfiniteZoomAsync(inst)
	case idGameRefresh:
		a.refreshGameSettings()
		a.setStatus("Odświeżono ustawienia gry.")
	}
}

// ---------- Serwery ----------

// refreshServers pobiera listy sekwencyjnie w tle, z cache 30 s i bez
// blokowania GRAJ (nie używa busy/runAsync). Błąd zachowuje stare listy.
func (a *launcherApp) refreshServers(announce bool) {
	if a.srvList == 0 {
		return
	}
	inst, _ := a.selectedInstance()
	if a.cli == "" {
		a.servers = a.settings.LocalServers
		a.hosted = nil
		a.fillServerLists()
		return
	}
	if a.serversGate.ttl == 0 {
		a.serversGate.ttl = 30 * time.Second
	}
	if !a.serversGate.begin(time.Now(), false, announce) {
		a.fillServerLists()
		return
	}
	cli := a.cli
	instName := inst.CLIArgName()
	guardGo("serwery:lista", func() {
		mp := runHorizonCLI(cli, 20*time.Second, horizonCLIArgs("multiplayer-list",
			map[string]string{"instance": instName})...)
		hosted := runHorizonCLI(cli, 20*time.Second, horizonCLIArgs("servers-list", nil)...)
		a.postToUI(func(string, error) {
			if mp.Err == nil {
				a.servers = nil
				for _, line := range parseNameList(mp.Output) {
					a.servers = append(a.servers, Server{Name: line, Address: line})
				}
			}
			if hosted.Err == nil {
				a.hosted = parseNameList(hosted.Output)
			}
			a.fillServerLists()
			if announce {
				a.setStatus("Odświeżono listy serwerów.")
			}
			if again, _ := a.serversGate.finish(time.Now()); again {
				a.refreshServers(announce)
			}
		})
	}, func(err error) {
		a.postToUI(func(string, error) { a.serversGate.finish(time.Now()) })
	})
}

func (a *launcherApp) fillServerLists() {
	var labels []string
	for _, s := range a.servers {
		if s.Name != "" && s.Name != s.Address {
			labels = append(labels, s.Name+" — "+s.Address)
		} else {
			labels = append(labels, s.Address)
		}
	}
	if len(labels) == 0 {
		labels = []string{"(brak serwerów — dodaj poniżej)"}
	}
	fillList(a.srvList, labels)
	hosted := a.hosted
	if len(hosted) == 0 {
		hosted = []string{"(brak serwerów dedykowanych)"}
	}
	fillList(a.hostedList, hosted)
}

func (a *launcherApp) serversAction(id int) {
	inst, _ := a.selectedInstance()
	switch id {
	case idSrvRefresh, idHostedRefresh:
		a.refreshServers(true)
	case idSrvAdd:
		name := strings.TrimSpace(getText(a.srvNameEdit))
		address := strings.TrimSpace(getText(a.srvAddrEdit))
		if address == "" {
			messageBox(a.hwnd, "Wpisz adres serwera (host albo host:port).",
				"Serwery", mbOK|mbIconInformation)
			return
		}
		if a.cli != "" {
			a.cliSimple("Dodaję serwer do listy multiplayer…", time.Minute,
				horizonCLIArgs("multiplayer-add", map[string]string{
					"address": address, "name": name, "instance": inst.CLIArgName()}),
				"Dodano serwer "+address+".", false)
			a.refreshServers(false)
		} else {
			a.settings.LocalServers = append(a.settings.LocalServers,
				Server{Name: name, Address: address})
			a.saveSettings()
			a.refreshServers(false)
			a.setStatus("Dodano serwer do lokalnej listy (bez Horizona lista gry jest niedostępna).")
		}
	case idSrvRemove:
		idx := listSel(a.srvList)
		if idx < 0 || idx >= len(a.servers) {
			messageBox(a.hwnd, "Zaznacz serwer na liście.", "Serwery", mbOK|mbIconInformation)
			return
		}
		server := a.servers[idx]
		if !confirmBox(a.hwnd, "Usunąć serwer?",
			"Usunąć „"+server.Address+"” z listy multiplayer?") {
			return
		}
		if a.cli != "" {
			a.cliSimple("Usuwam serwer…", time.Minute,
				horizonCLIArgs("multiplayer-remove", map[string]string{
					"server": server.Address, "instance": inst.CLIArgName()}),
				"Usunięto serwer.", false)
			a.refreshServers(false)
		} else {
			a.settings.LocalServers = append(
				a.settings.LocalServers[:idx], a.settings.LocalServers[idx+1:]...)
			a.saveSettings()
			a.refreshServers(false)
		}
	case idSrvJoin:
		idx := listSel(a.srvList)
		address := strings.TrimSpace(getText(a.srvAddrEdit))
		if idx >= 0 && idx < len(a.servers) {
			address = a.servers[idx].Address
		}
		if address == "" {
			messageBox(a.hwnd, "Zaznacz serwer albo wpisz adres.", "Serwery",
				mbOK|mbIconInformation)
			return
		}
		a.play(address, "")
	case idHostedCreate:
		name := strings.TrimSpace(getText(a.hostedNameEdit))
		if !confirmBox(a.hwnd, "Utworzyć serwer dedykowany?",
			"Oficjalny launcher utworzy serwer Horizon (domyślnie: survival, normalny, 10 graczy, tylko znajomi).\n\n"+
				"Tworząc serwer, akceptujesz EULA Minecrafta (https://aka.ms/MinecraftEULA). Kontynuować?") {
			return
		}
		a.cliSimple("Tworzę serwer dedykowany…", 10*time.Minute,
			horizonCLIArgs("servers-create", map[string]string{"name": name}),
			"Utworzono serwer. Odświeżam listę…", false)
		a.refreshServers(false)
	case idHostedStart, idHostedStop, idHostedStatus, idHostedLogs:
		idx := listSel(a.hostedList)
		if idx < 0 || idx >= len(a.hosted) {
			messageBox(a.hwnd, "Zaznacz serwer dedykowany na liście.", "Serwery",
				mbOK|mbIconInformation)
			return
		}
		command := map[int]string{idHostedStart: "start", idHostedStop: "stop",
			idHostedStatus: "status", idHostedLogs: "logs"}[id]
		server := a.hosted[idx]
		a.cliAsync("Serwer „"+server+"”: "+command+"…", 5*time.Minute,
			horizonCLIArgs("servers-run", map[string]string{
				"server": server, "command": command}),
			func(output string, err error) {
				if err != nil {
					setText(a.srvInfo, crlf(output+"\n\n"+err.Error()))
					a.setStatus("Serwer: " + err.Error())
					return
				}
				setText(a.srvInfo, crlf(output))
				a.setStatus("Serwer „" + server + "”: " + command + " — gotowe.")
			})
	case idHostedForget:
		idx := listSel(a.hostedList)
		if idx < 0 || idx >= len(a.hosted) {
			messageBox(a.hwnd, "Zaznacz serwer dedykowany na liście.", "Serwery",
				mbOK|mbIconInformation)
			return
		}
		server := a.hosted[idx]
		if !confirmBox(a.hwnd, "Zapomnieć serwer?",
			"Usunąć „"+server+"” z listy serwerów? Folder serwera zostanie na dysku.") {
			return
		}
		a.cliSimple("Usuwam serwer z listy…", time.Minute,
			horizonCLIArgs("servers-forget", map[string]string{"server": server}),
			"Zapomniano serwer (folder został).", false)
		a.refreshServers(false)
	}
}

// ---------- Logi i diagnostyka ----------

func (a *launcherApp) logsAction(id int) {
	inst, _ := a.selectedInstance()
	switch id {
	case idLogOwn:
		a.refreshOwnLog()
		a.setStatus("Log tego launchera (ostatnie 200 wpisów).")
	case idLogReportCopy:
		status := a.diagnosticStatus()
		guardGo("raport:budowa", func() {
			report := buildDiagnosticReport(status)
			a.postToUI(func(string, error) {
				setText(a.logEdit, crlf(report))
				if copyToClipboard(report) {
					a.setStatus("Skopiowano raport diagnostyczny — wklej go w czacie.")
					diagInfo("raport", "raport skopiowany do schowka (%d znaków)", len(report))
				} else {
					a.setStatus("Nie udało się skopiować raportu — użyj „Zapisz raport”.")
				}
			})
		}, nil)
	case idLogReportSave:
		status := a.diagnosticStatus()
		a.runAsync("Zapisuję raport diagnostyczny…", func() (string, error) {
			return saveDiagnosticReport(status)
		}, func(msg string, err error) {
			if err != nil {
				a.setStatus("Nie udało się zapisać raportu: " + err.Error())
				messageBox(a.hwnd, err.Error(), "Raport diagnostyczny", mbOK|mbIconError)
				return
			}
			setText(a.logEdit, crlf("Zapisano raport diagnostyczny:\n"+msg+
				"\n\nWyślij ten plik .txt w czacie (jako załącznik), a będzie wiadomo, na którym etapie wystąpił błąd."))
			a.setStatus("Zapisano raport: " + msg)
			openPath(filepath.Dir(msg))
		})
	case idLogOpenOwnDir:
		dir := diagLogsDir(launcherDataDir(a.env, a.home))
		_ = os.MkdirAll(dir, 0o755)
		diagInfo("logi", "otwarto folder logów: %s", dir)
		openPath(dir)
	case idLogClear:
		if confirmBox(a.hwnd, "Wyczyścić logi?",
			"Usunąć stare pliki logu tego launchera? Bieżący log zacznie się od znacznika czyszczenia. Raporty diagnostyczne zostaną.") {
			if err := clearDiagLogs(); err != nil {
				a.setStatus("Nie udało się wyczyścić logów: " + err.Error())
			} else {
				a.setStatus("Logi wyczyszczone.")
				a.refreshOwnLog()
			}
		}
	case idLogGame:
		if a.cli != "" {
			a.cliAsync("Pobieram log gry…", time.Minute,
				horizonCLIArgs("logs", map[string]string{
					"lines": "300", "instance": inst.CLIArgName()}),
				func(output string, err error) {
					if err != nil {
						a.showLocalLog(filepath.Join(inst.Path, "logs", "latest.log"))
						return
					}
					setText(a.logEdit, crlf(output))
					a.setStatus("Log gry (ostatnie 300 linii).")
				})
		} else {
			a.showLocalLog(filepath.Join(inst.Path, "logs", "latest.log"))
		}
	case idLogLauncher:
		if a.cli != "" {
			a.cliAsync("Pobieram log launchera…", time.Minute,
				horizonCLIArgs("logs-launcher", map[string]string{"lines": "300"}),
				func(output string, err error) {
					if err != nil {
						a.showLocalLog(launcherLogPath(a.env, a.home))
						return
					}
					setText(a.logEdit, crlf(output))
					a.setStatus("Log oficjalnego launchera.")
				})
		} else {
			a.showLocalLog(launcherLogPath(a.env, a.home))
		}
	case idLogCrash:
		crash := newestCrashReport(inst.Path)
		if crash == "" {
			setText(a.logEdit, "Brak raportów crasha dla aktywnej instancji. Dobra wiadomość!")
			a.setStatus("Brak raportów crasha.")
			return
		}
		a.showLocalLog(crash)
	case idLogCopy:
		if copyToClipboard(getText(a.logEdit)) {
			a.setStatus("Skopiowano log do schowka.")
		} else {
			a.setStatus("Nie udało się skopiować logu.")
		}
	case idLogOpenDir:
		dir := diagLogsDir(launcherDataDir(a.env, a.home))
		_ = os.MkdirAll(dir, 0o755)
		openPath(dir)
	case idSelfTest:
		a.runAsync("Uruchamiam autotest launchera…", func() (string, error) {
			report, err := runLauncherSelfTest()
			modsReport, modsErr := runSelfTest()
			combined := report + "\n\n" + modsReport
			if err != nil {
				return combined, err
			}
			return combined, modsErr
		}, func(msg string, err error) {
			setText(a.logEdit, crlf(msg))
			if err != nil {
				a.setStatus("Autotest: BŁĄD — szczegóły w logu.")
			} else {
				a.setStatus("Autotest launchera zakończony powodzeniem.")
			}
		})
	case idBenchmark:
		openBenchmarkWindow(a.hwnd)
	case idSystemInfo:
		info := systemInfo(a.env) + fmt.Sprintf(
			"Oficjalny launcher: %s\nInstancja: %s\nBuild: %s\nKonta: %d\n",
			firstNonEmpty(a.cli, "(nie znaleziono)"), inst.Path,
			firstNonEmpty(a.settings.SelectedVersion, "latest"), len(a.accounts))
		setText(a.logEdit, crlf(info))
		a.setStatus("Informacje o systemie i launcherze.")
	}
}

func (a *launcherApp) showLocalLog(path string) {
	if path == "" {
		setText(a.logEdit, "Nie znaleziono pliku logu.")
		return
	}
	guardGo("logi:odczyt", func() {
		text, err := tailFile(path, 400)
		a.postToUI(func(string, error) {
			if err != nil {
				setText(a.logEdit, crlf("Nie udało się odczytać logu "+path+": "+err.Error()))
				return
			}
			setText(a.logEdit, crlf(text))
			a.setStatus("Log: " + path)
		})
	}, nil)
}

// ---------- Ustawienia launchera ----------

func (a *launcherApp) readPersonalizationControls() {
	if idx := comboSel(a.setThemeCombo); idx >= 0 && idx < len(themeOptions) {
		a.settings.Theme = themeOptions[idx].Key
	}
	if idx := comboSel(a.setAccentCombo); idx >= 0 && idx < len(accentOptions) {
		a.settings.Accent = accentOptions[idx].Key
	}
	if idx := comboSel(a.setFontCombo); idx >= 0 && idx < len(fontSizeOptions) {
		a.settings.FontSize = fontSizeOptions[idx].Key
	}
	if idx := comboSel(a.setOpacityCombo); idx >= 0 && idx < len(windowOpacityOptions) {
		a.settings.WindowOpacity = windowOpacityOptions[idx]
	}
	normalizePersonalization(&a.settings)
}

// applyPersonalizationFromControls zapisuje wybór i stosuje go od razu,
// bez restartu launchera.
func (a *launcherApp) applyPersonalizationFromControls() {
	a.readPersonalizationControls()
	a.saveSettings()
	a.applyPersonalization()
	a.setStatus("Zastosowano personalizację wyglądu.")
}

func (a *launcherApp) launcherSettingsAction(id int) {
	switch id {
	case idSetPickCLI:
		if path := pickFile(a.hwnd, "Wybierz horizon-launcher.exe",
			"Programy (*.exe)\x00*.exe\x00Wszystkie pliki (*.*)\x00*.*\x00"); path != "" {
			setText(a.setCLIEdit, path)
		}
	case idSetSave:
		cliPath := strings.TrimSpace(getText(a.setCLIEdit))
		if cliPath != "" {
			if _, err := os.Stat(cliPath); err != nil {
				messageBox(a.hwnd, "Wskazany plik launchera nie istnieje: "+cliPath,
					"Ustawienia", mbOK|mbIconWarning)
				return
			}
			a.cli = cliPath
		}
		if comboSel(a.setWhileCombo) == 1 {
			a.settings.WhilePlaying = "minimize"
		} else {
			a.settings.WhilePlaying = "stay"
		}
		a.settings.CheckUpdatesOnStart =
			isChecked(a.setCheckUpd)
		if idx := comboSel(a.setPresetCombo); idx >= 0 && idx < len(presets) {
			a.settings.Preset = presets[idx].Key
		}
		a.readPersonalizationControls()
		a.saveSettings()
		a.applyPersonalization()
		a.refreshPresetControls()
		a.updateHomeStatus()
		a.setStatus("Zapisano ustawienia launchera.")
		messageBox(a.hwnd, "Ustawienia zapisane w:\n"+a.settingsFile,
			"Ustawienia", mbOK|mbIconInformation)
	case idSetApplyPersonalization:
		a.applyPersonalizationFromControls()
	case idSetResetPersonalization:
		resetPersonalization(&a.settings)
		a.refreshPersonalizationControls()
		a.saveSettings()
		a.applyPersonalization()
		a.setStatus("Przywrócono domyślną personalizację wyglądu.")
	case idSetOpenData:
		dir := launcherDataDir(a.env, a.home)
		_ = os.MkdirAll(dir, 0o755)
		openPath(dir)
	case idSetOpenHorizon:
		dir := horizonHomeDir(a.env, a.home)
		_ = os.MkdirAll(dir, 0o755)
		openPath(dir)
	}
}

// libraryAction obsługuje przyciski sekcji „Biblioteka modów”.
// Instalacja/włączenie wymaga jednorazowej zgody na kod natywny,
// bo GRAJ kompiluje mody przez oficjalny Horizon. Lista jest
// filtrowana (wyszukiwarka/kategoria) — a.libFiltered mapuje wiersz
// listy na indeks katalogu.
func (a *launcherApp) libraryAction(id int) {
	inst, ok := a.selectedInstance()
	if id == idLibRefresh {
		a.refreshLibrary()
		return
	}
	if !ok || inst.Path == "" {
		messageBox(a.hwnd, "Najpierw wybierz instancję na Starcie.", "Biblioteka modów", mbOK|mbIconInformation)
		return
	}
	m, found := a.selectedLibraryMod()
	if !found {
		messageBox(a.hwnd, "Zaznacz mod na liście.", "Biblioteka modów", mbOK|mbIconInformation)
		return
	}
	// Szybkie włącz/wyłącz (przycisk i dwuklik na liście).
	if id == idLibToggle && enabledModIDs(inst.Path)[m.ID] {
		id = idLibDisable
	} else if id == idLibToggle {
		id = idLibInstall
	}
	switch id {
	case idLibInstall:
		if !a.confirmNativeCodeTrust() {
			a.setStatus("Nie zainstalowano moda " + m.Name + " — brak zgody na kod natywny.")
			return
		}
		a.runAsync("Instaluję mod "+m.Name+"…", func() (string, error) {
			conflict, err := installLibraryMod(inst.Path, m)
			if err != nil {
				return "", err
			}
			msg := "Mod " + m.Name + " zainstalowany i włączony. Klawisz: " + m.Key + ". GRAJ zbuduje go razem z grą."
			if conflict != "" {
				msg += " " + conflict
			}
			return msg, nil
		}, func(msg string, err error) {
			if err != nil {
				messageBox(a.hwnd, err.Error(), "Biblioteka modów", mbOK|mbIconError)
				a.setStatus("Nie udało się zainstalować moda " + m.Name + ".")
			} else {
				a.setStatus(msg)
			}
			a.modsDirty = true
			a.refreshLibrary()
		})
	case idLibDisable:
		if err := disableLibraryMod(inst.Path, m); err != nil {
			messageBox(a.hwnd, err.Error(), "Biblioteka modów", mbOK|mbIconError)
			return
		}
		a.setStatus("Mod " + m.Name + " wyłączony.")
		a.modsDirty = true
		a.refreshLibrary()
	}
}
