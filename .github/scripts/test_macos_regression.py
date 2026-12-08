import tempfile
import unittest
from pathlib import Path

import macos_regression
import prepare_macos_visual_base


class MacosRegressionTests(unittest.TestCase):
    def test_interleaved_schedule_alternates_and_totals_thirty_each(self):
        schedule = macos_regression.interleaved_schedule(30, 3)
        self.assertEqual(len(schedule), 20)
        self.assertEqual([side for side, _ in schedule[:4]], ["base", "branch", "base", "branch"])
        self.assertEqual(sum(n for side, n in schedule if side == "base"), 30)
        self.assertEqual(sum(n for side, n in schedule if side == "branch"), 30)

    def test_timing_requires_two_native_frames_in_the_expected_state(self):
        state = {"display": [0, 0, 1200, 800], "windows": [[8, 30, 580, 750], [598, 30, 580, 750]]}
        self.assertTrue(macos_regression.fixture_frames_match(state, True))
        self.assertFalse(macos_regression.fixture_frames_match(state, False))
        state["windows"][0] = [1160, 760, 580, 750]
        self.assertFalse(macos_regression.fixture_frames_match(state, True))
        self.assertFalse(macos_regression.fixture_frames_match(state, False))
        state["windows"][1] = [1160, 760, 580, 750]
        self.assertTrue(macos_regression.fixture_frames_match(state, False))
        state["windows"][1] = None
        self.assertFalse(macos_regression.fixture_frames_match(state, False))
        state["windows"] = []
        self.assertFalse(macos_regression.fixture_frames_match(state, False))

    def test_older_base_visual_build_changes_only_test_modifier_reads(self):
        with tempfile.TemporaryDirectory() as folder:
            checkout = Path(folder)
            source = checkout / prepare_macos_visual_base.WATCH
            source.parent.mkdir(parents=True)
            source.write_text("before\nCGEventSourceFlagsState(1)\nbetween\nCGEventSourceFlagsState(1)\nafter\n")
            prepare_macos_visual_base.prepare(checkout)
            replacement = 'CGEventSourceFlagsState(if cfg!(feature = "simulated-keys") { 0 } else { 1 })'
            self.assertEqual(source.read_text(), f"before\n{replacement}\nbetween\n{replacement}\nafter\n")
            current = "before\nCGEventSourceFlagsState(MODIFIER_STATE)\nafter\n"
            source.write_text(current)
            prepare_macos_visual_base.prepare(checkout)
            self.assertEqual(source.read_text(), current)
            source.write_text("CGEventSourceFlagsState(1)")
            with self.assertRaises(ValueError):
                prepare_macos_visual_base.prepare(checkout)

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
