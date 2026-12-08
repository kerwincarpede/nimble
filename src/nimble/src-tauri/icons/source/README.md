# App icon source

Every file in `../` is generated from the SVGs here: Nimble's mark (three windows, the last one tilted above its slot) on a rounded black tile. `app-icon.svg` is the full icon; `app-icon-small.svg` leaves out the slot and window buttons, which blur at small sizes. See [design.md](../../../../../docs/standards/design.md#the-mark) for the mark itself, and [docs/design/app-icon](../../../../../docs/design/app-icon/README.md) for the other colours.

On a Mac with `rsvg-convert`, rebuild everything from `src/nimble/`:

```sh
python3 src-tauri/icons/source/build.py
```

It writes the files in `../`, the favicon in `public/icon.png`, and the docs site's logo and favicon.

- **Small sizes** are not scaled down. `build.py` draws 16, 24, 32 and 48 px for Windows and Linux, and 64 px for macOS, with the windows on whole pixels. If you change the icon's colours, change them there too.
- **`icon.icns`** uses Apple's tile size, 824 px in a 1024 px canvas. It has no 16 or 32 px images, because macOS 26 and later put those on a grey plate.
- **`icon.ico`** starts with the 32 px image, which Tauri uses for the window and tray.

`tray-icon.svg` is the macOS menu bar icon: the small mark alone, in black outline with the stray tile filled, which macOS tints as a template image. Keep it at exactly 44 × 44 px: macOS draws a tray image at one point per pixel, capped at 22 pt tall, so 44 px lands one-to-one on a Retina display. Any other size gets resampled and blurs. The mark fills about 33 px of it, leaving the same margin as other menu bar icons. From `src/nimble/src-tauri/icons/`, render it with:

```sh
rsvg-convert -w 44 -h 44 source/tray-icon.svg -o tray-icon.png
```
