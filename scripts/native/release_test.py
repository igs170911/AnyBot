"""Check the local feed layout using the built installer. No release key required."""
import runpy
from pathlib import Path
import tempfile
import unittest
import platform

stage = runpy.run_path("scripts/native/release.py")["stage"]


class Feed(unittest.TestCase):
    def test_staging(self):
        local = platform.machine()
        arch = "aarch64" if local == "arm64" else local
        package = Path("target/native") / f"AnyBot-{local}.pkg"
        spec = f"macos-pkg:{arch}:{package}"
        with tempfile.TemporaryDirectory(dir="target/native") as tmp:
            out = Path(tmp)
            [artifact] = stage([spec], out)
            path = out / f"anybot-macos-pkg-{arch}.pkg"
            self.assertEqual(artifact, f"macos-pkg:{arch}:{path}")
            self.assertEqual(path.read_bytes(), package.read_bytes())
            with self.assertRaises(ValueError):
                stage([spec], out)
            with self.assertRaises(ValueError):
                stage([spec.replace("macos-pkg", "linux-rpm")], out)


if __name__ == "__main__":
    unittest.main()
