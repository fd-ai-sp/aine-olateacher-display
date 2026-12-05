"""Guard the privilege and product boundaries of the Windows classroom installer."""
from pathlib import Path
import re
import unittest


class CurrentUserSetup(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.project = Path(__file__).resolve().parents[2]
        script = cls.project / "build-aux/rnote_inno.iss.in"
        cls.script = script.read_text(encoding="utf-8-sig")
        section = cls.script.split("[Setup]", 1)[1].split("[Languages]", 1)[0]
        cls.setup = dict(line.split("=", 1) for line in section.splitlines()
                         if "=" in line and not line.lstrip().startswith((";", "#")))

    def test_normal_install_always_runs_as_the_current_user(self):
        self.assertEqual(self.setup.get("PrivilegesRequired"), "lowest")
        self.assertNotIn("PrivilegesRequiredOverridesAllowed", self.setup)
        self.assertEqual(self.setup["DefaultDirName"], r"{localappdata}\Programs\OlaWhiteboard")

    def test_windows_packaging_uses_the_native_payload(self):
        paths = [
            "build-aux/rnote_inno.iss.in",
            "build-aux/classroom_portable.nsi",
            "build-aux/portable_classroom.py",
            ".github/workflows/build_win_installer.yml",
        ]
        for path in paths:
            recipe = (self.project / path).read_text(encoding="utf-8-sig")
            self.assertNotRegex(recipe, r"(?i)webview2|msedgewebview2", path)

    def test_the_portable_exe_only_embeds_the_whiteboard_tree(self):
        portable = (self.project / "build-aux/classroom_portable.nsi").read_text(encoding="utf-8-sig")
        inputs = re.findall(r'(?mi)^\s*File\s+/r\s+"([^"]+)"', portable)
        self.assertEqual(inputs, [r"${ClassroomPayload}\*"])

    def test_windows_packages_do_not_ship_pen_sounds(self):
        portable = (self.project / "build-aux/portable_classroom.py").read_text(encoding="utf-8")
        self.assertNotIn("data/sounds", portable)
        self.assertNotIn(r"data\sounds", self.script)

    def test_installer_and_uninstaller_ship_one_complete_simplified_chinese_interface(self):
        root = self.project / "build-aux" / "installer"
        languages = self.script.split("[Languages]", 1)[1].split("[Messages]", 1)[0]
        self.assertEqual(languages.count("MessagesFile:"), 1)
        self.assertIn("ChineseSimplified.isl", languages)
        translation = (root / "ChineseSimplified.isl").read_text(encoding="utf-8-sig")
        for message in ("ButtonNext", "ButtonInstall", "ButtonFinish", "ConfirmUninstall", "UninstalledAll"):
            self.assertRegex(translation, rf"(?m)^{message}=.*[\u4e00-\u9fff]")
        self.assertEqual(self.setup.get("VersionInfoVersion"), self.setup["AppVersion"])
        self.assertEqual(self.setup["VersionInfoCompany"], "欧拉老师")
        self.assertIn("欧拉老师", self.setup["UninstallDisplayName"])
        for bitmap in ("ola-wizard.bmp", "ola-wizard-small.bmp"):
            self.assertEqual((root / bitmap).read_bytes()[:2], b"BM")

    def test_intro_describes_the_whiteboard_tools(self):
        intro_name = self.setup["InfoBeforeFile"].rsplit("\\", 1)[-1]
        intro = (self.project / "build-aux/installer" / intro_name).read_text(encoding="utf-8-sig")
        labels = [line for line in self.script.splitlines()
                  if line.startswith(("WizardInfoBefore=", "InfoBeforeLabel="))]
        self.assertIn("WizardInfoBefore=欧拉白板简介", labels)
        for feature in ("板书", "组件库", "资料库"):
            self.assertIn(feature, intro)
        self.assertNotRegex("\n".join([*labels, intro]), r"(?i)rnote|gtk|开源|许可|gnu|license|authors")

    def test_the_desktop_builds_and_welcome_page_use_the_product_version(self):
        manifest = (self.project / "crates/rnote-ui/Cargo.toml").read_text(encoding="utf-8")
        package = manifest.split("[dependencies]", 1)[0]
        release = re.search(r'(?m)^version\s*=\s*"(\d+\.\d+\.\d+)"$', package)
        self.assertIsNotNone(release, "The whiteboard needs its own three-part release version")
        project = (self.project / "meson.build").read_text(encoding="utf-8").splitlines()[0]
        self.assertIn(f"version: '{release[1]}'", project)
        self.assertIn("WelcomeLabel1=欢迎安装欧拉白板 {#MyAppVersion}", self.script)

    def test_both_package_filenames_end_in_the_application_version(self):
        self.assertTrue(self.setup["OutputBaseFilename"].endswith("-v{#MyAppVersion}"))
        portable = (self.project / "build-aux/classroom_portable.nsi").read_text(encoding="utf-8-sig")
        default_name = next(line for line in portable.splitlines() if line.startswith("!define /ifndef PortableOutput "))
        self.assertTrue(default_name.endswith('-v${BoardVersion}.exe"'))

    def test_classroom_install_can_coexist_with_upstream_rnote(self):
        self.assertNotIn("14CA6E6F-6384-467B-B139-D6305C0F4431", self.setup["AppId"])
        self.assertIn('"OlaWhiteboard.exe"', self.script)
        self.assertIn('"OlaTeacher.Whiteboard.rnote"', self.script)
        self.assertIn('#define MyAppAssocExt ".olabn"', self.script)
        self.assertIn('#define MyLegacyAssocExt ".rnote"', self.script)
        for line in self.script.splitlines():
            if line.startswith("Root:"):
                self.assertTrue(line.startswith("Root: HKCU;"), line)


if __name__ == "__main__":
    unittest.main()
