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

    def test_classroom_install_can_coexist_with_upstream_rnote(self):
        self.assertNotIn("14CA6E6F-6384-467B-B139-D6305C0F4431", self.setup["AppId"])
        self.assertIn('"OlaWhiteboard.exe"', self.script)
        self.assertIn('"OlaTeacher.Whiteboard.rnote"', self.script)
        for line in self.script.splitlines():
            if line.startswith("Root:"):
                self.assertTrue(line.startswith("Root: HKCU;"), line)


if __name__ == "__main__":
    unittest.main()
