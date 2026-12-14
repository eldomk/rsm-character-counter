# Assets

- `icon.svg` / `icon.png` (512×512, rendered from the SVG): app icon. The document and
  "123" shapes are [Material Symbols](https://github.com/google/material-design-icons)
  Rounded (`description` filled, `123`), Apache License 2.0, © Google. Colors are the app's
  M3 theme (primary `#4c51bf`, tertiary container `#ffd8ee` / `#5e3c53`).
  Re-render the PNG with: `rsvg-convert -w 512 -h 512 assets/icon.svg -o assets/icon.png`
- `icon-macos.svg` / `icon.icns`: the macOS app icon, the same design on Apple's icon grid
  (824×824 rounded square in a 1024×1024 canvas, with the standard drop shadow). macOS 26
  shows icons of any other shape on a plain rounded tile. The `.icns` holds the SVG
  rendered at 16–1024 px (`rsvg-convert -w N -h N`), packed with Pillow.
