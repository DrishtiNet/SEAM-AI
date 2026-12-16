import hashlib
import json
from pathlib import Path
import struct
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
from check_windows_stage import check


def synthetic_pe(dll=False, machine=0x8664):
    """Headers only, not a real Windows executable or a vendor DLL."""
    data = bytearray(256)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 60, 64)
    struct.pack_into("<4sH", data, 64, b"PE\0\0", machine)
    struct.pack_into("<HHH", data, 84, 112, 2 | (0x2000 if dll else 0), 0x20B)
    return bytes(data)


class WindowsStageTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name) / "Seam Test"
        self.folder.mkdir()
        self.app = self.folder / "Seam.exe"
        self.receipt = Path(temp.name) / "expected.json"
        self.expected = {}
        self.stage(self.app.name, synthetic_pe())
        self.stage("Tesseract55.dll", synthetic_pe(dll=True))
        self.stage("leptonica.dll", synthetic_pe(dll=True) + b"placeholder")

    def stage(self, name, data):
        (self.folder / name).write_bytes(data)
        self.expected[name] = hashlib.sha256(data).hexdigest()

    def verify(self):
        self.receipt.write_text(json.dumps(self.expected), encoding="utf-8")
        return check(self.app, self.receipt)

    def test_matches_without_reading_other_files(self):
        (self.folder / "uninstall.exe").write_bytes(b"not part of the reviewed app")
        (self.folder / "resources").mkdir()
        self.assertEqual(self.verify(), 3)

    def test_detects_missing_and_unlisted_files(self):
        (self.folder / "leptonica.dll").unlink()
        (self.folder / "unlisted.dll").write_bytes(b"unlisted")
        with self.assertRaisesRegex(ValueError, "missing.*leptonica.dll.*unlisted.dll"):
            self.verify()

    def test_detects_hash_mismatch(self):
        (self.folder / "leptonica.dll").write_bytes(synthetic_pe(dll=True) + b"tamper")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            self.verify()

    def test_rejects_arm64_even_when_hash_matches(self):
        self.stage("Tesseract55.dll", synthetic_pe(dll=True, machine=0xAA64))
        with self.assertRaisesRegex(ValueError, r"x64 PE32\+"):
            self.verify()

    def test_rejects_wrong_pe_kind(self):
        self.stage("Tesseract55.dll", synthetic_pe())
        with self.assertRaisesRegex(ValueError, "DLL kind"):
            self.verify()

    def test_rejects_truncated_pe(self):
        self.stage("Tesseract55.dll", synthetic_pe(dll=True)[:92])
        with self.assertRaisesRegex(ValueError, "truncated"):
            self.verify()

    def test_rejects_multiple_ocr_candidates(self):
        self.stage("tesseract54.dll", synthetic_pe(dll=True))
        with self.assertRaisesRegex(ValueError, "exactly one supported"):
            self.verify()

    def test_rejects_case_duplicate_receipt(self):
        self.expected["TESSERACT55.DLL"] = self.expected["Tesseract55.dll"]
        with self.assertRaisesRegex(ValueError, "duplicate case-insensitive"):
            self.verify()

    def test_rejects_subdirectory(self):
        self.expected["elsewhere/leptonica.dll"] = self.expected["leptonica.dll"]
        with self.assertRaisesRegex(ValueError, "plain DLL"):
            self.verify()

    def test_rejects_symlink(self):
        link = self.folder / "leptonica.dll"
        source = self.folder.parent / "source.dll"
        link.rename(source)
        try:
            link.symlink_to(source)
        except (OSError, NotImplementedError):
            self.skipTest("symlinks are unavailable to this test user")
        with self.assertRaisesRegex(ValueError, "regular file"):
            self.verify()


if __name__ == "__main__":
    unittest.main()
