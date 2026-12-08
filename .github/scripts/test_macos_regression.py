import unittest

import macos_regression


class MacosRegressionTests(unittest.TestCase):
    def test_interleaved_schedule_alternates_and_totals_thirty_each(self):
        schedule = macos_regression.interleaved_schedule(30, 3)
        self.assertEqual(len(schedule), 20)
        self.assertEqual([side for side, _ in schedule[:4]], ["base", "branch", "base", "branch"])
        self.assertEqual(sum(n for side, n in schedule if side == "base"), 30)
        self.assertEqual(sum(n for side, n in schedule if side == "branch"), 30)

    def test_timing_fails_only_when_over_25_percent_and_over_25_ms_slower(self):
        # 10 ms -> 20 ms is +100% but only +10 ms: must pass.
        fast = macos_regression.evaluate_timing([10.0] * 30, [20.0] * 30)
        self.assertFalse(fast.regressed)

        # 200 ms -> 230 ms is +30 ms but only +15%: must pass.
        small_pct = macos_regression.evaluate_timing([200.0] * 30, [230.0] * 30)
        self.assertFalse(small_pct.regressed)

        # 80 ms -> 106 ms is +26 ms and +32.5%: must fail.
        regressed = macos_regression.evaluate_timing([80.0] * 30, [106.0] * 30)
        self.assertTrue(regressed.regressed)
        self.assertAlmostEqual(regressed.base_median_ms, 80.0)
        self.assertAlmostEqual(regressed.branch_median_ms, 106.0)
        self.assertIn("FAIL (regression)", macos_regression.render_timing_markdown(regressed))

        # Exact boundary (+25 ms and +25%): must pass (rule is "over").
        boundary = macos_regression.evaluate_timing([100.0] * 30, [125.0] * 30)
        self.assertFalse(boundary.regressed)
        self.assertIn("PASS", macos_regression.render_timing_markdown(boundary))


if __name__ == "__main__":
    unittest.main()
