import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import compare_benchmarks


class CompareBenchmarksTests(unittest.TestCase):
    def compare(self, *slower_by_attempt):
        """Compares two checkouts whose comparisons find these benchmarks slower."""
        self.saves = []
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for side in ("base", "head"):
                (root / side / "src/nimble/.agent-check").mkdir(parents=True)

            def perf(checkout, args):
                reports = checkout / "src/nimble/.agent-check"
                if args[0] == "save":
                    self.saves.append(args[1])
                    (reports / f"snapshot-{args[1]}.json").write_text("{}")
                    return
                attempt = int(Path(args[1]).stem.split("-")[1])
                rows = [{"benchmark": "rust/steady", "label": "steady", "verdict": "same"}]
                rows += [
                    {"benchmark": f"rust/{name}", "label": name, "verdict": "slower"}
                    for name in slower_by_attempt[attempt - 1]
                ]
                (reports / f"compare-base-{attempt}.head-{attempt}.json").write_text(
                    json.dumps({"benchmarks": rows})
                )
                (reports / "report.md").write_text(f"table {attempt}\n")

            slower = compare_benchmarks.compare(root / "base", root / "head", root / "out", perf)
            return slower, (root / "out/report.md").read_text()

    def test_never_reuses_a_saved_run(self):
        with mock.patch("compare_benchmarks.subprocess.run") as run:
            compare_benchmarks.performance_command(Path("base"), ["save", "base"])
        self.assertEqual(run.call_args.kwargs["env"]["NIMBLE_PERF_CACHE"], "off")

    def test_one_comparison_is_enough_when_nothing_is_slower(self):
        slower, report = self.compare([])
        self.assertEqual(slower, [])
        self.assertEqual(self.saves, ["base", "head"])
        self.assertIn("No benchmark got slower.\n\ntable 1", report)

    def test_a_benchmark_slower_twice_is_reported(self):
        slower, report = self.compare(["focus", "tile"], ["tile", "bar"])
        self.assertEqual(slower, ["rust/tile"])
        self.assertEqual(self.saves, ["base", "head", "head", "base"])
        self.assertIn("- tile\n\ntable 2", report)
        self.assertNotIn("- focus", report)
        self.assertNotIn("- bar", report)

    def test_a_slowdown_that_does_not_repeat_passes(self):
        slower, report = self.compare(["focus"], ["bar"])
        self.assertEqual(slower, [])
        self.assertIn("the second did not", report)


if __name__ == "__main__":
    unittest.main()
