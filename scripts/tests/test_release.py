import importlib.util
import plistlib
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
import sys

SCRIPTS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SCRIPTS))
import verify_macos
import release_macos


class ReleaseVerification(unittest.TestCase):
    def test_distribution_rejects_adhoc_unsigned_or_incomplete_signature(self):
        valid = "Authority=Developer ID Application: Example\nflags=0x10000(runtime)\nTimestamp=Dec 9, 2026\nTeamIdentifier=AB12345678"
        verify_macos.signature_checks(valid)
        for missing in valid.splitlines():
            with self.subTest(missing=missing), self.assertRaises(ValueError):
                verify_macos.signature_checks(valid.replace(missing, ""))
        with self.assertRaises(ValueError):
            verify_macos.signature_checks("Signature=adhoc\nTeamIdentifier=not set")

    def test_credentials_are_required_even_before_building(self):
        for environment in ({}, {"SYMPHOS_SIGN_IDENTITY": "-"}, {"SYMPHOS_SIGN_IDENTITY": "Developer ID Application: Example"}):
            with self.assertRaises(ValueError):
                release_macos.require_environment(environment)
        self.assertEqual(release_macos.require_environment({"SYMPHOS_SIGN_IDENTITY": "Developer ID Application: Example", "SYMPHOS_NOTARY_PROFILE": "release"})[1], "release")

    def make_app(self, directory):
        app = Path(directory) / "Symphos.app"
        (app / "Contents/Resources/Licenses/Cargo").mkdir(parents=True)
        (app / "Contents/MacOS").mkdir()
        info = {"CFBundleIdentifier": "io.github.riley.Symphos", "CFBundleExecutable": "symphos", "LSMinimumSystemVersion": "14.2", "CFBundlePackageType": "APPL", "CFBundleVersion": "0.1.0", "CFBundleShortVersionString": "0.1.0", "NSAudioCaptureUsageDescription": "Local audio"}
        (app / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
        for name in ["THIRD_PARTY_NOTICES.md", "LICENSE", "Licenses/COPYING", "Licenses/LICENSE.txt", "Licenses/Cargo/cargo-packages.json"]:
            (app / "Contents/Resources" / name).write_text("test license fixture")
        return app

    def test_local_mode_never_claims_notarization_and_public_mode_runs_all_gates(self):
        signature = "Authority=Developer ID Application: Example\nflags=0x10000(runtime)\nTimestamp=now\nTeamIdentifier=AB12345678"
        def response(*args):
            if args[-1] == "--version": return "Symphos 0.1.0 · build src-fixture"
            if args[0] == "lipo": return "arm64"
            if args[0] == "otool": return "      minos 14.2\n"
            if args[:2] == ("codesign", "-d"): return signature
            return "OK"
        with tempfile.TemporaryDirectory() as directory:
            app = self.make_app(directory)
            with patch.object(verify_macos, "run", side_effect=response) as command:
                self.assertEqual(verify_macos.verify(app, local=True)["verification"], "local-only")
                self.assertFalse(any(c.args[0] == "spctl" for c in command.call_args_list))
            with patch.object(verify_macos, "run", side_effect=response) as command:
                self.assertEqual(verify_macos.verify(app)["verification"], "signed-notarized-stapled")
                self.assertTrue(any(c.args[:3] == ("xcrun", "stapler", "validate") for c in command.call_args_list))
                self.assertTrue(any(c.args[0] == "spctl" for c in command.call_args_list))
            (app / "Contents/Resources/LICENSE").unlink()
            with self.assertRaises(ValueError): verify_macos.verify(app, local=True)

    def test_deployment_target_cannot_exceed_advertised_minimum(self):
        with tempfile.TemporaryDirectory() as directory:
            app = self.make_app(directory)
            with patch.object(verify_macos, "run", side_effect=["Symphos 0.1.0 · build src-fixture", "arm64", "   minos 15.0\n"]), self.assertRaises(ValueError):
                verify_macos.verify(app, local=True)


if __name__ == "__main__":
    unittest.main()
