"""Validate a submitted desktop acceptance ledger, not the evidence itself."""

import argparse
import json
import re
import sys
from pathlib import Path

PLATFORMS = ("windows", "macos", "fedora")
CASES = {f"{i:02d}" for i in range(1, 17)}
TIMED = {"14", "15", "16"}


def check(ledger):
    """Return (invalid, incomplete) lists; no external calls or file reads."""
    invalid, gaps = [], []
    if not isinstance(ledger, dict):
        return ["Expected an object"], gaps
    if not isinstance(ledger.get("commit"), str) or not re.fullmatch(
        r"[0-9a-f]{40}", ledger["commit"]
    ):
        invalid.append("Give one full Git commit SHA for all platforms")
    runs = ledger.get("platforms")
    if not isinstance(runs, dict) or set(runs) - set(PLATFORMS):
        return invalid + ["Expected platform objects named windows, macos, fedora"], gaps
    for platform in PLATFORMS:
        run = runs.get(platform)
        if run is None:
            gaps.append(f"{platform}: no native record")
            continue
        if not isinstance(run, dict):
            invalid.append(f"{platform}: expected an object")
            continue
        artifact = run.get("artifact_sha256")
        if not isinstance(artifact, str) or not re.fullmatch(r"[0-9a-f]{64}", artifact):
            invalid.append(f"{platform}: missing package SHA-256")
        if run.get("commit") != ledger.get("commit"):
            invalid.append(f"{platform}: revision differs from the acceptance commit")
        cases = run.get("cases")
        if not isinstance(cases, dict) or set(cases) - CASES:
            invalid.append(f"{platform}: expected case keys 01 through 16")
            continue
        for case in sorted(CASES):
            row = cases.get(case)
            label = f"{platform}/{case}"
            if row is None:
                gaps.append(f"{label}: missing")
                continue
            if not isinstance(row, dict) or row.get("status") not in ("pass", "fail", "not_run"):
                invalid.append(f"{label}: invalid case status")
                continue
            if row["status"] != "pass":
                gaps.append(f"{label}: {row['status']}")
                continue
            if row.get("source") != "native" or not isinstance(row.get("evidence"), str) or not row["evidence"].strip():
                gaps.append(f"{label}: no native evidence reference")
            if case in TIMED:
                for phase, minimum in (("cold", 1), ("warm", 10)):
                    samples = row.get(phase)
                    if not isinstance(samples, list) or len(samples) < minimum:
                        gaps.append(f"{label}: need at least {minimum} {phase} samples")
                        continue
                    for index, sample in enumerate(samples, 1):
                        ms = sample.get("ms") if isinstance(sample, dict) else None
                        if (
                            type(ms) is not int
                            or not 0 <= ms < 1500
                            or sample.get("correct") is not True
                        ):
                            gaps.append(f"{label}: {phase} attempt {index} missed the gate")
    return invalid, gaps


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", type=Path)
    args = parser.parse_args()
    try:
        data = json.loads(args.ledger.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        print(f"Cannot read acceptance ledger: {error}", file=sys.stderr)
        return 2
    invalid, gaps = check(data)
    for item in invalid + gaps:
        print(item)
    if invalid or gaps:
        return 2 if invalid else 1
    print("48/48 native case records meet the declared gates. Inspect evidence separately.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
