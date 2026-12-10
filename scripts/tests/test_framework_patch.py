"""An upgrade must not silently bypass the output-window cadence patch."""
import tomllib
import unittest
from pathlib import Path


class FrameworkPatch(unittest.TestCase):
    def test_pinned_framework_patch_is_used_by_the_declared_dependency(self):
        root = Path(__file__).resolve().parents[2]
        manifest = tomllib.loads((root / 'Cargo.toml').read_text())
        patched = root / manifest['patch']['crates-io']['eframe']['path']
        vendor = tomllib.loads((patched / 'Cargo.toml').read_text())
        self.assertEqual(manifest['dependencies']['eframe']['version'], vendor['package']['version'],
                         'Re-test minimized-editor output playback before upgrading/removing the pinned framework patch')
        self.assertTrue((patched / 'SYMPHOS_PATCH.md').is_file())
        self.assertTrue((patched / 'LICENSE-MIT').is_file())
        self.assertTrue((patched / 'LICENSE-APACHE').is_file())
