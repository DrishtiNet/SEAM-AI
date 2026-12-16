#!/usr/bin/env python3
"""Offline, operator-run checks. Not bundled, launched or invoked by the app."""
import argparse
import csv
import re
import stat
import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

FIELDS = (
    "id,source,backend,task,phase,variant,outcome,capture_ms,ocr_ms,routing_ms,"
    "action_ms,render_ms,total_ms,operation,approval_wait_ms,through_write_ms"
).split(",")
TASKS = ("terminal", "table", "email")
STAGES = FIELDS[7:12]
TARGET_MS = 1500
CHUNK = 65536


def natural(value):
    if not re.fullmatch(r"[0-9]{1,10}", value):
        raise ValueError
    return int(value)


def parse(rows):
    """Each input is one run set, one build, one machine, one backend."""
    reader = csv.reader(rows, strict=True)
    if next(reader, None) != FIELDS:
        raise ValueError("header")
    groups = defaultdict(list)
    identity = None
    for line_no, cells in enumerate(reader, 2):
        try:
            if len(cells) != len(FIELDS):
                raise ValueError
            row = dict(zip(FIELDS, cells))
            labels = {
                "source": ("packaged", "fixture"),
                "backend": ("cpu", "accelerated"),
                "task": TASKS,
                "phase": ("cold", "warm"),
                "variant": ("A", "B", "changed"),
                "outcome": ("correct", "wrong", "partial", "missing", "error"),
                "operation": ("none", "copy", "save"),
            }
            if any(row[k] not in values for k, values in labels.items()):
                raise ValueError
            kind = (row["source"], row["backend"])
            if identity not in (None, kind) or natural(row["id"]) != line_no - 1:
                raise ValueError
            identity = kind
            # A timeout or crash with no presentation is still a recorded failure.
            for key in FIELDS[7:13] + FIELDS[14:]:
                row[key] = natural(row[key]) if row[key] else None
            stages = [row[key] for key in STAGES]
            total = row["total_ms"]
            if total is None:
                if row["outcome"] == "correct" or any(v is not None for v in stages):
                    raise ValueError
            elif not total or None in stages or sum(stages) != total:
                raise ValueError
            wait, through = row["approval_wait_ms"], row["through_write_ms"]
            if row["operation"] == "none":
                if wait is not None or through is not None:
                    raise ValueError
            elif (row["outcome"] != "correct" or None in (wait, through)
                  or through < total + wait
                  or (row["operation"] == "save" and row["task"] != "table")):
                raise ValueError
            groups[row["task"], row["phase"]].append(row)
        except ValueError:
            raise ValueError(f"invalid record {line_no}") from None
    if not identity:
        raise ValueError("empty")
    return identity, groups


def describe(run):
    parts = " ".join(f"{k}={run[k]}" for k in STAGES if run[k] is not None)
    total = run["total_ms"] if run["total_ms"] is not None else "unobserved"
    return f'#{run["id"]} {run["outcome"]} total_ms={total} {parts}'.rstrip()


def bench(rows):
    (source, backend), groups = parse(rows)
    print(f"Operator-labelled {source} / {backend}. Numeric summary only; not release evidence by itself.")
    print("task phase | attempts timed | median p95 maximum (ms) | failures >=1500 misses")
    unresolved = source != "packaged"
    for task in TASKS:
        for phase, minimum in (("cold", 1), ("warm", 10)):
            runs = groups[task, phase]
            timed = [r for r in runs if r["total_ms"] is not None]
            times = sorted(r["total_ms"] for r in timed)
            failures = [r for r in runs if r["outcome"] != "correct"]
            over = [r for r in timed if r["total_ms"] >= TARGET_MS]
            misses = [r for r in runs if r["outcome"] != "correct" or r["total_ms"] >= TARGET_MS]
            # Nearest rank; never interpolate a high outlier towards the mean.
            stats = "n/a n/a n/a"
            if times:
                rank = (95 * len(times) + 99) // 100
                stats = f"{median(times)} {times[rank - 1]} {times[-1]}"
            print(f"{task} {phase} | {len(runs)} {len(timed)} | {stats} | "
                  f"{len(failures)} {len(over)} {len(misses)}")
            if len(runs) < minimum:
                print(f"  insufficient: need {minimum} attempts")
                unresolved = True
            if phase == "warm" and len({r["variant"] for r in runs}) < 2:
                print("  missing input variation")
                unresolved = True
            if times:
                print("  slowest", describe(max(timed, key=lambda r: r["total_ms"])))
                print("  stage medians", " ".join(
                    f"{k}={median(r[k] for r in timed)}" for k in STAGES))
            for run in misses:
                print("  miss", describe(run))
                unresolved = True
            for run in runs:
                if run["operation"] != "none":
                    print(f'  #{run["id"]} {run["operation"]} '
                          f'approval_wait_ms={run["approval_wait_ms"]} '
                          f'through_write_ms={run["through_write_ms"]}')
    print("Unresolved" if unresolved else "Within recorded numeric bounds; review presentation and provenance separately.")
    return int(unresolved)


def contains_marker(path, needles):
    overlap = max(map(len, needles)) - 1
    tail = b""
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(CHUNK), b""):
            window = tail + block
            if any(needle in window for needle in needles):
                return True
            tail = window[-overlap:]
    return False


def ordinary(info):
    # On Windows directory junctions can escape an apparently isolated tree.
    return not (stat.S_ISLNK(info.st_mode) or
                getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)


def scan(root, marker):
    """Only for a static, operator-prepared, disposable test snapshot."""
    if root.name != "seam-retention-snapshot" or not re.fullmatch(r"SEAM[A-Z0-9]{16,32}", marker):
        raise ValueError
    start = root.lstat()
    if not stat.S_ISDIR(start.st_mode) or not ordinary(start):
        raise ValueError
    needles = tuple(marker.encode(codec) for codec in ("ascii", "utf-16-le", "utf-16-be"))
    scanned = hits = skipped = 0
    pending = [root]
    while pending:
        path = pending.pop()
        try:
            info = path.lstat()
            if marker in path.name:
                hits += 1
            if not ordinary(info) or info.st_dev != start.st_dev:
                skipped += 1
            elif stat.S_ISDIR(info.st_mode):
                pending.extend(path.iterdir())
            elif stat.S_ISREG(info.st_mode) and info.st_nlink == 1:
                hits += int(contains_marker(path, needles))
                scanned += 1
            else:
                skipped += 1
        except OSError:
            skipped += 1
    print(f"files={scanned} marker_hits={hits} unchecked={skipped}")
    if hits or skipped or not scanned:
        print("Investigate hits or incomplete coverage.")
        return 1
    print("No literal match in scanned files. Other representations and locations not excluded.")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("check", choices=["bench", "scan"])
    parser.add_argument("path", type=Path)
    args = parser.parse_args()
    try:
        if args.check == "bench":
            with args.path.open(encoding="utf-8-sig", newline="") as stream:
                return bench(stream)
        print("Type the synthetic SEAM marker (not a real secret):", file=sys.stderr)
        return scan(args.path, input())
    except (OSError, ValueError, EOFError, csv.Error) as exc:
        # Never echo raw input, records, errors or paths.
        reason = str(exc) if type(exc) is ValueError else ""
        if not re.fullmatch(r"(header|empty|invalid record [0-9]+)", reason):
            reason = "check the path and input format"
        print(f"Evidence not evaluated: {reason}.", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
