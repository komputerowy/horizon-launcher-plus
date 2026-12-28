#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
Polski menedżer i konwerter modów dla Horizona (prototyp, etap 1).

Horizon to Minecraft: Java Edition przepisany w Ruście (natywny klient,
bez JVM). Zwykłe mody Java (Fabric/Forge/NeoForge) NIE wykonują się w nim:
przenieść da się tylko ich dane i assety (content), a kod wymaga osobnego
portu na mod natywny Rust / WebAssembly Horizona.

To narzędzie:
  * analizuje pliki .jar / .mrpack / .zip / .hmod i wystawia uczciwy raport
    zgodności po polsku (działa / częściowo / wymaga portu / niepotrzebny),
  * konwertuje wspieraną część danych i assetów z .jar do formatu .hmod
    (content mod), z cache po SHA-256 — konwersja dzieje się raz, przy
    instalacji, a nie przy każdej klatce gry,
  * instaluje/włącza/wyłącza mody .hmod w folderze instancji Horizona
    (horizon-mods/, horizon-native-mods/, horizon-mods.txt),
  * generuje presety dalekiego widoku (LOD) zgodne z rzeczywistymi
    ustawieniami Horizona (horizon-graphics.txt: lodDistance,
    options.txt: renderDistance),
  * waliduje archiwa: path traversal, symlinki, limity rozmiaru i liczby
    wpisów, współczynnik kompresji (zip-bomby), pliki wykonywalne.

Tylko biblioteka standardowa Pythona 3.11+. Bez assetów Mojanga, bez
pobierania plików gry, bez obchodzenia logowania: gra wymaga własnego
konta Microsoft z Minecraft: Java Edition (obsługuje to launcher Horizona).

Licencja tego prototypu: MIT (kod własny; nie zawiera kodu Horizona ani
Mojanga). Horizon jest na LGPL-3.0-or-later — patrz STATUS.md.
"""

from __future__ import annotations

import argparse
import datetime
import hashlib
import io
import json
import re
import shutil
import sys
import zipfile
from dataclasses import dataclass, field
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # Python < 3.11
    tomllib = None  # type: ignore

TOOL_VERSION = "0.2.0"
CONVERTER_VERSION = "2"  # podbij, gdy zmieni się format wyniku konwersji

# ---------------------------------------------------------------------------
# Limity bezpieczeństwa archiwów
# ---------------------------------------------------------------------------

@dataclass
class Limits:
    max_entries: int = 20_000
    max_total_uncompressed: int = 2 * 1024**3      # 2 GiB
    max_single_file: int = 512 * 1024**2           # 512 MiB
    max_compression_ratio: float = 200.0           # powyżej: podejrzenie zip-bomby
    max_metadata_bytes: int = 4 * 1024**2          # pliki metadanych czytane w całości


DEFAULT_LIMITS = Limits()

EXECUTABLE_SUFFIXES = {
    ".exe", ".dll", ".so", ".dylib", ".bat", ".cmd", ".ps1", ".sh",
    ".com", ".scr", ".msi", ".jar",  # zagnieżdżony jar = kod Java, nie zadziała
}

# Mody wydajnościowe: w Horizonie niepotrzebne (silnik jest zamiennikiem).
PERF_MOD_IDS = {
    "sodium", "lithium", "ferritecore", "immediatelyfast", "entityculling",
    "dynamicfps", "dynamic-fps", "krypton", "starlight", "modernfix",
    "c2me", "noisium", "memoryleakfix", "sodium-extra", "reeses-sodium-options",
    "iris", "optifine", "embeddium", "rubidium", "oculus", "chloride",
    "bad-optimizations", "moreculling", "fast-ip-ping", "debugify",
    "language-reload", "fastquit", "force-close-loading-screen",
}
# Zoom w Javie: niepotrzebny, zoom daje InfiniteZoom z Biblioteki (C + kółko).
ZOOM_MOD_IDS = {"zoomify", "ok-zoomer", "okzoomer", "just-zoom", "wi-zoom"}
# Biblioteki/API: same nie działają i nie są potrzebne; zależne od nich mody
# z kodem wymagają portu.
LIBRARY_MOD_IDS = {
    "fabric-api", "fabric", "fabric-language-kotlin", "cloth-config",
    "cloth-config2", "architectury", "balm", "geckolib", "midnightlib",
    "yet-another-config-lib", "yacl", "collective", "supermartijn642corelib",
    "supermartijn642configlib", "puzzles-lib", "forge-config-api-port",
    "modmenu", "placeholder-api", "cardinal-components-api", "owo-lib",
    "libipn", "kotlinlangforge", "moonlight", "resourceful-lib",
    "resourceful-config", "creativecore", "curios", "trinkets",
}

VERDICT_PL = {
    "dziala": "DZIAŁA",
    "czesciowo": "DZIAŁA CZĘŚCIOWO",
    "wymaga_portu": "WYMAGA PORTU",
    "niepotrzebny": "NIEPOTRZEBNY W HORIZONIE",
    "zgodny": "ZGODNY Z HORIZONEM",
    "odrzucony": "ODRZUCONY (bezpieczeństwo)",
}


class ModToolError(Exception):
    """Błąd zrozumiały dla użytkownika (komunikat po polsku)."""


# ---------------------------------------------------------------------------
# Pomocnicze
# ---------------------------------------------------------------------------

def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def sanitize_mod_id(raw: str) -> str:
    """Id moda Horizona: 1-64 znaki [a-z0-9_]."""
    s = re.sub(r"[^a-z0-9_]+", "_", (raw or "").strip().lower()).strip("_")
    return (s or "mod")[:64]


def normalize_name_key(name: str) -> str:
    """Klucz do dopasowania znanych modów po nazwie pliku/id."""
    s = Path(name).stem.lower()
    s = re.sub(r"[-_ ]?(mc)?\d+(\.\d+)*.*$", "", s)  # utnij wersje na końcu
    return s.strip("-_ ")


def known_category(mod_id: str | None, filename: str) -> str | None:
    """Zwraca 'perf' | 'zoom' | 'library' | None dla znanych modów."""
    candidates = set()
    if mod_id:
        candidates.add(mod_id.lower())
        candidates.add(mod_id.lower().replace("_", "-"))
    candidates.add(normalize_name_key(filename))
    candidates.add(normalize_name_key(filename).replace("_", "-"))
    if candidates & PERF_MOD_IDS:
        return "perf"
    if candidates & ZOOM_MOD_IDS:
        return "zoom"
    if candidates & LIBRARY_MOD_IDS:
        return "library"
    return None



def _pliki(n: int) -> str:
    return "plik" if n == 1 else ("pliki" if 2 <= n % 10 <= 4 and not 12 <= n % 100 <= 14 else "plików")


def _klasy(n: int) -> str:
    return "klasa" if n == 1 else ("klasy" if 2 <= n % 10 <= 4 and not 12 <= n % 100 <= 14 else "klas")

# ---------------------------------------------------------------------------
# Walidacja archiwum ZIP (jar/mrpack/hmod to zipy)
# ---------------------------------------------------------------------------

@dataclass
class ArchiveCheck:
    ok: bool = True
    errors: list[str] = field(default_factory=list)    # blokują konwersję/instalację
    warnings: list[str] = field(default_factory=list)
    entries: list[zipfile.ZipInfo] = field(default_factory=list)
    total_uncompressed: int = 0


def _entry_path_problem(name: str) -> str | None:
    if not name:
        return "pusta nazwa wpisu"
    if "\\" in name:
        # Backslash w zipie to wektor traversal na Windows; Horizon też go odrzuca.
        return f"backslash w ścieżce wpisu: {name!r}"
    if ":" in name:
        return f"dwukropek w ścieżce wpisu: {name!r}"
    parts = name.replace("\\", "/").split("/")
    if name.startswith("/") or re.match(r"^[a-zA-Z]:", name):
        return f"ścieżka bezwzględna: {name!r}"
    if ".." in parts:
        return f"path traversal (..): {name!r}"
    if any(p == "" for p in parts[:-1]):
        return f"pusty segment ścieżki: {name!r}"
    reserved = {"con", "prn", "aux", "nul"} | {f"com{i}" for i in range(1, 10)} \
        | {f"lpt{i}" for i in range(1, 10)}
    for part in parts:
        if part in (".", ".."):
            continue
        if part.endswith((".", " ")) and part.strip(". "):
            return f"segment kończy się kropką/spacją (Windows): {name!r}"
        if part.split(".")[0].lower() in reserved:
            return f"nazwa zarezerwowana w Windows: {name!r}"
        if any(ord(c) < 32 for c in part):
            return f"znak sterujący w ścieżce: {name!r}"
    return None


def check_archive(zf: zipfile.ZipFile, limits: Limits = DEFAULT_LIMITS) -> ArchiveCheck:
    chk = ArchiveCheck()
    infos = zf.infolist()
    chk.entries = infos
    if len(infos) > limits.max_entries:
        chk.errors.append(
            f"za dużo wpisów w archiwum: {len(infos)} (limit {limits.max_entries})")
    seen: dict[str, int] = {}
    for info in infos:
        name = info.filename
        seen[name] = seen.get(name, 0) + 1
        # Na Windows zipfile normalizuje backslashe w filename, ale surowa
        # nazwa z archiwum zostaje w orig_filename.
        problem = _entry_path_problem(info.orig_filename or name)
        if problem:
            chk.errors.append(problem)
        # Symlink unixowy: typ pliku 0o120000 w external_attr.
        mode = (info.external_attr >> 16) & 0xFFFF
        if mode and (mode & 0o170000) == 0o120000:
            chk.errors.append(f"wpis jest symlinkiem: {name!r}")
        if info.flag_bits & 0x1:
            chk.errors.append(f"wpis zaszyfrowany (nieobsługiwany): {name!r}")
        if info.compress_type not in (zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED):
            chk.errors.append(
                f"nieobsługiwana metoda kompresji wpisu {name!r} "
                "(Horizon czyta tylko Stored/Deflate)")
        if info.file_size > limits.max_single_file:
            chk.errors.append(
                f"plik {name!r} ma {info.file_size} B po rozpakowaniu "
                f"(limit {limits.max_single_file} B)")
        chk.total_uncompressed += info.file_size
        if info.compress_size > 0 and info.file_size > 1024 * 1024:
            ratio = info.file_size / info.compress_size
            if ratio > limits.max_compression_ratio:
                chk.errors.append(
                    f"podejrzany współczynnik kompresji {ratio:.0f}:1 dla {name!r} "
                    "(możliwa zip-bomba)")
        suffix = Path(name).suffix.lower()
        if suffix in EXECUTABLE_SUFFIXES and not name.endswith("/"):
            chk.warnings.append(
                f"plik wykonywalny/kod w archiwum: {name} — nie zostanie "
                "przeniesiony do .hmod")
    if chk.total_uncompressed > limits.max_total_uncompressed:
        chk.errors.append(
            f"archiwum po rozpakowaniu ma {chk.total_uncompressed} B "
            f"(limit {limits.max_total_uncompressed} B)")
    folded: dict[str, str] = {}
    for n in seen:
        key = n.casefold()
        if key in folded and folded[key] != n:
            chk.errors.append(
                f"wpisy różniące się tylko wielkością liter: {folded[key]!r} i {n!r} "
                "(kolizja na Windows)")
        folded.setdefault(key, n)
    dups = [n for n, c in seen.items() if c > 1]
    if dups:
        chk.errors.append(
            f"zduplikowane wpisy w archiwum: {', '.join(dups[:5])} "
            "(Horizon odrzuca pakiet z powtórzoną ścieżką)")
    chk.ok = not chk.errors
    return chk


def open_zip(path: Path) -> zipfile.ZipFile:
    if not path.is_file():
        raise ModToolError(f"Nie ma takiego pliku: {path}")
    if not zipfile.is_zipfile(path):
        raise ModToolError(
            f"{path.name} nie jest poprawnym archiwum ZIP (jar/mrpack/hmod to zipy).")
    return zipfile.ZipFile(path)


def read_small(zf: zipfile.ZipFile, name: str,
               limits: Limits = DEFAULT_LIMITS) -> bytes | None:
    try:
        info = zf.getinfo(name)
    except KeyError:
        return None
    if info.file_size > limits.max_metadata_bytes:
        return None
    return zf.read(name)


# ---------------------------------------------------------------------------
# Analiza .jar (mod Java)
# ---------------------------------------------------------------------------

@dataclass
class JarReport:
    path: str
    sha256: str
    verdict: str = "wymaga_portu"
    mod_id: str | None = None
    name: str | None = None
    version: str | None = None
    description: str | None = None
    authors: list[str] = field(default_factory=list)
    license: str | None = None
    loader: str | None = None            # fabric / forge / neoforge / quilt / datapack
    reasons: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
    security_errors: list[str] = field(default_factory=list)
    content_files: int = 0               # assets/ + data/
    code_files: int = 0                  # .class
    mixin_configs: list[str] = field(default_factory=list)
    entrypoints: list[str] = field(default_factory=list)
    data_categories: dict[str, int] = field(default_factory=dict)
    assets_categories: dict[str, int] = field(default_factory=dict)
    namespaces: list[str] = field(default_factory=list)
    icon_entry: str | None = None
    nested_jars: list[dict] = field(default_factory=list)   # jars-in-jar
    custom_recipe_types: list[str] = field(default_factory=list)
    custom_loot_types: list[str] = field(default_factory=list)

    def to_dict(self) -> dict:
        return self.__dict__.copy()


def _parse_fabric(zf: zipfile.ZipFile, rep: JarReport) -> None:
    raw = read_small(zf, "fabric.mod.json") or read_small(zf, "quilt.mod.json")
    if not raw:
        return
    rep.loader = "fabric" if zf.NameToInfo.get("fabric.mod.json") else "quilt"
    try:
        meta = json.loads(raw.decode("utf-8", "replace"))
    except json.JSONDecodeError:
        rep.warnings.append("fabric.mod.json nie jest poprawnym JSON-em.")
        return
    # Quilt zagnieżdża metadane pod kluczem quilt_loader.
    meta = meta.get("quilt_loader", meta)
    rep.mod_id = meta.get("id")
    rep.name = meta.get("name") or rep.mod_id
    rep.version = str(meta.get("version")) if meta.get("version") else None
    rep.description = meta.get("description")
    authors = meta.get("authors") or []
    rep.authors = [a if isinstance(a, str) else str(a.get("name", ""))
                   for a in authors]
    lic = meta.get("license")
    rep.license = ", ".join(lic) if isinstance(lic, list) else lic
    icon = meta.get("icon")
    if isinstance(icon, str):
        rep.icon_entry = icon
    eps = meta.get("entrypoints") or {}
    if isinstance(eps, dict):
        for kind, targets in eps.items():
            if targets:
                rep.entrypoints.append(kind)
    mixins = meta.get("mixins") or []
    for m in mixins:
        rep.mixin_configs.append(m if isinstance(m, str) else str(m.get("config", m)))


def _parse_forge_toml(zf: zipfile.ZipFile, rep: JarReport) -> None:
    for candidate, loader in (("META-INF/neoforge.mods.toml", "neoforge"),
                              ("META-INF/mods.toml", "forge")):
        raw = read_small(zf, candidate)
        if not raw:
            continue
        rep.loader = loader
        if tomllib is None:
            rep.warnings.append("Brak tomllib (Python < 3.11) — nie czytam mods.toml.")
            return
        try:
            meta = tomllib.loads(raw.decode("utf-8", "replace"))
        except Exception:
            rep.warnings.append(f"{candidate} nie jest poprawnym TOML-em.")
            return
        mods = meta.get("mods") or []
        if mods:
            m = mods[0]
            rep.mod_id = m.get("modId")
            rep.name = m.get("displayName") or rep.mod_id
            rep.version = str(m.get("version")) if m.get("version") else None
            rep.description = m.get("description")
            if m.get("authors"):
                rep.authors = [str(m["authors"])]
        rep.license = meta.get("license") or rep.license
        return


def _collect_type_values(obj, out: set[str], depth: int = 0) -> None:
    """Zbiera wartości pól "type" z JSON-a (loot: funkcje/warunki/wpisy)."""
    if depth > 12:
        return
    if isinstance(obj, dict):
        t = obj.get("type")
        if isinstance(t, str) and ":" in t:
            out.add(t)
        for v in obj.values():
            _collect_type_values(v, out, depth + 1)
    elif isinstance(obj, list):
        for v in obj:
            _collect_type_values(v, out, depth + 1)


def _scan_custom_types(zf: zipfile.ZipFile, names: list[str],
                       rep: JarReport) -> None:
    """Niestandardowe typy receptur/lootu (namespace inny niż minecraft).

    Horizon zna typy vanilla; typ z kodu moda (np. "mod:maszyna") bez portu
    najpewniej nie zadziała, więc taki mod nie jest już „działa w całości".
    Skan jest ograniczony (liczba i rozmiar plików), żeby analiza była szybka.
    """
    recipe_types: set[str] = set()
    loot_types: set[str] = set()
    scanned = 0
    small = Limits(max_metadata_bytes=1024 * 1024)
    for name in names:
        parts = name.split("/")
        if len(parts) < 4 or parts[0] != "data" or not name.endswith(".json"):
            continue
        category = parts[2]
        if category not in ("recipes", "recipe", "loot_tables", "loot_table"):
            continue
        if scanned >= 3000:
            rep.warnings.append(
                "Pominięto część plików receptur/lootu przy skanie typów "
                "(limit 3000 plików) — raport może nie wykryć wszystkich.")
            break
        raw = read_small(zf, name, small)
        if raw is None:
            continue
        scanned += 1
        try:
            data = json.loads(raw.decode("utf-8", "replace"))
        except json.JSONDecodeError:
            continue
        found: set[str] = set()
        if category in ("recipes", "recipe"):
            t = data.get("type") if isinstance(data, dict) else None
            if isinstance(t, str) and ":" in t:
                found.add(t)
            target = recipe_types
        else:
            _collect_type_values(data, found)
            target = loot_types
        for t in found:
            if not t.startswith("minecraft:"):
                target.add(t)
    rep.custom_recipe_types = sorted(recipe_types)
    rep.custom_loot_types = sorted(loot_types)


def _scan_nested_jars(zf: zipfile.ZipFile, names: list[str],
                      rep: JarReport) -> None:
    """Zagnieżdżone jary (Fabric jars-in-jar, Forge JarJar).

    Czytamy tylko metadane z pamięci (bez rozpakowywania na dysk) i z limitem
    rozmiaru. Kod z zagnieżdżonego jara nie wykona się w Horizonie, a jego
    dane/assety nie są obecnie konwertowane.
    """
    nested = [n for n in names if n.lower().endswith(".jar")]
    for name in nested[:50]:
        info = {"plik": name, "id": None, "nazwa": None,
                "kod_klas": 0, "tresc_plikow": 0}
        try:
            entry = zf.getinfo(name)
            if entry.file_size <= 64 * 1024 * 1024:
                with zipfile.ZipFile(io.BytesIO(zf.read(name))) as inner:
                    inner_names = [i.filename for i in inner.infolist()
                                   if not i.filename.endswith("/")]
                    info["kod_klas"] = sum(
                        1 for n in inner_names if n.endswith(".class"))
                    info["tresc_plikow"] = sum(
                        1 for n in inner_names
                        if len(n.split("/")) >= 3
                        and n.split("/")[0] in ("assets", "data"))
                    raw = read_small(inner, "fabric.mod.json") or \
                        read_small(inner, "quilt.mod.json")
                    if raw:
                        try:
                            meta = json.loads(raw.decode("utf-8", "replace"))
                            meta = meta.get("quilt_loader", meta)
                            info["id"] = meta.get("id")
                            info["nazwa"] = meta.get("name") or meta.get("id")
                        except json.JSONDecodeError:
                            pass
        except (zipfile.BadZipFile, KeyError, OSError, RuntimeError):
            info["nazwa"] = "(nie udało się odczytać)"
        rep.nested_jars.append(info)
    if len(nested) > 50:
        rep.warnings.append(
            f"Mod zawiera {len(nested)} zagnieżdżonych jarów; "
            "przeanalizowano pierwsze 50.")


def analyze_jar(path: Path, limits: Limits = DEFAULT_LIMITS) -> JarReport:
    rep = JarReport(path=str(path), sha256=sha256_file(path))
    with open_zip(path) as zf:
        chk = check_archive(zf, limits)
        rep.security_errors = chk.errors
        rep.warnings.extend(chk.warnings)
        names = [i.filename for i in chk.entries if not i.filename.endswith("/")]

        _parse_fabric(zf, rep)
        if rep.loader is None:
            _parse_forge_toml(zf, rep)
        if rep.loader is None and "pack.mcmeta" in names:
            rep.loader = "datapack/resourcepack"

        namespaces = set()
        for name in names:
            parts = name.split("/")
            if name.endswith(".class"):
                rep.code_files += 1
            elif len(parts) >= 3 and parts[0] in ("assets", "data"):
                rep.content_files += 1
                namespaces.add(parts[1])
                cats = rep.assets_categories if parts[0] == "assets" else rep.data_categories
                cats[parts[2]] = cats.get(parts[2], 0) + 1
            if name.endswith(".mixins.json") and name not in rep.mixin_configs:
                rep.mixin_configs.append(name)
        rep.namespaces = sorted(namespaces)

        has_access_widener = any(n.endswith(".accesswidener") for n in names)
        has_coremods = "META-INF/coremods.json" in names
        has_scripts = any(n.startswith(("kubejs/", "scripts/")) or
                          n.endswith((".js", ".zs")) and "kubejs" in n for n in names)
        has_native_libs = any(Path(n).suffix.lower() in {".dll", ".so", ".dylib"}
                              for n in names)
        _scan_custom_types(zf, names, rep)
        _scan_nested_jars(zf, names, rep)

    if rep.mod_id is None:
        rep.mod_id = normalize_name_key(path.name).replace("-", "_")
    if rep.name is None:
        rep.name = rep.mod_id

    # --- klasyfikacja (uczciwa, bez obiecywania translacji kodu) ---
    if rep.security_errors:
        rep.verdict = "odrzucony"
        rep.reasons.append("Archiwum nie przeszło walidacji bezpieczeństwa.")
        return rep

    known = known_category(rep.mod_id, path.name)
    if known == "perf":
        rep.verdict = "niepotrzebny"
        rep.reasons.append(
            "To mod wydajnościowy pod Javę. Horizon sam jest zamiennikiem "
            "(natywny silnik), więc ten mod nie jest potrzebny.")
        return rep
    if known == "zoom":
        rep.verdict = "niepotrzebny"
        rep.reasons.append(
            "Zoom w Javie jest niepotrzebny — zoom dodasz z Biblioteki modów: InfiniteZoom "
            "(przytrzymaj C i kręć kółkiem, bez limitu — każde kręcenie przybliża bardziej).")
        return rep
    if known == "library":
        rep.verdict = "niepotrzebny"
        rep.reasons.append(
            "To biblioteka/API dla innych modów Java. Sama nie dodaje treści; "
            "mody, które jej wymagają i mają kod, potrzebują portu.")
        return rep

    has_code = rep.code_files > 0 or bool(rep.entrypoints)
    has_mixins = bool(rep.mixin_configs) or has_access_widener or has_coremods

    if rep.content_files and not has_code and not has_mixins:
        rep.verdict = "dziala"
        rep.reasons.append(
            "Mod składa się wyłącznie z danych i assetów (content) — da się go "
            "przenieść do .hmod w całości.")
    elif rep.content_files and (has_code or has_mixins):
        rep.verdict = "czesciowo"
        rep.reasons.append(
            f"Dane i assety ({rep.content_files} {_pliki(rep.content_files)}) da się przenieść do .hmod, "
            f"ale kod Java ({rep.code_files} {_klasy(rep.code_files)}"
            + (f", mixiny: {', '.join(rep.mixin_configs[:3])}" if rep.mixin_configs else "")
            + ") nie wykona się w Horizonie — zachowanie bloków/przedmiotów/mobów "
              "z kodu nie zadziała bez portu.")
    elif has_code or has_mixins:
        rep.verdict = "wymaga_portu"
        rep.reasons.append(
            "Mod to głównie kod Java"
            + (" z mixinami" if has_mixins else "")
            + " i nie ma treści do przeniesienia. Wymaga ręcznego portu na mod "
              "natywny Rust / WebAssembly Horizona.")
    else:
        rep.verdict = "wymaga_portu"
        rep.reasons.append(
            "Nie znaleziono ani treści (assets/data), ani rozpoznawalnych "
            "metadanych moda. Nie da się tego automatycznie przenieść.")

    if has_scripts:
        rep.reasons.append("Wykryto skrypty (np. KubeJS) — nie działają w Horizonie.")
        if rep.verdict == "dziala":
            rep.verdict = "czesciowo"
    if has_native_libs:
        rep.warnings.append(
            "Archiwum zawiera biblioteki natywne (.dll/.so/.dylib) — nie zostaną "
            "przeniesione ani uruchomione.")
    if rep.nested_jars:
        labels = ", ".join(
            str(j.get("nazwa") or j.get("id") or j["plik"])
            for j in rep.nested_jars[:5])
        rep.reasons.append(
            f"Wykryto zagnieżdżone jary ({len(rep.nested_jars)}: {labels}). "
            "Ich kod Java nie wykona się w Horizonie, a dane/assety z ich "
            "wnętrza nie są konwertowane — funkcje zależne od nich nie zadziałają.")
        if rep.verdict == "dziala":
            rep.verdict = "czesciowo"
    if rep.custom_recipe_types or rep.custom_loot_types:
        details = []
        if rep.custom_recipe_types:
            details.append("receptury: " + ", ".join(rep.custom_recipe_types[:5]))
        if rep.custom_loot_types:
            details.append("loot: " + ", ".join(rep.custom_loot_types[:5]))
        rep.reasons.append(
            "Wykryto niestandardowe typy z kodu moda (" + "; ".join(details) +
            "). Horizon zna typy vanilla, więc te receptury/loot mogą nie "
            "zadziałać bez portu, mimo że pliki zostaną przeniesione.")
        if rep.verdict == "dziala":
            rep.verdict = "czesciowo"
    if rep.loader in ("forge", "neoforge") and rep.verdict == "dziala":
        rep.reasons.append(
            "Uwaga: metadane Forge/NeoForge; przenosimy same dane/assety, "
            "definicje z kodu rejestrującego bloki/przedmioty mogą nie istnieć.")
    return rep


# ---------------------------------------------------------------------------
# Konwersja .jar -> .hmod (content) z cache po SHA-256
# ---------------------------------------------------------------------------

def _toml_escape(s: str) -> str:
    return s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", " ").strip()


def sanitize_version(raw: str | None) -> str:
    """Wersja do manifestu: semver-podobna; placeholdery Forge itp. -> 0.1.0."""
    if raw:
        m = re.match(r"^(\d+(?:\.\d+){0,3})(?:[-+][0-9A-Za-z.-]+)?$", raw.strip())
        if m:
            parts = m.group(1).split(".")
            while len(parts) < 3:
                parts.append("0")
            return ".".join(parts[:3])
    return "0.1.0"


def build_manifest(rep: JarReport) -> str:
    mod_id = sanitize_mod_id(rep.mod_id or "mod")
    lines = [
        "# Manifest wygenerowany przez horizon_mods.py (konwersja content z .jar).",
        "# Przeniesiono wyłącznie dane i assety; kod Java nie działa w Horizonie.",
        f'id = "{mod_id}"',
        f'name = "{_toml_escape(rep.name or mod_id)}"',
        f'version = "{sanitize_version(rep.version)}"',
    ]
    if rep.description:
        lines.append(f'description = "{_toml_escape(rep.description)[:300]}"')
    authors = [a for a in rep.authors if a]
    if authors:
        lines.append("authors = [" + ", ".join(
            f'"{_toml_escape(a)}"' for a in authors) + "]")
    lines.append(f'license = "{_toml_escape(rep.license or "Unknown")}"')
    lines.append('api = "0.2"')
    lines.append('side = "both"')
    lines.append('capabilities = ["registries"]')
    extra_ns = [ns for ns in rep.namespaces
                if sanitize_mod_id(ns) != mod_id and re.fullmatch(r"[a-z0-9_.-]+", ns)]
    if extra_ns:
        lines.append("namespaces = [" + ", ".join(
            f'"{_toml_escape(ns)}"' for ns in extra_ns) + "]")
    return "\n".join(lines) + "\n"


@dataclass
class ConvertResult:
    hmod_path: str
    from_cache: bool
    report: JarReport
    included_files: int = 0
    skipped_files: int = 0
    notes: list[str] = field(default_factory=list)


def convert_jar(path: Path, out_dir: Path, cache_dir: Path | None = None,
                force: bool = False,
                limits: Limits = DEFAULT_LIMITS) -> ConvertResult:
    rep = analyze_jar(path, limits)
    if rep.verdict == "odrzucony":
        raise ModToolError(
            "Konwersja wstrzymana — archiwum nie przeszło walidacji: "
            + "; ".join(rep.security_errors))
    if rep.verdict == "niepotrzebny" and not force:
        raise ModToolError(
            f"„{rep.name}” jest niepotrzebny w Horizonie. " + " ".join(rep.reasons)
            + " (użyj --force, jeśli mimo to chcesz wyciągnąć dane/assety)")
    if rep.content_files == 0:
        raise ModToolError(
            f"„{rep.name}” nie ma danych/assetów do przeniesienia. "
            + " ".join(rep.reasons))

    mod_id = sanitize_mod_id(rep.mod_id or "mod")
    cache_key = hashlib.sha256(
        f"{rep.sha256}:{CONVERTER_VERSION}".encode()).hexdigest()
    out_dir.mkdir(parents=True, exist_ok=True)
    out_path = out_dir / f"{mod_id}.hmod"

    if cache_dir is not None and not force:
        cached = cache_dir / cache_key / f"{mod_id}.hmod"
        meta_file = cache_dir / cache_key / "meta.json"
        if cached.is_file() and meta_file.is_file():
            shutil.copyfile(cached, out_path)
            meta = json.loads(meta_file.read_text(encoding="utf-8"))
            return ConvertResult(str(out_path), True, rep,
                                 meta.get("included_files", 0),
                                 meta.get("skipped_files", 0),
                                 ["Wynik z cache (ten sam SHA-256 pliku źródłowego)."])

    included: list[tuple[str, bytes]] = []
    skipped = 0
    notes: list[str] = []
    if rep.nested_jars:
        notes.append(
            f"Zagnieżdżone jary ({len(rep.nested_jars)}) pominięto — ich kod "
            "i treść nie trafiają do .hmod.")
    if rep.custom_recipe_types or rep.custom_loot_types:
        notes.append(
            "Pliki z niestandardowymi typami receptur/lootu przeniesiono, ale "
            "Horizon może ich nie obsłużyć bez portu moda.")
    with open_zip(path) as zf:
        chk = check_archive(zf, limits)
        if not chk.ok:
            raise ModToolError("Walidacja archiwum: " + "; ".join(chk.errors))
        for info in chk.entries:
            name = info.filename
            if name.endswith("/"):
                continue
            parts = name.split("/")
            is_content = len(parts) >= 3 and parts[0] in ("assets", "data")
            if is_content and Path(name).suffix.lower() in EXECUTABLE_SUFFIXES:
                skipped += 1
                notes.append(f"Pominięto plik wykonywalny w treści: {name} "
                             "(Horizon odrzuca takie pakiety).")
            elif is_content:
                included.append((name, zf.read(name)))
            else:
                skipped += 1
        # Ikona: tylko poprawny mały PNG (limit Horizona: 512x512, 256 KiB).
        if rep.icon_entry and rep.icon_entry in zf.NameToInfo:
            icon = zf.read(rep.icon_entry)
            if icon[:8] == b"\x89PNG\r\n\x1a\n" and len(icon) <= 256 * 1024:
                included.append(("icon.png", icon))
            else:
                notes.append("Ikona pominięta (nie PNG albo > 256 KiB).")

    included.append(("horizon-mod.toml", build_manifest(rep).encode("utf-8")))
    included.sort(key=lambda kv: kv[0])

    # Deterministyczny zip: stała data, posortowane wpisy.
    with zipfile.ZipFile(out_path, "w", zipfile.ZIP_DEFLATED) as zf:
        for name, data in included:
            zi = zipfile.ZipInfo(name, date_time=(1980, 1, 1, 0, 0, 0))
            zi.compress_type = zipfile.ZIP_DEFLATED
            zi.external_attr = 0o644 << 16
            zf.writestr(zi, data)

    result = ConvertResult(str(out_path), False, rep,
                           len(included), skipped, notes)
    if cache_dir is not None:
        slot = cache_dir / cache_key
        slot.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(out_path, slot / f"{mod_id}.hmod")
        (slot / "meta.json").write_text(json.dumps({
            "source_sha256": rep.sha256,
            "converter_version": CONVERTER_VERSION,
            "mod_id": mod_id,
            "verdict": rep.verdict,
            "included_files": result.included_files,
            "skipped_files": result.skipped_files,
        }, ensure_ascii=False, indent=2), encoding="utf-8")
    return result


# ---------------------------------------------------------------------------
# Modpacki .mrpack (Modrinth) i .zip z modami — raport mod po modzie
# ---------------------------------------------------------------------------
# Klasyfikacja każdej pozycji: dziala (w całości) / czesciowo (dane i
# assety) / wymaga_portu (kod Java, mixiny) / niepotrzebny w Horizonie.
# Lokalnie instalujemy to, co fizycznie jest w paczce: osadzone mody
# .jar (konwersja do .hmod z cache SHA-256), resource/shader/data
# packi, configi i overrides (z kopią zapasową). Pliki tylko z manifestu
# .mrpack (linki) pobiera i konwertuje oficjalny launcher Horizona.

MAX_MODPACK_JARS = 1000
MAX_MODPACK_ITEMS = 4000

_MODPACK_ORDER = {"dziala": 0, "czesciowo": 1, "wymaga_portu": 2,
                  "niepotrzebny": 3, "odrzucony": 4}
_MODPACK_TAG = {"dziala": "W CAŁOŚCI", "czesciowo": "CZĘŚCIOWO",
                "wymaga_portu": "WYMAGA PORTU",
                "niepotrzebny": "NIEPOTRZEBNY", "odrzucony": "ODRZUCONY"}


@dataclass
class ModpackItem:
    name: str
    source: str = ""
    kind: str = "inne"        # mod|hmod|resourcepack|shaderpack|datapack|config|inne
    verdict: str = "wymaga_portu"
    reason: str = ""
    embedded: bool = False    # plik fizycznie jest w paczce
    installable: bool = False
    native: bool = False      # osadzony mod natywny .hmod
    entry: str = ""           # wpis zip do instalacji
    target: str = ""          # ścieżka docelowa w instancji (slash)
    group_files: list[str] = field(default_factory=list)


@dataclass
class MrpackReport:
    path: str
    sha256: str
    kind: str = "mrpack"      # mrpack | zip
    name: str | None = None
    version_id: str | None = None
    minecraft: str | None = None
    loader: str | None = None
    files_total: int = 0
    by_category: dict[str, int] = field(default_factory=dict)
    overrides_files: int = 0
    security_errors: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
    sample: dict[str, list[str]] = field(default_factory=dict)
    items: list[ModpackItem] = field(default_factory=list)
    counts: dict[str, int] = field(default_factory=dict)
    downloadable: int = 0     # pozycji tylko w manifeście (pobiera CLI)
    installable: int = 0      # pozycji do instalacji lokalnej
    has_native: bool = False
    server_skipped: int = 0

    def count(self, verdict: str) -> int:
        return self.counts.get(verdict, 0)

    def summary_line(self) -> str:
        return (f"w całości: {self.count('dziala')} • "
                f"częściowo: {self.count('czesciowo')} • "
                f"wymaga portu: {self.count('wymaga_portu')} • "
                f"niepotrzebny: {self.count('niepotrzebny')}")

    def to_dict(self) -> dict:
        data = self.__dict__.copy()
        data["items"] = [item.__dict__.copy() for item in self.items]
        return data


def zip_has_modpack_markers(path: Path) -> bool:
    """Czy .zip wygląda na paczkę z modami (nie pojedynczy resource pack)."""
    try:
        with open_zip(path) as zf:
            names = [i.filename for i in zf.infolist()
                     if not i.filename.endswith("/")]
    except ModToolError:
        return False
    for name in names:
        lower = name.lower()
        if name in ("modrinth.index.json", "manifest.json"):
            return True
        if lower.startswith(("overrides/", "client-overrides/", "mods/",
                             "config/", "resourcepacks/", "shaderpacks/")):
            return True
        if lower.endswith((".jar", ".hmod")):
            return True
    return False


def _stage_entry(zf: zipfile.ZipFile, entry: str, cache_dir: Path,
                 limits: Limits = DEFAULT_LIMITS) -> tuple[Path, str, bool]:
    """Wypakowuje wpis do <cache>/<sha256>/<nazwa> (cache po treści)."""
    cache_dir.mkdir(parents=True, exist_ok=True)
    h = hashlib.sha256()
    written = 0
    tmp = cache_dir / f".stage-{entry.replace('/', '_')}.tmp"
    with zf.open(entry) as src, open(tmp, "wb") as out:
        while True:
            chunk = src.read(1024 * 1024)
            if not chunk:
                break
            written += len(chunk)
            if written > limits.max_single_file:
                tmp.unlink(missing_ok=True)
                raise ModToolError(
                    f"plik {entry} przekracza limit {limits.max_single_file} B")
            h.update(chunk)
            out.write(chunk)
    digest = h.hexdigest()
    dest = cache_dir / digest / Path(entry).name
    if dest.is_file():
        tmp.unlink(missing_ok=True)
        return dest, digest, True
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp.replace(dest)
    return dest, digest, False


def _stage_entry_temp(zf: zipfile.ZipFile, entry: str) -> tuple[Path, Path]:
    """Wypakowanie do katalogu tymczasowego (analiza); zwraca (plik, katalog)."""
    import tempfile
    tmpdir = Path(tempfile.mkdtemp(prefix="hlp-modpack-"))
    staged, _, _ = _stage_entry(zf, entry, tmpdir)
    return staged, tmpdir


def _write_entry_to_instance(zf: zipfile.ZipFile, entry: str, instance: Path,
                             rel: str,
                             limits: Limits = DEFAULT_LIMITS) -> bool:
    """Zapisuje wpis pod instancją (zip-slip + limit). True = ten sam
    plik już był (ten sam SHA-256, cache)."""
    problem = _entry_path_problem(rel)
    if problem:
        raise ModToolError(f"niebezpieczna ścieżka docelowa: {problem}")
    dest = instance / rel
    if instance.resolve() not in dest.resolve().parents \
            and dest.resolve() != instance.resolve():
        # dest może jeszcze nie istnieć: resolve() i tak normalizuje.
        if not str(dest.resolve()).startswith(str(instance.resolve()) + "/"):
            raise ModToolError(
                f"ścieżka docelowa wychodzi poza instancję: {rel}")
    dest.parent.mkdir(parents=True, exist_ok=True)
    h = hashlib.sha256()
    written = 0
    tmp = dest.parent / f".hlp-{dest.name}.tmp"
    with zf.open(entry) as src, open(tmp, "wb") as out:
        while True:
            chunk = src.read(1024 * 1024)
            if not chunk:
                break
            written += len(chunk)
            if written > limits.max_single_file:
                tmp.unlink(missing_ok=True)
                raise ModToolError(
                    f"plik {entry} przekracza limit {limits.max_single_file} B")
            h.update(chunk)
            out.write(chunk)
    if dest.is_file() and sha256_file(dest) == h.hexdigest():
        tmp.unlink(missing_ok=True)
        return True
    tmp.replace(dest)
    return False


def _pack_folder_name(kind: str) -> str:
    return {"shader": "shaderpacks", "datapack": "datapacks"}.get(
        kind, "resourcepacks")


def _detect_pack_kind_from_names(names: list[str]) -> str:
    if any(n.startswith("shaders/") for n in names):
        return "shader"
    if "pack.mcmeta" in names:
        has_data = any(n.startswith("data/") for n in names)
        has_assets = any(n.startswith("assets/") for n in names)
        return "datapack" if has_data and not has_assets else "resource"
    return ""


def _legacy_category(rep: MrpackReport, fpath: str) -> None:
    base = Path(fpath).name
    if fpath.startswith("resourcepacks/"):
        cat = "resourcepacki (działają w Horizonie)"
    elif fpath.startswith("shaderpacks/"):
        cat = "shaderpacki (format Iris/OptiFine obsługiwany częściowo)"
    elif fpath.startswith("mods/"):
        cat = {"perf": "mody wydajnościowe (niepotrzebne)",
               "zoom": "zoom Java (zastąpiony)",
               "library": "biblioteki (niepotrzebne same w sobie)",
               None: "mody do analizy pojedynczo (jar)"}[
            known_category(None, base)]
    else:
        cat = "inne pliki"
    rep.by_category[cat] = rep.by_category.get(cat, 0) + 1
    rep.sample.setdefault(cat, [])
    if len(rep.sample[cat]) < 5:
        rep.sample[cat].append(base)


def _finalize_modpack(rep: MrpackReport) -> None:
    rep.items.sort(key=lambda i: (_MODPACK_ORDER.get(i.verdict, 9),
                                  i.name.lower()))
    if len(rep.items) > MAX_MODPACK_ITEMS:
        rep.warnings.append(
            f"Raport skrócono do {MAX_MODPACK_ITEMS} pozycji "
            f"(paczka ma ich {len(rep.items)}).")
        rep.items = rep.items[:MAX_MODPACK_ITEMS]
    rep.counts = {}
    rep.installable = 0
    for item in rep.items:
        rep.counts[item.verdict] = rep.counts.get(item.verdict, 0) + 1
        rep.installable += 1 if item.installable else 0
        rep.has_native = rep.has_native or item.native


def _is_launcher_owned(rel_lower: str) -> bool:
    return rel_lower in ("options.txt", "horizon-mods.txt",
                         "horizon-graphics.txt", "horizon-preset.json",
                         "servers.dat")


def _classify_embedded_jar(zf: zipfile.ZipFile, rel: str, entry: str,
                           limits: Limits) -> ModpackItem:
    item = ModpackItem(name=Path(rel).name, source=rel, kind="mod",
                       embedded=True, entry=entry)
    staged, tmpdir = _stage_entry_temp(zf, entry)
    try:
        jar = analyze_jar(staged, limits)
    except (ModToolError, OSError, zipfile.BadZipFile) as e:
        item.verdict = "odrzucony"
        item.reason = f"Mod nie jest poprawnym archiwum .jar: {e}"
        return item
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)
    item.name = jar.name or item.name
    item.verdict = jar.verdict
    item.reason = " ".join(jar.reasons)
    item.installable = jar.verdict in ("dziala", "czesciowo") \
        and jar.content_files > 0
    return item


def _classify_embedded_hmod(zf: zipfile.ZipFile, rel: str, entry: str,
                            limits: Limits) -> ModpackItem:
    item = ModpackItem(name=Path(rel).name, source=rel, kind="hmod",
                       embedded=True, entry=entry)
    staged, tmpdir = _stage_entry_temp(zf, entry)
    try:
        hmod = analyze_hmod(staged, limits)
    except (ModToolError, OSError, zipfile.BadZipFile) as e:
        item.verdict = "odrzucony"
        item.reason = f"Plik .hmod jest niepoprawny: {e}"
        return item
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)
    item.name = hmod.name or item.name
    item.native = hmod.kind == "native"
    if hmod.verdict == "odrzucony":
        item.verdict = "odrzucony"
        item.reason = "; ".join(hmod.security_errors)
        return item
    item.verdict = "dziala"
    item.installable = True
    item.reason = f"Mod Horizona ({hmod.kind}) — działa w całości."
    if item.native:
        item.reason += (" UWAGA: mod natywny (kod Rust bez piaskownicy) — "
                        "instalacja wymaga osobnej zgody.")
    return item


def _classify_loose_pack_zip(zf: zipfile.ZipFile, rel: str, entry: str,
                             limits: Limits) -> ModpackItem | None:
    staged, tmpdir = _stage_entry_temp(zf, entry)
    try:
        with open_zip(staged) as inner:
            names = [i.filename for i in inner.infolist()
                     if not i.filename.endswith("/")]
        kind = _detect_pack_kind_from_names(names)
    except ModToolError:
        return None
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)
    if not kind:
        return None
    base = Path(rel).name
    item = ModpackItem(name=base, source=rel, embedded=True,
                       installable=True, entry=entry,
                       target=f"{_pack_folder_name(kind)}/{base}")
    if kind == "shader":
        item.kind, item.verdict = "shaderpack", "czesciowo"
        item.reason = ("Shader pack w formacie Iris/OptiFine — Horizon "
                       "obsługuje go częściowo.")
    elif kind == "datapack":
        item.kind, item.verdict = "datapack", "dziala"
        item.reason = ("Data pack (same dane) — działa w Horizonie; po "
                       "instalacji dodaj go do wybranego świata.")
    else:
        item.kind, item.verdict = "resourcepack", "dziala"
        item.reason = "Resource pack (assety) — działa w Horizonie w całości."
    return item


def _classify_embedded(rep: MrpackReport, zf: zipfile.ZipFile,
                       embedded: list[tuple[str, str]],
                       limits: Limits) -> None:
    config_files: list[str] = []
    other_files: list[str] = []
    settings_files: list[str] = []
    jars = 0
    for rel, entry in embedded:
        lower = rel.lower()
        base = Path(rel).name
        if lower.endswith(".jar") and (lower.startswith("mods/")
                                       or "/" not in lower):
            jars += 1
            if jars > MAX_MODPACK_JARS:
                other_files.append(rel)
                continue
            rep.items.append(_classify_embedded_jar(zf, rel, entry, limits))
        elif lower.endswith(".hmod"):
            rep.items.append(_classify_embedded_hmod(zf, rel, entry, limits))
        elif lower.startswith("resourcepacks/") and lower.endswith(".zip"):
            rep.items.append(ModpackItem(
                name=base, source=rel, kind="resourcepack", verdict="dziala",
                reason="Resource pack (assety) — działa w Horizonie w całości.",
                embedded=True, installable=True, entry=entry, target=rel))
        elif lower.startswith("shaderpacks/") and \
                lower.endswith((".zip", ".hshader")):
            rep.items.append(ModpackItem(
                name=base, source=rel, kind="shaderpack", verdict="czesciowo",
                reason=("Shader pack w formacie Iris/OptiFine — Horizon "
                        "obsługuje go częściowo."),
                embedded=True, installable=True, entry=entry, target=rel))
        elif lower.startswith("datapacks/") and lower.endswith(".zip"):
            rep.items.append(ModpackItem(
                name=base, source=rel, kind="datapack", verdict="dziala",
                reason=("Data pack (same dane) — działa w Horizonie; po "
                        "instalacji dodaj go do wybranego świata."),
                embedded=True, installable=True, entry=entry, target=rel))
        elif lower.startswith(("config/", "defaultconfigs/")):
            if Path(rel).suffix.lower() in EXECUTABLE_SUFFIXES:
                other_files.append(rel)
            else:
                config_files.append(entry)
        elif lower.startswith(("kubejs/", "scripts/")):
            other_files.append(rel + " (skrypty)")
        elif _is_launcher_owned(lower):
            settings_files.append(rel)
        elif lower.endswith(".zip") and "/" not in rel:
            item = _classify_loose_pack_zip(zf, rel, entry, limits)
            if item is not None:
                rep.items.append(item)
            else:
                other_files.append(rel)
        else:
            other_files.append(rel)
    if jars > MAX_MODPACK_JARS:
        rep.warnings.append(
            f"Paczka ma {jars} osadzonych modów .jar; pojedynczo "
            f"przeanalizowano pierwsze {MAX_MODPACK_JARS}.")
    if config_files:
        rep.items.append(ModpackItem(
            name=(f"Konfiguracje paczki (config/, "
                  f"{len(config_files)} {_pliki(len(config_files))})"),
            source="config/", kind="config", verdict="dziala",
            reason=("Pliki konfiguracyjne kopiujemy do instancji w całości "
                    "(nadpisywane pliki dostają kopię zapasową). Configi "
                    "modów wymagających portu zadziałają dopiero po porcie "
                    "tych modów."),
            embedded=True, installable=True, group_files=config_files))
    if settings_files:
        rep.items.append(ModpackItem(
            name=f"Ustawienia gry z paczki ({', '.join(settings_files)})",
            source=", ".join(settings_files), kind="inne",
            verdict="niepotrzebny",
            reason=("Nie nadpisujemy Twoich ustawień gry i launchera "
                    "plikami z paczki — render distance i LOD "
                    "ustawisz w sekcji Ustawienia gry."),
            embedded=True))
    if other_files:
        rep.items.append(ModpackItem(
            name=f"Pozostałe pliki paczki ({len(other_files)})",
            source=", ".join(other_files[:5]), kind="inne",
            verdict="niepotrzebny",
            reason=("Pliki spoza znanych folderów (m.in. skrypty KubeJS, "
                    "pliki wykonywalne, notatki) — nie instalujemy ich; "
                    "skrypty i kod Java nie działają w Horizonie."),
            embedded=True))


def _classify_manifest_file(rep: MrpackReport, m: dict,
                            fpath: str) -> ModpackItem:
    base = Path(fpath).name
    item = ModpackItem(name=base, source=fpath)
    problem = _entry_path_problem(fpath)
    if problem:
        item.kind, item.verdict = "inne", "odrzucony"
        item.reason = f"Niebezpieczna ścieżka w manifeście: {problem}"
        rep.security_errors.append(f"ścieżka w manifeście .mrpack: {problem}")
        return item
    env = m.get("env") or {}
    if env.get("client") == "unsupported":
        item.kind, item.verdict = "mod", "niepotrzebny"
        item.reason = ("Manifest oznacza ten plik jako tylko serwerowy "
                       "(client: unsupported) — na kliencie nie jest "
                       "potrzebny.")
        return item
    if m.get("downloads"):
        rep.downloadable += 1
    brak = ("Pliku nie ma w paczce (tylko wpis w manifeście) — pobranie "
            "i konwersję robi oficjalny launcher Horizona.")
    if fpath.startswith("resourcepacks/"):
        item.kind, item.verdict = "resourcepack", "dziala"
        item.reason = ("Resource pack (assety) działa w Horizonie "
                       f"w całości. {brak}")
    elif fpath.startswith("shaderpacks/"):
        item.kind, item.verdict = "shaderpack", "czesciowo"
        item.reason = ("Shader pack w formacie Iris/OptiFine — Horizon "
                       f"obsługuje go częściowo. {brak}")
    elif fpath.startswith("mods/") and fpath.lower().endswith(".jar"):
        item.kind = "mod"
        known = known_category(None, base)
        if known == "perf":
            item.verdict = "niepotrzebny"
            item.reason = ("Mod wydajnościowy pod Javę — Horizon sam jest "
                           "zamiennikiem, ten mod nie jest potrzebny.")
        elif known == "zoom":
            item.verdict = "niepotrzebny"
            item.reason = ("Zoom w Javie jest niepotrzebny — zoom dodasz z Biblioteki modów: InfiniteZoom "
                           "Launcher Plus (C + kółko, bez limitu).")
        elif known == "library":
            item.verdict = "niepotrzebny"
            item.reason = ("Biblioteka/API dla innych modów Java — sama nie "
                           "dodaje treści i nie jest potrzebna w Horizonie.")
        else:
            item.verdict = "wymaga_portu"
            item.reason = ("Mod Java: kod i mixiny nie wykonają się "
                           "w Horizonie, a bez pliku nie da się wyciągnąć "
                           f"nawet danych/assetów. {brak} Po pobraniu część "
                           "danych/assetów może przenieść launcher; "
                           "zachowanie z kodu wymaga portu.")
    elif fpath.startswith("config/"):
        item.kind, item.verdict = "config", "dziala"
        item.reason = f"Plik konfiguracyjny — kopiowany w całości. {brak}"
    else:
        item.kind, item.verdict = "inne", "czesciowo"
        item.reason = f"Plik spoza znanych folderów modów/paczek. {brak}"
    return item


def analyze_modpack(path: Path, kind: str,
                    limits: Limits = DEFAULT_LIMITS) -> MrpackReport:
    rep = MrpackReport(path=str(path), sha256=sha256_file(path), kind=kind)
    with open_zip(path) as zf:
        chk = check_archive(zf, limits)
        rep.security_errors.extend(chk.errors)
        for w in chk.warnings:
            if "plik wykonywalny/kod" in w and ".jar —" in w.lower():
                continue  # osadzone .jar to normalna zawartość paczki
            rep.warnings.append(w)
        names = [i.filename for i in chk.entries
                 if not i.filename.endswith("/")]
        if rep.security_errors:
            return rep  # nie wypakowujemy wnętrza niebezpiecznego archiwum

        manifest_files: list[dict] = []
        raw = read_small(zf, "modrinth.index.json", limits)
        if raw:
            try:
                index = json.loads(raw.decode("utf-8", "replace"))
            except json.JSONDecodeError:
                raise ModToolError(
                    "modrinth.index.json nie jest poprawnym JSON-em.")
            rep.name = index.get("name")
            rep.version_id = index.get("versionId")
            deps = index.get("dependencies") or {}
            rep.minecraft = deps.get("minecraft")
            for key in ("fabric-loader", "quilt-loader", "forge", "neoforge"):
                if key in deps:
                    rep.loader = f"{key} {deps[key]}"
            manifest_files = [f for f in (index.get("files") or [])
                              if isinstance(f, dict)]
        elif kind == "mrpack":
            raise ModToolError(
                "To nie wygląda na .mrpack: brak modrinth.index.json "
                "w archiwum.")

        curse_files = 0
        raw_cf = read_small(zf, "manifest.json", limits)
        if raw_cf:
            try:
                cf = json.loads(raw_cf.decode("utf-8", "replace"))
            except json.JSONDecodeError:
                cf = {}
            rep.name = rep.name or cf.get("name")
            rep.version_id = rep.version_id or cf.get("version")
            mc = cf.get("minecraft") or {}
            rep.minecraft = rep.minecraft or mc.get("version")
            loaders = mc.get("modLoaders") or []
            if loaders and isinstance(loaders[0], dict):
                rep.loader = rep.loader or loaders[0].get("id")
            curse_files = len(cf.get("files") or [])
        rep.name = rep.name or path.stem

        embedded: list[tuple[str, str]] = []
        embedded_rel: set[str] = set()
        for name in names:
            if name in ("modrinth.index.json", "manifest.json"):
                continue
            rel = name
            if name.startswith("overrides/"):
                rel = name[len("overrides/"):]
                rep.overrides_files += 1
            elif name.startswith("client-overrides/"):
                rel = name[len("client-overrides/"):]
                rep.overrides_files += 1
            elif name.startswith("server-overrides/"):
                rep.overrides_files += 1
                rep.server_skipped += 1
                continue
            if not rel:
                continue
            embedded.append((rel, name))
            embedded_rel.add(rel)
        embedded.sort()

        # Pojedynczy resource/shader/data pack w .zip.
        if kind == "zip" and not manifest_files and not curse_files \
                and "pack.mcmeta" in names \
                and not zip_has_modpack_markers(path):
            pack_kind = _detect_pack_kind_from_names(names)
            item = ModpackItem(
                name=path.name, source=path.name, embedded=True,
                installable=True, entry=f"file:{path}",
                target=f"{_pack_folder_name(pack_kind)}/{path.name}")
            if pack_kind == "shader":
                item.kind, item.verdict = "shaderpack", "czesciowo"
                item.reason = ("Shader pack w formacie Iris/OptiFine — "
                               "Horizon obsługuje go częściowo.")
            elif pack_kind == "datapack":
                item.kind, item.verdict = "datapack", "dziala"
                item.reason = ("Data pack (same dane) — działa w Horizonie; "
                               "po instalacji dodaj go do wybranego świata.")
            else:
                item.kind, item.verdict = "resourcepack", "dziala"
                item.reason = ("Resource pack (assety) — działa w Horizonie "
                               "w całości.")
            rep.items.append(item)
            rep.files_total = len(names)
            _finalize_modpack(rep)
            return rep

        _classify_embedded(rep, zf, embedded, limits)

        seen: set[str] = set()
        for m in manifest_files:
            fpath = m.get("path") or ""
            if not fpath or fpath in seen:
                continue
            seen.add(fpath)
            _legacy_category(rep, fpath)
            if fpath in embedded_rel:
                continue
            rep.items.append(_classify_manifest_file(rep, m, fpath))
        rep.files_total = len(manifest_files) if kind == "mrpack" \
            else len(names)
        if curse_files:
            rep.downloadable += curse_files
            rep.items.append(ModpackItem(
                name=f"Mody z manifestu CurseForge ({curse_files})",
                source="manifest.json", kind="mod", verdict="wymaga_portu",
                reason=("Manifest CurseForge zawiera tylko numery "
                        "projektów, bez plików i nazw. Bez pobrania nie da "
                        "się wyciągnąć danych/assetów, a kod Java wymaga "
                        "portu; pobranie i konwersję robi oficjalny "
                        "launcher Horizona.")))
        if rep.server_skipped:
            rep.warnings.append(
                f"Pominięto {rep.server_skipped} "
                f"{_pliki(rep.server_skipped)} server-overrides — to "
                "ustawienia serwera, nie klienta.")
        _finalize_modpack(rep)
        return rep


def analyze_mrpack(path: Path, limits: Limits = DEFAULT_LIMITS) -> MrpackReport:
    return analyze_modpack(path, "mrpack", limits)


def analyze_zip_pack(path: Path,
                     limits: Limits = DEFAULT_LIMITS) -> MrpackReport:
    return analyze_modpack(path, "zip", limits)


def _embedded_rel_of(entry: str) -> str:
    for prefix in ("overrides/", "client-overrides/"):
        if entry.startswith(prefix):
            return entry[len(prefix):]
    return entry


@dataclass
class ModpackInstallResult:
    installed: int = 0
    from_cache: bool = False
    details: list[str] = field(default_factory=list)


def install_modpack_local(instance: Path, path: Path, rep: MrpackReport,
                          confirm=None, force: bool = False,
                          limits: Limits = DEFAULT_LIMITS,
                          ) -> ModpackInstallResult:
    """Instaluje do instancji osadzoną część paczki (bez pobierania).

    confirm(tytuł, treść) -> bool jest wymagane dla osadzonych modów
    natywnych .hmod; bez zgody taki mod jest pomijany.
    """
    if rep.security_errors:
        raise ModToolError(
            "Instalacja wstrzymana — paczka nie przeszła walidacji: "
            + "; ".join(rep.security_errors))
    work = instance / ".horizon-mody-cache"
    stage_cache = work / "modpack-files"
    backup_rels: list[str] = []
    for item in rep.items:
        if not item.installable:
            continue
        if item.target:
            backup_rels.append(item.target)
        backup_rels.extend(_embedded_rel_of(e) for e in item.group_files)
    backup = backup_config_files(instance, backup_rels)
    result = ModpackInstallResult()
    if backup is not None:
        result.details.append(f"Poprzednie pliki zapisano w kopii: {backup}")

    with open_zip(path) as zf:
        for item in rep.items:
            if not item.installable:
                continue
            try:
                note, cached = _install_modpack_item(
                    instance, work, stage_cache, zf, item, confirm, force,
                    limits)
            except (ModToolError, OSError) as e:
                result.details.append(f"[BŁĄD] {item.name}: {e}")
                continue
            if note:
                result.details.append(note)
            result.from_cache = result.from_cache or cached
            result.installed += 1
    return result


def _install_modpack_item(instance: Path, work: Path, stage_cache: Path,
                          zf: zipfile.ZipFile, item: ModpackItem,
                          confirm, force: bool,
                          limits: Limits) -> tuple[str, bool]:
    if item.kind == "mod":
        staged, _, stage_hit = _stage_entry(zf, item.entry, stage_cache,
                                            limits)
        converted = convert_jar(staged, work / "converted",
                                work / "cache", force=force, limits=limits)
        install_hmod(instance, Path(converted.hmod_path))
        note = (f"[OK] {item.name}: zainstalowano i włączono "
                f"({_MODPACK_TAG[item.verdict]}).")
        cached = stage_hit or converted.from_cache
        if cached:
            note += " Wynik z cache SHA-256."
        return note, cached
    if item.kind == "hmod":
        if item.native and (confirm is None or not confirm(
                "Mod natywny w paczce — wymagane potwierdzenie",
                f"„{item.name}” z paczki to mod NATYWNY. Launcher Horizona "
                "skompiluje jego kod Rust na Twoim komputerze, bez "
                "piaskownicy. Instaluj tylko, jeśli ufasz autorowi. "
                "Zainstalować?")):
            return (f"[POMINIĘTO] {item.name}: mod natywny bez osobnej "
                    "zgody."), False
        staged, _, stage_hit = _stage_entry(zf, item.entry, stage_cache,
                                            limits)
        install_hmod(instance, staged, allow_native=item.native)
        return (f"[OK] {item.name}: zainstalowano i włączono "
                "(mod Horizona)."), stage_hit
    if item.kind == "config":
        copied = cached_files = 0
        for entry in item.group_files:
            hit = _write_entry_to_instance(
                zf, entry, instance, _embedded_rel_of(entry), limits)
            copied += 1
            cached_files += 1 if hit else 0
        note = (f"[OK] {item.name}: skopiowano {copied} "
                f"{_pliki(copied)}.")
        if cached_files:
            note += f" Bez zmian (ten sam SHA-256): {cached_files}."
        return note, copied > 0 and cached_files == copied
    # resourcepack / shaderpack / datapack
    if item.entry.startswith("file:"):
        src = Path(item.entry[len("file:"):])
        dest = instance / item.target
        if dest.is_file() and sha256_file(dest) == sha256_file(src):
            return (f"[OK] {item.name}: ten sam plik już jest "
                    f"w {item.target} (cache SHA-256)."), True
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dest)
        return f"[OK] {item.name}: zapisano w {item.target}.", False
    hit = _write_entry_to_instance(zf, item.entry, instance, item.target,
                                   limits)
    note = f"[OK] {item.name}: zapisano w {item.target}."
    if hit:
        note += " Ten sam plik już był (cache SHA-256)."
    return note, hit


# ---------------------------------------------------------------------------
# Analiza i instalacja .hmod
# ---------------------------------------------------------------------------

@dataclass
class HmodReport:
    path: str
    sha256: str
    mod_id: str | None = None
    name: str | None = None
    version: str | None = None
    kind: str = "content"          # content | native | wasm
    api: str | None = None
    side: str | None = None
    verdict: str = "zgodny"
    reasons: list[str] = field(default_factory=list)
    warnings: list[str] = field(default_factory=list)
    security_errors: list[str] = field(default_factory=list)

    def to_dict(self) -> dict:
        return self.__dict__.copy()


def analyze_hmod(path: Path, limits: Limits = DEFAULT_LIMITS) -> HmodReport:
    rep = HmodReport(path=str(path), sha256=sha256_file(path))
    with open_zip(path) as zf:
        chk = check_archive(zf, limits)
        rep.security_errors = chk.errors
        rep.warnings.extend(chk.warnings)
        names = [i.filename for i in chk.entries if not i.filename.endswith("/")]
        raw = read_small(zf, "horizon-mod.toml")
        if not raw:
            raise ModToolError(
                "To nie jest poprawny .hmod: brak horizon-mod.toml w korzeniu archiwum.")
        if tomllib is None:
            raise ModToolError("Wymagany Python 3.11+ (tomllib).")
        try:
            manifest = tomllib.loads(raw.decode("utf-8", "replace"))
        except Exception as e:
            raise ModToolError(f"horizon-mod.toml nie jest poprawnym TOML-em: {e}")
    rep.mod_id = manifest.get("id")
    rep.name = manifest.get("name") or rep.mod_id
    rep.version = str(manifest.get("version")) if manifest.get("version") else None
    rep.api = manifest.get("api")
    rep.side = manifest.get("side", "client")
    if not rep.mod_id or not re.fullmatch(r"[a-z0-9_]{1,64}", str(rep.mod_id)):
        rep.security_errors.append(
            f"niepoprawne id moda w manifeście: {rep.mod_id!r} (wymagane [a-z0-9_], 1-64)")
    if rep.api != "0.2":
        rep.warnings.append(
            f"api = {rep.api!r}, a dokumentacja Horizona wymaga \"0.2\" — "
            "mod może nie zostać wczytany przez bieżący build.")
    if "native" in manifest or ("Cargo.toml" in names and
                                any(n.startswith("src/") for n in names)):
        rep.kind = "native"
        rep.warnings.append(
            "MOD NATYWNY: launcher Horizona skompiluje jego kod Rust na Twoim "
            "komputerze. Nie jest piaskownicą — działa z Twoimi uprawnieniami. "
            "Instaluj tylko od zaufanych autorów.")
    elif "wasm" in manifest or "mod.wasm" in names:
        rep.kind = "wasm"
        rep.reasons.append("Mod WebAssembly: działa w piaskownicy Horizona.")
    else:
        rep.kind = "content"
        rep.reasons.append("Mod content: tylko dane i assety, bez kodu.")
    if rep.security_errors:
        rep.verdict = "odrzucony"
    return rep


BACKUP_DIR_NAME = ".horizon-mody-backups"


def backup_config_files(instance: Path, relative_names: list[str],
                        now: datetime.datetime | None = None) -> Path | None:
    """Kopiuje istniejące pliki konfiguracyjne przed zmianą.

    Kopia trafia do <instancja>/.horizon-mody-backups/<data-godzina>/ z
    zachowaniem ścieżek względnych. Zwraca folder kopii albo None, gdy nie
    było czego kopiować. Błąd kopii wstrzymuje zmianę (ModToolError).
    """
    existing = [name for name in relative_names
                if (instance / name).is_file()]
    if not existing:
        return None
    stamp = (now or datetime.datetime.now()).strftime("%Y%m%d-%H%M%S")
    dest_root = instance / BACKUP_DIR_NAME / stamp
    suffix = 2
    while dest_root.exists():
        dest_root = instance / BACKUP_DIR_NAME / f"{stamp}-{suffix}"
        suffix += 1
    try:
        for name in existing:
            target = dest_root / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(instance / name, target)
    except OSError as e:
        raise ModToolError(
            f"Nie udało się zrobić kopii zapasowej ustawień ({e}). "
            "Zmiana została wstrzymana, nic nie nadpisano.")
    return dest_root


def _mods_txt_path(instance: Path) -> Path:
    return instance / "horizon-mods.txt"


def set_mod_enabled(instance: Path, mod_id: str, enabled: bool,
                    _backup: bool = True) -> None:
    """Ustawia linię mod.<id>:true/false w horizon-mods.txt, zachowując resztę."""
    mod_id = sanitize_mod_id(mod_id)
    instance.mkdir(parents=True, exist_ok=True)
    if _backup:
        backup_config_files(instance, ["horizon-mods.txt"])
    txt = _mods_txt_path(instance)
    lines = txt.read_text(encoding="utf-8").splitlines() if txt.is_file() else []
    prefix = f"mod.{mod_id}:"
    new_line = f"mod.{mod_id}:{'true' if enabled else 'false'}"
    out, replaced = [], False
    for line in lines:
        if line.strip().startswith(prefix):
            if not replaced:
                out.append(new_line)
                replaced = True
            # duplikaty pomijamy
        else:
            out.append(line)
    if not replaced:
        out.append(new_line)
    txt.write_text("\n".join(out) + "\n", encoding="utf-8")


def install_hmod(instance: Path, hmod_path: Path, enable: bool = True,
                 allow_native: bool = False) -> HmodReport:
    rep = analyze_hmod(hmod_path)
    if rep.verdict == "odrzucony":
        raise ModToolError("Instalacja wstrzymana: " + "; ".join(rep.security_errors))
    if rep.kind == "native" and not allow_native:
        raise ModToolError(
            "To mod natywny (kod Rust kompilowany na Twoim komputerze, bez "
            "piaskownicy). Jeśli ufasz autorowi, ponów z --allow-native.")
    subdir = "horizon-native-mods" if rep.kind == "native" else "horizon-mods"
    dest_dir = instance / subdir
    dest_dir.mkdir(parents=True, exist_ok=True)
    dest = dest_dir / f"{sanitize_mod_id(rep.mod_id or 'mod')}.hmod"
    backup = backup_config_files(
        instance, ["horizon-mods.txt", f"{subdir}/{dest.name}"])
    shutil.copyfile(hmod_path, dest)
    set_mod_enabled(instance, rep.mod_id or "mod", enable, _backup=False)
    if backup is not None:
        rep.reasons.append(f"Poprzednie ustawienia zapisano w kopii: {backup}")
    rep.reasons.append(f"Zainstalowano do {dest} i "
                       + ("włączono." if enable else "zostawiono wyłączony."))
    return rep


def list_installed(instance: Path) -> list[dict]:
    enabled: dict[str, bool] = {}
    txt = _mods_txt_path(instance)
    if txt.is_file():
        for line in txt.read_text(encoding="utf-8").splitlines():
            m = re.match(r"\s*mod\.([a-z0-9_]+):(true|false)\s*$", line)
            if m:
                enabled[m.group(1)] = m.group(2) == "true"
    result = []
    for subdir, kind in (("horizon-mods", "content/wasm"),
                         ("horizon-native-mods", "native")):
        folder = instance / subdir
        if folder.is_dir():
            for f in sorted(folder.glob("*.hmod")):
                result.append({
                    "plik": str(f), "folder": subdir, "rodzaj": kind,
                    "id": f.stem, "wlaczony": enabled.get(f.stem, False),
                })
    return result


# ---------------------------------------------------------------------------
# Zoom: NIE ma wbudowanego zooma. Zoom dodaje się z Biblioteki modów
# launchera (InfiniteZoom, C + kółko), tylko ręcznie przez użytkownika.
# Stary horizon_plus_zoom w instancji launcher (Go) wyłącza przy GRAJ.
# ---------------------------------------------------------------------------

LEGACY_BUILTIN_ZOOM_MOD_ID = "horizon_plus_zoom"


# ---------------------------------------------------------------------------
# Presety: daleki widok (LOD)
# ---------------------------------------------------------------------------

# Wartości zgodne z dokumentacją Horizona: LOD 64/128/256/512/1024 chunków,
# renderDistance w options.txt. Presety nie ruszają zooma — zoom to
# InfiniteZoom z Biblioteki modów.
PRESETS: dict[str, dict] = {
    "wydajnosc": {
        "opis": "Maksymalne FPS: skromny render distance, LOD 64.",
        "render_distance": 8, "lod_distance": 64,
    },
    "zbalansowany": {
        "opis": "Polecany start: render 12 + LOD 256 (przykład z dokumentacji Horizona).",
        "render_distance": 12, "lod_distance": 256,
    },
    "daleki-widok": {
        "opis": "Daleko widać: render 16 + LOD 512. Wymaga mocniejszego GPU.",
        "render_distance": 16, "lod_distance": 512,
    },
    "maksymalny": {
        "opis": "LOD 1024 chunków. "
                "Na zintegrowanym GPU Horizon sam ograniczy daleki teren.",
        "render_distance": 16, "lod_distance": 1024,
    },
}


def _merge_key_value_file(path: Path, updates: dict[str, str]) -> None:
    """Aktualizuje plik formatu klucz:wartość, zachowując pozostałe linie."""
    lines = path.read_text(encoding="utf-8").splitlines() if path.is_file() else []
    remaining = dict(updates)
    out = []
    for line in lines:
        key = line.split(":", 1)[0].strip() if ":" in line else None
        if key in remaining:
            out.append(f"{key}:{remaining.pop(key)}")
        else:
            out.append(line)
    for key, value in remaining.items():
        out.append(f"{key}:{value}")
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(out) + "\n", encoding="utf-8")


def apply_preset(instance: Path, preset_name: str) -> dict:
    if preset_name not in PRESETS:
        raise ModToolError(
            f"Nieznany preset {preset_name!r}. Dostępne: {', '.join(PRESETS)}")
    preset = PRESETS[preset_name]
    instance.mkdir(parents=True, exist_ok=True)
    backup = backup_config_files(
        instance, ["options.txt", "horizon-graphics.txt",
                   "horizon-preset.json"])
    _merge_key_value_file(instance / "horizon-graphics.txt",
                          {"lodDistance": str(preset["lod_distance"])})
    _merge_key_value_file(instance / "options.txt",
                          {"renderDistance": str(preset["render_distance"])})
    record = {
        "preset": preset_name,
        "render_distance_chunki": preset["render_distance"],
        "lod_distance_chunki": preset["lod_distance"],
        "zoom_uwaga": ("Zoom: launcher nie włącza go sam — dodaj InfiniteZoom "
                       "z Biblioteki modów (C + kółko, bez limitu). Zoom "
                       "powiększa tylko to, co gra już rysuje — daleki "
                       "teren daje LOD, nie zoom."),
        "opis": preset["opis"],
        "kopia_zapasowa": str(backup) if backup is not None else None,
    }
    (instance / "horizon-preset.json").write_text(
        json.dumps(record, ensure_ascii=False, indent=2), encoding="utf-8")
    return record


# ---------------------------------------------------------------------------
# Raporty po polsku + CLI
# ---------------------------------------------------------------------------

def format_jar_report(rep: JarReport) -> str:
    lines: list[str] = []
    lines.append(f"Plik: {rep.path}")
    lines.append(f"SHA-256: {rep.sha256}")
    lines.append(f"Mod: {rep.name} (id: {rep.mod_id}, wersja: {rep.version or '?'}, "
          f"loader: {rep.loader or 'nieznany'})")
    lines.append(f"Werdykt: {VERDICT_PL.get(rep.verdict, rep.verdict)}")
    for r in rep.reasons:
        lines.append(f"  - {r}")
    lines.append(f"Treść (assets/data): {rep.content_files} {_pliki(rep.content_files)}; "
          f"kod Java (.class): {rep.code_files}")
    if rep.data_categories:
        lines.append("  data/: " + ", ".join(f"{k}={v}" for k, v in
                                      sorted(rep.data_categories.items())))
    if rep.assets_categories:
        lines.append("  assets/: " + ", ".join(f"{k}={v}" for k, v in
                                        sorted(rep.assets_categories.items())))
    if rep.namespaces:
        lines.append(f"  namespace'y: {', '.join(rep.namespaces)}")
    if rep.nested_jars:
        lines.append("  zagnieżdżone jary: " + ", ".join(
            f"{j.get('nazwa') or j.get('id') or j['plik']}"
            f" (kod: {j['kod_klas']}, treść: {j['tresc_plikow']})"
            for j in rep.nested_jars))
    if rep.custom_recipe_types:
        lines.append("  niestandardowe typy receptur: "
                     + ", ".join(rep.custom_recipe_types))
    if rep.custom_loot_types:
        lines.append("  niestandardowe typy lootu: "
                     + ", ".join(rep.custom_loot_types))
    for w in rep.warnings:
        lines.append(f"  ! {w}")
    for e in rep.security_errors:
        lines.append(f"  !! BŁĄD BEZPIECZEŃSTWA: {e}")


    return "\n".join(lines)

def format_modpack_report(rep: MrpackReport) -> str:
    lines: list[str] = []
    lines.append(f"Plik: {rep.path}")
    lines.append(f"SHA-256: {rep.sha256}")
    title = rep.name or "?"
    if rep.version_id:
        title += f" {rep.version_id}"
    meta = []
    if rep.minecraft:
        meta.append(f"Minecraft {rep.minecraft}")
    if rep.loader:
        meta.append(rep.loader)
    if meta:
        title += f" ({', '.join(meta)})"
    lines.append(f"Modpack: {title}")
    if rep.kind == "mrpack":
        lines.append(f"Plików w manifeście: {rep.files_total}; "
                     f"overrides: {rep.overrides_files}")
    lines.append(f"Podsumowanie: {rep.summary_line()} "
                 f"(razem {len(rep.items)} pozycji)")
    if rep.installable:
        lines.append("Do zainstalowania od razu z tej paczki (bez "
                     f"pobierania): {rep.installable} pozycji.")
    if rep.downloadable:
        lines.append("Tylko w manifeście, do pobrania przez oficjalny "
                     f"launcher Horizona: {rep.downloadable} pozycji.")
    if rep.items:
        lines.append("")
        lines.append("Pozycje (mod po modzie):")
        for item in rep.items:
            lines.append(f"  [{_MODPACK_TAG[item.verdict]}] {item.name} "
                         f"— {item.reason}")
            where = "plik jest w paczce" if item.embedded else \
                "tylko wpis w manifeście"
            if item.source and item.source != item.name:
                lines.append(f"      {item.source} ({where})")
    lines.append("")
    lines.append("Jak to działa: dane i assety przenosimy do .hmod, "
                 "resourcepacki/configi/overrides kopiujemy do instancji "
                 "(z kopią zapasową). Kod Java i mixiny nie wykonują się "
                 "w Horizonie — takie mody wymagają ręcznego portu na mod "
                 "natywny Rust / WebAssembly.")
    for w in rep.warnings:
        lines.append(f"  ! {w}")
    for e in rep.security_errors:
        lines.append(f"  !! BŁĄD BEZPIECZEŃSTWA: {e}")
    return "\n".join(lines)


def format_mrpack_report(rep: MrpackReport) -> str:
    return format_modpack_report(rep)


def format_hmod_report(rep: HmodReport) -> str:
    lines: list[str] = []
    lines.append(f"Plik: {rep.path}")
    lines.append(f"SHA-256: {rep.sha256}")
    lines.append(f"Mod Horizona: {rep.name} (id: {rep.mod_id}, wersja: {rep.version or '?'}, "
          f"rodzaj: {rep.kind}, api: {rep.api or '?'}, side: {rep.side})")
    lines.append(f"Werdykt: {VERDICT_PL.get(rep.verdict, rep.verdict)}")
    for r in rep.reasons:
        lines.append(f"  - {r}")
    for w in rep.warnings:
        lines.append(f"  ! {w}")
    for e in rep.security_errors:
        lines.append(f"  !! BŁĄD BEZPIECZEŃSTWA: {e}")


    return "\n".join(lines)

def print_jar_report(rep: JarReport) -> None:
    print(format_jar_report(rep))


def print_mrpack_report(rep: MrpackReport) -> None:
    print(format_mrpack_report(rep))


def print_modpack_report(rep: MrpackReport) -> None:
    print(format_modpack_report(rep))


def print_hmod_report(rep: HmodReport) -> None:
    print(format_hmod_report(rep))


def analyze_any(path: Path):
    suffix = path.suffix.lower()
    if suffix == ".jar":
        return analyze_jar(path)
    if suffix == ".mrpack":
        return analyze_mrpack(path)
    if suffix == ".zip":
        return analyze_zip_pack(path)
    if suffix == ".hmod":
        return analyze_hmod(path)
    raise ModToolError(
        f"Nieobsługiwane rozszerzenie {suffix!r}. Obsługuję: .jar, .mrpack, .zip, .hmod")


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, ValueError):
            pass
    parser = argparse.ArgumentParser(
        prog="horizon_mods",
        description="Polski menedżer/konwerter modów dla Horizona (prototyp).")
    parser.add_argument("--version", action="version",
                        version=f"horizon_mods {TOOL_VERSION}")
    sub = parser.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("analizuj", aliases=["analyze"],
                       help="Raport zgodności dla .jar/.mrpack/.zip/.hmod")
    p.add_argument("plik")
    p.add_argument("--json", action="store_true", help="Wynik jako JSON")

    p = sub.add_parser("konwertuj", aliases=["convert"],
                       help="Konwertuj dane/assety z .jar do .hmod (z cache SHA-256)")
    p.add_argument("plik")
    p.add_argument("--out", default=".", help="Folder wynikowy (domyślnie .)")
    p.add_argument("--cache", default=None,
                   help="Folder cache konwersji (domyślnie: <out>/.horizon-cache)")
    p.add_argument("--force", action="store_true",
                   help="Konwertuj mimo werdyktu 'niepotrzebny' / pomiń cache")

    p = sub.add_parser("instaluj", aliases=["install"],
                       help="Zainstaluj .hmod albo osadzoną część modpacka "
                            ".mrpack/.zip do folderu instancji Horizona")
    p.add_argument("plik")
    p.add_argument("--instancja", required=True,
                   help="Folder gry instancji (ten z options.txt)")
    p.add_argument("--wylaczony", action="store_true",
                   help="Zainstaluj, ale zostaw wyłączony")
    p.add_argument("--allow-native", action="store_true",
                   help="Zezwól na mod natywny (kod Rust, bez piaskownicy)")

    p = sub.add_parser("wlacz", aliases=["enable"], help="Włącz mod po id")
    p.add_argument("mod_id")
    p.add_argument("--instancja", required=True)

    p = sub.add_parser("wylacz", aliases=["disable"], help="Wyłącz mod po id")
    p.add_argument("mod_id")
    p.add_argument("--instancja", required=True)

    p = sub.add_parser("lista", aliases=["list"], help="Lista modów w instancji")
    p.add_argument("--instancja", required=True)

    p = sub.add_parser("preset", help="Zastosuj preset LOD do instancji")
    p.add_argument("nazwa", choices=sorted(PRESETS))
    p.add_argument("--instancja", required=True)

    sub.add_parser("gui", help="Uruchom graficzny instalator (horizon-mody.exe)")

    args = parser.parse_args(argv)
    try:
        if args.cmd in ("analizuj", "analyze"):
            rep = analyze_any(Path(args.plik))
            if args.json:
                print(json.dumps(rep.to_dict(), ensure_ascii=False, indent=2))
            elif isinstance(rep, JarReport):
                print_jar_report(rep)
            elif isinstance(rep, MrpackReport):
                print_mrpack_report(rep)
            else:
                print_hmod_report(rep)
        elif args.cmd in ("konwertuj", "convert"):
            out = Path(args.out)
            cache = Path(args.cache) if args.cache else out / ".horizon-cache"
            result = convert_jar(Path(args.plik), out, cache, force=args.force)
            print_jar_report(result.report)
            print(f"Wynik: {result.hmod_path} "
                  f"({'cache' if result.from_cache else 'świeża konwersja'}; "
                  f"przeniesiono {result.included_files} plików, "
                  f"pominięto {result.skipped_files})")
            for n in result.notes:
                print(f"  ! {n}")
        elif args.cmd in ("instaluj", "install"):
            plik = Path(args.plik)
            if plik.suffix.lower() in (".mrpack", ".zip"):
                rep_pack = analyze_any(plik)
                print_modpack_report(rep_pack)
                wynik = install_modpack_local(
                    Path(args.instancja), plik, rep_pack,
                    confirm=(lambda t, b: True) if args.allow_native
                    else None)
                for linia in wynik.details:
                    print(linia)
                print(f"Zainstalowano pozycji: {wynik.installed}"
                      + (" (część z cache SHA-256)" if wynik.from_cache
                         else ""))
            else:
                rep = install_hmod(Path(args.instancja), plik,
                                   enable=not args.wylaczony,
                                   allow_native=args.allow_native)
                print_hmod_report(rep)
        elif args.cmd in ("wlacz", "enable"):
            set_mod_enabled(Path(args.instancja), args.mod_id, True)
            print(f"Włączono mod.{sanitize_mod_id(args.mod_id)}")
        elif args.cmd in ("wylacz", "disable"):
            set_mod_enabled(Path(args.instancja), args.mod_id, False)
            print(f"Wyłączono mod.{sanitize_mod_id(args.mod_id)}")
        elif args.cmd in ("lista", "list"):
            mods = list_installed(Path(args.instancja))
            if not mods:
                print("Brak modów .hmod w tej instancji.")
            for m in mods:
                print(f"{'[x]' if m['wlaczony'] else '[ ]'} {m['id']} "
                      f"({m['rodzaj']}, {m['folder']}/)")
        elif args.cmd == "gui":
            import os
            exe = Path(__file__).resolve().parent / "dist" / "horizon-mody.exe"
            if sys.platform.startswith("win") and exe.is_file():
                os.startfile(exe)  # type: ignore[attr-defined]
                print(f"Uruchomiono {exe}")
            else:
                print("Graficzny instalator to plik dist/horizon-mody.exe "
                      "(Windows x64). Zbuduj go skryptem "
                      "packaging/build-exe.sh albo "
                      "packaging/windows/build-windows.ps1.")
        elif args.cmd == "preset":
            record = apply_preset(Path(args.instancja), args.nazwa)
            print(json.dumps(record, ensure_ascii=False, indent=2))
            print("Zapisano lodDistance w horizon-graphics.txt i renderDistance "
                  "w options.txt (pozostałe ustawienia zachowane).")
    except ModToolError as e:
        print(f"Błąd: {e}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
