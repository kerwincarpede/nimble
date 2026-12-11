# A virtual machine with Hyprland, which needs a graphics device even without
# a screen. Packages come from one day of the Arch archive, so a new release
# there never changes a result here. Move the date to test a newer Hyprland.
FROM archlinux:base AS guest
ARG ARCHIVE=2026/12/10
RUN echo "Server=https://archive.archlinux.org/repos/$ARCHIVE/\$repo/os/\$arch" > /etc/pacman.d/mirrorlist \
  && pacman -Syyuu --noconfirm --needed hyprland webkit2gtk-4.1 gtk-layer-shell libayatana-appindicator \
    mesa grim wtype nodejs dbus ttf-dejavu procps-ng seatd linux mkinitcpio \
  && rm -rf /var/cache/pacman/pkg/*
RUN sed -i 's/^MODULES=.*/MODULES=(virtio_pci virtio_blk virtio_gpu virtio_input 9p 9pnet_virtio ext4)/; s/^HOOKS=.*/HOOKS=(base udev modconf block filesystems)/' /etc/mkinitcpio.conf \
  && kernel=$(ls /usr/lib/modules | head -1) \
  && mkinitcpio -k "$kernel" -g /boot/initrd.img && cp "/usr/lib/modules/$kernel/vmlinuz" /boot/vmlinuz
RUN useradd --create-home --groups seat,video,render,input tester
COPY guest.sh /nimble-init
RUN chmod 755 /nimble-init

FROM ubuntu:26.04
RUN apt-get update && apt-get install -y --no-install-recommends qemu-system-x86 e2fsprogs && rm -rf /var/lib/apt/lists/*
COPY --from=guest / /guest
RUN cp /guest/boot/vmlinuz /guest/boot/initrd.img / && chmod 644 /vmlinuz /initrd.img \
  && truncate -s 8G /disk.img && mke2fs -q -t ext4 -d /guest /disk.img && rm -rf /guest
