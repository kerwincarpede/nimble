# App icon

Nimble's app icon is **Ink and blue** and its mark moves with **Shuffle**. This folder keeps every option that was drawn, so a colour can be revisited without drawing it again.

Open [index.html](index.html) in a browser to compare the icons, play each motion, and see them in a Dock and as the in-app logo.

The shape never changes: see [the mark](../../standards/design.md#the-mark). Each file in `variants/` is a 1024 px SVG. The `-small` files, for sizes under 100 px, leave out the slot and window buttons. Outline has neither, so it has one file.

## Icons

| Icon | Files | Tile | Main window | Second window | Stray tile | Notes |
| --- | --- | --- | --- | --- | --- | --- |
| Ink | [full](variants/ink.svg), [small](variants/ink-small.svg) | `#2b2d30` to `#0a0b0c` | `#ffffff` | `#7c7f84` | `#ffffff` | Black and white. The tile nearly disappears on a very dark Dock; the rim keeps its edge. |
| Paper | [full](variants/paper.svg), [small](variants/paper-small.svg) | `#ffffff` to `#e6e7e9` | `#111214` | `#a0a3a8` | `#111214` | Ink inverted. Bright in a dark Dock, quiet in a light one. |
| Split | [full](variants/split.svg), [small](variants/split-small.svg) | `#0c0c0d` and `#ffffff` | `#f3f3f2` | `#949494` | `#000000` | Half black, half white, divided at the gap between the windows. |
| Outline | [full](variants/outline.svg) | `#2b2d30` to `#0a0b0c` | `#ffffff` | `#85888d` | `#ffffff` | The macOS menu bar icon on a tile. |
| **Ink and blue** (chosen) | [full](variants/ink-and-blue.svg), [small](variants/ink-and-blue-small.svg) | `#2b2d30` to `#0a0b0c` | `#ffffff` | `#7c7f84` | `#8297ff` | Ink with the stray tile in the dark theme's accent, like the logo inside the app. |
| Ink and amber | [full](variants/ink-and-amber.svg), [small](variants/ink-and-amber-small.svg) | `#2b2d30` to `#0a0b0c` | `#ffffff` | `#7c7f84` | `#f6b032` | Ink with the leader key colour on the stray tile. |
| Amber | [full](variants/amber.svg), [small](variants/amber-small.svg) | `#fbc04a` to `#ee9d12` | `#17140d` | `#8f6716` | `#ffffff` | |
| Vermilion | [full](variants/vermilion.svg), [small](variants/vermilion-small.svg) | `#ff6a45` to `#dc3a17` | `#ffffff` | `#ffb5a0` | `#1a0f0c` | |
| Pine | [full](variants/pine.svg), [small](variants/pine-small.svg) | `#1f5c48` to `#0c3327` | `#f5f1e4` | `#7fa08f` | `#c9ee5a` | |
| Periwinkle | [full](variants/periwinkle.svg), [small](variants/periwinkle-small.svg) | `#6c80f5` to `#3b4fcb` | `#ffffff` | white at 50% | `#f6b032` | The icon before Ink and blue. Not in `index.html`. |

## Motions

| Motion | Length | What it does |
| --- | --- | --- |
| **Shuffle** (chosen) | 2.2 s | The stray tile straightens, the three windows step through two other layouts, then come home and the tile pops back to its tilt. |
| Land | 1.25 s | The stray tile flies into its slot, holds a beat, then pops back to its tilt. The motion before Shuffle. |
| Invert | 1.9 s | The stray tile drops into its slot and the colours flip outward from it, then flip back. |
| Bump | 1.3 s | The stray tile lands hard enough to shove the other two windows, and all three spring back. |
| Draw | 1.4 s | The windows trace their outlines, then fill in, the stray tile last. |

The motions play inside Nimble. The icon in the Dock or taskbar is always still.

To switch icon, copy a variant over `app-icon.svg` and `app-icon-small.svg`, set its colours in `build.py`, and follow the [icon README](../../../src/nimble/src-tauri/icons/source/README.md).
