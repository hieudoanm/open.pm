# Assets

Brand sources, generated rasters and product imagery for OpenPM.

## Layout

```text
assets/
├── branding/
│   ├── svg/   # canonical editable SVG masters
│   └── png/   # generated PNG rasters; do not edit by hand
├── screenshoots/
│   ├── app/       # numbered 1600x900 application captures
│   └── landing/   # numbered 1600x900 landing/docs captures
├── svg-to-png.sh   # render branding SVG masters to PNG
└── sync-assets.sh  # copy generated brand assets into both Next.js packages
```

## Brand masters

| SVG           | Purpose                                       |
| ------------- | --------------------------------------------- |
| `logo.svg`    | Primary 512×512 rounded-square workspace mark |
| `favicon.svg` | Browser favicon master                        |
| `og.svg`      | 1200×630 social/Open Graph card               |
| `square.svg`  | 1080×1080 square social/profile card          |

The mark is the OpenPM kanban grid: a dark rounded-square tile, three white work
cells and one blue active cell. Keep it flat, geometric and high contrast. Do
not add gradients, shadows or decorative effects.

Brand colors:

| Color      | Hex       | Use                                  |
| ---------- | --------- | ------------------------------------ |
| Ink        | `#111827` | Primary tile, heading text           |
| White      | `#ffffff` | Mark cells and light surfaces        |
| Blue       | `#60a5fa` | Active cell on the dark tile         |
| Deep blue  | `#2563eb` | Small accent text/rules on light art |
| Canvas     | `#f8fafc` | Social-card background               |
| Muted ink  | `#4b5563` | Secondary social-card text           |
| Subtle ink | `#6b7280` | Header/footer metadata               |

## Regenerate

```bash
make assets
```

Equivalent steps:

```bash
./assets/svg-to-png.sh
./assets/sync-assets.sh
```

`svg-to-png.sh` requires `rsvg-convert` (`brew install librsvg` on macOS or
`sudo apt-get install librsvg2-bin` on Debian). `sync-assets.sh` additionally
uses ImageMagick (`magick`) when available to generate `favicon.ico` and
`apple-touch-icon.png`.

The sync step writes browser icons, touch icons, logo SVGs and Open Graph PNGs
into `packages/apps/cross/tauri/public/` and `packages/landing/public/`. It also refreshes
`packages/landing/src/app/icon.svg`, which Next.js uses as the landing site's
metadata icon.

Commit regenerated PNGs together with the SVG master that produced them.
