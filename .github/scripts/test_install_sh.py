from __future__ import annotations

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
TOOLS = ["sh", "awk", "cat", "chmod", "cp", "grep", "head", "jq", "mkdir", "mktemp", "mv", "python3", "rm", "sed", "sort", "tail", "tar"]
NEVER_RUNS = """while [ $# -gt 0 ]; do
  case "$1" in -o) out=$2; shift ;; --retry) shift ;; http*) url=$1 ;; esac
  shift
done
case "$url" in
  *latest.json) cp "$FAKE_MANIFEST" "$out" ;;
  *.AppImage) printf '#!/bin/sh\\necho "libc.so.6: version GLIBC_2.38 not found" >&2\\nexit 1\\n' >"$out" ;;
  *) : >"$out" ;;
esac"""
RECORD = 'printf "%s %s\\n" "${0##*/}" "$*" >>"$HOME/ran"; '


def deb_installed(version: str) -> str:
    return f'case "$*" in *nimble*) echo "installed {version}" ;; esac'


def rpm_installed(version: str) -> str:
    return f'{RECORD}case "$*" in "-q "*) echo {version} ;; esac'


@unittest.skipUnless(sys.platform == "linux", "the script's Linux installs run on Linux")
class InstallScript(unittest.TestCase):
    def install(self, **commands: str | None) -> tuple[subprocess.CompletedProcess[str], Path]:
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
            stub.unlink(missing_ok=True)
            if body is None:
                continue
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

    def test_a_manifest_that_cannot_be_read_says_nimble_was_not_installed(self) -> None:
        ran, _ = self.install(python3="exit 1", jq="exit 1")
        self.assertEqual(ran.returncode, 1)
        self.assertIn("Nimble install failed: could not read the release manifest.", ran.stderr)

    def test_a_working_apt_installs_the_deb(self) -> None:
        ran, appimage = self.install(apt_get="exit 0")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertNotIn("AppImage", ran.stdout)
        self.assertFalse(appimage.exists())

    def ran(self, appimage: Path) -> str:
        record = appimage.parents[2] / "ran"
        return record.read_text() if record.exists() else ""

    def test_a_newer_installed_package_is_kept(self) -> None:
        for commands in (
            {"apt_get": f"{RECORD}exit 100", "dpkg_query": deb_installed("1.10.0")},
            {"dnf": f"{RECORD}exit 0", "rpm": rpm_installed("1.10.0"), "dpkg": None},
            {"zypper": f"{RECORD}exit 0", "rpm": rpm_installed("1.10.0"), "dpkg": None},
            {"sudo": None, "dpkg_query": deb_installed("1.10.0")},
        ):
            with self.subTest(commands):
                ran, appimage = self.install(**commands)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertIn("Nimble 1.10.0 is already installed", ran.stdout)
                self.assertNotIn("Downloading", ran.stdout)
                self.assertNotIn(" install ", self.ran(appimage))
                self.assertFalse(appimage.exists())

    def test_an_older_installed_package_is_updated(self) -> None:
        for commands, expected in (
            ({"apt_get": RECORD, "dpkg_query": deb_installed("1.2.2")}, "apt-get install -y /"),
            ({"dnf": RECORD, "rpm": rpm_installed("1.2.2"), "dpkg": None}, "dnf install -y /"),
        ):
            with self.subTest(expected):
                ran, appimage = self.install(**commands)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertIn(expected, self.ran(appimage))
                self.assertIn("Nimble 1.2.3 is installed.", ran.stdout)

    def test_the_same_version_is_installed_again(self) -> None:
        for commands, expected in (
            ({"apt_get": RECORD, "dpkg_query": deb_installed("1.2.3")}, "apt-get install -y --reinstall /"),
            ({"dnf": RECORD, "rpm": rpm_installed("1.2.3"), "dpkg": None}, "rpm -U --replacepkgs "),
            ({"zypper": RECORD, "rpm": rpm_installed("1.2.3"), "dpkg": None}, "rpm -U --replacepkgs "),
        ):
            with self.subTest(expected):
                ran, appimage = self.install(**commands)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertIn(expected, self.ran(appimage))
                self.assertFalse(appimage.exists())

    def test_a_package_that_cannot_be_updated_gets_no_second_copy(self) -> None:
        for commands in ({"apt_get": "exit 100"}, {"sudo": None}):
            with self.subTest(commands):
                ran, appimage = self.install(dpkg_query=deb_installed("1.2.2"), **commands)
                self.assertEqual(ran.returncode, 1, ran.stdout)
                self.assertIn("Nimble 1.2.2", ran.stderr)
                self.assertFalse(appimage.exists())

    def test_a_removed_package_or_another_rpm_message_is_not_an_installed_copy(self) -> None:
        for commands in (
            {"apt_get": "exit 0", "dpkg_query": 'echo "config-files 9.0.0"'},
            {"dnf": "exit 0", "rpm": 'case "$*" in "-q "*) echo "package nimble is not installed"; exit 1 ;; esac', "dpkg": None},
        ):
            with self.subTest(commands):
                ran, _ = self.install(**commands)
                self.assertEqual(ran.returncode, 0, ran.stderr)
                self.assertIn("Nimble 1.2.3 is installed.", ran.stdout)

    def test_an_appimage_that_cannot_run_is_not_installed(self) -> None:
        ran, appimage = self.install(dnf="exit 1", rpm="exit 1", dpkg=None, curl=NEVER_RUNS)
        self.assertEqual(ran.returncode, 1, ran.stdout)
        self.assertIn("can't run on this system", ran.stderr)
        self.assertIn("GLIBC_2.38", ran.stderr)
        self.assertNotIn("Opening Nimble", ran.stdout)
        home = appimage.parents[2]
        self.assertEqual([path for path in home.rglob("*") if path.is_file()], [])

    def test_an_appimage_that_cannot_run_leaves_the_working_one(self) -> None:
        working = 'mkdir -p "$HOME/.local/bin"; echo working >"$HOME/.local/bin/Nimble.AppImage"\n'
        ran, appimage = self.install(dpkg=None, curl=working + NEVER_RUNS)
        self.assertEqual(ran.returncode, 1, ran.stdout)
        self.assertEqual(appimage.read_text(), "working\n")

    def test_an_appimage_that_runs_only_unpacked_is_still_installed(self) -> None:
        unpacked = NEVER_RUNS.replace("#!/bin/sh\\n", '#!/bin/sh\\n[ "$APPIMAGE_EXTRACT_AND_RUN" != 1 ] || exit 0\\n')
        ran, appimage = self.install(dpkg=None, curl=unpacked)
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertTrue(appimage.exists())


@unittest.skipUnless(sys.platform == "darwin", "macOS reads the manifest with osascript")
class InstallScriptOnMac(unittest.TestCase):
    def install(self, url: str, **commands: str) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            path = root / "bin"
            path.mkdir()
            for tool in ("cat", "cp", "head", "mktemp", "osascript", "rm", "sort"):
                found = next(Path(place) / tool for place in ("/usr/bin", "/bin") if (Path(place) / tool).exists())
                (path / tool).symlink_to(found)
            stubs = {
                "uname": 'case "$1" in -s) echo Darwin ;; -m) echo arm64 ;; esac',
                "python3": 'echo "xcode-select: note: No developer tools were found" >&2; exit 1',
                "tar": "exit 1",
                "curl": 'case "$*" in *latest.json) cp "$FAKE_MANIFEST" "$5" ;; *) exit 22 ;; esac',
                "open": 'echo "opened $*"',
                "defaults": "exit 1",
                **commands,
            }
            for name, body in stubs.items():
                (path / name).write_text(f"#!/bin/sh\n{body}\n")
                (path / name).chmod(0o755)
            manifest = root / "manifest.json"
            manifest.write_text(json.dumps({"version": "1.2.3", "platforms": {"darwin-aarch64-app": {"url": url}}}))
            env = {"PATH": str(path), "HOME": folder, "FAKE_MANIFEST": str(manifest), "TMPDIR": folder}
            return subprocess.run(["/bin/sh", str(SCRIPT)], env=env, capture_output=True, text=True, timeout=60)

    def test_a_mac_without_jq_or_developer_tools_reads_the_manifest(self) -> None:
        url = "https://example.invalid/nimble.app.tar.gz"
        ran = self.install(url)
        self.assertNotIn("xcode-select", ran.stderr)
        self.assertIn("Downloading Nimble 1.2.3", ran.stdout)
        self.assertIn(f"could not download {url}", ran.stderr)

    def test_a_newer_installed_app_is_kept(self) -> None:
        ran = self.install("https://example.invalid/nimble.app.tar.gz", defaults="echo 1.10.0")
        self.assertEqual(ran.returncode, 0, ran.stderr)
        self.assertIn("Nimble 1.10.0 is already installed", ran.stdout)
        self.assertNotIn("Downloading", ran.stdout)
        self.assertIn("opened /Applications/Nimble.app", ran.stdout)


if __name__ == "__main__":
    unittest.main()
