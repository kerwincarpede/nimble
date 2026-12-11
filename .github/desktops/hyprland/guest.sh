#!/bin/bash
# The first and only process of the virtual machine: it mounts the checkout,
# runs the desktop suite in Hyprland and powers off.
export PATH=/usr/bin LANG=C.UTF-8
mountpoint -q /proc || mount -t proc proc /proc
mountpoint -q /sys || mount -t sysfs sys /sys
mountpoint -q /dev || mount -t devtmpfs dev /dev
mkdir -p /dev/pts /dev/shm /job
mount -t devpts pts /dev/pts
mount -t tmpfs shm /dev/shm
mount -t tmpfs run /run
mount -t tmpfs -o mode=1777 tmp /tmp
share() {
  mkdir -p "$2"
  mount -t 9p -o "trans=virtio,version=9p2000.L,msize=512000,$3" "$1" "$2"
}
share job /job rw
. /job/settings
share tree "$TREE" ro,cache=loose
share report "$TREE/.playwright-mcp" rw
/usr/lib/systemd/systemd-udevd --daemon
udevadm trigger --action=add
udevadm settle --timeout 20
seatd -g seat > /dev/null 2>&1 &
# The checkout belongs to the person running this, so the suite runs as them.
usermod --uid "$(stat -c %u "$TREE")" tester
chown -R tester /home/tester
cat > /tmp/suite <<SUITE
cd "$TREE/src/nimble"
export HOME=/home/tester LANG=$LANG LIBSEAT_BACKEND=seatd LIBGL_ALWAYS_SOFTWARE=1
export NIMBLE_DESKTOP_SESSION=hyprland NIMBLE_DESKTOP_TESTS_BINARY="$BINARY"
exec node scripts/test-desktop.mjs $FILTER
SUITE
su tester -s /bin/bash -c 'bash /tmp/suite'
echo $? > /job/exit
sync
echo o > /proc/sysrq-trigger
sleep 10
