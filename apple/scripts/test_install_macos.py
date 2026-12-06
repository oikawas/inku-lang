"""Check the installer's signing helpers: nested code order and identity selection."""

import importlib.util
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock


SPEC = importlib.util.spec_from_file_location("install_macos", Path(__file__).with_name("install-macos.py"))
installer = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(installer)

LISTING = """  1) 7028C69592561CC72661F470275B10CDE67900EC "Apple Development: A (X)"
  2) DA11A1ADFC3338BF49B2CD1C9596CFF705B9B998 "Developer ID Application: A (Y)"
     2 valid identities found
"""


class InstallMacosSigningTest(unittest.TestCase):
    def test_nested_code_is_deepest_first_and_skips_main_executable(self):
        with tempfile.TemporaryDirectory() as directory:
            app = Path(directory) / "Inku.app"
            (app / "Contents" / "MacOS").mkdir(parents=True)
            (app / "Contents" / "Frameworks" / "F.framework" / "Versions" / "A").mkdir(parents=True)
            (app / "Contents" / "Resources" / "R.bundle").mkdir(parents=True)
            magic = bytes.fromhex("cffaedfe") + b"\0" * 8
            (app / "Contents" / "MacOS" / "Inku").write_bytes(magic)
            (app / "Contents" / "MacOS" / "helper").write_bytes(magic)
            (app / "Contents" / "Frameworks" / "F.framework" / "Versions" / "A" / "F").write_bytes(magic)
            (app / "Contents" / "Resources" / "note.txt").write_text("plain")
            found = [str(path.relative_to(app)) for path in installer.nested_code(app)]
            self.assertEqual(found[0], "Contents/Frameworks/F.framework/Versions/A/F")
            self.assertNotIn("Contents/MacOS/Inku", found)
            self.assertIn("Contents/MacOS/helper", found)
            self.assertLess(found.index("Contents/Frameworks/F.framework/Versions/A/F"),
                            found.index("Contents/Frameworks/F.framework"))
            self.assertNotIn("Contents/Resources/note.txt", found)

    def test_identity_is_apple_development_or_named_or_none(self):
        with mock.patch.object(installer, "run", return_value=LISTING):
            with mock.patch.dict(os.environ, {}, clear=False):
                os.environ.pop(installer.IDENTITY_ENVIRONMENT, None)
                self.assertEqual(installer.find_signing_identity()[1], "Apple Development: A (X)")
            with mock.patch.dict(os.environ, {installer.IDENTITY_ENVIRONMENT: "Developer ID Application: A (Y)"}):
                self.assertTrue(installer.find_signing_identity()[0].startswith("DA11"))
            with mock.patch.dict(os.environ, {installer.IDENTITY_ENVIRONMENT: "nope"}):
                with self.assertRaises(installer.InstallError):
                    installer.find_signing_identity()
        with mock.patch.object(installer, "run", return_value="     0 valid identities found\n"):
            os.environ.pop(installer.IDENTITY_ENVIRONMENT, None)
            self.assertIsNone(installer.find_signing_identity())


if __name__ == "__main__":
    unittest.main()
