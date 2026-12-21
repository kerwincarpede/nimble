"""Pull requests wait while the newest main build that has an answer is red."""

import unittest

from main_health import outdated, verdict


def build(conclusion, status="completed", attempt=1):
    return {"conclusion": conclusion, "status": status, "attempt": attempt}


class MainHealth(unittest.TestCase):
    def green(self, *runs):
        return verdict(list(runs))[1]

    def test_the_newest_finished_build_decides(self):
        self.assertTrue(self.green(build("success"), build("failure")))
        self.assertFalse(self.green(build("failure"), build("success")))
        self.assertFalse(self.green(build("timed_out"), build("success")))

    def test_cancelled_and_unfinished_builds_leave_the_answer_to_the_one_before(self):
        self.assertFalse(self.green(build("", "in_progress"), build("cancelled"), build("failure")))
        self.assertTrue(self.green(build("", "queued"), build("cancelled"), build("success")))

    def test_a_failed_build_stays_red_while_it_runs_again(self):
        self.assertFalse(self.green(build("", "in_progress", attempt=2), build("success")))

    def test_no_builds_block_nothing(self):
        self.assertTrue(self.green())

    def test_only_a_finished_check_with_the_other_answer_runs_again(self):
        self.assertTrue(outdated(build("failure"), True))
        self.assertTrue(outdated(build("success"), False))
        self.assertFalse(outdated(build("success"), True))
        self.assertFalse(outdated(build("failure"), False))
        self.assertFalse(outdated(build("", "in_progress"), True))


if __name__ == "__main__":
    unittest.main()
