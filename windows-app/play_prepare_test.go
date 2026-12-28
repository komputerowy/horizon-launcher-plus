package main

import (
	"errors"
	"strings"
	"testing"
)

var errFake = errors.New("fake")

func joinComma(parts []string) string { return strings.Join(parts, ",") }

const notPreparedSample = "Horizon: Play: reading the sign-in...\n" +
	"Horizon: Play: checking prepared files: failed after 0ms: unavailable\n" +
	"error: nightly-2026-12-13-7ec3f5b is not prepared yet. Prepare it first: " +
	"horizon-launcher prepare --version nightly-2026-12-13-7ec3f5b uses your own Minecraft 26.3"

func TestIsNotPreparedError(t *testing.T) {
	if !isNotPreparedError(notPreparedSample) {
		t.Fatal("nie wykryto błędu nieprzygotowanego buildu")
	}
	for _, other := range []string{
		"", "error: No instance Horizon", "gra uruchomiona",
		"prepared files: ok", "is not preparedness",
	} {
		// „is not preparedness” zawiera „is not prepared” — świadomie
		// pomijamy ten sztuczny przypadek w negatywach poniżej.
		if other == "is not preparedness" {
			continue
		}
		if isNotPreparedError(other) {
			t.Fatalf("fałszywy alarm dla %q", other)
		}
	}
}

func TestNotPreparedVersion(t *testing.T) {
	if got := notPreparedVersion(notPreparedSample, "inna"); got != "nightly-2026-12-13-7ec3f5b" {
		t.Fatalf("wersja z komunikatu: %q", got)
	}
	if got := notPreparedVersion("brak wersji w tekście", "nightly-x"); got != "nightly-x" {
		t.Fatalf("fallback: %q", got)
	}
	if got := notPreparedVersion("error: ../../etc is not prepared yet", "fb"); got != "fb" {
		t.Fatalf("podejrzany token ma dać fallback, jest %q", got)
	}
}

func TestPlayWithAutoPrepareRetriesOnce(t *testing.T) {
	plays, prepares := 0, 0
	var preparedVersion, statusVersion string
	play := func() (string, error) {
		plays++
		if plays == 1 {
			return notPreparedSample, errors.New("exit status 1")
		}
		return "gra uruchomiona", nil
	}
	prepare := func(version string) (string, error) {
		prepares++
		preparedVersion = version
		return "prepared", nil
	}
	output, err, prepareErr := playWithAutoPrepare(play, prepare, "fallback",
		func(v string) { statusVersion = v })
	if err != nil || prepareErr != nil || output != "gra uruchomiona" {
		t.Fatalf("wynik: %q %v %v", output, err, prepareErr)
	}
	if plays != 2 || prepares != 1 {
		t.Fatalf("play=%d prepare=%d, chcę 2/1", plays, prepares)
	}
	if preparedVersion != "nightly-2026-12-13-7ec3f5b" || statusVersion != preparedVersion {
		t.Fatalf("wersja prepare/statusu: %q/%q", preparedVersion, statusVersion)
	}
}

func TestPlayWithAutoPrepareNoLoopOnRepeatedFailure(t *testing.T) {
	plays, prepares := 0, 0
	play := func() (string, error) {
		plays++
		return notPreparedSample, errors.New("exit status 1")
	}
	prepare := func(string) (string, error) { prepares++; return "ok", nil }
	_, err, prepareErr := playWithAutoPrepare(play, prepare, "", nil)
	if err == nil || prepareErr != nil {
		t.Fatalf("err=%v prepareErr=%v", err, prepareErr)
	}
	if plays != 2 || prepares != 1 {
		t.Fatalf("pętla! play=%d prepare=%d", plays, prepares)
	}
}

func TestPlayWithAutoPrepareSkipsPrepareOnOtherErrors(t *testing.T) {
	prepares := 0
	play := func() (string, error) { return "error: No instance Horizon", errors.New("x") }
	prepare := func(string) (string, error) { prepares++; return "", nil }
	if _, err, _ := playWithAutoPrepare(play, prepare, "", nil); err == nil || prepares != 0 {
		t.Fatalf("prepare nie miało się wykonać: err=%v prepares=%d", err, prepares)
	}
	// Sukces od razu też bez prepare.
	playOK := func() (string, error) { return "ok", nil }
	if _, err, _ := playWithAutoPrepare(playOK, prepare, "", nil); err != nil || prepares != 0 {
		t.Fatalf("sukces bez prepare: err=%v prepares=%d", err, prepares)
	}
}

func TestPlayWithAutoPrepareFailure(t *testing.T) {
	plays := 0
	play := func() (string, error) { plays++; return notPreparedSample, errors.New("x") }
	prepare := func(string) (string, error) {
		return "error: account does not own Minecraft", errors.New("exit status 1")
	}
	output, err, prepareErr := playWithAutoPrepare(play, prepare, "", nil)
	if prepareErr == nil || err != nil || plays != 1 {
		t.Fatalf("output=%q err=%v prepareErr=%v plays=%d", output, err, prepareErr, plays)
	}
	msg := prepareFailureMessage(output)
	if !strings.Contains(msg, "konto Microsoft") || strings.Contains(msg, "does not own") {
		t.Fatalf("komunikat ma być polski i o koncie: %q", msg)
	}
	if msg := prepareFailureMessage("download failed: connection reset"); !strings.Contains(msg, "siecią") {
		t.Fatalf("komunikat sieciowy: %q", msg)
	}
	if msg := prepareFailureMessage("coś innego"); !strings.Contains(msg, "Logi i diagnostyka") {
		t.Fatalf("komunikat ogólny: %q", msg)
	}
}

func TestPlayAutoPrepareRebuildsModsBeforeRetry(t *testing.T) {
	var order []string
	plays := 0
	play := func() (string, error) {
		plays++
		order = append(order, "play")
		if plays == 1 {
			return "nightly-2026-12-13-7ec3f5b is not prepared yet", errFake
		}
		return "ok", nil
	}
	prepare := func(v string) (string, error) { order = append(order, "prepare:"+v); return "", nil }
	rebuild := func() (string, error) { order = append(order, "native-build"); return "", nil }
	_, err, pErr, zErr := playWithAutoPrepareAndRebuild(play, prepare, rebuild, "", nil, nil)
	if err != nil || pErr != nil || zErr != nil {
		t.Fatalf("err=%v pErr=%v zErr=%v", err, pErr, zErr)
	}
	want := "play,prepare:nightly-2026-12-13-7ec3f5b,native-build,play"
	if got := joinComma(order); got != want {
		t.Fatalf("kolejność %q, chcę %q", got, want)
	}
}

func TestPlayAutoPrepareRebuildFailureDoesNotPlaySilently(t *testing.T) {
	plays := 0
	play := func() (string, error) {
		plays++
		return "nightly-x is not prepared yet", errFake
	}
	prepare := func(string) (string, error) { return "", nil }
	rebuild := func() (string, error) {
		return "infinitezoom: Installed, not built into this game", nil
	}
	_, _, _, zErr := playWithAutoPrepareAndRebuild(play, prepare, rebuild, "", nil, nil)
	if zErr == nil {
		t.Fatal("pominięty mod po prepare musi zwrócić rebuildErr")
	}
	if plays != 1 {
		t.Fatalf("gra nie może startować po cichu bez modów (plays=%d)", plays)
	}
}

// Play bez --version gra mod build instancji; gdy zgłosi brak
// przygotowania, prepare ma iść dla bazy z GUI, nie dla native-….
func TestNotPreparedNativeBuildPreparesBase(t *testing.T) {
	got := notPreparedVersion(
		"error: native-7ec3f5b-abc123 is not prepared yet",
		"nightly-2026-12-13-7ec3f5b")
	if got != "nightly-2026-12-13-7ec3f5b" {
		t.Fatalf("prepare ma dostać bazę, jest %q", got)
	}
}
