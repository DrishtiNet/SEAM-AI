"""Synthetic self-checks only. Nothing here observes a desktop or times Seam."""
import contextlib
import io
import tempfile
import unittest
from pathlib import Path

from scripts import evidence


def record(**changes):
    row = dict(zip(evidence.FIELDS, [
        1, "packaged", "cpu", "terminal", "warm", "A", "correct",
        100, 200, 50, 100, 50, 500, "none", "", "",
    ]))
    row.update(changes)
    return row


def matrix():
    return [record(task=task, phase=phase, variant="A" if i % 2 else "B")
            for task in evidence.TASKS for phase, count in [("cold", 1), ("warm", 10)]
            for i in range(count)]


def csv_records(rows):
    yield ",".join(evidence.FIELDS)
    for i, row in enumerate(rows, start=1):
        row["id"] = i
        yield ",".join(str(row[key]) for key in evidence.FIELDS)


def run_check(handler, *args):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        code = handler(*args)
    return code, buf.getvalue()


class Timing(unittest.TestCase):
    def test_full_matrix_and_optional_action(self):
        rows = matrix()
        rows[11].update(operation="save", approval_wait_ms=44, through_write_ms=555)
        code, report = run_check(evidence.bench, csv_records(rows))
        self.assertEqual(code, 0)
        self.assertIn("#12 save approval_wait_ms=44 through_write_ms=555", report)
        self.assertIn("review presentation", report)

    def test_strict_limit_and_failed_answers_count_once(self):
        rows = matrix()
        rows[1].update(capture_ms=1100, total_ms=1500, outcome="partial")
        rows[2].update(outcome="wrong")
        rows[3].update(outcome="missing", **{k: "" for k in evidence.FIELDS[7:13]})
        rows[4].update(total_ms=1499, action_ms=1099)
        code, report = run_check(evidence.bench, csv_records(rows))
        self.assertEqual(code, 1)
        self.assertIn("terminal warm | 10 9 | 500 1500 1500 | 3 1 3", report)
        self.assertIn("miss #4 missing total_ms=unobserved", report)
        self.assertNotIn("miss #5", report)

    def test_p95_is_nearest_rank(self):
        rows = [record(action_ms=i, total_ms=400 + i) for i in range(1, 21)]
        _, report = run_check(evidence.bench, csv_records(rows))
        self.assertIn("20 20 | 410.5 419 420", report)

    def test_small_constant_or_fixture_dataset_never_qualifies(self):
        for rows in [matrix()[:-1], [dict(r, variant="A") for r in matrix()],
                     [dict(r, source="fixture") for r in matrix()]]:
            self.assertEqual(run_check(evidence.bench, csv_records(rows))[0], 1)

    def test_malformed_or_mixed_rows_fail_closed(self):
        for bad in [dict(capture_ms=-1), dict(total_ms=""), dict(total_ms=501),
                    dict(action_ms="NaN"), dict(outcome="sensitive text"),
                    dict(source="fixture"), dict(backend="accelerated"),
                    dict(operation="copy"), dict(approval_wait_ms=44),
                    dict(operation="copy", approval_wait_ms=88, through_write_ms=555),
                    dict(operation="save", approval_wait_ms=55, through_write_ms=555)]:
            with self.assertRaisesRegex(ValueError, "^invalid record 3$"):
                evidence.parse(csv_records([record(), record(**bad)]))
        with self.assertRaises(ValueError):
            evidence.parse([",".join(evidence.FIELDS) + ",ocr_text"])
        with self.assertRaises(ValueError):
            evidence.parse(csv_records([]))
        header, first = csv_records([record()])
        with self.assertRaises(ValueError):
            evidence.parse([header, first, first])


class Retention(unittest.TestCase):
    marker = "SEAM0123456789ABCDEF"

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name) / "seam-retention-snapshot"
        self.root.mkdir()

    def test_chunk_boundary_encodings_and_redaction(self):
        for encoding in ("utf-8", "utf-16-le", "utf-16-be"):
            (self.root / encoding).write_bytes(b"a" * (evidence.CHUNK - 2)
                                               + self.marker.encode(encoding))
        (self.root / self.marker).mkdir()
        code, report = run_check(evidence.scan, self.root, self.marker)
        self.assertEqual(code, 1)
        self.assertIn("files=3 marker_hits=4 unchecked=0", report)
        self.assertNotIn(self.marker, report)
        self.assertNotIn(str(self.root), report)

    def test_empty_inconclusive_and_wrong_root_rejected(self):
        self.assertEqual(run_check(evidence.scan, self.root, self.marker)[0], 1)
        with self.assertRaises(ValueError):
            evidence.scan(self.root.parent, self.marker)
        with self.assertRaises(ValueError):
            evidence.scan(self.root, "secret")
        (self.root / "empty").write_bytes(b"")
        self.assertEqual(run_check(evidence.scan, self.root, self.marker)[0], 0)

    def test_link_does_not_escape_snapshot(self):
        outside = self.root.parent / "outside"
        outside.write_text(self.marker, encoding="utf8")
        try:
            (self.root / "link").symlink_to(outside)
        except OSError:
            self.skipTest("symlinks unavailable in test environment")
        code, report = run_check(evidence.scan, self.root, self.marker)
        self.assertEqual(code, 1)
        self.assertIn("marker_hits=0 unchecked=1", report)


if __name__ == "__main__":
    unittest.main()
