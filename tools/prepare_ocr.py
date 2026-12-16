#!/usr/bin/env python3
"""Build-time asset provisioning only. The desktop executable never calls this script."""
import argparse
import hashlib
import os
from pathlib import Path
import tempfile
import urllib.request

ROOT = Path(__file__).resolve().parent.parent
OUTPUT = ROOT / "src-tauri" / "resources" / "ocr"
REVISION = "87416418657359cb625c412a48b6e1d6d41c29bd"
ARTIFACTS = {
    "eng.traineddata": (4113088, "7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2"),
    "LICENSE": (11358, "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"),
}


def verified(reader, name):
    size, expected = ARTIFACTS[name]
    data = reader.read(size + 1)
    if len(data) != size or hashlib.sha256(data).hexdigest() != expected:
        raise SystemExit(f"Invalid {name}: refusing unverified OCR assets")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--source", type=Path, help="local pinned tessdata_fast checkout")
    mode.add_argument("--download", action="store_true", help="explicit build-time network access")
    args = parser.parse_args()
    if (OUTPUT / "eng.sha256").read_text(encoding="ascii").strip() != ARTIFACTS["eng.traineddata"][1]:
        raise SystemExit("Build manifest disagrees with runtime OCR checksum")
    for name in ARTIFACTS:
        path = OUTPUT / name
        if path.exists() and not (args.source or args.download):
            with path.open("rb") as reader:
                verified(reader, name)
        elif args.source or args.download:
            url = f"https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/{REVISION}/{name}"
            with (urllib.request.urlopen(url, timeout=60) if args.download
                  else (args.source / name).open("rb")) as reader:
                data = verified(reader, name)
            with tempfile.NamedTemporaryFile(dir=OUTPUT, delete=False) as dst:
                dst.write(data)
            tmp = Path(dst.name)
            try:
                tmp.chmod(0o644)
                os.replace(tmp, path)
            finally:
                tmp.unlink(missing_ok=True)
        else:
            raise SystemExit(f"Missing {name}. Use --source PATH or --download during preparation.")
        print(f"Verified {name} (sha256: {ARTIFACTS[name][1]})")


if __name__ == "__main__":
    main()
