#!/bin/sh
# Lets systemd forget the erased unit file. Upgrades keep it.
if [ "$1" -eq 0 ] && [ -d /run/systemd/system ]; then
	rm -f /etc/systemd/system/multi-user.target.wants/nimble-keyd.service
	systemctl daemon-reload >/dev/null 2>&1 || true
	systemctl reset-failed nimble-keyd.service >/dev/null 2>&1 || true
fi
exit 0
