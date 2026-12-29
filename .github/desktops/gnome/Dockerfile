FROM ubuntu:26.04
# Ubuntu 26.04 ships GNOME Shell 50.1, the release whose top window group
# fault the extension works around. The snapshot keeps it at 50.1. When the
# snapshot service is too slow, the packages come from the archive, and the
# version check still stops anything but 50.1.
ARG SNAPSHOT_LIMIT=300
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
  && packages="gnome-shell xwayland dbus dbus-daemon python3-gi python3-dbusmock gir1.2-gtk-4.0 libglib2.0-bin nodejs \
    libwebkit2gtk-4.1-0 libgtk-layer-shell0 libgtk-3-bin libayatana-appindicator3-1 librsvg2-common \
    libgl1-mesa-dri libegl1 libgles2 fonts-dejavu-core procps" \
  && snapshot="--snapshot 20261210T000000Z" \
  && if ! timeout "$SNAPSHOT_LIMIT" sh -c "apt-get update $snapshot \
      && apt-get install -y --no-install-recommends --download-only $snapshot $packages"; then \
    echo "The Ubuntu snapshot is too slow; installing from the archive." >&2; \
    snapshot=""; apt-get update; \
  fi \
  && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends $snapshot $packages \
  && rm -rf /var/lib/apt/lists/* \
  && mkdir -p -m 1777 /tmp/.X11-unix \
  && gnome-shell --version | grep -q '^GNOME Shell 50\.1$'
