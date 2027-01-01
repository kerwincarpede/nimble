#!/bin/sh
# Installs the latest Nimble on macOS or Linux, then opens it.
#
#   curl -fsSL https://kerwincarpede.github.io/nimble/install.sh | sh
#
# It reads the newest release's latest.json (the same manifest the in-app
# updater uses) and takes the package for this machine from it:
#
#   macOS  the .app.tar.gz, unpacked into /Applications (Apple silicon only).
#   Linux  the .deb with apt, or the .rpm with dnf or zypper (through sudo
#          unless run as root); otherwise, or when that fails, the AppImage
#          in ~/.local/bin with an app menu entry.
#
# It never replaces a newer Nimble, such as one from the Edge channel, with an
# older one. It can't tell the version of an AppImage, so it replaces that.
#
# On macOS and with the AppImage, it then runs `nimble install-cli`, which
# links the nimble command into ~/.local/bin and adds that folder to PATH in
# your shell's startup file. A .deb or .rpm puts it in /usr/bin already.
#
# Needs curl and tar, and on Linux jq or python3. The script is wrapped in main(), so a
# download cut short runs nothing.

set -eu

MANIFEST_URL="https://github.com/kerwincarpede/nimble/releases/latest/download/latest.json"
RELEASES_URL="https://github.com/kerwincarpede/nimble/releases/latest"
ICON_URL="https://raw.githubusercontent.com/kerwincarpede/nimble/main/src/nimble/src-tauri/icons/128x128.png"
APP_ID="com.kerwincarpede.nimble"

usage() {
  cat <<'EOF'
Install the latest Nimble on macOS or Linux, then open it.

Usage:
  curl -fsSL https://kerwincarpede.github.io/nimble/install.sh | sh
  sh install.sh [--help]

macOS: installs Nimble.app into /Applications (Apple silicon only).
Linux: installs the .deb (apt) or .rpm (dnf, zypper), using sudo when not
       root; otherwise, or when that fails, installs the AppImage into
       ~/.local/bin and adds Nimble to the app menu.

Needs curl and tar, and on Linux jq or python3.
EOF
}

say() { printf '%s\n' "$*"; }
fail() {
  printf 'Nimble install failed: %s\n' "$*" >&2
  exit 1
}
has() { command -v "$1" >/dev/null 2>&1; }

# The latest.json field `.platforms[KEY].url`, or `.version` without a KEY.
# Prints nothing when the field is absent. Every Mac has osascript, but its
# python3 may only be a stand-in that asks to install the developer tools.
manifest_field() {
  if has jq; then
    jq -r --arg key "$1" '(if $key == "" then .version else .platforms[$key].url end) // empty' "$MANIFEST"
  elif [ "$os" = darwin ]; then
    osascript -l JavaScript - "$MANIFEST" "$1" <<'EOF'
ObjC.import("Foundation");
function run([path, key]) {
  const text = $.NSString.stringWithContentsOfFileEncodingError(path, $.NSUTF8StringEncoding, null);
  const manifest = JSON.parse(text.js);
  return (key ? ((manifest.platforms || {})[key] || {}).url : manifest.version) || "";
}
EOF
  else
    python3 - "$MANIFEST" "$1" <<'EOF'
import json, sys
with open(sys.argv[1]) as f:
    manifest = json.load(f)
key = sys.argv[2]
entry = (manifest.get("platforms", {}).get(key) or {}) if key else manifest
print(entry.get("url" if key else "version", ""))
EOF
  fi || fail "could not read the release manifest."
}

platform_url() { manifest_field "$1"; }

manifest_version() { manifest_field ""; }

download() {
  curl -fsSL --retry 3 -o "$2" "$1" || fail "could not download $1"
}

# Runs a command as root: directly when already root, otherwise with sudo.
as_root() {
  if [ "$(id -u)" -eq 0 ]; then
    "$@"
  else
    sudo "$@"
  fi
}

can_be_root() {
  [ "$(id -u)" -eq 0 ] || has sudo
}

has_display() {
  [ -n "${DISPLAY:-}" ] || [ -n "${WAYLAND_DISPLAY:-}" ]
}

# Puts the nimble command on PATH with the installed app's install-cli.
install_cli() {
  if [ "$(id -u)" -eq 0 ]; then
    return
  fi
  "$1" install-cli ||
    say "Could not set up the nimble command. Run \"$1\" install-cli to try again."
}

# Starts Nimble in the background for the desktop user, when there is one.
launch() {
  if [ "$(id -u)" -eq 0 ] || ! has_display; then
    say "Open Nimble from your app menu."
    return
  fi
  say "Opening Nimble..."
  nohup "$1" >/dev/null 2>&1 &
}

# Whether version $1 is newer than version $2.
is_newer() {
  [ "$1" != "$2" ] &&
    [ "$(printf '%s\n%s\n' "$1" "$2" | sort -rV | head -n 1)" = "$1" ]
}

say_kept() {
  say "Nimble $1 is already installed, and it is newer than the latest Stable version ($version). Nothing was changed."
}

# Prints the version of the installed .deb or .rpm, if there is one.
installed_package() {
  found=$(dpkg-query -W -f='${db:Status-Status} ${Version}' nimble 2>/dev/null) || found=""
  case "$found" in
    "installed "*) printf '%s\n' "${found#installed }" ;;
    *) found=$(rpm -q --qf '%{VERSION}\n' nimble 2>/dev/null) && printf '%s\n' "$found" ;;
  esac
}

detect_arch() {
  case "$(uname -m)" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) fail "Nimble has no build for $(uname -m) processors." ;;
  esac
  # A shell running under Rosetta reports x86_64 on Apple silicon.
  if [ "$os" = darwin ] && [ "$arch" = x86_64 ] &&
    [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then
    arch=aarch64
  fi
}

no_build() {
  fail "the latest release ($version) has no $1 for this computer ($os-$arch).
See $RELEASES_URL for the downloads it does have."
}

install_macos() {
  # Nimble ships no Intel build for macOS.
  [ "$arch" = aarch64 ] ||
    fail "Nimble for macOS needs Apple silicon (M1 or later); this Mac has an Intel processor."
  url=$(platform_url "darwin-$arch-app")
  [ -n "$url" ] || no_build "macOS app"

  dest="/Applications/Nimble.app"
  installed=$(defaults read "$dest/Contents/Info" CFBundleShortVersionString 2>/dev/null) || installed=""
  if [ -n "$installed" ] && is_newer "$installed" "$version"; then
    say_kept "$installed"
    open "$dest"
    return
  fi

  say "Downloading Nimble $version for macOS..."
  download "$url" "$tmp/Nimble.app.tar.gz"
  mkdir "$tmp/app"
  tar -xzf "$tmp/Nimble.app.tar.gz" -C "$tmp/app"
  app=$(find "$tmp/app" -maxdepth 1 -name '*.app' | head -n 1)
  [ -n "$app" ] || fail "the download has no .app in it."

  run=""
  if [ ! -w /Applications ] || { [ -e "$dest" ] && [ ! -w "$dest" ]; }; then
    say "/Applications is not writable by you, so this step uses sudo."
    run=sudo
  fi

  # Quit a running copy before replacing it.
  if pgrep -f "$dest/Contents/MacOS/" >/dev/null 2>&1; then
    say "Quitting the running Nimble..."
    osascript -e "tell application id \"$APP_ID\" to quit" >/dev/null 2>&1 || true
    sleep 2
  fi

  say "Installing into $dest..."
  $run rm -rf "$dest"
  $run mv "$app" "$dest"
  # curl leaves no quarantine flag, but clear any so Gatekeeper never asks.
  $run xattr -dr com.apple.quarantine "$dest" 2>/dev/null || true

  install_cli "$dest/Contents/MacOS/nimble"
  say "Nimble $version is installed. Opening it..."
  open "$dest"
}

# Sets kind and url to the native package to install: the .deb where apt is,
# the .rpm where dnf or zypper is. Leaves kind empty when there is no package
# manager, no way to become root, or no such package for this machine.
pick_linux_native() {
  kind=""
  url=""
  can_be_root || return 0
  if has apt-get && has dpkg; then
    kind=deb
  elif has dnf || has zypper; then
    kind=rpm
  else
    return 0
  fi
  url=$(platform_url "linux-$arch-$kind")
  [ -n "$url" ] || kind=""
}

# .deb with apt, or .rpm with dnf or zypper, as chosen by pick_linux_native.
# Returns 1 when the package manager or sudo refuses, so main() can use the
# AppImage. `set -e` is off in here because main() tests the result.
# apt, dnf and zypper skip a version that is already installed, so that one is
# put back in a way that replaces its files.
install_linux_native() {
  say "Downloading Nimble $version (.$kind)..."
  pkg="$tmp/nimble.$kind"
  download "$url" "$pkg"
  # apt reads local packages as its unprivileged _apt user.
  chmod 755 "$tmp"
  chmod 644 "$pkg"

  [ "$(id -u)" -eq 0 ] || say "Installing the package needs sudo."
  case "$kind" in
    deb)
      # Refresh the package lists first: the .deb needs libraries (WebKitGTK,
      # GTK) that a missing or stale index cannot find.
      as_root apt-get update ||
        say "Could not refresh every package list. Trying the install anyway."
      if [ "$installed" = "$version" ]; then
        as_root apt-get install -y --reinstall "$pkg" || return 1
      else
        as_root apt-get install -y "$pkg" || return 1
      fi
      bin=$(dpkg-deb -c "$pkg" | awk '{print $NF}' | sed -n 's|^\./usr/bin/|/usr/bin/|p' | head -n 1)
      ;;
    rpm)
      # The .rpm is not GPG-signed; its download is verified by HTTPS.
      if [ "$installed" = "$version" ]; then
        as_root rpm -U --replacepkgs --nosignature "$pkg" || return 1
      elif has dnf; then
        as_root dnf install -y "$pkg" || return 1
      else
        as_root zypper --non-interactive install --allow-unsigned-rpm "$pkg" || return 1
      fi
      bin=$(rpm -qlp "$pkg" 2>/dev/null | grep '^/usr/bin/' | head -n 1 || true)
      ;;
  esac

  say "Nimble $version is installed."
  launch "${bin:-/usr/bin/nimble}"
}

# Fails when the AppImage $1 can't start, such as where glibc is too old, and
# leaves the reason in $why. Where AppImages can't be mounted, it unpacks.
can_run() {
  "$1" help >/dev/null 2>&1 ||
    why=$(APPIMAGE_EXTRACT_AND_RUN=1 "$1" help 2>&1 >/dev/null)
}

install_linux_appimage() {
  url=$(platform_url "linux-$arch-appimage")
  [ -n "$url" ] || no_build "Linux package"

  bin_dir="$HOME/.local/bin"
  apps_dir="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
  icon_dir="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/128x128/apps"
  appimage="$bin_dir/Nimble.AppImage"

  say "Downloading Nimble $version (AppImage)..."
  download "$url" "$tmp/Nimble.AppImage"
  chmod 755 "$tmp/Nimble.AppImage"
  mkdir -p "$bin_dir"
  # Tried in the folder it stays in, because programs in /tmp may not run.
  new="$bin_dir/.Nimble.AppImage.new"
  mv -f "$tmp/Nimble.AppImage" "$new"
  if ! can_run "$new"; then
    fail "Nimble $version can't run on this system, so it was not installed.
$(printf '%s\n' "$why" | tail -n 1)
See https://kerwincarpede.github.io/nimble/install/ for the systems it runs on."
  fi
  mkdir -p "$apps_dir" "$icon_dir"
  # A new file in its place, so a running copy keeps working until it quits.
  mv -f "$new" "$appimage"

  # The icon is cosmetic; a failed download leaves the menu's default.
  curl -fsSL -o "$icon_dir/nimble.png" "$ICON_URL" 2>/dev/null ||
    say "Could not download the icon; the app menu shows a default one."

  cat >"$apps_dir/nimble.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Nimble
Comment=A cross-platform workspace and profile manager
Exec="$appimage"
Icon=nimble
Terminal=false
Categories=Utility;
EOF
  if has update-desktop-database; then
    update-desktop-database "$apps_dir" >/dev/null 2>&1 || true
  fi

  install_cli "$appimage"
  say "Nimble $version is installed at $appimage."
  launch "$appimage"
}

main() {
  case "${1:-}" in
    "") ;;
    -h | --help)
      usage
      return 0
      ;;
    *)
      usage >&2
      fail "unknown option: $1"
      ;;
  esac

  case "$(uname -s)" in
    Darwin) os=darwin ;;
    Linux) os=linux ;;
    *) fail "this installer is for macOS and Linux. Download Nimble for $(uname -s) from $RELEASES_URL." ;;
  esac
  detect_arch

  has curl || fail "curl is required."
  has tar || fail "tar is required."
  [ "$os" = darwin ] || has jq || has python3 ||
    fail "jq or python3 is required to read the release manifest."

  tmp=$(mktemp -d 2>/dev/null || mktemp -d -t nimble)
  new=""
  trap 'rm -rf "$tmp" ${new:+"$new"}' EXIT
  trap 'exit 130' INT TERM

  MANIFEST="$tmp/latest.json"
  download "$MANIFEST_URL" "$MANIFEST"
  version=$(manifest_version)
  [ -n "$version" ] || fail "the release manifest has no version."

  if [ "$os" = darwin ]; then
    install_macos
  else
    installed=$(installed_package) || installed=""
    if [ -n "$installed" ] && is_newer "$installed" "$version"; then
      say_kept "$installed"
      launch /usr/bin/nimble
      return 0
    fi
    pick_linux_native
    if [ -n "$kind" ]; then
      if install_linux_native; then
        return 0
      fi
      [ -n "$installed" ] ||
        say "The .$kind could not be installed, so Nimble uses the AppImage instead."
    fi
    # An AppImage beside the package would be a second copy.
    [ -z "$installed" ] ||
      fail "could not replace the installed package, Nimble $installed, with $version.
That needs your package manager and sudo."
    install_linux_appimage
  fi
}

main "$@"
