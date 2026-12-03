"""Guard the privilege and product boundaries of the Windows classroom installer."""
from pathlib import Path
import unittest


class CurrentUserSetup(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        script = Path(__file__).resolve().parents[2] / "build-aux/rnote_inno.iss.in"
        cls.script = script.read_text(encoding="utf-8-sig")
        section = cls.script.split("[Setup]", 1)[1].split("[Languages]", 1)[0]
        cls.setup = dict(line.split("=", 1) for line in section.splitlines()
                         if "=" in line and not line.lstrip().startswith((";", "#")))

    def test_normal_install_always_runs_as_the_current_user(self):
        self.assertEqual(self.setup.get("PrivilegesRequired"), "lowest")
        self.assertNotIn("PrivilegesRequiredOverridesAllowed", self.setup)
        self.assertEqual(self.setup["DefaultDirName"], r"{localappdata}\Programs\OlaWhiteboard")

    def test_installer_and_uninstaller_ship_one_complete_simplified_chinese_interface(self):
        root = Path(__file__).resolve().parents[2] / "build-aux" / "installer"
        languages = self.script.split("[Languages]", 1)[1].split("[Messages]", 1)[0]
        self.assertEqual(languages.count("MessagesFile:"), 1)
        self.assertIn("ChineseSimplified.isl", languages)
        translation = (root / "ChineseSimplified.isl").read_text(encoding="utf-8-sig")
        for message in ("ButtonNext", "ButtonInstall", "ButtonFinish", "ConfirmUninstall", "UninstalledAll"):
            self.assertRegex(translation, rf"(?m)^{message}=.*[\u4e00-\u9fff]")
        self.assertEqual(self.setup.get("VersionInfoVersion"), self.setup["AppVersion"])
        self.assertEqual(self.setup["VersionInfoCompany"], "欧拉老师")
        self.assertIn("欧拉老师", self.setup["UninstallDisplayName"])
        self.assertIn("欧拉白板", (root / "开源说明.txt").read_text(encoding="utf-8-sig"))
        for bitmap in ("ola-wizard.bmp", "ola-wizard-small.bmp"):
            self.assertEqual((root / bitmap).read_bytes()[:2], b"BM")

    def test_classroom_install_can_coexist_with_upstream_rnote(self):
        self.assertNotIn("14CA6E6F-6384-467B-B139-D6305C0F4431", self.setup["AppId"])
        self.assertIn('"OlaWhiteboard.exe"', self.script)
        self.assertIn('"OlaTeacher.Whiteboard.rnote"', self.script)
        for line in self.script.splitlines():
            if line.startswith("Root:"):
                self.assertTrue(line.startswith("Root: HKCU;"), line)


if __name__ == "__main__":
    unittest.main()
