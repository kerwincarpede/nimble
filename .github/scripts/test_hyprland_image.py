"""Exercise the Hyprland image build without Docker or the Arch archive."""

import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "desktops/hyprland/run.sh"
DOCKER = """#!/bin/bash
if [ "$1" = build ]; then
  echo build >> "$CALLS"
  if [ "$(grep -c build "$CALLS")" -le "$FAILURES" ]; then
    [[ " $* " == *" --quiet "* ]] || echo "error: failed retrieving file 'core.db'" >&2
    exit 1
  fi
  exit
fi
echo run >> "$CALLS"
for argument; do
  if [[ "$argument" == *:/job ]]; then echo 0 > "${argument%:/job}/exit"; fi
done
"""


class HyprlandImage(unittest.TestCase):
    def run_suite(self, failures):
        folder = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, folder)
        script = folder / ".github/desktops/hyprland/run.sh"
        script.parent.mkdir(parents=True)
        shutil.copy(SCRIPT, script)
        tools = folder / "tools"
        tools.mkdir()
        commands = {
            "docker": DOCKER,
            "sleep": '#!/bin/bash\necho "wait $1" >> "$CALLS"\n',
            "timeout": '#!/bin/bash\nshift\nexec "$@"\n',
            "nproc": "#!/bin/bash\necho 2\n",
        }
        for name, text in commands.items():
            (tools / name).write_text(text)
            (tools / name).chmod(0o755)
        calls = folder / "calls"
        result = subprocess.run(
            ["bash", script],
            env={**os.environ, "PATH": f"{tools}:{os.environ['PATH']}", "CALLS": str(calls), "FAILURES": str(failures)},
            capture_output=True,
            text=True,
            timeout=30,
        )
        return result, calls.read_text().splitlines()

    def test_waits_longer_between_builds_until_the_archive_answers(self):
        result, calls = self.run_suite(failures=3)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(calls, ["build", "wait 30", "build", "wait 60", "build", "wait 120", "build", "run"])

    def test_shows_why_the_build_failed_and_stops_after_the_last_try(self):
        result, calls = self.run_suite(failures=9)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(calls.count("build"), 4)
        self.assertNotIn("run", calls)
        self.assertIn("failed retrieving file 'core.db'", result.stderr)

    def test_a_build_that_works_says_nothing_and_does_not_wait(self):
        result, calls = self.run_suite(failures=0)
        self.assertEqual((result.returncode, result.stderr), (0, ""))
        self.assertEqual(calls, ["build", "run"])


if __name__ == "__main__":
    unittest.main()
