#!/bin/sh
# Stops and disables Nimble's keyboard helper when the package is erased
# ($1 is 0), not when it is upgraded ($1 is 1 or more).
if [ "$1" -eq 0 ] && [ -d /run/systemd/system ]; then
	systemctl disable --now nimble-keyd.service >/dev/null 2>&1 || true
fi
exit 0
