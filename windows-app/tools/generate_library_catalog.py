#!/usr/bin/env python3
"""Generuje library_catalog.go z mods/catalog-{a,b,c}.json + starych modów.

Katalogi JSON i paczki packages-*/ NIE są osadzane w .exe (go:embed
obejmuje tylko katalogi źródłowe modów); ten skrypt zamienia je na
kod Go. Uruchom po zmianie katalogów: python3 tools/generate_library_catalog.py
"""
import json, os, re, sys

ROOT = os.path.join(os.path.dirname(__file__), "..")
DROP = {  # duplikaty B/C — zostaje wariant B (bogatszy config)
    "horizon_plus_mute_villager_sounds",  # = mute_villagers
    "horizon_plus_music_off",             # = no_music (dostaje grupę music)
    "horizon_plus_quiet_hostile_mobs",    # = quiet_hostile
}
# Dodatkowe grupy konfliktów: rodziny formatów HUD (warianty C + stare)
# i stare mody dokładane do grup z katalogów.
EXTRA_CONFLICT = {
    "horizon_plus_no_music": "music",
    "horizon_plus_fps": "fps_format", "horizon_plus_fps_right": "fps_format",
    "horizon_plus_fps_frametime": "fps_format", "horizon_plus_fps_minimal": "fps_format",
    "horizon_plus_coords": "coords_format", "horizon_plus_coords_compact": "coords_format",
    "horizon_plus_coords_block": "coords_format", "horizon_plus_coords_bottom": "coords_format",
    "horizon_plus_compass": "compass_format", "horizon_plus_compass_tape": "compass_format",
    "horizon_plus_compass_degrees": "compass_format",
    "horizon_plus_clock": "clock_format", "horizon_plus_clock_12h": "clock_format",
    "horizon_plus_clock_phase": "clock_format", "horizon_plus_clock_bottom": "clock_format",
    "horizon_plus_camera_distance": "camera_distance",
    "horizon_plus_fullbright": "fullbright",
    "horizon_plus_no_fog": "fog_preset",
    "horizon_plus_clear_water": "water_fog",
    "horizon_plus_stable_fov": "fov_preset",
}
CATEGORY_FIX = {"HUD gracza": "HUD", "HUD świata": "HUD",
                "horizon_plus_no_music": "Muzyka"}
# Stare mody biblioteki (zoom daje
# InfiniteZoom z biblioteki, włączany tylko ręcznie przez użytkownika).
OLD = [
    ("infinitezoom", "InfiniteZoom", "Zoom", "C + kółko", "zoom",
     "Port zachowania InfiniteZoom (Fabric): przytrzymaj C (start 2,5×) i kręć kółkiem, bez limitu. Config: config/infinitezoom-client.toml albo Opcje > Mody > Config.",
     "limit_enabled (domyślnie false = bez limitu); max_zoom; camera_dolly"),
    ("horizon_plus_binoculars", "Lornetka", "Lornetka", "X (przytrzymaj)", "zoom",
     "Stałe przybliżenie jak lornetka po przytrzymaniu X. Mnożnik zmienisz w grze: Opcje > Mody > Config.", "mnożnik przybliżenia"),
    ("horizon_plus_fps", "Licznik FPS", "HUD", "F6", "",
     "Liczba klatek na sekundę w lewym górnym rogu. F6 pokazuje/ukrywa, pozycję zmienisz w Configu moda.", "offset_y"),
    ("horizon_plus_coords", "Współrzędne XYZ", "HUD", "F7", "",
     "Pozycja XYZ i numer chunka na ekranie. F7 pokazuje/ukrywa.", "offset_y"),
    ("horizon_plus_compass", "Kompas", "HUD", "F8", "",
     "Kierunek patrzenia (N/NE/E/SE/S/SW/W/NW) i kąt. F8 pokazuje/ukrywa.", "offset_y"),
    ("horizon_plus_clock", "Zegar w grze", "HUD", "F9", "",
     "Godzina w świecie gry i numer dnia. F9 pokazuje/ukrywa.", "offset_y"),
    ("horizon_plus_speed", "Prędkościomierz", "HUD", "—", "",
     "Prędkość ruchu w blokach na sekundę na ekranie.", "offset_y"),
    ("horizon_plus_target", "Odległość celu", "HUD", "—", "",
     "Odległość bloku pod celownikiem w blokach.", "offset_y"),
    ("horizon_plus_keystrokes", "Keystrokes WASD", "HUD", "—", "",
     "Wciskane klawisze ruchu (W A S D, skok, sneak, sprint) na ekranie.", "offset_y"),
    ("horizon_plus_cps", "Licznik CPS", "HUD", "—", "",
     "Kliknięcia myszy na sekundę (lewy | prawy przycisk).", "offset_y"),
    ("horizon_plus_fullbright", "Pełna jasność (fullbright)", "Jasność", "B", "",
     "Klawisz B włącza pełną jasność świata, bez pochodni. W Configu możesz ustawić włączoną od startu.", "włączona od startu"),
    ("horizon_plus_toggle_sprint", "Toggle sprint", "Sterowanie", "—", "",
     "Sprint włącza się sam przy biegu do przodu, bez trzymania klawisza sprintu.", ""),
    ("horizon_plus_toggle_sneak", "Toggle sneak", "Sterowanie", "V", "",
     "Klawisz V przełącza skradanie na stałe, bez trzymania Shift.", ""),
    ("horizon_plus_no_hurt_tilt", "Bez przechyłu kamery przy obrażeniach", "Kamera", "—", "",
     "Wyłącza przechył kamery po otrzymaniu obrażeń.", ""),
    ("horizon_plus_hide_hand", "Ukryj rękę", "Kamera", "H", "",
     "Klawisz H ukrywa rękę i trzymany przedmiot w pierwszej osobie.", ""),
    ("horizon_plus_stable_fov", "Stabilne FOV", "FOV", "—", "",
     "Pole widzenia nie rośnie przy sprincie ani efektach prędkości. Zoom z biblioteki dalej działa.", ""),
    ("horizon_plus_no_fog", "Bez mgły", "Mgła", "—", "",
     "Mgła atmosferyczna odsunięta daleko — daleki teren widać wyraźniej. Zasięg w Configu moda.", "zasięg mgły"),
    ("horizon_plus_clear_water", "Czysta woda", "Woda", "—", "",
     "Pod wodą widać daleko, bez gęstej niebieskiej mgły.", ""),
    ("horizon_plus_dynamic_fps", "Dynamiczne FPS w tle", "Debug", "—", "",
     "Gdy okno gry jest w tle albo zminimalizowane, FPS spada i oszczędza procesor.", ""),
    ("horizon_plus_camera_distance", "Dalsza kamera (F5)", "Kamera", "F5", "",
     "Kamera trzeciej osoby stoi dalej od gracza. Mnożnik w Configu moda.", "mnożnik odległości"),
    ("horizon_plus_perspective", "F5 bez widoku z przodu", "Kamera", "F5", "",
     "F5 przełącza tylko między pierwszą osobą a widokiem z tyłu.", ""),
]
CAT_ORDER = ["Zoom", "Lornetka", "HUD", "Alerty", "Sieć i sesja", "Czat",
             "Kamera", "FOV", "Sterowanie", "Świat", "Mgła", "Woda",
             "Jasność", "Dźwięk", "Muzyka", "Waypointy", "Debug"]

def hud_slot(mod_id):
    path = os.path.join(ROOT, "mods", mod_id, "src", "lib.rs")
    if not os.path.isfile(path):
        return ""
    src = open(path, encoding="utf-8").read()
    m = re.search(r"offset_x:\s*([\d.]+),\s*offset_y:\s*([\d.]+)", src)
    if m:
        x, y = float(m.group(1)), float(m.group(2))
        col = {8.0: "lewa kolumna", 210.0: "środkowa kolumna",
               412.0: "prawa kolumna"}.get(x, f"kolumna x={x:g}")
        return f"{col}, y={y:g}"
    m = re.search(r"offset_y:\s*([\d.]+)", src)
    if not m:
        return ""
    y = float(m.group(1))
    if "size[1] - y" in src or "size[1]-y" in src:
        side = "prawy dół" if "size[0] - w - 8" in src else "lewy dół"
        return f"{side} ekranu, offset_y={y:g}"
    if "(size[0] - w) / 2" in src:
        return f"środek u góry, y={y:g}"
    if "size[0] - w - 8" in src:
        return f"prawa krawędź, y={y:g}"
    return f"lewa kolumna, y={y:g}"

def version(mod_id):
    toml = open(os.path.join(ROOT, "mods", mod_id, "horizon-mod.toml"),
                encoding="utf-8").read()
    m = re.search(r'^version\s*=\s*"([^"]+)"', toml, re.M)
    return m.group(1) if m else "1.0.0"

def go_str(s):
    return json.dumps(s, ensure_ascii=False)

def main():
    mods = []
    for part in "abc":
        data = json.load(open(os.path.join(ROOT, "mods", f"catalog-{part}.json"),
                              encoding="utf-8"))
        for x in data:
            if x["id"] in DROP:
                continue
            cat = CATEGORY_FIX.get(x["id"], CATEGORY_FIX.get(x["kategoria"], x["kategoria"]))
            mods.append(dict(id=x["id"], name=x["nazwa_pl"], desc=x["opis_pl"],
                             cat=cat, key=x["klawisz"] or "—",
                             config=x.get("config", ""),
                             conflict=EXTRA_CONFLICT.get(x["id"], x.get("konflikt_grupa", ""))))
    for mid, name, cat, key, conflict, desc, config in OLD:
        mods.append(dict(id=mid, name=name, desc=desc, cat=cat, key=key,
                         config=config,
                         conflict=EXTRA_CONFLICT.get(mid, conflict)))
    ids = [m["id"] for m in mods]
    assert len(ids) == len(set(ids)), "duplikaty ID"
    for m in mods:
        d = os.path.join(ROOT, "mods", m["id"])
        assert os.path.isfile(os.path.join(d, "horizon-mod.toml")), m["id"]
        assert os.path.isfile(os.path.join(d, "uses.json")), m["id"]
        m["version"] = version(m["id"])
        m["slot"] = hud_slot(m["id"]) if m["cat"] in ("HUD", "Alerty", "Sieć i sesja", "Debug") else ""
    mods.sort(key=lambda m: (CAT_ORDER.index(m["cat"]) if m["cat"] in CAT_ORDER else 99,
                             m["name"].lower()))
    out = ["package main\n",
           "// KOD GENEROWANY przez tools/generate_library_catalog.py",
           "// z mods/catalog-{a,b,c}.json i starych modów biblioteki.",
           "// Nie edytuj ręcznie — zmień katalog i wygeneruj jeszcze raz.",
           f"// Modów w bibliotece: {len(mods)}.\n",
           "var libraryCatalog = []LibraryMod{"]
    for m in mods:
        out.append("\t{ID: %s, Name: %s, Category: %s, Key: %s, Version: %s, "
                   "Dir: %s, Conflict: %s, Config: %s, HudSlot: %s,\n\t\tDescription: %s},"
                   % (go_str(m["id"]), go_str(m["name"]), go_str(m["cat"]),
                      go_str(m["key"]), go_str(m["version"]),
                      go_str("mods/" + m["id"]), go_str(m["conflict"]),
                      go_str(m["config"]), go_str(m["slot"]), go_str(m["desc"])))
    out.append("}\n")
    with open(os.path.join(ROOT, "library_catalog.go"), "w", encoding="utf-8") as f:
        f.write("\n".join(out))
    from collections import Counter
    print(len(mods), Counter(m["cat"] for m in mods))

if __name__ == "__main__":
    main()
