import unittest

from scripts.check_acceptance import CASES, PLATFORMS, TIMED, check


def complete():
    commit = "a" * 40
    platforms = {}
    for platform in PLATFORMS:
        cases = {}
        for case in CASES:
            row = {"status": "pass", "source": "native", "evidence": f"synthetic-evidence-{case}"}
            if case in TIMED:
                row["cold"] = [{"ms": 1499, "correct": True}]
                row["warm"] = [{"ms": 700, "correct": True} for _ in range(10)]
            cases[case] = row
        platforms[platform] = {"commit": commit, "artifact_sha256": "b" * 64, "cases": cases}
    return {"commit": commit, "platforms": platforms}


class AcceptanceTests(unittest.TestCase):
    def test_complete_matrix(self):
        self.assertEqual(check(complete()), ([], []))

    def test_missing_and_synthetic_platform_evidence(self):
        ledger = complete()
        del ledger["platforms"]["macos"]
        ledger["platforms"]["fedora"]["cases"]["01"]["source"] = "ci"
        invalid, gaps = check(ledger)
        self.assertFalse(invalid)
        self.assertEqual(gaps, ["macos: no native record", "fedora/01: no native evidence reference"])

    def test_fast_wrong_exact_threshold_and_missing_samples_are_misses(self):
        ledger = complete()
        cases = ledger["platforms"]["windows"]["cases"]
        cases["14"]["warm"][0]["correct"] = False
        cases["15"]["warm"][0]["ms"] = 1500
        cases["16"]["warm"].pop()
        invalid, gaps = check(ledger)
        self.assertFalse(invalid)
        self.assertEqual(len(gaps), 3)

    def test_mixed_commit_is_invalid(self):
        ledger = complete()
        ledger["platforms"]["fedora"]["commit"] = "c" * 40
        self.assertEqual(check(ledger)[0], ["fedora: revision differs from the acceptance commit"])


if __name__ == "__main__":
    unittest.main()
