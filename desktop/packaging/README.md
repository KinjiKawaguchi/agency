# Desktop packaging files

What the release builds put around the `agency-desktop` binary (`docs/releasing.md`):

| File | Used by |
|---|---|
| `agency-desktop.desktop` | Linux packages: the menu entry. `Exec` and `Icon` name the binary; `StartupWMClass` matches the window's app id. |
| `agency-desktop.svg`, `agency-desktop-256.png` | Linux packages: the icon at any size and at 256 pixels. |
| `agency-desktop.ico` | Windows installer: the Start menu entry and the setup's icon (16 to 256 pixels). |

The icon is the web app's mark (`web/public/icons/seal.svg`), copied unchanged; CI fails when the two differ. The PNG and the icon file are made from it with ImageMagick:

```sh
convert -background none -density 384 agency-desktop.svg -resize 256x256 PNG32:agency-desktop-256.png
convert -background none -density 768 agency-desktop.svg -resize 512x512 PNG32:/tmp/agency-512.png
convert /tmp/agency-512.png -define icon:auto-resize=256,128,64,48,32,24,16 agency-desktop.ico
```

## Linux run-time libraries

The Debian package names these packages in its `Depends`, with `libc6` at the version the binary was linked against. The names are Ubuntu 24.04's, where the release is built (`libasound2t64` is `libasound2` on Debian 12, which would need a build of its own). `ci/check_depends.py` fails CI when the binary links a library whose package is missing here. GPUI opens Vulkan and the Wayland and X11 keyboard libraries at run time, which no link-time check sees: the release workflow's start in a clean system catches those.

<!-- Depends: libasound2t64, libgcc-s1, libfontconfig1, libfreetype6, libvulkan1, libwayland-client0, libx11-6, libx11-xcb1, libxcb1, libxkbcommon0, libxkbcommon-x11-0 -->
