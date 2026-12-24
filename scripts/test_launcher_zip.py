#!/usr/bin/env python3
"""Tests for what the portable zip ships of tools/launcher (tools/launcher/zip-exclude.txt).

  python3 scripts/test_launcher_zip.py

The release workflows copy tools/launcher into the zip minus the patterns in zip-exclude.txt. This pins the
result: the launcher still runs from the zip, and the developer-only files stay out of it.
"""
import fnmatch
import pathlib
import re
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
LAUNCHER = ROOT / "tools" / "launcher"
EXCLUDE_FILE = LAUNCHER / "zip-exclude.txt"
WORKFLOWS = [ROOT / ".github/workflows/release.yml", ROOT / ".github/workflows/release-build.yml"]

# Without these the launcher in the zip does not work (snipdeck.ps1 dot-sources every .ps1 at start-up).
MUST_SHIP = [
    "snipdeck.ps1", "cli.ps1", "core.ps1", "data.ps1", "lib.ps1", "release.ps1", "build.ps1", "selftest.ps1",
    "release-sha256.txt", "README.md",
    "commands/Help (all commands).bat",
    "commands/Check my setup (doctor).bat",
    "commands/Update Snipdeck.bat",
    "commands/Reinstall Snipdeck (keep my data).bat",
    "commands/Back up my library.bat",
    "commands/Restore a backup.bat",
    "commands/Open the logs.bat",
    "commands/Uninstall Snipdeck (keep my data).bat",
    "commands/Uninstall Snipdeck and erase my data.bat",
]
# Developer files: the launcher's test fixtures and the two developer-only commands.
MUST_NOT_SHIP = [
    "tests/ok.log", "tests/expect.txt", "tests/release.json", "tests/network.log",
    "commands/Build from source (developers only).bat",
    "commands/Start without rebuilding (after a pull).bat",
    "zip-exclude.txt",
]


def patterns():
    return [
        line.strip()
        for line in EXCLUDE_FILE.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.lstrip().startswith("#")
    ]


def tracked():
    """Launcher files relative to tools/launcher, forward slashes."""
    out = subprocess.run(
        ["git", "ls-files", "-z", "--", "tools/launcher"], cwd=ROOT, check=True, capture_output=True, text=True
    ).stdout
    return sorted(p.split("/", 2)[2] for p in out.split("\0") if p)


def excluded(rel):
    return any(fnmatch.fnmatchcase(rel, pat) for pat in patterns())


def shipped():
    return [rel for rel in tracked() if not excluded(rel)]


class ZipContents(unittest.TestCase):
    def test_the_launcher_still_ships_what_it_needs(self):
        have = set(shipped())
        for rel in MUST_SHIP:
            self.assertIn(rel, have, f"{rel} must be in the zip")

    def test_developer_files_stay_out(self):
        have = set(shipped())
        for rel in MUST_NOT_SHIP:
            self.assertNotIn(rel, have, f"{rel} must not be in the zip")
        self.assertFalse([r for r in have if r.startswith("tests/") or r.endswith(".log")], "no test fixtures or logs")

    def test_every_script_snipdeck_ps1_loads_is_shipped(self):
        loaded = re.findall(r"Combine\(\$PSScriptRoot, '([\w.-]+\.ps1)'\)", (LAUNCHER / "snipdeck.ps1").read_text(encoding="utf-8"))
        self.assertGreaterEqual(len(loaded), 5, "found the dot-sourced scripts")
        have = set(shipped())
        for name in loaded:
            self.assertIn(name, have, f"snipdeck.ps1 loads {name}, so it must be in the zip")

    def test_the_shipped_set_is_a_snapshot(self):
        # A new launcher file ships by default: adding one means choosing here (and in zip-exclude.txt) whether
        # the zip carries it.
        self.assertEqual(sorted(shipped()), sorted(MUST_SHIP))

    def test_no_stale_pattern(self):
        files = tracked()
        for pat in patterns():
            self.assertTrue(any(fnmatch.fnmatchcase(rel, pat) for rel in files), f"{pat!r} matches no launcher file")

    def test_patterns_are_plain_enough_for_powershell_like(self):
        # The workflows apply them with PowerShell -like: no [ ] sets, no backticks (its escape), no backslashes (paths are matched with /).
        for pat in patterns():
            self.assertNotRegex(pat, r"[\[\]\\`]", pat)

    def test_both_zip_builds_use_the_list(self):
        script = (ROOT / "scripts" / "copy-launcher.ps1").read_text(encoding="utf-8")
        self.assertIn("zip-exclude.txt", script)
        for wf in WORKFLOWS:
            text = wf.read_text(encoding="utf-8")
            self.assertIn("scripts\\copy-launcher.ps1", text, f"{wf.name} must copy the launcher with copy-launcher.ps1")
            lines = [l for l in text.splitlines() if re.search(r"tools[\\/]launcher", l) and "copy-launcher.ps1" not in l and not l.lstrip().startswith("#")]
            self.assertEqual(lines, [], f"{wf.name} touches tools\\launcher outside copy-launcher.ps1")


if __name__ == "__main__":
    unittest.main()
