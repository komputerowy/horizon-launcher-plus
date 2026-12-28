#!/usr/bin/env python3
"""Wierny podgląd Horizon Launcher Plus 1.4.4 (Start + Biblioteka modów).

Renderowane odwzorowanie prawdziwego układu launchera: te same sekcje
sidebaru z ikonami, profil w prawym górnym rogu, karty, wartości pól,
badge LOD 1024, wyśrodkowany GRAJ z ▶ i podpisem. To NIE jest zrzut
z Windows — służy tylko do porównania układu przed testem Jakuba.
Współrzędne = siatka projektowa launchera (1220x792, treść x236..1180).
"""
from PIL import Image, ImageDraw, ImageFont, ImageFilter
import pathlib

W, H = 1220, 792
BG = (10, 12, 22); SIDEBAR = (13, 16, 28); HEADER = (12, 14, 26)
CARD = (17, 21, 34); CARD2 = (23, 28, 44); INPUT = (22, 27, 42)
BORDER = (25, 29, 46); BORDER_ACTIVE = (64, 47, 114)
TEXT = (226, 230, 242); MUTED = (148, 156, 180); ACCENT = (139, 92, 246)
ACCENT2 = (196, 181, 253); GREEN = (74, 222, 128)
PLAY1 = (147, 51, 234); PLAY2 = (109, 40, 217)

def font(size, bold=False):
    name = "DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"
    return ImageFont.truetype(f"/usr/share/fonts/truetype/dejavu/{name}", size)

SECTIONS = ["Start / Graj", "Instalacja i\naktualizacje", "Instancje",
            "Wersje / buildy", "Mody i paczki", "Biblioteka\nmodów",
            "Ustawienia gry", "Serwery", "Logi i diagnostyka",
            "Ustawienia\nlaunchera"]

def base(active):
    img = Image.new("RGB", (W, H), BG)
    d = ImageDraw.Draw(img, "RGBA")
    # miękka mgławica fioletowa po prawej (bez kropek/pikseli)
    neb = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    nd = ImageDraw.Draw(neb)
    for r, a in [(460, 26), (340, 34), (230, 42)]:
        nd.ellipse([W-300-r, -r//2, W-300+r, r], fill=(109, 40, 217, a))
    img.paste(Image.alpha_composite(img.convert("RGBA"),
              neb.filter(ImageFilter.GaussianBlur(90))).convert("RGB"), (0, 0))
    d = ImageDraw.Draw(img, "RGBA")
    d.rectangle([0, 0, 208, H], fill=SIDEBAR)
    d.rectangle([0, 0, W, 104], fill=HEADER)
    d.line([0, 104, W, 104], fill=BORDER)
    d.line([208, 104, 208, H], fill=BORDER)
    d.text((28, 26), "HORIZON LAUNCHER", font=font(30, True), fill=TEXT)
    d.text((30, 74), "Launcher Plus 1.4.4", font=font(13), fill=MUTED)
    # profil w prawym górnym rogu
    d.text((1010, 52), "NOVANITY_", font=font(15, True), fill=TEXT, anchor="rm")
    d.ellipse([1092, 34, 1156, 98], fill=(124, 58, 237), outline=BORDER_ACTIVE, width=2)
    d.text((1124, 66), "N", font=font(30, True), fill=(238, 235, 255), anchor="mm")
    # sidebar
    for i, name in enumerate(SECTIONS):
        y = 146 + i * 48
        if i == active:
            d.rounded_rectangle([12, y, 196, y+44], 10, fill=(38, 30, 66),
                                outline=BORDER_ACTIVE, width=1)
        icon(d, i, 38, y+22, ACCENT2 if i == active else MUTED)
        d.multiline_text((62, y+22), name, font=font(14, i == active),
                         fill=TEXT if i == active else (190, 196, 214), anchor="lm", spacing=2)
    d.multiline_text((20, 692), "Silnik: oficjalny Horizon\nMody: cache przy instalacji",
                     font=font(11), fill=MUTED, spacing=3)
    d.multiline_text((20, 742), "Gra uruchomiona. Miłej gry!\nZoom: C + kółko myszy.",
                     font=font(11), fill=MUTED, spacing=3)
    return img, d

def icon(d, i, cx, cy, c):
    s = 10
    if i == 0:
        d.line([(cx-s, cy), (cx, cy-s), (cx+s, cy)], fill=c, width=2)
        d.line([(cx-s+3, cy-2), (cx-s+3, cy+s), (cx+s-3, cy+s), (cx+s-3, cy-2)], fill=c, width=2)
    elif i == 1:
        d.line([(cx, cy-s), (cx, cy+3)], fill=c, width=2)
        d.line([(cx-6, cy-2), (cx, cy+5), (cx+6, cy-2)], fill=c, width=2)
        d.line([(cx-s, cy+s-4), (cx-s, cy+s), (cx+s, cy+s), (cx+s, cy+s-4)], fill=c, width=2)
    elif i == 2:
        d.line([(cx, cy-s), (cx+s, cy-s//2), (cx+s, cy+s//2), (cx, cy+s),
                (cx-s, cy+s//2), (cx-s, cy-s//2), (cx, cy-s)], fill=c, width=2)
        d.line([(cx-s, cy-s//2), (cx, cy), (cx+s, cy-s//2)], fill=c, width=2)
        d.line([(cx, cy), (cx, cy+s)], fill=c, width=2)
    elif i == 3:
        d.ellipse([cx-s, cy-s, cx-1, cy-1], outline=c, width=2)
        d.line([(cx-3, cy-3), (cx+s, cy+s)], fill=c, width=2)
    elif i == 4:
        d.line([(cx-s, cy-s+3), (cx-3, cy-s+3), (cx, cy-s+7), (cx+s, cy-s+7),
                (cx+s, cy+s), (cx-s, cy+s), (cx-s, cy-s+3)], fill=c, width=2)
    elif i == 5:
        for j, x in enumerate([cx-s, cx-3, cx+4]):
            h = s - j*2
            d.rectangle([x, cy-h, x+5, cy+h], outline=c, width=2)
    elif i == 6:
        for j, y in enumerate([cy-7, cy, cy+7]):
            d.line([(cx-s, y), (cx+s, y)], fill=c, width=2)
            k = cx - 4 + j*5
            d.ellipse([k-3, y-3, k+3, y+3], outline=c, width=2)
    elif i == 7:
        d.rectangle([cx-s, cy-s, cx+s, cy-2], outline=c, width=2)
        d.rectangle([cx-s, cy+2, cx+s, cy+s], outline=c, width=2)
    elif i == 8:
        d.line([(cx-7, cy-s), (cx+3, cy-s), (cx+8, cy-s+5), (cx+8, cy+s),
                (cx-7, cy+s), (cx-7, cy-s)], fill=c, width=2)
        d.line([(cx-3, cy-1), (cx+4, cy-1)], fill=c, width=2)
        d.line([(cx-3, cy+4), (cx+2, cy+4)], fill=c, width=2)
    else:
        d.ellipse([cx-7, cy-7, cx+7, cy+7], outline=c, width=2)
        d.ellipse([cx-3, cy-3, cx+3, cy+3], outline=c, width=2)
        for dx, dy in [(0,-1),(1,0),(0,1),(-1,0)]:
            d.line([(cx+dx*8, cy+dy*8), (cx+dx*s, cy+dy*s)], fill=c, width=2)

def card(d, x, y, w, h, title=None):
    d.rounded_rectangle([x, y, x+w, y+h], 14, fill=CARD, outline=BORDER, width=1)
    if title:
        d.text((x+24, y+10), title, font=font(15, True), fill=TEXT)

def field(d, x, y, w, text, h=36):
    d.rounded_rectangle([x, y, x+w, y+h], 9, fill=INPUT, outline=BORDER, width=1)
    d.text((x+12, y+h//2), text, font=font(14), fill=TEXT, anchor="lm")
    cx = x + w - 18
    d.line([(cx-5, y+h//2-3), (cx, y+h//2+3), (cx+5, y+h//2-3)], fill=MUTED, width=2)

def button(d, x, y, w, h, text, bold=True):
    d.rounded_rectangle([x, y, x+w, y+h], 10, fill=CARD2, outline=BORDER, width=1)
    d.text((x+w//2, y+h//2), text, font=font(14, bold), fill=TEXT, anchor="mm")

def start():
    img, d = base(0)
    x, w = 236, 944
    d.text((x, 148), "Start", font=font(32, True), fill=TEXT)
    d.text((x, 192), "Wybierz instancję i kliknij GRAJ. Konto i silnik gry obsługuje oficjalny Horizon.",
           font=font(14), fill=MUTED)
    # badge LOD
    d.rounded_rectangle([x+w-132, 150, x+w, 186], 18, fill=(38, 30, 66), outline=BORDER_ACTIVE)
    d.text((x+w-66, 168), "LOD 1024", font=font(14, True), fill=ACCENT2, anchor="mm")
    card(d, x, 218, w, 124, "1. Status gotowości")
    d.rounded_rectangle([x+24, 254, x+w-24, 334], 9, fill=INPUT, outline=BORDER)
    lines = [("✓ Oficjalny Horizon: gotowy", GREEN),
             ("✓ Instancja: horizon  •  Wersja gry: nightly-2026-12-13-7ec3f5b", GREEN),
             ("✓ Konto Microsoft: NOVANITY_", GREEN),
             ("• Widok: render 16, LOD 1024, modów: 1  •  Zoom: bez limitu — każde kręcenie przybliża bardziej (C + kółko)", MUTED)]
    for i, (t, c) in enumerate(lines):
        d.text((x+40, 266+i*18), t, font=font(14), fill=c)
    card(d, x, 350, w, 198, "2. Wybór gry i konto")
    cols = [(x+24, "Instancja", "horizon"), (x+336, "Build / wersja", "nightly-2026-12-13-7ec3f5b"),
            (x+648, "Konto Microsoft", "NOVANITY_ (gra)")]
    for cx, label, val in cols:
        d.text((cx, 390), label, font=font(14, True), fill=TEXT)
        field(d, cx, 414, 272, val)
    # GRAJ gradient, wyśrodkowany ▶ + podpis
    gx, gy, gw, gh = x+24, 466, 576, 68
    grad = Image.new("RGB", (gw, gh))
    gd = ImageDraw.Draw(grad)
    for i in range(gh):
        t = i / gh
        gd.line([(0, i), (gw, i)],
                fill=tuple(int(PLAY1[j] + (PLAY2[j]-PLAY1[j]) * t) for j in range(3)))
    mask = Image.new("L", (gw, gh), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, gw, gh], 12, fill=255)
    img.paste(grad, (gx, gy), mask)
    d.rounded_rectangle([gx, gy, gx+gw, gy+gh], 12, outline=BORDER_ACTIVE, width=1)
    d.polygon([(gx+gw//2-78, gy+22), (gx+gw//2-78, gy+42), (gx+gw//2-58, gy+32)], fill=(255,255,255))
    d.text((gx+gw//2-48, gy+32), "GRAJ", font=font(28, True), fill=(255,255,255), anchor="lm")
    d.text((gx+gw//2, gy+56), "Uruchom grę", font=font(11), fill=(221,214,254), anchor="mm")
    button(d, x+616, 466, 304, 32, "Zaloguj konto Microsoft")
    button(d, x+616, 502, 304, 32, "Odśwież status")
    card(d, x, 564, 464, 154, "3. Widok i gra ze znajomymi")
    d.text((x+24, 604), "Preset widoku", font=font(14, True), fill=TEXT)
    field(d, x+24, 628, 280, "Maksymalny")
    button(d, x+320, 628, 120, 36, "Zastosuj")
    d.rounded_rectangle([x+24, 676, x+304, 712], 9, fill=INPUT, outline=BORDER)
    button(d, x+320, 676, 120, 36, "Dołącz kodem")
    card(d, x+480, 564, 464, 154, "Konto")
    d.text((x+504, 604), "Konto Microsoft", font=font(14, True), fill=TEXT)
    button(d, x+504, 628, 200, 36, "Wybierz"); button(d, x+720, 628, 200, 36, "Odśwież")
    button(d, x+504, 676, 200, 36, "Wyloguj"); button(d, x+720, 676, 200, 36, "Oficjalny")
    d.text((x, 732), "Status gry: nieuruchomiona.", font=font(14, True), fill=TEXT)
    d.text((x+336, 732), "Zoom: C + kółko myszy (bez limitu).", font=font(12), fill=MUTED)
    d.text((x+w, 732), "Ostatnie uruchomienie: 2026-12-27 12:35", font=font(12), fill=MUTED, anchor="ra")
    return img

def library():
    img, d = base(5)
    x, w = 236, 944
    d.text((x, 148), "PRZETŁUMACZONE MODY  •  JEDEN KLIK", font=font(11, True), fill=ACCENT2)
    d.text((x, 168), "Biblioteka\nmodów", font=font(32, True), fill=TEXT)
    d.multiline_text((x, 208), "Przetłumaczone mody wbudowane w launcher — jeden klik instaluje i włącza mod\nw wybranej instancji. GRAJ buduje włączone mody razem z grą.",
                     font=font(14), fill=MUTED, spacing=4)
    card(d, x, 250, 560, 462, "Mody biblioteki")
    d.rounded_rectangle([x+24, 292, x+536, 688], 9, fill=INPUT, outline=BORDER)
    mods = ["● Zoom bez limitu — zainstalowany i włączony",
            "○ InfiniteZoom — niezainstalowany",
            "○ Lornetka — niezainstalowany",
            "● Licznik FPS — zainstalowany i włączony",
            "○ Współrzędne XYZ — niezainstalowany",
            "○ Kompas — niezainstalowany",
            "○ Zegar w grze — niezainstalowany",
            "○ Prędkościomierz — niezainstalowany",
            "○ Odległość celu — niezainstalowany",
            "○ Keystrokes WASD — niezainstalowany",
            "○ Licznik CPS — niezainstalowany",
            "○ Pełna jasność (fullbright) — niezainstalowany",
            "○ Toggle sprint — niezainstalowany",
            "○ Toggle sneak — niezainstalowany"]
    for i, m in enumerate(mods):
        y = 306 + i * 28
        if i == 3:
            d.rounded_rectangle([x+28, y-4, x+532, y+22], 6, fill=(52, 40, 92))
        d.text((x+40, y), m, font=font(14), fill=TEXT)
    card(d, x+576, 250, 368, 462, "Szczegóły")
    d.rounded_rectangle([x+600, 292, x+920, 592], 9, fill=INPUT, outline=BORDER)
    detail = ("Licznik FPS\n\nLiczba klatek na sekundę w lewym\ngórnym rogu. F6 pokazuje/ukrywa,\npozycję zmienisz w Configu moda.\n\n"
              "Klawisz: F6\nWersja: 1.0.0\nStatus: zainstalowany i włączony\n\n"
              "Config w grze: Opcje > Mody >\nLicznik FPS > Config.")
    d.multiline_text((x+616, 308), detail, font=font(14), fill=TEXT, spacing=5)
    button(d, x+600, 608, 320, 44, "Zainstaluj i włącz")
    button(d, x+600, 660, 152, 40, "Wyłącz")
    button(d, x+768, 660, 152, 40, "Odśwież")
    d.text((x, 732), "Instancja: horizon. ● = włączony. Zoom, InfiniteZoom i lornetka nie działają naraz — launcher sam wyłączy pozostałe.",
           font=font(12), fill=MUTED)
    return img

if __name__ == "__main__":
    dist = pathlib.Path(__file__).resolve().parents[2] / "dist"
    dist.mkdir(exist_ok=True)
    start().save(dist / "horizon-launcher-plus-1.4.4-podglad.png")
    library().save(dist / "horizon-launcher-plus-1.4.4-biblioteka-podglad.png")
    print("podglądy zapisane w", dist)
