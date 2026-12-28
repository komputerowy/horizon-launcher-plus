#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Testy modpacków .mrpack/.zip: raport mod po modzie, lokalna
instalacja osadzonej części, cache SHA-256, bezpieczeństwo archiwów.
Fixture syntetyczne, budowane w locie (bez assetów Mojanga)."""

import io
import json
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import gui_logic as gl  # noqa: E402
import horizon_mods as hm  # noqa: E402


def zip_bytes(files: dict) -> bytes:
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", zipfile.ZIP_DEFLATED) as zf:
        for name, data in files.items():
            zf.writestr(name, data)
    return buf.getvalue()


def make_zip(path: Path, files: dict) -> Path:
    path.write_bytes(zip_bytes(files))
    return path


def synthetic_jar(mod_id: str, code: bool, content: bool) -> bytes:
    files = {"fabric.mod.json": json.dumps({
        "schemaVersion": 1, "id": mod_id, "version": "1.0.0",
        "name": f"Mod {mod_id}", "license": "MIT"})}
    if code:
        files["com/example/Main.class"] = b"\xca\xfe\xba\xbe"
        files[f"{mod_id}.mixins.json"] = '{"package":"com.example.mixin"}'
    if content:
        files[f"assets/{mod_id}/lang/pl_pl.json"] = '{"x":"y"}'
        files[f"data/{mod_id}/recipes/x.json"] = \
            '{"type":"minecraft:crafting_shaped"}'
    return zip_bytes(files)


def synthetic_mrpack(directory: Path) -> Path:
    index = {
        "formatVersion": 1, "game": "minecraft", "versionId": "2.0",
        "name": "Testowa Paczka",
        "dependencies": {"minecraft": "26.3", "fabric-loader": "0.16.0"},
        "files": [
            {"path": "mods/zdalny-mod-1.0.jar", "hashes": {},
             "downloads": ["https://example.invalid/zdalny.jar"]},
            {"path": "mods/sodium-fabric-0.6.jar", "hashes": {},
             "downloads": ["https://example.invalid/sodium.jar"]},
            {"path": "resourcepacks/ladne-tekstury.zip", "hashes": {},
             "downloads": ["https://example.invalid/rp.zip"]},
            {"path": "mods/serwerowy-1.0.jar", "hashes": {},
             "env": {"client": "unsupported", "server": "required"},
             "downloads": ["https://example.invalid/srv.jar"]},
        ],
    }
    return make_zip(directory / "testowa.mrpack", {
        "modrinth.index.json": json.dumps(index),
        "overrides/mods/contentmod-1.0.jar":
            synthetic_jar("contentmod", code=False, content=True),
        "overrides/mods/mieszanymod-1.0.jar":
            synthetic_jar("mieszanymod", code=True, content=True),
        "overrides/mods/kodowymod-1.0.jar":
            synthetic_jar("kodowymod", code=True, content=False),
        "overrides/mods/sodium-fabric-0.6.jar":
            synthetic_jar("sodium", code=True, content=False),
        "overrides/resourcepacks/osadzony-rp.zip": zip_bytes({
            "pack.mcmeta": '{"pack":{"pack_format":34}}',
            "assets/minecraft/lang/pl.json": "{}"}),
        "overrides/shaderpacks/osadzony-shader.zip": zip_bytes({
            "shaders/composite.fsh": "void main(){}"}),
        "overrides/config/testowa.toml": "x=1\n",
        "overrides/config/pod/folder.json": '{"a":1}',
        "overrides/options.txt": "renderDistance:2\n",
        "server-overrides/config/serwer.toml": "s=1\n",
    })


class ModpackTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.instance = self.dir / "instance"
        self.instance.mkdir()
        (self.instance / "options.txt").write_text(
            "renderDistance:12\nfov:0.5\n", encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def test_raport_mrpack_licznik_i_pozycje(self):
        pack = synthetic_mrpack(self.dir)
        analysis = gl.analyze_file(pack)
        rep = analysis.report
        self.assertEqual(analysis.kind, "mrpack")
        self.assertEqual(rep.count("dziala"), 4)
        self.assertEqual(rep.count("czesciowo"), 2)
        self.assertEqual(rep.count("wymaga_portu"), 2)
        self.assertEqual(rep.count("niepotrzebny"), 3)
        self.assertEqual(rep.downloadable, 2)
        self.assertEqual(rep.installable, 5)
        for fragment in (
                "Podsumowanie: w całości: 4 • częściowo: 2 • "
                "wymaga portu: 2 • niepotrzebny: 3",
                "[W CAŁOŚCI] Mod contentmod",
                "[CZĘŚCIOWO] Mod mieszanymod",
                "[WYMAGA PORTU] Mod kodowymod",
                "[NIEPOTRZEBNY] Mod sodium",
                "tylko wpis w manifeście",
                "server-overrides"):
            self.assertIn(fragment, analysis.report_text)
        self.assertIn("w całości: 4", analysis.verdict_label)

    def test_instalacja_lokalna_i_cache(self):
        (self.instance / "config").mkdir()
        (self.instance / "config" / "testowa.toml").write_text(
            "stary=1\n", encoding="utf-8")
        pack = synthetic_mrpack(self.dir)
        outcome = gl.install_file(self.instance, pack,
                                  confirm=lambda t, b: True)
        self.assertEqual(outcome.status, "zainstalowano", outcome.message)
        for rel in ("horizon-mods/contentmod.hmod",
                    "horizon-mods/mieszanymod.hmod",
                    "resourcepacks/osadzony-rp.zip",
                    "shaderpacks/osadzony-shader.zip",
                    "config/testowa.toml",
                    "config/pod/folder.json"):
            self.assertTrue((self.instance / rel).is_file(), rel)
        for rel in ("horizon-mods/kodowymod.hmod",
                    "horizon-mods/sodium.hmod"):
            self.assertFalse((self.instance / rel).exists(), rel)
        self.assertIn("renderDistance:12",
                      (self.instance / "options.txt").read_text())
        self.assertEqual(
            (self.instance / "config" / "testowa.toml").read_text(), "x=1\n")
        backups = list((self.instance / hm.BACKUP_DIR_NAME).glob(
            "*/config/testowa.toml"))
        self.assertTrue(backups, "brak kopii zapasowej configa")
        enabled = {m["id"]: m["wlaczony"]
                   for m in hm.list_installed(self.instance)}
        self.assertTrue(enabled.get("contentmod"))
        self.assertTrue(enabled.get("mieszanymod"))
        self.assertIn("wymaga pobrania", outcome.message)
        # Drugi import: cache SHA-256.
        outcome2 = gl.install_file(self.instance, pack,
                                   confirm=lambda t, b: True)
        self.assertEqual(outcome2.status, "zainstalowano")
        self.assertIn("cache", outcome2.message + outcome2.details)
        staged = list((self.instance / ".horizon-mody-cache"
                       / "modpack-files").glob("*/*.jar"))
        self.assertTrue(staged, "brak plików w cache modpack-files")

    def test_zip_z_modami(self):
        pack = make_zip(self.dir / "mody.zip", {
            "mods/contentmod-1.0.jar":
                synthetic_jar("contentmod", code=False, content=True),
            "mods/kodowymod-1.0.jar":
                synthetic_jar("kodowymod", code=True, content=False),
            "config/mody.toml": "y=2\n",
            "resourcepacks/rp.zip": zip_bytes({"pack.mcmeta": "{}"}),
            "kubejs/server_scripts/x.js": "// skrypt",
            "notatka.txt": "hej",
        })
        self.assertTrue(hm.zip_has_modpack_markers(pack))
        analysis = gl.analyze_file(pack)
        self.assertEqual(analysis.kind, "zip")
        self.assertEqual(analysis.report.count("dziala"), 3)
        self.assertEqual(analysis.report.count("wymaga_portu"), 1)
        outcome = gl.install_file(self.instance, pack,
                                  confirm=lambda t, b: True)
        self.assertEqual(outcome.status, "zainstalowano", outcome.message)
        for rel in ("horizon-mods/contentmod.hmod", "config/mody.toml",
                    "resourcepacks/rp.zip"):
            self.assertTrue((self.instance / rel).is_file(), rel)
        self.assertFalse((self.instance / "kubejs").exists())

    def test_zip_slip_odrzucony(self):
        pack = make_zip(self.dir / "zla.zip", {
            "overrides/config/ok.toml": "x=1",
            "../ucieczka.txt": "zlo",
        })
        analysis = gl.analyze_file(pack)
        self.assertEqual(analysis.verdict, "odrzucony")
        self.assertFalse(analysis.installable)
        outcome = gl.install_file(self.instance, pack,
                                  confirm=lambda t, b: True)
        self.assertEqual(outcome.status, "blad")
        self.assertFalse((self.dir / "ucieczka.txt").exists())
        self.assertFalse((self.instance / "config" / "ok.toml").exists())

    def test_manifest_traversal_odrzucony(self):
        index = {"formatVersion": 1, "game": "minecraft", "versionId": "1.0",
                 "name": "Zla", "dependencies": {"minecraft": "26.3"},
                 "files": [{"path": "../ucieczka.jar", "hashes": {},
                            "downloads": ["https://example.invalid/x.jar"]}]}
        pack = make_zip(self.dir / "zla.mrpack",
                        {"modrinth.index.json": json.dumps(index)})
        rep = hm.analyze_mrpack(pack)
        self.assertTrue(rep.security_errors)
        self.assertEqual(rep.count("odrzucony"), 1)


if __name__ == "__main__":
    unittest.main()
