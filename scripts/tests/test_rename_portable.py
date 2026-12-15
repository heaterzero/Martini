# SPDX-License-Identifier: GPL-3.0-or-later
import importlib.util
from pathlib import Path
import tempfile
import unittest
import zipfile

spec = importlib.util.spec_from_file_location("rename_portable", Path(__file__).resolve().parents[1] / "rename-portable.py")
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class PortableExport(unittest.TestCase):
    def test_renames_exact_pair_and_preserves_all_bytes(self):
        with tempfile.TemporaryDirectory() as temp:
            source = Path(temp) / "original.zip"
            dest = Path(temp) / "martini.zip"
            payload = {"vodka.exe": b"core", "vodka-launcher.exe": b"launcher",
                       "shader-replace/nvidia-od/example.dxil": b"shader",
                       "LICENSE": b"license", "linux/run.sh": b"helper"}
            with zipfile.ZipFile(source, "w") as archive:
                for name, data in payload.items():
                    archive.writestr(name, data)
            original = source.read_bytes()
            module.export(source, dest)
            with zipfile.ZipFile(dest) as archive:
                self.assertEqual(set(archive.namelist()),
                                 {module.NAMES.get(n, n) for n in payload})
                for name, data in payload.items():
                    self.assertEqual(archive.read(module.NAMES.get(name, name)), data)
            self.assertEqual(source.read_bytes(), original)

    def test_rejects_bad_members_without_replacing_previous_output(self):
        for bad in ("martini.exe", "Vodka.exe", "../escape", "nested/tool.exe",
                    "LICENSE.", "folder/../escape"):
            with self.subTest(bad=bad), tempfile.TemporaryDirectory() as temp:
                source = Path(temp) / "original.zip"
                dest = Path(temp) / "martini.zip"
                dest.write_bytes(b"previous")
                with zipfile.ZipFile(source, "w") as archive:
                    archive.writestr("vodka.exe", b"core")
                    archive.writestr("vodka-launcher.exe", b"launcher")
                    archive.writestr(bad, b"bad")
                with self.assertRaises(ValueError):
                    module.export(source, dest)
                self.assertEqual(dest.read_bytes(), b"previous")

    def test_rejects_missing_pair(self):
        with tempfile.TemporaryDirectory() as temp:
            source = Path(temp) / "original.zip"
            dest = Path(temp) / "martini.zip"
            with zipfile.ZipFile(source, "w") as archive:
                archive.writestr("vodka.exe", b"core")
            with self.assertRaises(ValueError):
                module.export(source, dest)
            self.assertFalse(dest.exists())


if __name__ == "__main__":
    unittest.main()
