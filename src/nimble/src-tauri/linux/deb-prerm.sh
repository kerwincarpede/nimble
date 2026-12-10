#!/bin/sh
# Stops and disables Nimble's keyboard helper when the package is removed, so
# it can't keep the keyboard grabbed from a deleted binary. An upgrade leaves
# it running; the new Nimble restarts it.
set -e
case "$1" in
remove | purge | deconfigure)
	if [ -d /run/systemd/system ]; then
		systemctl disable --now nimble-keyd.service >/dev/null 2>&1 || true
	fi
	;;
esac
exit 0
