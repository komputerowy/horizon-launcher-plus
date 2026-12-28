//go:build windows

package main

import (
	"fmt"
	"os"
	"strings"
	"time"
)

// buildLauncherWindow tworzy tylko sidebar, status i ekran Start.
// Pozostałe sekcje powstają leniwie przy pierwszym wejściu, więc na
// słabym laptopie start nie buduje setek kontrolek. Pierwszy ekran
// pokazuje ostatni znany status z cache; odświeżanie rusza dopiero
// z kolejki komunikatów, po pokazaniu okna.
func buildLauncherWindow(hwnd uintptr) {
	buildStarted := time.Now()
	defer func() { diagTimed("start:budowa-okna", buildStarted, nil) }()
	a := app
	a.hwnd = hwnd
	a.building = true
	defer func() { a.building = false }()

	// Ostatni dobry status od razu, bez CLI/sieci/skanu dysku.
	a.cli = a.settings.HorizonCLIPath
	a.instances, a.cliInstances, a.accounts, a.versions, a.accountKnown =
		statusCacheFromSettings(a.settings)
	a.startupCheck = a.settings.CheckUpdatesOnStart

	// Nagłówek jak na referencji: tytuł po lewej, profil użytkownika
	// zawsze w prawym górnym rogu (nazwa konta + okrągły awatar).
	nextCtlKind = ctlKindLabel
	logo := createWindowEx(0, "STATIC", "HORIZON LAUNCHER", wsChild|wsVisible|ssOwnerDraw,
		28, 26, 560, 40, hwnd, 0)
	setFont(logo, fontLogo)
	a.trackAlways(logo, 28, 26, 560, 40)
	nextCtlKind = ctlKindLabel
	sub := createWindowEx(0, "STATIC", "Launcher Plus "+launcherVersion,
		wsChild|wsVisible|ssOwnerDraw, 30, 74, 300, 22, hwnd, 0)
	setFont(sub, fontSmall)
	a.trackAlways(sub, 30, 74, 300, 22)
	a.setColorRole(sub, colorRoleMuted)

	profile := profileDisplayName(a.accounts, a.settings.SelectedAccount,
		a.settings.CachedAccount, a.accountKnown)
	a.profileName = createWindowEx(0, "BUTTON", profile,
		wsChild|wsVisible|wsTabStop|bsOwnerDraw, 812, 42, 262, 44, hwnd, idProfile)
	setFont(a.profileName, fontBold)
	nextCtlKind = ctlKindProfileName
	nextCtlID = idProfile
	a.trackAlways(a.profileName, 812, 42, 262, 44)
	a.profileAvatar = createWindowEx(0, "BUTTON", profile,
		wsChild|wsVisible|bsOwnerDraw, 1092, 34, 64, 64, hwnd, idProfileAvatar)
	setFont(a.profileAvatar, fontTitle)
	nextCtlKind = ctlKindAvatar
	nextCtlID = idProfileAvatar
	a.trackAlways(a.profileAvatar, 1092, 34, 64, 64)

	for i, name := range sectionNames {
		btn := createWindowEx(0, "BUTTON", name,
			wsChild|wsVisible|wsTabStop|bsOwnerDraw,
			12, int32(146+i*48), 184, 44, hwnd, uintptr(idNavBase+i))
		setFont(btn, fontNav)
		a.navBtns = append(a.navBtns, btn)
		nextCtlKind = ctlKindNav
		nextCtlID = idNavBase + i
		a.trackAlways(btn, 12, int32(146+i*48), 184, 44)
	}
	nextCtlKind = ctlKindLabel
	ver := createWindowEx(0, "STATIC",
		"Silnik: oficjalny Horizon\nMody: cache przy instalacji",
		wsChild|wsVisible|ssOwnerDraw, 20, 692, 168, sidebarInfoH, hwnd, 0)
	setFont(ver, fontSmall)
	a.trackAlways(ver, 20, 692, 168, sidebarInfoH)
	a.setColorRole(ver, colorRoleMuted)

	nextCtlKind = ctlKindLabel
	a.statusLabel = createWindowEx(0, "STATIC", "Gotowe.",
		wsChild|wsVisible|ssOwnerDraw, 20, 778, 168, sidebarStatusH, hwnd, 0)
	setFont(a.statusLabel, fontSmall)
	a.trackAlways(a.statusLabel, 20, 778, 168, sidebarStatusH)
	a.setColorRole(a.statusLabel, colorRoleMuted)

	buildStartSection(a)
	a.sectionBuilt[secStart] = true

	proc(shell32, "DragAcceptFiles").Call(hwnd, 1)
	a.modsDirty = true
	a.gameDirty = true
	a.refreshGate.ttl = 30 * time.Second
	a.refreshInstanceControls()
	a.refreshPresetControls()
	a.refreshAccountVersionControls()
	a.updateHomeStatus()
	a.updateBusyUI()
	a.setStatus("Gotowe — odświeżam status w tle.")
	a.switchSection(secStart)
	// Dopiero po WM_CREATE/pokazaniu okna: etapowe odświeżanie w tle.
	a.postToUI(func(string, error) { a.refreshAll(true) })
}

// ensureSection buduje sekcję przy pierwszym wejściu i wypełnia ją
// bieżącymi danymi z cache. Kolejne wejścia niczego nie tworzą.
func (a *launcherApp) ensureSection(section int) {
	if section < 0 || section >= secCount || a.sectionBuilt[section] {
		return
	}
	started := time.Now()
	a.building = true
	switch section {
	case secInstall:
		buildInstallSection(a)
	case secInstances:
		buildInstancesSection(a)
	case secVersions:
		buildVersionsSection(a)
	case secMods:
		buildModsSection(a)
	case secLibrary:
		buildLibrarySection(a)
	case secGameSettings:
		buildGameSettingsSection(a)
	case secServers:
		buildServersSection(a)
	case secLogs:
		buildLogsSection(a)
	case secLauncherSettings:
		buildLauncherSettingsSection(a)
	default:
		buildStartSection(a)
	}
	a.building = false
	a.sectionBuilt[section] = true
	switch section {
	case secInstall:
		a.updateHomeStatus()
	case secInstances:
		a.refreshInstanceControls()
	case secVersions:
		a.refreshAccountVersionControls()
	case secMods:
		a.renderModsAndPacks()
	case secLibrary:
		a.refreshLibrary()
	case secGameSettings:
		a.refreshPresetControls()
		a.renderGameSettings()
	case secLauncherSettings:
		a.refreshSettingsControls()
		a.refreshPresetControls()
	}
	diagTimed("ui:budowa-sekcji:"+sectionPlainNames[section], started, nil)
}

func buildStartSection(a *launcherApp) {
	s := secStart
	title := a.label(s, "Start", contentX, contentTop, 320, 36, true)
	setFont(title, fontTitle)
	a.ctls[len(a.ctls)-1].fontRole = fontRoleTitle
	intro := a.label(s, "Wybierz instancję i kliknij GRAJ. Konto i silnik gry obsługuje oficjalny Horizon.",
		contentX, 190, 760, 20, false)
	a.setColorRole(intro, colorRoleMuted)
	badge := createWindowEx(0, "BUTTON", "LOD 1024",
		wsChild|bsOwnerDraw, contentX+contentW-132, 150, 132, 36, a.hwnd, idStartBadge)
	setFont(badge, fontBold)
	nextCtlKind = ctlKindBadge
	nextCtlID = idStartBadge
	a.startBadge = a.register(badge, s, contentX+contentW-132, 150, 132, 36)

	// Karta 1: status.
	a.group(s, "1. Status gotowości", contentX, startStatusCardY, contentW, startStatusCardH)
	a.fieldFrame(s, contentX+24, startStatusFieldY, contentW-48, startStatusFieldH, false)
	a.homeStatus = a.label(s, "", contentX+24, startStatusFieldY, contentW-48, startStatusFieldH, false)

	// Karta 2: trzy równe kolumny i GRAJ na 2/3 szerokości.
	a.group(s, "2. Wybór gry i konto", contentX, 350, contentW, 198)
	xs, ws := gridColumns(3)
	a.label(s, "Instancja", xs[0]+24, 390, ws[0]-48, 20, true)
	a.homeInstanceCombo = a.combo(s, xs[0]+24, 414, ws[0]-48, idHomeInstanceCombo)
	a.label(s, "Build / wersja", xs[1]+24, 390, ws[1]-48, 20, true)
	a.homeVersionCombo = a.combo(s, xs[1]+24, 414, ws[1]-48, idHomeVersionCombo)
	a.label(s, "Konto Microsoft", xs[2]+24, 390, ws[2]-48, 20, true)
	a.homeAccountCombo = a.combo(s, xs[2]+24, 414, ws[2]-48, idHomeAccountCombo)
	play := a.button(s, "GRAJ", contentX+24, 466, 576, 68, idPlay)
	a.playBtn = play
	setFont(play, fontBig)
	a.ctls[len(a.ctls)-1].fontRole = fontRoleBig
	a.button(s, "Zaloguj konto Microsoft", contentX+616, 466, 304, 32, idSignIn)
	a.refreshBtn = a.button(s, "Odśwież status", contentX+616, 502, 304, 32, idRefreshStatus)

	// Karta 3: dwie równe półkarty zamiast zatłoczonej jednej.
	a.group(s, "3. Widok i gra ze znajomymi", contentX, startCard3Y, 464, startCard3H)
	a.label(s, "Preset widoku", contentX+24, 604, 416, 20, true)
	a.homePresetCombo = a.combo(s, contentX+24, 628, 280, idHomePresetCombo)
	a.button(s, "Zastosuj", contentX+320, 628, 120, 36, idHomeApplyPreset)
	a.joinCodeEdit = a.edit(s, contentX+24, 676, 280, 36, false, false)
	a.button(s, "Dołącz kodem", contentX+320, 676, 120, 36, idJoinCode)

	a.group(s, "Konto", contentX+480, startCard3Y, 464, startCard3H)
	a.label(s, "Konto Microsoft", contentX+504, 604, 416, 20, true)
	a.button(s, "Wybierz", contentX+504, 628, 200, 36, idAccountSelect)
	a.button(s, "Odśwież", contentX+720, 628, 200, 36, idAccountRefresh)
	a.button(s, "Wyloguj", contentX+504, 676, 200, 36, idAccountSignOut)
	a.button(s, "Oficjalny", contentX+720, 676, 200, 36, idOpenOfficial)

	// Stopka: trzy równe kolumny, wyższe pole i krótsze teksty,
	// żeby 2 linie nie były przycinane przy niższym oknie.
	a.gameStatus = a.label(s, "Status gry: nieuruchomiona.",
		xs[0], startFooterY, ws[0], startFooterH, true)
	a.homeZoomHint = a.label(s, "Zoom: dodaj InfiniteZoom z Biblioteki modów.",
		xs[1], startFooterY, ws[1], startFooterH, false)
	setFont(a.homeZoomHint, fontSmall)
	a.ctls[len(a.ctls)-1].fontRole = fontRoleSmall
	a.setColorRole(a.homeZoomHint, colorRoleMuted)
	a.lastPlayed = a.label(s, "", xs[2], startFooterY, ws[2], startFooterH, false)
	setFont(a.lastPlayed, fontSmall)
	a.ctls[len(a.ctls)-1].fontRole = fontRoleSmall
	a.setColorRole(a.lastPlayed, colorRoleMuted)

	// Baner poprzedniej awarii zastępuje kartę 3 w tym samym miejscu:
	// wszystkie kontrolki karty 3 chowają się, gdy baner jest widoczny,
	// więc nic nie nachodzi na siebie.
	for i := range a.ctls {
		c := &a.ctls[i]
		if c.section == s && c.y >= startCard3Y && c.y < startCard3Y+startCard3H {
			c.startCard3 = true
		}
	}
	bx, by, bw, bh := crashBannerRect()
	bannerCard := a.group(s, "Poprzednia sesja nie zamknęła się czysto",
		bx, by, bw, bh)
	a.markCrashBanner(bannerCard, idCrashBannerCard)
	a.crashBannerText = a.label(s, "", contentX+24, 608, 576, 96, false)
	a.markCrashBanner(a.crashBannerText, idCrashBannerCard)
	a.markCrashBanner(a.button(s, "Pokaż przyczynę", contentX+616, 604, 304, 34, idCrashCauseShow), idCrashCauseShow)
	a.markCrashBanner(a.button(s, "Otwórz logi", contentX+616, 646, 304, 34, idCrashCauseLogs), idCrashCauseLogs)
	a.markCrashBanner(a.button(s, "Ukryj", contentX+616, 688, 304, 34, idCrashCauseHide), idCrashCauseHide)
}

func (a *launcherApp) markCrashBanner(hwnd uintptr, id int) {
	if idx, ok := a.ctlByHwnd[hwnd]; ok && idx < len(a.ctls) {
		a.ctls[idx].id = id
		a.ctls[idx].visible = false
	}
}

func (a *launcherApp) setCrashBannerVisible(visible bool) {
	a.crashBanner = visible
	if a.layoutW > 0 && a.layoutH > 0 {
		a.layoutControls(a.layoutW, a.layoutH)
	}
	a.applyVisibility()
}

func (a *launcherApp) showCrashBanner() {
	if !a.prevCrash {
		return
	}
	cause := a.prevCause
	if cause.Title == "" {
		cause = classifyCrashCause("")
		a.prevCause = cause
	}
	setText(a.crashBannerText, cause.Title+"\n"+cause.What+"\n"+cause.Action)
	a.setStatus(cause.Short())
	a.setCrashBannerVisible(true)
	diagInfo("start", "pokazano baner przyczyny poprzedniej sesji: %s", cause.Kind)
}

func (a *launcherApp) hideCrashBanner() {
	a.setCrashBannerVisible(false)
	a.setStatus("Gotowe.")
}

func buildInstallSection(a *launcherApp) {
	s := secInstall
	a.title(s, "Instalacja i aktualizacje")
	a.label(s, "Oficjalny Horizon pobieramy wyłącznie z oficjalnych źródeł "+
		"(playhorizon.dev / wydania horizon-rust/horizon na GitHubie) i weryfikujemy rozmiar oraz SHA-256, "+
		"jeśli wydanie go podaje. Aktualizacje wykonuje sam Horizon.",
		contentX, 206, contentW, 40, false)
	a.installStatus = a.edit(s, contentX, 258, contentW, 176, true, true)
	xs, ws := gridColumns(2)
	a.button(s, "Pobierz i zainstaluj Horizon (oficjalny)", xs[0], 446, ws[0], 44, idInstallHorizon)
	a.button(s, "Otwórz stronę pobierania", xs[1], 446, ws[1], 44, idOpenDownloadPage)
	xs3, ws3 := gridColumns(3)
	a.button(s, "Sprawdź aktualizacje", xs3[0], 502, ws3[0], 40, idCheckUpdates)
	a.button(s, "Aktualizuj Horizon", xs3[1], 502, ws3[1], 40, idDoUpdate)
	a.button(s, "Napraw / zweryfikuj instalację", xs3[2], 502, ws3[2], 40, idRepair)
	a.button(s, "Przygotuj grę z mojej kopii Minecrafta", xs[0], 554, ws[0], 40, idPrepare)
	a.button(s, "Pobierz z Mojanga i przygotuj (właściciel gry)", xs[1], 554, ws[1], 40, idPrepareDownload)
	a.button(s, "Notatki do najnowszego wydania", xs[0], 606, ws[0], 40, idReleaseNotes)
	note := a.label(s, "„Przygotuj” buduje zasoby Horizona z Twojej legalnej kopii Minecraft: Java Edition. "+
		"Pobieranie z Mojanga działa tylko dla zalogowanego konta, które posiada grę. "+
		"Ten launcher nie zawiera plików ani assetów Mojanga.",
		contentX, 658, contentW, 64, false)
	a.setColorRole(note, colorRoleMuted)
}

func buildInstancesSection(a *launcherApp) {
	s := secInstances
	a.title(s, "Instancje")
	a.label(s, "Każda instancja ma osobne światy, mody, paczki i ustawienia.",
		contentX, 206, contentW, 20, false)
	a.instList = a.list(s, contentX, 238, 544, 248, idInstList)
	a.instInfo = a.edit(s, contentX+560, 238, 384, 248, true, true)
	a.label(s, "Nazwa nowej / nowej nazwy instancji", contentX, 498, 464, 20, true)
	a.instNameEdit = a.edit(s, contentX, 522, 464, 40, false, false)
	a.button(s, "Utwórz", contentX+480, 522, 144, 40, idInstCreate)
	a.button(s, "Klonuj wybraną", contentX+640, 522, 144, 40, idInstClone)
	a.button(s, "Zmień nazwę", contentX+800, 522, 144, 40, idInstRename)
	xs, ws := gridColumns(4)
	a.button(s, "Wybierz jako aktywną", xs[0], 574, ws[0], 40, idInstSelect)
	a.button(s, "Otwórz folder", xs[1], 574, ws[1], 40, idInstOpenFolder)
	a.button(s, "Eksportuj (zip)", xs[2], 574, ws[2], 40, idInstExport)
	a.button(s, "Importuj…", xs[3], 574, ws[3], 40, idInstImport)
	xs3i, ws3i := gridColumns(3)
	a.button(s, "Odśwież listę", xs3i[0], 626, ws3i[0], 40, idInstRefresh)
	a.button(s, "Wybierz folder ręcznie…", xs3i[1], 626, ws3i[1], 40, idInstPickFolder)
	a.button(s, "Usuń…", xs3i[2], 626, ws3i[2], 40, idInstDelete)
	a.label(s, "Usuwanie wymaga potwierdzenia. Oficjalny launcher przenosi instancję do kosza; "+
		"tryb lokalny przenosi ją do kopii zapasowej. Eksport nie zawiera logów, sesji ani danych konta.",
		contentX, 678, contentW, 64, false)
}

func buildVersionsSection(a *launcherApp) {
	s := secVersions
	a.title(s, "Wersje / buildy Horizona")
	a.label(s, "Podpisane buildy obsługuje oficjalny launcher. Możesz przypiąć build do instancji.",
		contentX, 206, contentW, 20, false)
	a.verList = a.list(s, contentX, 238, 544, 292, idVerList)
	a.verInfo = a.edit(s, contentX+560, 238, 384, 292, true, true)
	xs, ws := gridColumns(3)
	a.button(s, "Zainstalowane", xs[0], 542, ws[0], 40, idVerRefreshInst)
	a.button(s, "Dostępne (internet)", xs[1], 542, ws[1], 40, idVerRefreshAvail)
	a.button(s, "Zainstaluj wybraną / latest", xs[2], 542, ws[2], 40, idVerInstall)
	a.button(s, "Ustaw dla aktywnej instancji", xs[0], 594, ws[0], 40, idVerSetInstance)
	a.button(s, "Przygotuj wybraną wersję", xs[1], 594, ws[1], 40, idVerPrepare)
	a.button(s, "Usuń wybraną…", xs[2], 594, ws[2], 40, idVerRemove)
	a.label(s, "Build przypisany do instancji będzie używany przy uruchamianiu gry. "+
		"„Przygotuj” pobiera i weryfikuje pliki przez oficjalny launcher Horizona.",
		contentX, 646, contentW, 64, false)
}

func buildModsSection(a *launcherApp) {
	s := secMods
	a.title(s, "Mody i paczki")
	a.label(s, "Przeciągnij .jar, .mrpack, .hmod albo .zip z modami — raport mod po modzie zobaczysz przed instalacją.",
		contentX, 206, contentW, 20, false)
	a.modFileEdit = a.edit(s, contentX, modsFileY, 728, 40, false, true)
	a.button(s, "Wybierz plik…", contentX+744, modsFileY, 200, 40, idModPickFile)
	// Werdykt/licznik modpacka w ciemnej ramce, 2 linie — nie ucina się.
	a.fieldFrame(s, contentX+12, modsVerdictY, contentW-24, modsVerdictH, false)
	a.modVerdict = a.label(s, "Werdykt pojawi się po wyborze pliku. Dla modpacka: ile w całości, częściowo, wymaga portu i niepotrzebnych.",
		contentX+12, modsVerdictY, contentW-24, modsVerdictH, true)
	a.modReport = a.edit(s, contentX, modsReportY, modsReportW, modsReportH, true, true)
	a.label(s, "Zainstalowane mody aktywnej instancji", contentX+616, modsReportY, 328, 20, true)
	a.modsList = a.list(s, contentX+616, modsReportY+24, 328, 84, idModsList)
	a.button(s, "Włącz", contentX+616, modsReportY+116, 104, 36, idModEnable)
	a.button(s, "Wyłącz", contentX+728, modsReportY+116, 104, 36, idModDisable)
	a.button(s, "Odśwież", contentX+840, modsReportY+116, 104, 36, idModsRefresh)
	a.modForceCheck = a.check(s, "Mimo to wyciągnij dane (mody „niepotrzebne”)",
		contentX, modsForceY, 600, idModForce)
	a.button(s, "Zainstaluj", contentX+616, modsForceY-12, 328, 40, idModInstall)

	a.label(s, "Szukaj w rejestrze Horizona / Modrinth (nazwa lub id projektu)",
		contentX, modsSearchLabelY, 464, 20, true)
	a.modSearchEdit = a.edit(s, contentX, modsSearchY, 432, 40, false, false)
	a.button(s, "Szukaj", contentX+448, modsSearchY, 128, 40, idModSearch)
	a.button(s, "Zainstaluj projekt", contentX+592, modsSearchY, 160, 40, idModInstallProj)
	a.button(s, "Aktualizacje modów", contentX+768, modsSearchY, 176, 40, idModsUpdateCheck)

	a.label(s, "Paczki", contentX, modsPacksRowY, 120, 20, true)
	a.packKindCombo = a.combo(s, contentX+136, modsPacksRowY, 200, idPackKindCombo)
	fillCombo(a.packKindCombo, []string{"Resource packi", "Shader packi"}, 0)
	a.button(s, "Aktualizuj mody", contentX+352, modsPacksRowY, 144, 36, idModsUpdate)
	a.button(s, "Odśwież paczki", contentX+512, modsPacksRowY, 144, 36, idPacksRefresh)
	a.label(s, "Data packi świata", contentX+672, modsPacksRowY, 272, 20, true)
	a.packsList = a.list(s, contentX, modsPacksListY, 360, 72, idPacksList)
	a.button(s, "Dodaj paczkę…", contentX+376, modsPacksListY, 136, 34, idPackAdd)
	a.button(s, "Włącz paczkę", contentX+528, modsPacksListY, 128, 34, idPackOn)
	a.button(s, "Wyłącz paczkę", contentX+376, modsPacksListY+38, 136, 34, idPackOff)
	a.button(s, "Usuń paczkę", contentX+528, modsPacksListY+38, 128, 34, idPackRemove)
	a.worldCombo = a.combo(s, contentX+672, modsPacksRowY+28, 272, idWorldCombo)
	a.datapacksList = a.list(s, contentX+672, modsPacksListY+26, 272, 40, idDatapacksList)
	a.button(s, "Dodaj data pack…", contentX+672, modsPacksBottom-34, 132, 34, idDatapackAdd)
	a.button(s, "Usuń data pack", contentX+812, modsPacksBottom-34, 132, 34, idDatapackRemove)
}

func buildGameSettingsSection(a *launcherApp) {
	s := secGameSettings
	a.title(s, "Ustawienia gry — widok i zoom")
	a.gameCurrent = a.label(s, "", contentX, 206, contentW, 20, true)
	a.label(s, "Preset widoku", contentX, 238, 464, 20, true)
	a.gamePresetCombo = a.combo(s, contentX, 262, 464, idGamePresetCombo)
	a.button(s, "Zastosuj preset", contentX+480, 262, 224, 40, idGameApplyPreset)
	a.gamePresetDesc = a.label(s, "", contentX+720, 238, 224, 68, false)

	a.group(s, "Własne ustawienia", contentX, 310, contentW, 108)
	a.label(s, "Render distance (chunki 2–64)", contentX+24, 346, 280, 20, false)
	a.renderEdit = a.edit(s, contentX+24, 370, 160, 40, false, false)
	a.label(s, "Daleki teren LOD", contentX+336, 346, 224, 20, false)
	a.lodCombo = a.combo(s, contentX+336, 370, 224, idLODCombo)
	fillCombo(a.lodCombo, []string{"0", "64", "128", "256", "512", "1024"}, 3)
	a.button(s, "Zastosuj własne", contentX+696, 370, 224, 40, idGameApplyCustom)

	a.group(s, "Zoom — InfiniteZoom z Biblioteki modów (C + kółko myszy)", contentX, 426, contentW, 216)
	a.zoomStatus = a.label(s, "Zoom dodasz w sekcji „Biblioteka modów”: InfiniteZoom. "+
		"Przytrzymaj C i kręć kółkiem, bez limitu. "+
		"Poniżej tylko jego config: config/infinitezoom-client.toml.",
		contentX+24, 466, contentW-48, 36, false)
	a.label(s, "Limit InfiniteZoom (×, puste = bez limitu)", contentX+24, 510, 320, 20, true)
	a.zoomMaxEdit = a.edit(s, contentX+360, 506, 120, 40, false, false)
	setText(a.zoomMaxEdit, zoomMaxEditText(a.settings.InfiniteZoomMax))
	a.button(s, "Zastosuj config", contentX+496, 506, 200, 40, idGameZoomApply)
	a.button(s, "Zainstaluj / włącz InfiniteZoom", contentX+712, 506, 208, 40, idGameZoomInstall)
	presetX := int32(contentX + 24)
	for i, preset := range zoomMaxPresets {
		w := int32(112)
		if preset == 0 {
			w = 160
		}
		a.button(s, zoomMaxPresetLabel(preset), presetX, 554, w, 36, idGameZoomPreset0+i)
		presetX += w + 12
	}
	a.zoomDollyCheck = a.check(s, "Dosuwanie kamery ponad 1000× (bez ściany)", contentX+24, 602, 520, idGameZoomDolly)
	setCheckState(a.zoomDollyCheck, !a.settings.InfiniteZoomNoCameraDolly)
	a.label(s, "Ten sam config w grze: Opcje > Mody > InfiniteZoom > Config.",
		contentX+560, 604, 360, 36, false)

	a.label(s, "Kopie zapasowe konfiguracji aktywnej instancji", contentX, 650, 544, 20, true)
	a.backupsList = a.list(s, contentX, 674, 544, 52, idBackupsList)
	a.button(s, "Przywróć wybraną kopię", contentX+560, 674, 384, 36, idBackupRestore)
	a.button(s, "Odśwież ustawienia", contentX+560, 714, 384, 36, idGameRefresh)
	a.label(s, "Przed każdą zmianą zapisuję kopię options.txt i horizon-graphics.txt. "+
		"Przywracanie też najpierw kopiuje bieżące ustawienia, więc jest odwracalne.",
		contentX, 732, 544, 36, false)
}

func buildServersSection(a *launcherApp) {
	s := secServers
	a.title(s, "Serwery")
	a.label(s, "Serwery multiplayer aktywnej instancji i serwery dedykowane Horizon.",
		contentX, 206, contentW, 20, false)
	a.group(s, "Serwery multiplayer", contentX, 238, 464, 380)
	a.srvList = a.list(s, contentX+24, 278, 416, 140, idSrvList)
	a.label(s, "Nazwa", contentX+24, 430, 416, 20, false)
	a.srvNameEdit = a.edit(s, contentX+24, 454, 416, 40, false, false)
	a.label(s, "Adres", contentX+24, 502, 416, 20, false)
	a.srvAddrEdit = a.edit(s, contentX+24, 526, 416, 40, false, false)
	a.button(s, "Dodaj", contentX+24, 574, 92, 36, idSrvAdd)
	a.button(s, "Usuń", contentX+132, 574, 92, 36, idSrvRemove)
	a.button(s, "Dołącz", contentX+240, 574, 92, 36, idSrvJoin)
	a.button(s, "Odśwież", contentX+348, 574, 92, 36, idSrvRefresh)

	a.group(s, "Moje serwery dedykowane (hosting Horizon)", contentX+480, 238, 464, 380)
	a.hostedList = a.list(s, contentX+504, 278, 416, 116, idHostedList)
	a.label(s, "Nazwa nowego serwera", contentX+504, 406, 416, 20, false)
	a.hostedNameEdit = a.edit(s, contentX+504, 430, 416, 40, false, false)
	a.button(s, "Utwórz serwer…", contentX+504, 482, 200, 36, idHostedCreate)
	a.button(s, "Odśwież serwery", contentX+720, 482, 200, 36, idHostedRefresh)
	a.button(s, "Start", contentX+504, 530, 92, 36, idHostedStart)
	a.button(s, "Stop", contentX+612, 530, 92, 36, idHostedStop)
	a.button(s, "Status", contentX+720, 530, 92, 36, idHostedStatus)
	a.button(s, "Logi", contentX+828, 530, 92, 36, idHostedLogs)
	a.button(s, "Zapomnij serwer…", contentX+504, 574, 416, 36, idHostedForget)

	a.srvInfo = a.edit(s, contentX, 630, contentW, 124, true, true)
	setText(a.srvInfo, crlf("Uwaga: pełny panel serwerów (gracze, TPS/RAM, konsola, backupy, "+
		"zaproszenia Tailscale) jest w oficjalnym launcherze Horizona. Tutaj masz tworzenie, "+
		"start/stop, status i logi przez udokumentowane CLI."))
}

func buildLogsSection(a *launcherApp) {
	s := secLogs
	a.title(s, "Logi i diagnostyka")
	a.label(s, "Logi zapisują etapy startu, odświeżania i uruchamiania gry — bez tokenów i haseł.",
		contentX, 206, contentW, 20, false)
	xs, ws := gridColumns(4)
	a.button(s, "Log tego launchera", xs[0], 238, ws[0], 40, idLogOwn)
	a.button(s, "Log gry", xs[1], 238, ws[1], 40, idLogGame)
	a.button(s, "Log oficjalnego", xs[2], 238, ws[2], 40, idLogLauncher)
	a.button(s, "Raport crasha gry", xs[3], 238, ws[3], 40, idLogCrash)
	xs3, ws3 := gridColumns(3)
	a.button(s, "Kopiuj raport diagnostyczny", xs3[0], 290, ws3[0], 40, idLogReportCopy)
	a.button(s, "Zapisz raport do wysłania", xs3[1], 290, ws3[1], 40, idLogReportSave)
	a.button(s, "Otwórz folder logów", xs3[2], 290, ws3[2], 40, idLogOpenOwnDir)
	a.button(s, "Autotest launchera", xs[0], 342, ws[0], 40, idSelfTest)
	a.button(s, "Benchmark FPS…", xs[1], 342, ws[1], 40, idBenchmark)
	a.button(s, "Informacje o systemie", xs[2], 342, ws[2], 40, idSystemInfo)
	a.button(s, "Wyczyść logi", xs[3], 342, ws[3], 40, idLogClear)
	a.logEdit = a.edit(s, contentX, 394, contentW, 360, true, true)
	setFont(a.logEdit, fontMono) // monospace: linie logu nie nachodzą na siebie
	a.ctls[len(a.ctls)-1].fontRole = fontRoleMono
	setText(a.logEdit, crlf("Log tego launchera zapisuje każdy etap: start, odświeżanie, "+
		"polecenia oficjalnego Horizona, mody biblioteki i GRAJ krok po kroku.\n\n"+
		"Po błędzie kliknij „Zapisz raport do wysłania” i wyślij powstały plik .txt — "+
		"albo „Kopiuj raport diagnostyczny” i wklej go w czacie. "+
		"Raport nie zawiera tokenów, haseł ani kodów logowania. Logi nie są nigdzie wysyłane automatycznie."))
}

func buildLauncherSettingsSection(a *launcherApp) {
	s := secLauncherSettings
	a.title(s, "Ustawienia launchera")
	a.label(s, "Ścieżki, zachowanie okna i wygląd — zmiany zapisują się lokalnie.",
		contentX, 206, contentW, 20, false)

	a.group(s, "Podstawowe", contentX, 238, contentW, 278)
	a.label(s, "Ścieżka oficjalnego launchera Horizona (horizon-launcher.exe)",
		contentX+24, 278, 680, 20, true)
	a.setCLIEdit = a.edit(s, contentX+24, 302, 680, 40, false, false)
	a.button(s, "Wybierz plik…", contentX+720, 302, 200, 40, idSetPickCLI)
	a.label(s, "Zachowanie okna podczas gry", contentX+24, 348, 304, 20, true)
	a.setWhileCombo = a.combo(s, contentX+344, 348, 304, idSetWhileCombo)
	fillCombo(a.setWhileCombo, []string{"Zostaje otwarte", "Minimalizuje się"}, 0)
	a.label(s, "Domyślny preset widoku", contentX+24, 394, 304, 20, true)
	a.setPresetCombo = a.combo(s, contentX+344, 394, 304, idSetPresetCombo)
	a.setCheckUpd = a.check(s, "Sprawdzaj aktualizacje Horizona przy starcie",
		contentX+24, 440, 464, idSetCheckUpd)
	a.button(s, "Zapisz ustawienia", contentX+24, 474, 288, 36, idSetSave)
	a.button(s, "Folder danych tego launchera", contentX+328, 474, 288, 36, idSetOpenData)
	a.button(s, "Folder danych Horizona", contentX+632, 474, 288, 36, idSetOpenHorizon)

	a.group(s, "Personalizacja wyglądu", contentX, 528, contentW, 154)
	columns := []struct {
		label string
		x     int32
	}{
		{"Motyw", contentX + 24},
		{"Kolor akcentu", contentX + 248},
		{"Rozmiar czcionki", contentX + 472},
		{"Przejrzystość okna", contentX + 696},
	}
	for _, column := range columns {
		a.label(s, column.label, column.x, 568, 208, 20, true)
	}
	a.setThemeCombo = a.combo(s, contentX+24, 592, 208, idSetThemeCombo)
	a.setAccentCombo = a.combo(s, contentX+248, 592, 208, idSetAccentCombo)
	a.setFontCombo = a.combo(s, contentX+472, 592, 208, idSetFontCombo)
	a.setOpacityCombo = a.combo(s, contentX+696, 592, 208, idSetOpacityCombo)
	a.refreshPersonalizationControls()
	a.button(s, "Zastosuj personalizację", contentX+24, 640, 280, 36, idSetApplyPersonalization)
	a.button(s, "Resetuj personalizację", contentX+320, 640, 280, 36, idSetResetPersonalization)
	note := a.label(s, "Reset wraca do ciemnego fioletu Horizon, normalnej czcionki i 100%.",
		contentX+616, 640, 304, 36, false)
	a.setColorRole(note, colorRoleMuted)

	a.aboutEdit = a.edit(s, contentX, 694, contentW, 60, true, true)
	removeVScroll(a.aboutEdit) // tekst mieści się w polu; jasny scrollbar psuł czysty wygląd
	setText(a.aboutEdit, crlf(fmt.Sprintf(
		"%s %s — pełny polski launcher na bazie Horizon Launcher. "+
			"Silnik gry, logowanie Microsoft, weryfikację własności Minecraft: Java Edition, "+
			"pobieranie plików z Mojanga i podpisane aktualizacje wykonuje oficjalny launcher Horizona "+
			"przez udokumentowane CLI. Projekt nieoficjalny, niepowiązany z Mojang/Microsoft.",
		launcherName, launcherVersion)))
}

// refreshOwnLog pokazuje ostatnie wpisy logu tego launchera (odczyt w tle).
func (a *launcherApp) refreshOwnLog() {
	if a.logEdit == 0 {
		return
	}
	guardGo("logi:podglad", func() {
		text := diagTailLines(200)
		if a.prevCrash {
			text = "PRAWDOPODOBNA PRZYCZYNA POPRZEDNIEJ SESJI\n" +
				a.prevCause.Text() + "\n\n--- SUROWY LOG ---\n" + text
		}
		a.postToUI(func(string, error) {
			if a.section == secLogs {
				setText(a.logEdit, crlf(text))
			}
		})
	}, nil)
}

// diagnosticStatus składa status do raportu (bez sekretów; maskowanie
// robi dodatkowo buildDiagnosticReport).
func (a *launcherApp) diagnosticStatus() string {
	inst, hasInst := a.selectedInstance()
	account := "(brak)"
	for _, acc := range a.accounts {
		if acc.Selected || acc.Name == a.settings.SelectedAccount {
			account = acc.Name
			break
		}
	}
	zoom := "(nieznany)"
	mods := 0
	render, lod := 0, 0
	if scan, ok := a.cachedScan(); ok {
		zoom = scan.ZoomText
		mods = len(scan.Mods)
		render, lod = scan.Render, scan.LOD
	}
	instText := "(brak instancji)"
	if hasInst {
		instText = fmt.Sprintf("%s (CLI: %s) folder: %s",
			inst.DisplayName(), inst.CLIArgName(), inst.Path)
	}
	return fmt.Sprintf(
		"Oficjalny Horizon: %s\nInstancja: %s\nInstancje wg CLI: %s\n"+
			"Build/wersja: %s\nKonto: %s (kont znanych: %d)\n"+
			"Preset: %s, render: %d, LOD: %d, modów: %d\nZoom: %s\n"+
			"Ostatnia operacja: %s\nPoprzednie zamknięcie nieprawidłowe: %v",
		firstNonEmpty(a.cli, "(nie znaleziono)"), instText,
		strings.Join(cliInstanceNames(a.cliInstances), ", "),
		firstNonEmpty(a.settings.SelectedVersion, "latest (auto)"),
		account, len(a.accounts), a.settings.Preset, render, lod, mods,
		zoom, diagLastOp(), a.prevCrash)
}

func pickInstance(instances []InstanceCandidate, settings LauncherSettings) (InstanceCandidate, bool) {
	for _, inst := range instances {
		if inst.Path != "" && sameInstancePath(inst.Path, settings.SelectedInstancePath) {
			return inst, true
		}
	}
	wanted := sanitizeCLIInstanceName(settings.SelectedInstanceCLI)
	if wanted == "" {
		wanted = sanitizeCLIInstanceName(settings.SelectedInstanceName)
	}
	if wanted != "" {
		for _, inst := range instances {
			if strings.EqualFold(inst.CLIArgName(), wanted) {
				return inst, true
			}
		}
	}
	for _, inst := range instances {
		if inst.CLISelected {
			return inst, true
		}
	}
	if len(instances) > 0 {
		return instances[0], true
	}
	return InstanceCandidate{}, false
}

// refreshAll odświeża status sekwencyjnie i etapami, nigdy równolegle:
// lokalne wykrywanie -> instancje z CLI -> konto -> wersje. Każdy etap
// publikuje wynik od razu, więc wiszące konto/wersje nie blokują
// instancji. Błąd etapu zachowuje ostatni dobry status. Skan instancji
// (mody/paczki) nie należy do odświeżania statusu — rusza dopiero przy
// wejściu w Mody/Ustawienia gry.
func (a *launcherApp) refreshAll(fetchRemote bool) {
	if a.refreshGate.ttl == 0 {
		a.refreshGate.ttl = 30 * time.Second
	}
	if !a.refreshGate.begin(time.Now(), fetchRemote, true) {
		diagInfo("odswiezanie", "połączono z trwającym odświeżaniem (coalescing)")
		return
	}
	a.refreshGen++
	gen := a.refreshGen
	diagInfo("odswiezanie", "start etapowy (pełne=%v, generacja=%d)", fetchRemote, gen)
	refreshStarted := time.Now()
	a.loading = true
	a.updateBusyUI()
	a.setStatus("Odświeżam status w tle…")
	a.updateHomeStatus()

	settings := a.settings
	env := a.env
	knownCLI := a.cli
	accountKnown := a.accountKnown
	guardGo("odswiezanie", func() {
		defer diagTimed("odswiezanie", refreshStarted, nil)
		home, _ := os.UserHomeDir()
		cli := knownCLI
		if settings.HorizonCLIPath != "" {
			if _, err := os.Stat(settings.HorizonCLIPath); err == nil {
				cli = settings.HorizonCLIPath
			} else if cli == settings.HorizonCLIPath {
				cli = ""
			}
		}
		if cli == "" {
			cli = findHorizonCLI(env, nil)
		}
		local := discoverInstances(env, home)
		diagInfo("odswiezanie", "etap lokalny: cli=%v instancji=%d", cli != "", len(local))
		a.postToUI(func(string, error) {
			a.applyLocalStage(gen, home, cli, local)
		})
		if cli == "" {
			a.postToUI(func(string, error) { a.finishRefresh(gen, false) })
			return
		}
		partial := false

		// Etap 1: prawdziwe instancje z oficjalnego CLI.
		res := runHorizonCLI(cli, 12*time.Second,
			horizonCLIArgs("instance-list", nil)...)
		cliInstances := parseCLIInstances(res.Output)
		success := res.Err == nil || len(cliInstances) > 0
		if !success && needsInstanceListFallback(res.Output) {
			res = runHorizonCLI(cli, 8*time.Second, "instance", "list")
			cliInstances = parseCLIInstances(res.Output)
			success = res.Err == nil || len(cliInstances) > 0
		}
		if !success {
			partial = true
		}
		a.postToUI(func(string, error) {
			a.applyCLIInstancesStage(gen, cliInstances, success)
		})

		// Etap 2: konto (niezależnie od wersji).
		if fetchRemote || !accountKnown {
			res = runHorizonCLI(cli, 12*time.Second,
				horizonCLIArgs("account-list", nil)...)
			accounts := parseAccounts(res.Output)
			success = res.Err == nil
			if !success {
				partial = true
			}
			a.postToUI(func(string, error) {
				a.applyAccountStage(gen, accounts, success)
			})
		}

		// Etap 3: zainstalowane wersje.
		if fetchRemote || !accountKnown {
			res = runHorizonCLI(cli, 12*time.Second,
				horizonCLIArgs("versions-installed", nil)...)
			versions := parseVersions(res.Output)
			success = res.Err == nil
			if !success {
				partial = true
			}
			a.postToUI(func(string, error) {
				a.applyVersionsStage(gen, versions, success)
			})
		}
		a.postToUI(func(string, error) { a.finishRefresh(gen, partial) })
	}, func(err error) {
		a.postToUI(func(string, error) {
			if !refreshResultCurrent(gen, a.refreshGen) {
				return
			}
			a.loading = false
			a.updateBusyUI()
			a.setStatus("Błąd odświeżania: " + err.Error())
			if again, full := a.refreshGate.finish(time.Now()); again {
				a.refreshAll(full)
			}
		})
	})
}

// needsInstanceListFallback: starsze buildy mogą nie znać --json dla
// instance list. Drugie wywołanie tylko wtedy, gdy wyjście na to
// wskazuje — nie po każdym timeoucie na słabym komputerze.
func needsInstanceListFallback(output string) bool {
	lower := strings.ToLower(output)
	return strings.Contains(lower, "--json") ||
		strings.Contains(lower, "unknown") ||
		strings.Contains(lower, "unexpected") ||
		strings.Contains(lower, "unrecognized")
}

func (a *launcherApp) applyLocalStage(gen uint64, home, cli string,
	local []InstanceCandidate) {
	if !refreshResultCurrent(gen, a.refreshGen) {
		return
	}
	a.home = home
	a.cli = cli
	if len(local) > 0 {
		a.instances = reconcileInstances(local, a.cliInstances)
	}
	// Pusty wynik lokalny nie kasuje cache — rozstrzygnie etap CLI.
	a.syncSelectedInstance()
	a.refreshInstanceControls()
	a.updateHomeStatus()
}

func (a *launcherApp) applyCLIInstancesStage(gen uint64,
	cliInstances []CLIInstance, success bool) {
	if !refreshResultCurrent(gen, a.refreshGen) {
		return
	}
	a.cliInstances = preserveLastGood(a.cliInstances, cliInstances, success)
	if success && len(cliInstances) > 0 {
		a.instances = reconcileInstances(a.instances, cliInstances)
	}
	a.syncSelectedInstance()
	a.refreshInstanceControls()
	a.updateHomeStatus()
}

func (a *launcherApp) applyAccountStage(gen uint64,
	accounts []AccountInfo, success bool) {
	if !refreshResultCurrent(gen, a.refreshGen) {
		return
	}
	a.accounts = preserveLastGood(a.accounts, accounts, success)
	if success {
		a.accountKnown = true
	}
	a.refreshAccountVersionControls()
	a.updateHomeStatus()
	a.persistStatusCache()
}

func (a *launcherApp) applyVersionsStage(gen uint64,
	versions []string, success bool) {
	if !refreshResultCurrent(gen, a.refreshGen) {
		return
	}
	a.versions = preserveLastGood(a.versions, versions, success)
	a.refreshAccountVersionControls()
	a.persistStatusCache()
}

func (a *launcherApp) finishRefresh(gen uint64, partial bool) {
	if !refreshResultCurrent(gen, a.refreshGen) {
		return
	}
	a.loading = false
	a.modsDirty = true
	a.gameDirty = true
	a.updateBusyUI()
	a.updateHomeStatus()
	a.persistStatusCache()
	if a.cli == "" {
		a.setStatus("Nie znaleziono oficjalnego Horizona — zainstaluj go w sekcji Instalacja.")
	} else if partial {
		a.setStatus("Status częściowy — pokazuję ostatnie znane dane.")
	} else {
		a.setStatus("Gotowe.")
	}
	if again, full := a.refreshGate.finish(time.Now()); again {
		a.refreshAll(full)
		return
	}
	if a.section == secMods || a.section == secGameSettings {
		a.requestScan()
	}
	// Sprawdzanie aktualizacji dopiero po statusie, nigdy równolegle
	// z zapytaniami CLI o instancje/konto/wersje.
	if a.startupCheck && a.cli != "" {
		a.startupCheck = false
		a.checkUpdates(false)
	}
}

// syncSelectedInstance aktualizuje wybraną instancję tylko przy zmianie.
func (a *launcherApp) syncSelectedInstance() {
	inst, ok := a.selectedInstance()
	if !ok {
		return
	}
	if a.settings.SelectedInstancePath != inst.Path ||
		a.settings.SelectedInstanceName != inst.DisplayName() ||
		a.settings.SelectedInstanceCLI != inst.CLIArgName() {
		a.settings.SelectedInstancePath = inst.Path
		a.settings.SelectedInstanceName = inst.DisplayName()
		a.settings.SelectedInstanceCLI = inst.CLIArgName()
		a.saveSettings()
	}
}

func (a *launcherApp) persistStatusCache() {
	if updateStatusCache(&a.settings, a.instances, a.accounts, a.versions) {
		a.saveSettings()
	}
}

func (a *launcherApp) cachedScan() (instanceScan, bool) {
	inst, ok := a.selectedInstance()
	if !ok {
		return instanceScan{}, false
	}
	if a.scanCache != nil {
		if scan, found := a.scanCache[normalizeInstancePath(inst.Path)]; found && scan.Known {
			return scan, true
		}
	}
	if a.homeScan.Known && sameInstancePath(a.homeScan.Path, inst.Path) {
		return a.homeScan, true
	}
	return instanceScan{}, false
}

// requestScan scans the selected instance in the background (coalesced).
func (a *launcherApp) requestScan() {
	inst, ok := a.selectedInstance()
	if !ok {
		return
	}
	if !a.scanGate.begin(time.Now(), false, true) {
		diagInfo("skan-instancji", "połączono z trwającym skanem (cache/coalescing)")
		return
	}
	guardGo("skan-instancji", func() {
		scanStarted := time.Now()
		scan := scanInstance(inst)
		diagTimed("skan-instancji", scanStarted, nil)
		a.postToUI(func(string, error) {
			if a.scanCache == nil {
				a.scanCache = map[string]instanceScan{}
			}
			a.scanCache[normalizeInstancePath(scan.Path)] = scan
			if current, ok := a.selectedInstance(); ok &&
				sameInstancePath(current.Path, scan.Path) {
				a.homeScan = scan
				a.refreshInstanceControls()
				if a.section == secMods {
					a.renderModsAndPacks()
				}
				if a.section == secGameSettings {
					a.renderGameSettings()
				}
				a.updateHomeStatus()
			}
			if again, _ := a.scanGate.finish(time.Now()); again {
				a.requestScan()
			}
		})
	}, func(err error) {
		a.postToUI(func(string, error) { a.scanGate.finish(time.Now()) })
	})
}

func (a *launcherApp) refreshInstanceControls() {
	var labels []string
	selected := 0
	current, hasCurrent := a.selectedInstance()
	for i, inst := range a.instances {
		labels = append(labels, inst.Label())
		if hasCurrent && inst.CLIArgName() == current.CLIArgName() &&
			(inst.Path == current.Path || sameInstancePath(inst.Path, current.Path)) {
			selected = i
		}
	}
	if len(labels) == 0 {
		labels = []string{"(brak instancji — zainstaluj Horizon)"}
	}
	fillCombo(a.homeInstanceCombo, labels, selected)
	fillList(a.instList, labels)
	if len(a.instances) > 0 && a.instList != 0 {
		sendMessage(a.instList, lbSetCurSel, uintptr(selected), 0)
		inst := a.instances[selected]
		detail := "Ładowanie szczegółów instancji…"
		if scan, ok := a.cachedScan(); ok {
			detail = fmt.Sprintf("%s\n\nMody: %d zainstalowanych\nŚwiaty: %s",
				scan.ValidateMsg, len(scan.Mods), strings.Join(scan.Worlds, ", "))
		}
		setText(a.instInfo, crlf(fmt.Sprintf(
			"Nazwa: %s\nNazwa w oficjalnym CLI: %s\nFolder: %s\nŹródło wykrycia: %s\n\n%s",
			inst.DisplayName(), inst.CLIArgName(), inst.Path, inst.Source, detail)))
	} else {
		setText(a.instInfo, crlf("Nie znaleziono instancji Horizona.\n\n"+
			"Zainstaluj oficjalny launcher w sekcji „Instalacja i aktualizacje”, "+
			"zaloguj się i uruchom grę raz — albo utwórz instancję lokalnie poniżej."))
	}
}

func (a *launcherApp) refreshPresetControls() {
	var labels []string
	selected := 1
	for i, p := range presets {
		labels = append(labels, p.Label)
		if p.Key == a.settings.Preset {
			selected = i
		}
	}
	fillCombo(a.homePresetCombo, labels, selected)
	fillCombo(a.gamePresetCombo, labels, selected)
	fillCombo(a.setPresetCombo, labels, selected)
	if selected >= 0 && selected < len(presets) {
		setText(a.gamePresetDesc, presets[selected].FullDescription())
	}
}

func (a *launcherApp) refreshPersonalizationControls() {
	normalizePersonalization(&a.settings)
	fillCombo(a.setThemeCombo, personalizationLabels(themeOptions),
		personalizationOptionIndex(themeOptions, a.settings.Theme))
	fillCombo(a.setAccentCombo, personalizationLabels(accentOptions),
		personalizationOptionIndex(accentOptions, a.settings.Accent))
	fillCombo(a.setFontCombo, personalizationLabels(fontSizeOptions),
		personalizationOptionIndex(fontSizeOptions, a.settings.FontSize))
	opacityLabels := make([]string, len(windowOpacityOptions))
	for i, opacity := range windowOpacityOptions {
		opacityLabels[i] = fmt.Sprintf("%d%%", opacity)
		if opacity == 100 {
			opacityLabels[i] = "100% (zalecane)"
		}
	}
	fillCombo(a.setOpacityCombo, opacityLabels,
		windowOpacityIndex(a.settings.WindowOpacity))
}

func (a *launcherApp) refreshSettingsControls() {
	setText(a.setCLIEdit, a.cli)
	whileSel := 0
	if a.settings.WhilePlaying == "minimize" {
		whileSel = 1
	}
	if a.setWhileCombo != 0 {
		sendMessage(a.setWhileCombo, cbSetCurSel, uintptr(whileSel), 0)
	}
	setCheckState(a.setCheckUpd, a.settings.CheckUpdatesOnStart)
	if a.settings.LastPlayed != "" {
		setText(a.lastPlayed, "Ostatnie uruchomienie: "+a.settings.LastPlayed)
	}
	a.refreshPersonalizationControls()
}

// updateProfile odświeża nazwę i awatar w prawym górnym rogu.
func (a *launcherApp) updateProfile() {
	name := profileDisplayName(a.accounts, a.settings.SelectedAccount,
		a.settings.CachedAccount, a.accountKnown)
	setText(a.profileName, name)
	setText(a.profileAvatar, name)
	if a.profileAvatar != 0 {
		proc(user32, "InvalidateRect").Call(a.profileAvatar, 0, 0)
	}
	if a.profileName != 0 {
		proc(user32, "InvalidateRect").Call(a.profileName, 0, 0)
	}
}

// updateHomeStatus renders only from cache — no disk or CLI access, so it
// can be called freely on the UI thread. Paths live in Install/Instances.
func (a *launcherApp) updateHomeStatus() {
	a.updateProfile()
	data := homeStatusData{
		CLIFound:     a.cli != "",
		Loading:      a.loading,
		Version:      a.settings.SelectedVersion,
		AccountKnown: a.accountKnown,
	}
	if inst, ok := a.selectedInstance(); ok {
		data.InstanceName = inst.DisplayName()
	}
	for _, acc := range a.accounts {
		if acc.Selected || acc.Name == a.settings.SelectedAccount {
			data.AccountName = acc.Name
			break
		}
	}
	if data.AccountName == "" && len(a.accounts) > 0 {
		data.AccountName = a.accounts[0].Name
	}
	if scan, ok := a.cachedScan(); ok {
		data.ScanKnown = true
		data.Render, data.LOD, data.Mods = scan.Render, scan.LOD, len(scan.Mods)
		data.ZoomText = scan.ZoomText
		if a.zoomStatus != 0 && scan.ZoomText != "" {
			setText(a.zoomStatus, scan.ZoomText)
		}
	}
	setText(a.homeStatus, crlf(formatHomeStatus(data)))
	if a.homeZoomHint != 0 {
		// Prawdziwy stan zooma z biblioteki (skan instancji);
		// launcher sam żadnego zooma nie włącza.
		if scan, ok := a.cachedScan(); ok && scan.ZoomText != "" {
			setText(a.homeZoomHint, scan.ZoomText)
		} else {
			setText(a.homeZoomHint, "Zoom: dodaj InfiniteZoom z Biblioteki modów (C + kółko).")
		}
	}

	// Nieaktualny baner (np. „brak instancji/konta”, gdy instancja
	// i konto już są) znika po odświeżeniu statusu.
	if a.crashBanner && crashBannerStale(a.prevCause.Kind, a.cli != "",
		data.InstanceName != "", data.AccountName != "") {
		a.prevCrash = false
		a.setCrashBannerVisible(false)
	}

	var diag strings.Builder
	if a.cli == "" {
		diag.WriteString("Oficjalny launcher Horizona: nie znaleziono.\n" +
			"Zainstaluj go przyciskiem poniżej albo wskaż plik w Ustawieniach launchera.\n")
	} else {
		diag.WriteString("Oficjalny launcher Horizona:\n" + a.cli + "\n")
	}
	if inst, ok := a.selectedInstance(); ok {
		fmt.Fprintf(&diag, "\nInstancja: %s (CLI: %s)\nFolder: %s\n",
			inst.DisplayName(), inst.CLIArgName(), inst.Path)
	}
	if len(a.cliInstances) > 0 {
		diag.WriteString("\nInstancje według oficjalnego launchera: " +
			strings.Join(cliInstanceNames(a.cliInstances), ", ") + "\n")
	}
	diag.WriteString("\nLogowanie Microsoft, silnik gry i aktualizacje obsługuje oficjalny Horizon.")
	setText(a.installStatus, crlf(diag.String()))
}

// fetchAccountsAndVersions odświeża status etapowo (instancje, konto,
// wersje sekwencyjnie) — bez równoległych procesów CLI.
func (a *launcherApp) fetchAccountsAndVersions() {
	a.refreshAll(true)
}

func (a *launcherApp) fetchRemote(force bool) {
	_ = force
	a.refreshAll(true)
}

func (a *launcherApp) refreshAccountVersionControls() {
	a.updateProfile()
	var accLabels []string
	accSel := 0
	for i, acc := range a.accounts {
		label := acc.Name
		if acc.Selected {
			label += " (gra)"
			accSel = i
		}
		if acc.Name == a.settings.SelectedAccount {
			accSel = i
		}
		accLabels = append(accLabels, label)
	}
	if len(accLabels) == 0 {
		if a.accountKnown {
			accLabels = []string{"(brak zalogowanego konta)"}
		} else {
			accLabels = []string{"(sprawdzam konto…)"}
		}
	}
	fillCombo(a.homeAccountCombo, accLabels, accSel)

	verLabels := append([]string{"Najnowsza stabilna"}, a.versions...)
	verSel := 0
	for i, v := range a.versions {
		if v == a.settings.SelectedVersion {
			verSel = i + 1
		}
	}
	fillCombo(a.homeVersionCombo, verLabels, verSel)
	if len(a.versions) == 0 {
		fillList(a.verList, []string{"(brak znanych buildów — odśwież)"})
	}
	if len(a.versions) > 0 {
		fillList(a.verList, a.versions)
		setText(a.verInfo, crlf("Zainstalowane buildy:\n"+strings.Join(a.versions, "\n")+
			"\n\nWybrany build ustawisz dla aktywnej instancji przyciskiem poniżej."))
	}
}

// refreshModsAndPacks forces a background rescan; rendering uses cache.
func (a *launcherApp) refreshModsAndPacks() {
	a.modsDirty = true
	if _, ok := a.cachedScan(); ok && a.section == secMods {
		a.renderModsAndPacks()
	}
	a.requestScan()
}

func (a *launcherApp) renderModsAndPacks() {
	scan, ok := a.cachedScan()
	if !ok {
		fillList(a.modsList, []string{"(ładowanie…)"})
		fillList(a.packsList, []string{"(ładowanie…)"})
		fillCombo(a.worldCombo, []string{"(ładowanie…)"}, 0)
		fillList(a.datapacksList, []string{"(ładowanie…)"})
		return
	}
	a.modsDirty = false
	a.mods = scan.Mods
	var labels []string
	for _, mod := range a.mods {
		mark := "[ ]"
		if mod.Wlaczony {
			mark = "[x]"
		}
		labels = append(labels, fmt.Sprintf("%s %s (%s)", mark, mod.ID, mod.Rodzaj))
	}
	if len(labels) == 0 {
		labels = []string{"(brak modów .hmod)"}
	}
	fillList(a.modsList, labels)

	kind := "resource"
	if comboSel(a.packKindCombo) == 1 {
		kind = "shader"
	}
	if kind == "shader" {
		a.packs = scan.ShaderPacks
	} else {
		a.packs = scan.ResourcePacks
	}
	var packLabels []string
	for _, p := range a.packs {
		packLabels = append(packLabels, p.Name)
	}
	if len(packLabels) == 0 {
		packLabels = []string{"(brak paczek)"}
	}
	fillList(a.packsList, packLabels)

	a.worlds = scan.Worlds
	if len(a.worlds) == 0 {
		fillCombo(a.worldCombo, []string{"(brak światów)"}, 0)
		fillList(a.datapacksList, []string{"(brak data packów)"})
		a.datapacks = nil
		return
	}
	fillCombo(a.worldCombo, a.worlds, 0)
	a.refreshDatapacks()
}

func (a *launcherApp) refreshDatapacks() {
	scan, ok := a.cachedScan()
	if !ok || len(a.worlds) == 0 {
		return
	}
	idx := comboSel(a.worldCombo)
	if idx < 0 || idx >= len(a.worlds) {
		idx = 0
	}
	a.datapacks = scan.Datapacks[a.worlds[idx]]
	var labels []string
	for _, p := range a.datapacks {
		labels = append(labels, p.Name)
	}
	if len(labels) == 0 {
		labels = []string{"(brak data packów)"}
	}
	fillList(a.datapacksList, labels)
}

// refreshGameSettings forces a background rescan; rendering uses cache.
func (a *launcherApp) refreshGameSettings() {
	a.gameDirty = true
	if _, ok := a.cachedScan(); ok && a.section == secGameSettings {
		a.renderGameSettings()
	}
	a.requestScan()
}

func (a *launcherApp) renderGameSettings() {
	inst, ok := a.selectedInstance()
	if !ok {
		setText(a.gameCurrent, "Brak aktywnej instancji.")
		return
	}
	scan, cached := a.cachedScan()
	if !cached {
		setText(a.gameCurrent, "Ładowanie ustawień instancji „"+inst.DisplayName()+"”…")
		return
	}
	a.gameDirty = false
	if a.zoomStatus != 0 && scan.ZoomText != "" {
		setText(a.zoomStatus, scan.ZoomText)
	}
	setText(a.gameCurrent, fmt.Sprintf(
		"Aktywna instancja: %s — render %d chunków, LOD %d chunków.",
		inst.DisplayName(), scan.Render, scan.LOD))
	setText(a.renderEdit, fmt.Sprintf("%d", scan.Render))
	lodOptions := []int{0, 64, 128, 256, 512, 1024}
	sel := 3
	for i, v := range lodOptions {
		if v == scan.LOD {
			sel = i
		}
	}
	sendMessage(a.lodCombo, cbSetCurSel, uintptr(sel), 0)
	a.backups = scan.Backups
	if len(a.backups) == 0 {
		fillList(a.backupsList, []string{"(brak kopii — powstaną przy pierwszej zmianie)"})
	} else {
		fillList(a.backupsList, a.backups)
	}
}

// ---------- Biblioteka modów ----------

func buildLibrarySection(a *launcherApp) {
	s := secLibrary
	a.title(s, "Biblioteka modów")
	a.label(s, fmt.Sprintf("%d przetłumaczone mody wbudowane w launcher — jeden klik instaluje i włącza mod w wybranej instancji. "+
		"GRAJ buduje włączone mody razem z grą; konflikty grup launcher rozwiązuje sam.", len(libraryCatalog)),
		contentX, 206, contentW, 36, false)
	a.group(s, "Mody biblioteki", contentX, 250, 560, 462)
	a.label(s, "Szukaj", contentX+24, 282, 64, 20, true)
	a.libSearchEdit = a.edit(s, contentX+88, 276, 224, 36, false, false)
	a.label(s, "Kategoria", contentX+328, 282, 88, 20, true)
	a.libCategoryCombo = a.combo(s, contentX+416, 276, 120, idLibCategoryCombo)
	cats := append([]string{"Wszystkie"}, libraryCategories()...)
	fillCombo(a.libCategoryCombo, cats, 0)
	a.libList = a.list(s, contentX+24, 326, 512, 362, idLibList)
	a.group(s, "Szczegóły", contentX+576, 250, 368, 462)
	a.libDetail = a.edit(s, contentX+600, 278, 320, 300, true, true)
	a.button(s, "Zainstaluj i włącz", contentX+600, 598, 320, 40, idLibInstall)
	a.button(s, "Włącz / wyłącz", contentX+600, 646, 152, 40, idLibToggle)
	a.button(s, "Odśwież", contentX+768, 646, 152, 40, idLibRefresh)
	a.libStatus = a.label(s, "", contentX, 724, contentW, 40, false)
	a.setColorRole(a.libStatus, colorRoleMuted)
}

// selectedLibraryMod: mod zaznaczony na filtrowanej liście.
func (a *launcherApp) selectedLibraryMod() (LibraryMod, bool) {
	idx := listSel(a.libList)
	if idx < 0 || idx >= len(a.libFiltered) {
		return LibraryMod{}, false
	}
	return libraryCatalog[a.libFiltered[idx]], true
}

// refreshLibrary odświeża filtrowaną listę i szczegóły z aktywnej
// instancji. Zachowuje zaznaczony mod; licznik pokazuje łącznie /
// włączone / pokazane po filtrze.
func (a *launcherApp) refreshLibrary() {
	if a.libList == 0 {
		return
	}
	prevID := ""
	if m, ok := a.selectedLibraryMod(); ok {
		prevID = m.ID
	}
	category := "Wszystkie"
	if a.libCategoryCombo != 0 {
		cats := append([]string{"Wszystkie"}, libraryCategories()...)
		if idx := comboSel(a.libCategoryCombo); idx >= 0 && idx < len(cats) {
			category = cats[idx]
		}
	}
	query := ""
	if a.libSearchEdit != 0 {
		query = getText(a.libSearchEdit)
	}
	a.libFiltered = filterLibraryMods(category, query)
	inst, ok := a.selectedInstance()
	hasInst := ok && inst.Path != ""
	statuses := map[int]LibraryModStatus{}
	enabledCount := 0
	if hasInst {
		enabledCount = libraryEnabledCount(inst.Path)
		idx := scanLibraryInstance(inst.Path)
		for _, catIdx := range a.libFiltered {
			statuses[catIdx] = idx.status(inst.Path, libraryCatalog[catIdx])
		}
	}
	items := make([]string, 0, len(a.libFiltered))
	sel := 0
	for row, catIdx := range a.libFiltered {
		m := libraryCatalog[catIdx]
		if m.ID == prevID {
			sel = row
		}
		if hasInst {
			st := statuses[catIdx]
			mark := "○"
			if st.Enabled {
				mark = "●"
			}
			items = append(items, mark+" "+m.Name+" — "+st.Label())
		} else {
			items = append(items, "○ "+m.Name+" ("+m.Category+")")
		}
	}
	if len(items) == 0 {
		items = []string{"(brak modów dla tego filtra)"}
	}
	fillList(a.libList, items)
	sendMessage(a.libList, lbSetCurSel, uintptr(sel), 0)
	if hasInst {
		setText(a.libStatus, fmt.Sprintf(
			"Modów w bibliotece: %d, włączonych: %d, pokazano: %d. Instancja: %s. "+
				"● = włączony; dwuklik na liście włącza/wyłącza. Konflikty grup launcher rozwiązuje sam.",
			len(libraryCatalog), enabledCount, len(a.libFiltered), inst.DisplayName()))
	} else {
		setText(a.libStatus, fmt.Sprintf(
			"Modów w bibliotece: %d, pokazano: %d. Wybierz instancję na Starcie, żeby instalować mody.",
			len(libraryCatalog), len(a.libFiltered)))
	}
	a.renderLibraryDetail()
}

func (a *launcherApp) renderLibraryDetail() {
	if a.libDetail == 0 {
		return
	}
	m, ok := a.selectedLibraryMod()
	if !ok {
		setText(a.libDetail, crlf("Brak moda dla tego filtra.\n\nZmień wyszukiwarkę albo kategorię."))
		return
	}
	status := "niezainstalowany"
	if inst, has := a.selectedInstance(); has && inst.Path != "" {
		status = libraryModStatus(inst.Path, m).Label()
	}
	text := m.Name + "\n\n" + m.Description +
		"\n\nKategoria: " + m.Category +
		"\nKlawisz: " + m.Key +
		"\nWersja: " + m.Version +
		"\nStatus: " + status
	if m.HudSlot != "" {
		text += "\nSlot HUD: " + m.HudSlot
	}
	if m.Config != "" {
		text += "\nConfig: " + m.Config
	}
	if m.Conflict != "" {
		var others []string
		for _, other := range libraryCatalog {
			if other.ID != m.ID && other.Conflict == m.Conflict {
				others = append(others, other.Name)
			}
		}
		text += "\n\nKonflikt: naraz działa tylko jeden z grupy: " +
			m.Name + ", " + strings.Join(others, ", ") +
			". Launcher sam wyłączy pozostałe."
	}
	text += "\n\nConfig w grze: Opcje > Mody > " + m.Name + " > Config (jeśli mod ma opcje)."
	setText(a.libDetail, crlf(text))
}
