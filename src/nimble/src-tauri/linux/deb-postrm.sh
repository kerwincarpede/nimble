#!/bin/sh
# Lets systemd forget the removed unit file. Upgrades keep it.
set -e
case "$1" in
remove | purge)
	if [ -d /run/systemd/system ]; then
		rm -f /etc/systemd/system/multi-user.target.wants/nimble-keyd.service
		systemctl daemon-reload >/dev/null 2>&1 || true
		systemctl reset-failed nimble-keyd.service >/dev/null 2>&1 || true
	fi
	;;
esac
exit 0
