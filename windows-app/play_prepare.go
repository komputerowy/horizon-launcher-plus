package main

import (
	"errors"
	"strings"
)

// Automatyczne przygotowanie buildu przed grą.
//
// Oficjalny Horizon rozróżnia build „zainstalowany” od „przygotowanego”
// (prepared): dopiero prepare pobiera/przygotowuje pliki Minecrafta dla
// zalogowanego konta właściciela. Wcześniej GRAJ wołał od razu play
// i użytkownik dostawał angielski błąd „is not prepared yet” z odesłaniem
// do sekcji Instalacja. Teraz przepływ GRAJ sam wykrywa ten błąd,
// uruchamia oficjalne prepare --version <build> i raz ponawia play.

// isNotPreparedError rozpoznaje błąd nieprzygotowanego buildu z wyjścia
// oficjalnego CLI (np. „nightly-… is not prepared yet. Prepare it first: …”).
func isNotPreparedError(output string) bool {
	lower := strings.ToLower(output)
	return strings.Contains(lower, "is not prepared") ||
		strings.Contains(lower, "not prepared yet") ||
		strings.Contains(lower, "checking prepared files: failed")
}

// notPreparedVersion wyciąga nazwę buildu z komunikatu
// „<build> is not prepared yet…”. Gdy się nie uda, zwraca fallback
// (wersję wybraną w GUI; pusta = prepare bez --version, czyli wybrany build).
func notPreparedVersion(output, fallback string) string {
	lower := strings.ToLower(output)
	idx := strings.Index(lower, " is not prepared")
	if idx < 0 {
		return fallback
	}
	fields := strings.Fields(output[:idx])
	if len(fields) == 0 {
		return fallback
	}
	candidate := strings.Trim(fields[len(fields)-1], " \t\r\n\"'`:;,()[]")
	if candidate == "" || len(candidate) > 128 {
		return fallback
	}
	// Build z modami (native-…) dzieli przygotowane pliki bazy —
	// prepare robimy dla wersji bazowej wybranej w GUI, nie dla
	// samego mod buildu.
	if strings.HasPrefix(candidate, "native-") && fallback != "" {
		return fallback
	}
	for _, r := range candidate {
		ok := r >= 'a' && r <= 'z' || r >= 'A' && r <= 'Z' ||
			r >= '0' && r <= '9' || r == '-' || r == '_' || r == '.'
		if !ok {
			return fallback
		}
	}
	return candidate
}

// prepareFailureMessage zamienia wyjście nieudanego prepare na krótki
// polski komunikat z prawdopodobną przyczyną. Surowy log zostaje
// w diagnostyce, nie jako główny tekst dla użytkownika.
func prepareFailureMessage(output string) string {
	lower := strings.ToLower(output)
	switch {
	case containsAny(lower,
		"does not own", "doesn't own", "not own", "no licence", "no license",
		"not entitled", "entitlement", "sign-in", "sign in", "signed-in",
		"not signed", "log in", "login", "unauthorized", "401", "403"):
		return "Nie udało się przygotować gry: zalogowane konto Microsoft " +
			"nie ma przypisanego Minecraft: Java Edition albo sesja logowania wygasła.\n\n" +
			"Sprawdź konto na ekranie Start (Zaloguj konto Microsoft) i kliknij GRAJ jeszcze raz."
	case containsAny(lower,
		"network", "dns", "connection", "connect", "download", "timed out",
		"timeout", "deadline", "unreachable", "reset by peer", "eof"):
		return "Nie udało się przygotować gry: problem z siecią podczas pobierania " +
			"plików Minecrafta z Mojanga.\n\n" +
			"Sprawdź połączenie z internetem i kliknij GRAJ jeszcze raz — " +
			"pobieranie dokończy się samo."
	default:
		return "Nie udało się przygotować gry przez oficjalny Horizon.\n\n" +
			"Kliknij GRAJ jeszcze raz. Jeśli błąd wróci, wyślij raport " +
			"z sekcji „Logi i diagnostyka”."
	}
}

// playAttempt to jedna próba uruchomienia gry przez oficjalny CLI.
type playAttempt func() (output string, err error)

// prepareBuild uruchamia oficjalne prepare dla podanego buildu
// (pusta wersja = build wybrany w oficjalnym launcherze).
type prepareBuild func(version string) (output string, err error)

// playWithAutoPrepare wykonuje play; gdy build nie jest przygotowany,
// raz uruchamia prepare i raz ponawia play. Bez pętli: prepare+retry
// maksymalnie raz na kliknięcie GRAJ. onPrepare (opcjonalne) wołane jest
// przed prepare, żeby GUI pokazało czytelny status po polsku.
//
// Zwraca wyjście i błąd ostatniej próby play albo — gdy prepare się nie
// uda — wyjście prepare z prepareErr != nil.
func playWithAutoPrepare(play playAttempt, prepare prepareBuild,
	fallbackVersion string, onPrepare func(version string)) (output string, err error, prepareErr error) {
	output, err = play()
	if err == nil || !isNotPreparedError(output) {
		return output, err, nil
	}
	version := notPreparedVersion(output, fallbackVersion)
	if onPrepare != nil {
		onPrepare(version)
	}
	prepareOutput, pErr := prepare(version)
	if pErr != nil {
		return prepareOutput, nil, pErr
	}
	output, err = play()
	return output, err, nil
}

// rebuildMods przebudowuje mody natywne (biblioteka) oficjalnym
// native-build. Po prepare build gry jest nowy, więc mod zbudowany
// PRZED prepare nie jest wbudowany w przygotowaną grę („Installed, not
// built into this game”) — trzeba zbudować go jeszcze raz po prepare,
// przed ponownym play.
type rebuildMods func() (output string, err error)

var errModsLeftOut = errors.New("mod biblioteki pominięty przez Horizona")

// playWithAutoPrepareAndRebuild jak playWithAutoPrepare, ale po udanym
// prepare (i przed ponownym play) woła rebuild (jeśli podany), żeby
// włączone mody biblioteki trafiły do przygotowanego buildu. Porażka
// rebuild zwraca rebuildErr — gra NIE startuje po cichu bez modów,
// które użytkownik włączył; wywołujący pyta, czy grać bez nich.
func playWithAutoPrepareAndRebuild(play playAttempt, prepare prepareBuild,
	rebuild rebuildMods, fallbackVersion string,
	onPrepare func(version string), onRebuild func()) (output string, err error, prepareErr error, rebuildErr error) {
	output, err = play()
	if err == nil || !isNotPreparedError(output) {
		return output, err, nil, nil
	}
	version := notPreparedVersion(output, fallbackVersion)
	if onPrepare != nil {
		onPrepare(version)
	}
	prepareOutput, pErr := prepare(version)
	if pErr != nil {
		return prepareOutput, nil, pErr, nil
	}
	if rebuild != nil {
		if onRebuild != nil {
			onRebuild()
		}
		rebuildOutput, rErr := rebuild()
		if rErr != nil || modsLeftOut(rebuildOutput) {
			if rErr == nil {
				rErr = errModsLeftOut
			}
			return rebuildOutput, nil, nil, rErr
		}
	}
	output, err = play()
	return output, err, nil, nil
}

// modsLeftOut: Horizon pominął jakiś mod w buildzie (generycznie).
func modsLeftOut(output string) bool {
	low := strings.ToLower(output)
	for _, marker := range []string{
		"left out of this build", "doesn't say what it uses",
		"does not say what it uses", "not built into this game",
		"installed, not built",
	} {
		if strings.Contains(low, marker) {
			return true
		}
	}
	return false
}
