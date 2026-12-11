FROM ubuntu:26.04
RUN apt-get update && apt-get install -y --no-install-recommends \
    kwin-wayland breeze dbus nodejs xvfb x11-utils xdotool imagemagick libkscreen-bin qt6-wayland libcap2-bin \
    libwebkit2gtk-4.1-0 libgtk-layer-shell0 libgtk-3-bin libayatana-appindicator3-1 librsvg2-common \
    libgl1-mesa-dri libegl1 libgles2 fonts-dejavu-core procps \
  && rm -rf /var/lib/apt/lists/*
# A container cannot grant the scheduling priority this file asks for.
RUN setcap -r /usr/bin/kwin_wayland && mkdir -m 1777 /tmp/.X11-unix
