#!/usr/bin/env python3
"""Compare a staged Windows x64 app and its local DLLs to expected SHA-256 values.

Review tooling only. Never loads an executable, changes a file or uses the network.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import stat
import struct


# Must agree with crates/seam-ocr/src/native.rs on Windows.
OCR_NAMES = {
    "tesseract55.dll",
    "tesseract54.dll",
    "tesseract53.dll",
    "libtesseract-5.dll",
    "tesseract.dll",
}
BASENAME = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9._+-]{0,119}\.(?:dll|exe)", re.I | re.ASCII)
SHA256 = re.compile(r"[a-fA-F0-9]{64}")
AMD64, PE32_PLUS = 0x8664, 0x20B
PE_DLL, PE_EXECUTABLE = 0x2000, 0x0002


def unique_object(pairs):
    result = {}
    for name, value in pairs:
        if name.lower() in result:
            raise ValueError("duplicate case-insensitive manifest key")
        result[name.lower()] = value
    return result


def expected_files(manifest, app_name):
    # This receipt is only a compact file inventory, not a dependency tree.
    with manifest.open("rb") as stream:
        data = stream.read(65537)
    if len(data) > 65536:
        raise ValueError("manifest exceeds 64 KiB")
    expected = json.loads(data, object_pairs_hook=unique_object)
    if not isinstance(expected, dict) or not 2 <= len(expected) <= 128:
        raise ValueError("expected one executable and up to 127 DLLs")
    if app_name not in expected or not app_name.endswith(".exe"):
        raise ValueError("manifest does not pin the selected app executable")
    if len(OCR_NAMES & expected.keys()) != 1:
        raise ValueError("manifest must pin exactly one supported Tesseract DLL name")
    for name, digest in expected.items():
        if not BASENAME.fullmatch(name) or (name != app_name and not name.endswith(".dll")):
            raise ValueError("manifest entries must be plain DLL or selected EXE filenames")
        if not isinstance(digest, str) or not SHA256.fullmatch(digest):
            raise ValueError("manifest values must be SHA-256 hex strings")
    return expected


def validate_pe(stream, name, size, is_dll):
    dos = stream.read(64)
    if len(dos) != 64 or dos[:2] != b"MZ":
        raise ValueError(f"{name}: missing DOS/PE header")
    offset = struct.unpack_from("<I", dos, 60)[0]
    if offset < 64 or offset > size - 26:
        raise ValueError(f"{name}: invalid PE header offset")
    stream.seek(offset)
    pe = stream.read(26)
    if len(pe) != 26 or pe[:4] != b"PE\0\0":
        raise ValueError(f"{name}: missing PE signature")
    machine = struct.unpack_from("<H", pe, 4)[0]
    optional_size, flags, magic = struct.unpack_from("<HHH", pe, 20)
    if machine != AMD64 or magic != PE32_PLUS:
        raise ValueError(f"{name}: not a Windows x64 PE32+ binary")
    if optional_size < 112 or offset + 24 + optional_size > size:
        raise ValueError(f"{name}: truncated PE32+ optional header")
    if not flags & PE_EXECUTABLE or bool(flags & PE_DLL) != is_dll:
        raise ValueError(f"{name}: not the expected executable or DLL kind")


def check(executable, manifest):
    app_name = executable.name.lower()
    expected = expected_files(manifest, app_name)
    staged = {}
    for path in executable.parent.iterdir():
        name = path.name.lower()
        if name != app_name and not name.endswith(".dll"):
            continue
        if name in staged:
            raise ValueError("duplicate case-insensitive filename in staging directory")
        staged[name] = path
    if expected.keys() != staged.keys():
        missing = sorted(expected.keys() - staged.keys())
        extra = sorted(staged.keys() - expected.keys())
        raise ValueError(f"staging inventory differs: missing {missing}; unlisted {extra}")
    for name, path in staged.items():
        info = path.lstat()
        attrs = getattr(info, "st_file_attributes", 0)
        if not stat.S_ISREG(info.st_mode) or attrs & stat.FILE_ATTRIBUTE_REPARSE_POINT:
            raise ValueError(f"{name}: use a regular file, not a symlink or reparse point")
        with path.open("rb") as stream:
            validate_pe(stream, name, info.st_size, name != app_name)
            stream.seek(0)
            digest = hashlib.sha256()
            while block := stream.read(1024 * 1024):
                digest.update(block)
            if digest.hexdigest() != expected[name].lower():
                raise ValueError(f"{name}: SHA-256 does not match the trusted manifest")
    return len(staged)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path, help="Seam.exe in a disposable staging directory")
    parser.add_argument("manifest", type=Path, help="expected filename-to-SHA-256 JSON")
    args = parser.parse_args()
    try:
        count = check(args.executable, args.manifest)
    except (ValueError, OSError) as error:
        parser.exit(1, f"Windows staging check failed: {error}\n")
    print(f"Matched the supplied manifest: {count} x64 PE files.")
    print("No native loading, WebView2, signatures, licenses or dependency resolution verified.")


if __name__ == "__main__":
    main()
