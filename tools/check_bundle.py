"""Validate a staged resource tree from an extracted package. No network."""
import argparse
from pathlib import Path
from prepare_ocr import ARTIFACTS, verified

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("resource_dir", type=Path)
    args = parser.parse_args()
    root = args.resource_dir / "resources"
    for name in ARTIFACTS:
        with (root / "ocr" / name).open("rb") as source:
            verified(source, name)
    if (root / "fonts" / "DM-Sans-OFL.txt").stat().st_size < 500:
        raise SystemExit("Font notice missing")
    print("English model and license hashes match; local font notice present.")

if __name__ == "__main__":
    main()
