import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "src/nimble-docs/public/install.sh"
STUBS = {
    "uname": 'case "$1" in -s) echo Linux ;; -m) echo x86_64 ;; esac',
    "id": "echo 1000",
    "sudo": 'exec "$@"',
    "nohup": "exit 0",
    "dpkg": "exit 0",
    "dpkg-deb": 'echo "-rwxr-xr-x root/root 1 2026-01-01 00:00 ./usr/bin/nimble"',
    "curl": """
while [ $# -gt 0 ]; do
  case "$1" in -o) out=$2; shift ;; --retry) shift ;; http*) url=$1 ;; esac
  shift
done
case "$url" in
  *latest.json) cp "$FAKE_MANIFEST" "$out" ;;
  *.AppImage) printf '#!/bin/sh\\nexit 0\\n' >"$out" ;;
  *) : >"$out" ;;
esac""",
}
MANIFEST = {
    "version": "1.2.3",
    "platforms": {
        f"linux-x86_64-{kind}": {"url": f"https://example.invalid/nimble.{ending}"}
        for kind, ending in (("deb", "deb"), ("rpm", "rpm"), ("appimage", "AppImage"))
    },
}
TOOLS = ["sh", "awk", "cat", "chmod", "cp", "grep", "head", "jq", "mkdir", "mktemp", "mv", "python3", "rm", "sed", "tar"]


@unittest.skipUnless(sys.platform == "linux", "the script's Linux installs run on Linux")
class InstallScript(unittest.TestCase):
    def install(self, **commands: str) -> tuple[subprocess.CompletedProcess[str], Path]:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(folder.name)
        path = root / "bin"
        home = root / "home"
        path.mkdir()
        home.mkdir()
        for tool in TOOLS:
            found = next((Path(place) / tool for place in ("/usr/bin", "/bin") if (Path(place) / tool).exists()), None)
            if found:
                (path / tool).symlink_to(found)
        for name, body in {**STUBS, **{name.replace("_", "-"): body for name, body in commands.items()}}.items():
            stub = path / name
            stub.write_text(f"#!/bin/sh\n{body}\n")
            stub.chmod(0o755)
        manifest = root / "manifest.json"
        manifest.write_text(json.dumps(MANIFEST))
        env = {"PATH": str(path), "HOME": str(home), "FAKE_MANIFEST": str(manifest), "TMPDIR": folder.name, "LANG": os.environ.get("LANG", "C")}
        ran = subprocess.run(["/bin/sh", str(SCRIPT)], env=env, capture_output=True, text=True, timeout=60)
        return ran, home / ".local/bin/Nimble.AppImage"

    def test_a_broken_apt_source_does_not_stop_the_install(self) -> None:
        ran, appimage = self.install(apt_get='case "$1" in update) exit 100 ;; esac')
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("Could not refresh every package list.", ran.stdout)
        self.assertIn("Nimble 1.2.3 is installed.", ran.stdout)
        self.assertFalse(appimage.exists())

    def test_the_appimage_is_used_when_the_package_cannot_be_installed(self) -> None:
        for commands in ({"apt_get": "exit 100"}, {"apt_get": "exit 0", "sudo": "exit 1"}):
            with self.subTest(commands):
                ran, appimage = self.install(**commands)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertIn("The .deb could not be installed", ran.stdout)
                self.assertTrue(appimage.exists())

    def test_a_working_apt_installs_the_deb(self) -> None:
        ran, appimage = self.install(apt_get="exit 0")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertNotIn("AppImage", ran.stdout)
        self.assertFalse(appimage.exists())


if __name__ == "__main__":
    unittest.main()
