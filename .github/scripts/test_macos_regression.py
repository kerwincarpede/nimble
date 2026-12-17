import tempfile
import unittest
from pathlib import Path

import macos_regression
import prepare_macos_visual_base

# Switch times in ms from main build 49966293036. Its medians are 45 ms apart,
# but so are those of one build in about one run of samples this noisy in four.
NOISY_BASE_MS = [
    286, 55, 88, 285, 84, 132, 96, 46, 193, 191, 101, 187, 45, 36, 205,
    44, 107, 66, 229, 35, 35, 181, 34, 61, 209, 207, 48, 69, 237, 230,
    175, 103, 196, 244, 43, 82, 69, 68, 325, 185, 226, 58, 234, 72, 74,
    193, 35, 195, 85, 35, 247, 197, 77, 47, 45, 164, 39, 198, 36, 204,
    134, 83, 48, 60, 58, 742, 106, 60, 39, 146, 100, 189, 197, 200, 46,
    555, 120, 83, 60, 151, 120, 882, 107, 180, 94, 82, 40, 216, 35, 87,
]
NOISY_BRANCH_MS = [
    106, 49, 184, 101, 178, 182, 200, 71, 221, 224, 216, 201, 38, 67, 31,
    111, 124, 85, 208, 153, 74, 142, 204, 161, 164, 194, 49, 159, 72, 216,
    191, 53, 224, 78, 53, 145, 222, 194, 176, 206, 175, 35, 211, 99, 188,
    214, 218, 75, 137, 86, 155, 98, 44, 217, 108, 224, 174, 37, 187, 235,
    86, 41, 30, 97, 84, 147, 135, 102, 144, 84, 224, 110, 264, 206, 53,
    176, 179, 220, 62, 89, 33, 195, 205, 29, 36, 203, 116, 162, 111, 248,
]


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

    def test_timing_ignores_a_difference_that_noise_explains(self):
        noisy = macos_regression.evaluate_timing(NOISY_BASE_MS, NOISY_BRANCH_MS)
        self.assertGreater(noisy.delta_ms, macos_regression.MAX_SLOWER_MS)
        self.assertGreater(noisy.delta_pct, macos_regression.MAX_SLOWER_PCT)
        self.assertGreater(noisy.p_value, macos_regression.MAX_P_VALUE)
        self.assertFalse(noisy.regressed)
        self.assertIn("PASS", macos_regression.render_timing_markdown(noisy))

    def test_timing_still_fails_a_real_slowdown_in_noisy_samples(self):
        slower = macos_regression.evaluate_timing(NOISY_BASE_MS, [ms + 60 for ms in NOISY_BASE_MS])
        self.assertLess(slower.p_value, macos_regression.MAX_P_VALUE)
        self.assertTrue(slower.regressed)

    def test_chance_of_slower_handles_identical_and_tied_samples(self):
        self.assertEqual(macos_regression.chance_of_slower([5.0] * 9, [5.0] * 9), 1.0)
        self.assertAlmostEqual(macos_regression.chance_of_slower([1.0, 2.0, 3.0], [1.0, 2.0, 3.0]), 0.5)
        self.assertLess(macos_regression.chance_of_slower([1.0] * 9, [2.0] * 9), 0.01)
        self.assertGreater(macos_regression.chance_of_slower([2.0] * 9, [1.0] * 9), 0.99)


if __name__ == "__main__":
    unittest.main()
