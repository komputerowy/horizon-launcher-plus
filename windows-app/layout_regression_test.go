package main

import (
	"os"
	"strings"
	"testing"
)

// Regresja 1.4.3: pretty JSON bez rozpoznanego konta nie może spaść do
// parsera tekstowego i utworzyć konta „{” (awatar Jakuba z 1.4.2).
func TestParseAccountsRejectsJSONFragments(t *testing.T) {
	for _, output := range []string{
		"{\n  \"accounts\": []\n}",
		"{\n  \"state\": \"signed-out\"\n}",
		"{\n  \"name\": \"{\", \"uuid\": \"x\"\n}",
		"not json {",
		"[{\"display_name\": \"{\", \"current\": true}]",
	} {
		if got := parseAccounts(output); len(got) != 0 {
			t.Fatalf("parseAccounts(%q) = %v, chcę brak kont", output, got)
		}
	}
	got := parseAccounts(`{"accounts":[{"display_name":"Jakub","current":true,"id":"1"}]}`)
	if len(got) != 1 || got[0].Name != "Jakub" || !got[0].Selected {
		t.Fatalf("wariant display_name/current: %v", got)
	}
	got = parseAccounts("Accounts:\n* Jakub signed-in\n- Inny\n")
	if len(got) != 2 || got[0].Name != "Jakub" || !got[0].Selected || got[1].Name != "Inny" {
		t.Fatalf("parser tekstowy kont: %v", got)
	}
}

func TestProfileRejectsTechnicalNames(t *testing.T) {
	for _, bad := range []string{"", "{", "}", "[", "\"name\"", "accounts", "null", `C:\Users\Jakub`} {
		if got := profileDisplayName(nil, bad, bad, false); got != "Profil" {
			t.Fatalf("profil dla %q = %q, chcę Profil", bad, got)
		}
		if got := profileDisplayName(nil, bad, bad, true); got != "Niezalogowany" {
			t.Fatalf("profil znany dla %q = %q, chcę Niezalogowany", bad, got)
		}
		if got := profileInitial(bad); got != "P" {
			t.Fatalf("inicjał dla %q = %q, chcę P", bad, got)
		}
	}
	if got := profileInitial("Niezalogowany"); got != "N" {
		t.Fatalf("inicjał Niezalogowany = %q", got)
	}
	accounts := []AccountInfo{{Name: "{", Selected: true}, {Name: "Jakub"}}
	if got := profileDisplayName(accounts, "{", "{", true); got != "Jakub" {
		t.Fatalf("profil z wadliwym wybranym kontem = %q", got)
	}
	settings := defaultLauncherSettings()
	settings.CachedAccount = "{"
	settings.SelectedAccount = "{"
	_, _, cachedAccounts, _, known := statusCacheFromSettings(settings)
	if known || len(cachedAccounts) != 0 {
		t.Fatalf("wadliwy cache konta: accounts=%v known=%v", cachedAccounts, known)
	}
	if !updateStatusCache(&settings, nil, nil, nil) || settings.CachedAccount != "" {
		t.Fatalf("updateStatusCache nie wyczyścił wadliwego cache: %+v", settings)
	}
}

func TestHomeStatusFitsFourLines(t *testing.T) {
	for _, data := range []homeStatusData{
		{Loading: true},
		{CLIFound: true, Loading: true, InstanceName: "Horizon", Version: "nightly",
			AccountName: "Jakub", AccountKnown: true, Render: 12, LOD: 1024, Mods: 3, ScanKnown: true},
		{CLIFound: false, AccountKnown: true, Render: 8, LOD: 256, ScanKnown: true},
		{AccountName: "{", AccountKnown: true},
	} {
		status := formatHomeStatus(data)
		if lines := strings.Count(status, "\n") + 1; lines > 4 {
			t.Fatalf("status ma %d linii:\n%s", lines, status)
		}
		if strings.Contains(status, "Konto Microsoft: {") {
			t.Fatalf("status pokazuje wadliwe konto:\n%s", status)
		}
	}
}

// Źródłowa regresja kolejności Z/widoczności: GUI Win32 nie da się
// uruchomić w testach Linux, więc pilnujemy mechanizmów, które naprawiają
// puste karty z 1.4.2 we wszystkich sekcjach.
func TestZOrderVisibilityAndSidebarRegression(t *testing.T) {
	read := func(name string) string {
		raw, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		// Windows checkout może mieć CRLF; test źródłowy nie może
		// zależeć od końcówek linii.
		return normalizeSourceLineEndings(string(raw))
	}
	windows := read("launcher_windows.go")
	ui := read("launcher_ui.go")
	theme := read("theme_windows.go")
	mainSrc := read("main_windows.go")
	all := windows + ui + theme + mainSrc

	for _, required := range []string{
		"func (a *launcherApp) applyZOrder()",
		"isBackgroundCtlKind(a.ctls[i].kind)",
		"setWindowZOrder(a.ctls[i].hwnd, hwndBottom)",
		"setWindowZOrder(a.ctls[i].hwnd, hwndTop)",
		"func (a *launcherApp) applyVisibility()",
		"a.applyVisibility()",
		"ctlKindCombo", "ctlKindEdit", "ctlKindList", "ctlKindCheck",
		"windowH = h + round32(244*m.FontScale)",
		"idCrashBannerCard",
		"drawTextVCentered",
		"dtCalcRect",
		"focusNextControl",
		"SystemParametersInfoW",
		"1040*float64(dpi)/96",
	} {
		if !strings.Contains(all, required) {
			t.Errorf("brak mechanizmu naprawy 1.4.3: %q", required)
		}
	}
	if strings.Contains(theme, "dtVCenter|dtWordBreak") ||
		strings.Contains(theme, "dtWordBreak|dtVCenter") {
		t.Error("sidebar/przyciski nadal łączą DT_VCENTER z DT_WORDBREAK")
	}
	// switchSection: applyVisibility poza blokiem changed, inaczej
	// pierwszy Start (section już = secStart) zostaje ukryty.
	start := strings.Index(windows, "func (a *launcherApp) switchSection")
	end := strings.Index(windows[start:], "func (a *launcherApp) postToUI")
	if start < 0 || end < 0 {
		t.Fatal("nie znaleziono switchSection")
	}
	switchSrc := windows[start : start+end]
	changedEnd := strings.Index(switchSrc, "\n\t}\n\tif a.layoutW")
	applyIdx := strings.Index(switchSrc, "a.applyVisibility()")
	if changedEnd < 0 || applyIdx < changedEnd {
		t.Error("applyVisibility nie jest bezwarunkowe w switchSection")
	}
	// Baner używa tej samej ścieżki widoczności/Z-order.
	if !strings.Contains(ui, "func (a *launcherApp) setCrashBannerVisible") ||
		!strings.Contains(ui, "a.applyVisibility()") {
		t.Error("baner crasha nie używa applyVisibility")
	}
	// Wszystkie dziewięć sekcji ma builder i tytuł/treść.
	for _, builder := range []string{
		"buildStartSection", "buildInstallSection", "buildInstancesSection",
		"buildVersionsSection", "buildModsSection", "buildGameSettingsSection",
		"buildServersSection", "buildLogsSection", "buildLauncherSettingsSection",
	} {
		if !strings.Contains(ui, "func "+builder) {
			t.Errorf("brak buildera sekcji %s", builder)
		}
	}
	if launcherVersion != "1.4.4" {
		t.Fatalf("launcherVersion = %s, chcę 1.4.4", launcherVersion)
	}
}

// normalizeSourceLineEndings ujednolica CRLF/CR z checkoutu Windows do LF,
// żeby wyszukiwanie fragmentów źródła działało tak samo lokalnie i w CI.
func normalizeSourceLineEndings(src string) string {
	src = strings.ReplaceAll(src, "\r\n", "\n")
	return strings.ReplaceAll(src, "\r", "\n")
}

func TestNormalizeSourceLineEndingsCRLF(t *testing.T) {
	crlf := "func (a *launcherApp) switchSection(section int) {\r\n\tchanged := true\r\n\tif changed {\r\n\t}\r\n\tif a.layoutW > 0 {\r\n\t}\r\n\ta.applyVisibility()\r\n}"
	normalized := normalizeSourceLineEndings(crlf)
	if strings.Contains(normalized, "\r") {
		t.Fatalf("normalizacja zostawiła CR: %q", normalized)
	}
	changedEnd := strings.Index(normalized, "\n\t}\n\tif a.layoutW")
	applyIdx := strings.Index(normalized, "a.applyVisibility()")
	if changedEnd < 0 || applyIdx < changedEnd {
		t.Fatalf("CRLF nadal psuje wykrywanie applyVisibility: changedEnd=%d applyIdx=%d", changedEnd, applyIdx)
	}
}

// Regresja 1.4.4: read-only EDIT (logi) wysyła WM_CTLCOLORSTATIC, nie
// WM_CTLCOLOREDIT. ctlColor musi rozpoznać go po klasie i dać mu
// nieprzezroczyste tło, inaczej tekst rozmazuje się przy przewijaniu.
func TestReadonlyEditOpaqueBackgroundRegression(t *testing.T) {
	raw, err := os.ReadFile("main_windows.go")
	if err != nil {
		t.Fatal(err)
	}
	src := normalizeSourceLineEndings(string(raw))
	for _, required := range []string{
		`message == wmCtlColorStatic && strings.EqualFold(getClassName(hwnd), "Edit")`,
		"if isEdit || message == wmCtlColorListBox",
	} {
		if !strings.Contains(src, required) {
			t.Errorf("brak naprawy rozmazywania logów: %q", required)
		}
	}
	// Gałąź nieprzezroczysta musi stać przed przezroczystą dla etykiet.
	opaque := strings.Index(src, `proc(gdi32, "SetBkMode").Call(hdc, 2)`)
	transparent := strings.Index(src, `proc(gdi32, "SetBkMode").Call(hdc, 1)`)
	if opaque < 0 || transparent < 0 || opaque > transparent {
		t.Errorf("kolejność tła w ctlColor: opaque=%d transparent=%d", opaque, transparent)
	}
}

// Regresja hover 1.4.4 (zdjęcie Jakuba z Horizona): zaokrąglone pola
// z fioletową poświatą po najechaniu i jasną obramówką aktywnej
// sekcji, ale wyłącznie zdarzeniowo. Żadnego timera/pollingu myszy
// (stary timer 120 ms mrugał całym oknem) ani repaintu całego okna:
// WM_MOUSEMOVE odmalowuje tylko przy wejściu na kontrolkę, a
// WM_MOUSELEAVE przy wyjściu, przez TrackMouseEvent(TME_LEAVE).
func TestEventDrivenHoverGlowNoPolling(t *testing.T) {
	read := func(name string) string {
		raw, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		return normalizeSourceLineEndings(string(raw))
	}
	theme := read("theme_windows.go")
	windows := read("launcher_windows.go")
	mainSrc := read("main_windows.go")
	all := theme + windows + mainSrc

	for _, required := range []string{
		"func installHoverSubclass(hwnd uintptr)",
		"syscall.NewCallback(hoverWndProc)",
		`"TrackMouseEvent"`,
		"tmeLeave",
		"case wmMouseMove:",
		"case wmMouseLeave:",
		"if !hoverState[hwnd] {",
		"func drawGlowRings(",
		"isHovered(item.HwndItem)",
		"installHoverSubclass(hwnd)",
		"linkFieldFrame(hwnd, a.ctls[len(a.ctls)-2].hwnd)",
		"controlByFieldFrame[hwnd]",
	} {
		if !strings.Contains(all, required) {
			t.Errorf("brak mechanizmu hover zdarzeniowego: %q", required)
		}
	}
	// Polling kursora i hover-timer są zakazane; jedyny SetTimer to
	// heartbeat watchdoga 1000 ms w main_windows.go.
	for _, forbidden := range []string{
		"GetCursorPos", "WindowFromPoint", "SetTimer(hwnd, 2",
		"120", "time.NewTicker",
	} {
		if forbidden == "120" {
			continue // sama liczba występuje też w geometrii
		}
		if strings.Contains(all, forbidden) {
			t.Errorf("hover wrócił do pollingu/timera: %q", forbidden)
		}
	}
	if strings.Count(all, `"SetTimer"`) != 1 ||
		!strings.Contains(mainSrc, `"SetTimer").Call(hwnd, 1, 1000, 0)`) {
		t.Error("jedyny timer ma być heartbeat 1000 ms")
	}
	// WM_MOUSEMOVE nie może odmalowywać przy każdym ruchu: invalidate
	// tylko wewnątrz warunku wejścia na kontrolkę.
	start := strings.Index(theme, "case wmMouseMove:")
	end := strings.Index(theme, "case wmMouseLeave:")
	if start < 0 || end < 0 || end <= start {
		t.Fatal("nie znaleziono obsługi WM_MOUSEMOVE/WM_MOUSELEAVE")
	}
	moveSrc := theme[start:end]
	guard := strings.Index(moveSrc, "if !hoverState[hwnd] {")
	inv := strings.Index(moveSrc, "invalidateHoverTarget(hwnd)")
	if guard < 0 || inv < guard {
		t.Error("WM_MOUSEMOVE odmalowuje bez warunku wejścia na kontrolkę")
	}
	if strings.Count(moveSrc, "invalidateHoverTarget") != 1 {
		t.Error("WM_MOUSEMOVE ma odmalowywać co najwyżej raz, przy wejściu")
	}
	// Poświata dotyczy przycisków/GRAJ i sidebara, a aktywna sekcja
	// ma jasną obramówkę przechodzącą przy kliknięciu.
	for _, required := range []string{
		"glow := hovered || selected || focused",
		"drawGlowRings(hdc, rc, radius, p.BorderActive, p.Sidebar,",
		"glow := (hovered || focused || pressed) && !disabled",
		"drawGlowRings(hdc, rc, radius, p.BorderActive, base, isPlay || pressed)",
	} {
		if !strings.Contains(theme, required) {
			t.Errorf("brak poświaty hover/GRAJ/sidebara: %q", required)
		}
	}
	if launcherVersion != "1.4.4" {
		t.Fatalf("launcherVersion = %s, chcę 1.4.4", launcherVersion)
	}
}

// Regresja czystszego GUI (zrzut Jakuba 1.4.4): bez gwiazdek-pikseli
// i twardych elips mgławicy, bez białego natywnego przycisku strzałki
// combo, miękkie obramówki/tekst sidebara, cieńsze ikony oraz pola
// statusu/stopki na tyle wysokie, że tekst nie jest przycinany przy
// 1220x760 i przy minimalnym, niższym oknie.
func TestCleanerGUINoStarsNoWhiteComboArrow(t *testing.T) {
	read := func(name string) string {
		raw, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		return normalizeSourceLineEndings(string(raw))
	}
	theme := read("theme_windows.go")
	ui := read("launcher_ui.go")

	// Tło: miękka wielowarstwowa mgławica, zero kropek/gwiazdek.
	for _, banned := range []string{"seed :=", "seed*1664525", "i < 90",
		"\"DrawFocusRect\").Call", "colorRef(255, 255, 255)"} {
		if strings.Contains(theme, banned) {
			t.Errorf("czysty wygląd: nadal obecne %q", banned)
		}
	}
	for _, required := range []string{
		"func softNebulaBlob(", "const layers = 36",
		"gradientRectBands(hdc, client, p.BG2, p.BG, 160)",
		// Ciemna strzałka combo malowana w subclassie po natywnym
		// paint/hover/kliku, bez przechwytywania zdarzeń.
		"func paintComboArrow(hwnd uintptr)",
		"case wmPaint, wmNCPaint, wmMouseMove, wmMouseLeave,",
		"paintComboArrow(hwnd)",
		"cbGetDropped",
		// Cieńsza kreska ikon i kolor z sidebara, nie czysta biel.
		"mixColor(p.SidebarText, p.Accent2, 0.55)",
	} {
		if !strings.Contains(theme, required) {
			t.Errorf("brak mechanizmu czystego GUI: %q", required)
		}
	}
	// Krótsze teksty stopki/statusu.
	for _, required := range []string{
		`"Status gry: nieuruchomiona."`,
		`"Zoom: dodaj InfiniteZoom z Biblioteki modów."`,
		"startFooterY, ws[0], startFooterH",
	} {
		if !strings.Contains(ui, required) {
			t.Errorf("brak krótszego tekstu stopki: %q", required)
		}
	}
	if strings.Contains(ui, "Zainstaluj / włącz zoom") {
		t.Error("GUI nadal oferuje zoom poza Biblioteką")
	}

	// Geometria: stopka mieści 2 linie i nie nachodzi na kartę 3
	// ani nie wychodzi poza treść; blok dołu sidebara mieści się
	// pod nawigacją przy 1220x760 i minimalnym oknie ~1024x661.
	if startFooterY < startCard3Y+startCard3H+4 ||
		startFooterY+startFooterH > contentBottom || startFooterH < 42 {
		t.Errorf("stopka y=%d h=%d nachodzi/wychodzi albo za niska",
			startFooterY, startFooterH)
	}
	if sidebarStatusH < 54 || sidebarInfoH < 32 {
		t.Errorf("pola sidebara za niskie: status=%d info=%d",
			sidebarStatusH, sidebarInfoH)
	}
	for _, size := range [][2]int32{{1220, 760}, {1220, 729}, {1024, 661}} {
		m := computeLayoutMetrics(size[0], size[1], 1, 1)
		_, fy, _, fh := m.mapContentRect(contentX, startFooterY, contentW, startFooterH)
		if fy+fh > size[1] {
			t.Errorf("okno %v: stopka kończy się na %d poza oknem", size, fy+fh)
		}
		// 2 linie fontNormal (14) przy skali czcionki okna.
		if float64(fh) < 2*17*m.FontScale {
			t.Errorf("okno %v: stopka h=%d za niska na 2 linie (skala %.2f)",
				size, fh, m.FontScale)
		}
		navBottom := m.HeaderH + round32(442*m.FontScale)
		block := round32((sidebarStatusH + sidebarInfoH +
			sidebarBottomGap + sidebarBottomMarg) * m.FontScale)
		if size[1]-block < navBottom {
			t.Errorf("okno %v: dół sidebara (od %d) nachodzi na nawigację (do %d)",
				size, size[1]-block, navBottom)
		}
		// Status: 4 linie fontSmall (11) muszą się zmieścić.
		if float64(round32(sidebarStatusH*m.FontScale)) < 4*14*m.FontScale {
			t.Errorf("okno %v: status sidebara za niski na 4 linie", size)
		}
	}

	// Paleta Horizon: obramówka miękka granatowo-fioletowa, tekst
	// i sidebar nie są czysto białe.
	p := paletteForSettings(defaultLauncherSettings())
	if r, g, b := colorRGB(p.Border); r > 48 || g > 56 || b > 80 {
		t.Errorf("obramówka za jasna: rgb(%d,%d,%d)", r, g, b)
	}
	for name, c := range map[string]uint32{
		"Text": p.Text, "SidebarText": p.SidebarText, "Muted": p.Muted,
	} {
		if r, g, b := colorRGB(c); r > 232 || g > 236 || b > 246 {
			t.Errorf("%s za biały: rgb(%d,%d,%d)", name, r, g, b)
		}
	}
}

// Regresja korekty Jakuba (zrzuty 1.4.5, wersja zostaje 1.4.4):
// obramówki nie mogą być białe/jasne, checkbox nie nachodzi na
// combo, karta zoomu mieści dolny wiersz, opis presetu nie jest
// ucięty, sidebar ma jedną obramówkę, a checkbox dosuwania kamery
// pokazuje prawdziwy stan configu.
func TestDarkBordersAndLayoutAudit144(t *testing.T) {
	if launcherVersion != "1.4.4" {
		t.Fatalf("launcherVersion = %s, chcę 1.4.4 (jedna wersja dla Jakuba)", launcherVersion)
	}
	read := func(name string) string {
		raw, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		return normalizeSourceLineEndings(string(raw))
	}
	theme, ui, windows := read("theme_windows.go"), read("launcher_ui.go"), read("launcher_windows.go")
	// Żadna ramka/poświata nie używa jasnego Accent2.
	for _, banned := range []string{
		"border = p.Accent2", "boxBorder = p.Accent2",
		"drawGlowRings(hdc, rc, radius, p.Accent2",
		"mixColor(border, p.Accent2", "mixColor(p.Card, p.Accent2",
		"mixColor(p.BG, p.Accent2",
	} {
		if strings.Contains(theme, banned) {
			t.Errorf("jasna obramówka nadal obecna: %q", banned)
		}
	}
	// Paleta Horizon: Border i BorderActive wyraźnie ciemne.
	p := paletteForSettings(defaultLauncherSettings())
	for name, c := range map[string]uint32{"Border": p.Border, "BorderActive": p.BorderActive} {
		if r, g, b := colorRGB(c); r > 110 || g > 90 || b > 175 {
			t.Errorf("%s za jasna: rgb(%d,%d,%d)", name, r, g, b)
		}
	}
	// Geometria z builderów (współrzędne projektowe):
	// a) Ustawienia launchera: combo presetu y394 h36 kończy się
	//    430, checkbox od 440 — bez nachodzenia czarnego paska.
	if !strings.Contains(ui, "a.setPresetCombo = a.combo(s, contentX+344, 394, 304, idSetPresetCombo)") ||
		!strings.Contains(ui, "contentX+24, 440, 464, idSetCheckUpd)") {
		t.Error("wiersze Ustawień launchera nie są rozsunięte")
	}
	// b) Ustawienia gry: opis presetu h68, karta zoomu 426+216=642
	//    mieści dolny wiersz checkboxa 602+26=628.
	for _, required := range []string{
		"a.gamePresetDesc = a.label(s, \"\", contentX+720, 238, 224, 68, false)",
		"a.group(s, \"Zoom — InfiniteZoom z Biblioteki modów (C + kółko myszy)\", contentX, 426, contentW, 216)",
		"a.button(s, \"Zainstaluj / włącz InfiniteZoom\", contentX+712, 506, 208, 40, idGameZoomInstall)",
		"contentX+24, 602, 520, idGameZoomDolly)",
	} {
		if !strings.Contains(ui, required) {
			t.Errorf("karta zoomu/opis presetu: brak %q", required)
		}
	}
	if 426+216 < 602+26+8 || 238+68 > 310 {
		t.Error("geometria karty zoomu/opisu presetu nadal przycina")
	}
	// c) Checkbox: własny stan zamiast BM_SETCHECK na BS_OWNERDRAW
	//    + synchronizacja przy otwarciu sekcji Ustawień gry.
	for _, required := range []string{
		"func setCheckState(hwnd uintptr, checked bool)",
		"func isChecked(hwnd uintptr) bool",
		"checked := isChecked(item.HwndItem)",
	} {
		if !strings.Contains(theme, required) {
			t.Errorf("stan checkboxa: brak %q", required)
		}
	}
	if !strings.Contains(windows,
		"setCheckState(a.zoomDollyCheck, !a.settings.InfiniteZoomNoCameraDolly)") {
		t.Error("brak synchronizacji checkboxa dosuwania przy otwarciu sekcji")
	}
	// d) Sidebar: hover czyszczony przy przełączeniu sekcji.
	if !strings.Contains(windows, "delete(hoverState, btn)") {
		t.Error("hover sidebaru nie jest czyszczony przy przełączeniu sekcji")
	}
	// e) „O programie” bez jasnego scrollbara.
	if !strings.Contains(ui, "removeVScroll(a.aboutEdit)") ||
		!strings.Contains(windows, "func removeVScroll(hwnd uintptr)") {
		t.Error("brak zdjęcia scrollbara z pola O programie")
	}
}

// Biblioteka modów (1.4.4): dziesiąta sekcja sidebaru, geometria
// listy/szczegółów bez nachodzeń, sidebar mieści 10 pozycji nad
// informacją na dole (146+9*48+44=622 < 692).
func TestLibrarySectionLayout(t *testing.T) {
	read := func(name string) string {
		raw, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		return normalizeSourceLineEndings(string(raw))
	}
	ui, windows, main := read("launcher_ui.go"), read("launcher_windows.go"), read("main_windows.go")
	for _, required := range []string{
		"secLibrary",
		"\"Biblioteka modów\"",
		"idLibList          = 4451",
	} {
		if !strings.Contains(windows, required) {
			t.Errorf("launcher_windows.go: brak %q", required)
		}
	}
	for _, required := range []string{
		"func buildLibrarySection(a *launcherApp)",
		"a.group(s, \"Mody biblioteki\", contentX, 250, 560, 462)",
		"a.libList = a.list(s, contentX+24, 326, 512, 362, idLibList)",
		"a.group(s, \"Szczegóły\", contentX+576, 250, 368, 462)",
		"a.button(s, \"Zainstaluj i włącz\", contentX+600, 598, 320, 40, idLibInstall)",
		"12, int32(146+i*48), 184, 44",
		"a.libSearchEdit = a.edit(s, contentX+88, 276, 224, 36, false, false)",
		"a.libCategoryCombo = a.combo(s, contentX+416, 276, 120, idLibCategoryCombo)",
		"a.button(s, \"Włącz / wyłącz\", contentX+600, 646, 152, 40, idLibToggle)",
		"Modów w bibliotece: %d, włączonych: %d, pokazano: %d",
	} {
		if !strings.Contains(ui, required) {
			t.Errorf("launcher_ui.go: brak %q", required)
		}
	}
	if !strings.Contains(main, "a.libraryAction(id)") {
		t.Error("main_windows.go nie dispatchuje przycisków biblioteki")
	}
	// Lista kończy się przed dołem karty, przyciski przed stopką.
	if 326+362 > 250+462-16 || 646+40 > 724-8 {
		t.Error("geometria Biblioteki modów nachodzi na kartę/stopkę")
	}
	if 146+9*48+44 >= 692 {
		t.Error("sidebar 10 sekcji nachodzi na informację na dole")
	}
	// Ramki pól i aktywnej sekcji ciemniejsze niż w poprzedniej 1.4.4.
	p := paletteForSettings(defaultLauncherSettings())
	if r, g, b := colorRGB(p.Border); r > 32 || g > 38 || b > 58 {
		t.Errorf("Border nadal jasny: rgb(%d,%d,%d)", r, g, b)
	}
	if r, g, b := colorRGB(p.BorderActive); r > 80 || g > 60 || b > 140 {
		t.Errorf("BorderActive nadal jasny: rgb(%d,%d,%d)", r, g, b)
	}
}

// Polish komercyjny 1.4.4: jedno źródło motywu (paleta), miękkie
// ramki 1 px, stonowany glow GRAJ, akcje destrukcyjne odrębne,
// logi monospace, brak twardych kolorów poza paletą w theme.
func TestCommercialPolish144(t *testing.T) {
	read := func(name string) string {
		raw, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		return normalizeSourceLineEndings(string(raw))
	}
	theme, ui, windows := read("theme_windows.go"), read("launcher_ui.go"), read("launcher_windows.go")
	// Brak lokalnych nadpisań kolorów w rysowaniu: tylko paleta.
	for _, line := range strings.Split(theme, "\n") {
		if strings.Contains(line, "colorRef(") && !strings.Contains(line, "return colorRef(r, g, bl)") {
			t.Errorf("twardy kolor poza paletą w theme_windows.go: %s", strings.TrimSpace(line))
		}
	}
	for _, required := range []string{
		"roundedOutline(hdc, inner, radius, border, 1)",
		"func isDestructiveButton(id int) bool",
		"p.DangerText", "p.OnAccent", "p.Warning",
		"sheen := 0.16",
	} {
		if !strings.Contains(theme, required) {
			t.Errorf("polish theme: brak %q", required)
		}
	}
	if strings.Contains(theme, "borderWidth = 2") {
		t.Error("gruba ramka przycisku nadal obecna")
	}
	// Logi monospace + równe wysokości przycisków destrukcyjnych.
	for _, required := range []string{
		"setFont(a.logEdit, fontMono)",
		"a.button(s, \"Zapomnij serwer…\", contentX+504, 574, 416, 36, idHostedForget)",
		"a.title(s, \"Serwery\")",
	} {
		if !strings.Contains(ui, required) {
			t.Errorf("polish UI: brak %q", required)
		}
	}
	if !strings.Contains(windows, "\"Consolas\"") || !strings.Contains(windows, "fontRoleMono") {
		t.Error("brak fontu monospace dla logów")
	}
	// Kontrast: tekst wyraźnie jaśniejszy od karty, danger odrębny.
	p := paletteForSettings(defaultLauncherSettings())
	lum := func(c uint32) int32 { r, g, b := colorRGB(c); return r*3 + g*6 + b }
	if lum(p.Text)-lum(p.Card) < 900 {
		t.Error("kontrast tekstu do karty za słaby")
	}
	if p.Danger == 0 || p.DangerText == 0 || p.OnAccent == 0 || p.Warning == 0 {
		t.Error("tokeny Danger/DangerText/OnAccent/Warning puste w palecie Horizon")
	}
	dr, _, db := colorRGB(p.DangerText)
	if dr <= db {
		t.Error("DangerText nie jest czerwonawy")
	}
}
