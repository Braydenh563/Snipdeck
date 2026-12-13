#!/usr/bin/env python3
"""Tests for scripts/installer_check.py: the real files pass, and each rule fails when broken.

  python3 scripts/test_installer_check.py
"""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import installer_check as ic  # noqa: E402

ISS = ic.ISS.read_text(encoding="utf-8")
MANIFEST = ic.MANIFEST.read_text(encoding="utf-8")


def iss_errors(text):
    errors = []
    ic.check_iss(errors, iss_text=text)
    return errors


def manifest_errors(text, iss_setup=None):
    errors = []
    ic.check_manifest(errors, manifest_text=text, iss_setup=iss_setup)
    return errors


class RealFiles(unittest.TestCase):
    def test_repo_passes(self):
        self.assertEqual(ic.run(), [])

    def test_mutex_comes_from_the_app(self):
        self.assertEqual(ic.rust_mutex(), "Snipdeck-main")


class IssRules(unittest.TestCase):
    def broken(self, old, new, needle):
        self.assertIn(old, ISS)
        errors = iss_errors(ISS.replace(old, new))
        self.assertTrue(any(needle in e for e in errors), errors)

    def test_app_id(self):
        self.broken("5ACCE38D", "6ACCE38D", "AppId")

    def test_privileges(self):
        self.broken("PrivilegesRequired=lowest", "PrivilegesRequired=admin", "PrivilegesRequired")

    def test_app_mutex(self):
        self.broken("AppMutex=Snipdeck-main", "AppMutex=Other", "AppMutex")

    def test_code_mutex(self):
        self.broken("MutexName = 'Snipdeck-main'", "MutexName = 'Nope'", "[Code] mutex")

    def test_missing_source(self):
        self.broken(r'{#RepoRoot}\LICENSE"', r'{#RepoRoot}\NOPE"', "does not exist")

    def test_exe_may_be_absent(self):
        self.assertEqual(iss_errors(ISS), [])

    def test_run_value_name(self):
        self.broken('ValueName: "Snipdeck"', 'ValueName: "Other"', "Run value")

    def test_run_value_flag(self):
        self.broken("uninsdeletevalue", "", "uninsdeletevalue")

    def test_version_guard(self):
        self.broken("#ifndef AppVersion\n  #error", "#ifndef AppVersion2\n  #error", "#error")


class ManifestRules(unittest.TestCase):
    def test_task_id(self):
        self.assertTrue(manifest_errors(MANIFEST.replace("SnipdeckStartup", "Other")))

    def test_executable(self):
        self.assertTrue(manifest_errors(MANIFEST.replace('Executable="snipdeck.exe"', 'Executable="x.exe"')))

    def test_unknown_asset(self):
        errors = manifest_errors(MANIFEST.replace(r"Assets\StoreLogo.png", r"Assets\Nope.png"))
        self.assertTrue(any("Nope.png" in e for e in errors), errors)

    def test_min_version_must_agree(self):
        self.assertEqual(manifest_errors(MANIFEST, {"MinVersion": "10.0.18362"}), [])
        errors = manifest_errors(MANIFEST, {"MinVersion": "10.0.17763"})
        self.assertTrue(any("MinVersion" in e for e in errors), errors)

    def test_not_xml(self):
        self.assertTrue(manifest_errors("<a>"))


import json  # noqa: E402

ISS_TEXT = ic.ISS.read_text(encoding="utf-8-sig")
TABLE = json.loads(ic.TABLE.read_text(encoding="utf-8"))
LAUNCHER = ic.LAUNCHER_DATA.read_text(encoding="utf-8")


def run_check(fn, *args):
    errors = []
    fn(errors, *args)
    return errors


class NewRules(unittest.TestCase):
    def test_real_files_pass(self):
        self.assertEqual(run_check(ic.check_custom_messages, ISS_TEXT), [])
        self.assertEqual(run_check(ic.check_code, ISS_TEXT), [])
        self.assertEqual(run_check(ic.check_registration, ISS_TEXT, TABLE, MANIFEST, LAUNCHER), [])
        self.assertEqual(run_check(ic.check_docs), [])

    def test_missing_translation(self):
        text = ISS_TEXT.replace("\ngerman.EraseQuestion=", "\nxx.EraseQuestion=", 1)
        errors = run_check(ic.check_custom_messages, text)
        self.assertTrue(any("EraseQuestion" in e and "german" in e for e in errors), errors)

    def test_bare_bom_free_non_ascii(self):
        errors = run_check(ic.check_encoding, "\u00e4".encode("utf-8"))
        self.assertTrue(errors)
        self.assertEqual(run_check(ic.check_encoding, b"\xef\xbb\xbf\xc3\xa4"), [])

    def test_leftover_flag_removed(self):
        text = ISS_TEXT.replace("uninsdeletevalue", "", 1)
        self.assertTrue(run_check(ic.check_registration, text, TABLE, MANIFEST, LAUNCHER))

    def test_leftover_only_lines_must_not_create_their_key(self):
        # Every "none" line (the Explorer verbs among them) carries dontcreatekey.
        none_lines = [l for l in ISS_TEXT.splitlines() if "ValueType: none" in l]
        self.assertGreaterEqual(len(none_lines), 5)
        for line in none_lines:
            self.assertIn("dontcreatekey", line)
            bad = ISS_TEXT.replace(line, line.replace("dontcreatekey ", "", 1))
            errors = run_check(ic.check_registration, bad, TABLE, MANIFEST, LAUNCHER)
            self.assertTrue(any("dontcreatekey" in e for e in errors), line)

    def test_manifest_alias_must_match(self):
        bad = MANIFEST.replace('Alias="snipdeck.exe"', 'Alias="other.exe"')
        self.assertTrue(run_check(ic.check_registration, ISS_TEXT, TABLE, bad, LAUNCHER))

    def test_launcher_list_must_match(self):
        self.assertTrue(run_check(ic.check_registration, ISS_TEXT, TABLE, MANIFEST, LAUNCHER.replace("StartupApproved", "X")))

    def test_deltree_on_bare_environment(self):
        text = ISS_TEXT.replace("DelTree(Tmp + ", "DelTree(GetEnv('TEMP') + ", 1)
        self.assertTrue(run_check(ic.check_code, text))

    def test_erase_rules_pass(self):
        self.assertEqual(run_check(ic.check_erase), [])

    def test_erase_tables_must_match_rust(self):
        self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace("snipdeck.lock|", "", 1)))
        self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace("documents|", "", 1)))
        self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace("snipdeck-data-folder.txt", "x.txt", 1)))
        self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace("'DataDirs'", "'DataDir'", 1)))

    def test_erase_never_deltrees_a_recorded_folder(self):
        bad = ISS_TEXT.replace("EraseOwnFiles(Copy(Rest, 1, P - 1));", "DelTree(Copy(Rest, 1, P - 1), True, True, True);", 1)
        self.assertTrue(run_check(ic.check_code, bad))
        bad = ISS_TEXT.replace("EraseOwnFiles(Copy(Rest, 1, P - 1));", "DelTree(Custom, True, True, True);", 1)
        self.assertTrue(run_check(ic.check_erase, bad))
        self.assertTrue(run_check(ic.check_code, bad))

    def test_erase_needs_the_marker_and_the_empty_check(self):
        self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace(" and FileExists(RemoveBackslash(Folder) + '\\' + MarkerFile)", "", 1)))
        self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace("  RemoveDir(RemoveBackslash(Folder));\n", "", 1)))
        self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace("RegQueryMultiStringValue", "RegQueryStringValue", 1)))

    def test_erase_guard_needs_its_checks(self):
        for needle in ("USERPROFILE", "ProtectedNames", "Length(P) <= 3"):
            self.assertTrue(run_check(ic.check_erase, ISS_TEXT.replace(needle, "X", 1)), needle)

    def test_downgrade_guard_required(self):
        self.assertTrue(run_check(ic.check_code, ISS_TEXT.replace("DowngradeWarning", "Nothing")))

    def test_arch_define_required(self):
        self.assertTrue(run_check(ic.check_arch, ISS_TEXT.replace("x64compatible", "x64"), {"ArchitecturesAllowed": "{#Arch}", "ArchitecturesInstallIn64BitMode": "{#Arch}"}))

    def test_docs_need_makepri(self):
        self.assertTrue(run_check(ic.check_docs, ["no step", "makepri new resources.pri"]))

    def test_app_manifest_parts_required(self):
        text = ic.APP_MANIFEST.read_text(encoding="utf-8")
        build = ic.APP_BUILD_RS.read_text(encoding="utf-8")
        self.assertEqual(run_check(ic.check_app_manifest, text, build), [])
        for needle, _ in ic.APP_MANIFEST_PARTS:
            self.assertIn(needle, text)
            self.assertTrue(run_check(ic.check_app_manifest, text.replace(needle, "x", 1), build), needle)
        self.assertTrue(run_check(ic.check_app_manifest, text, build.replace("set_manifest_file", "other")))
        code_page = '<activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>'
        self.assertTrue(run_check(ic.check_app_manifest, text.replace("</windowsSettings>", code_page + "</windowsSettings>"), build))


if __name__ == "__main__":
    unittest.main()
