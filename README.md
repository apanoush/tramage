# Halftone

Convert an image or a 3D OBJ mesh into a vector halftone SVG.

Halftone reproduces a picture as a pattern of dots, lines or dither cells. This
project turns that pattern into **vector** output (SVG), so the result scales
without pixelation and can be edited, printed or plotted.

## Features

- **Image input**: PNG, JPEG, WebP, BMP, TIFF, PPM, GIF (whatever the `image`
  crate decodes).
- **3D input**: Wavefront OBJ, rendered with a built-in software rasterizer.
  The GUI lets you rotate the model with the mouse.
- **Pattern families**: *Dots* covers amplitude-modulated dots on a rotatable
  screen (circle, square, diamond, ellipse, cross), parallel lines and
  crosshatch. *Palette* covers ordered (Bayer), Floyd-Steinberg, Riemersma and
  Atkinson dithering on a cell grid, with the mono/CMYK inks or quantized to a
  fixed palette (Game Boy, CGA, PICO-8, black and white) or one derived from
  the image. *Glyph* renders ASCII-art glyphs as vector outlines from a bundled
  font, with 2:1 cells and a print-direction ramp.
- **Color**: single-ink mono, four-layer CMYK at the classic screen angles
  (cyan 15, magenta 75, yellow 0, black 45 degrees), or a fixed output palette.
- **Tone controls**: brightness, contrast, gamma and inversion.
- **Presets**: shipped with the app, editable in `presets.toml`, and copyable
  with `halftone init`.
- **Output**: SVG by default; PNG and JPEG when the output path ends in
  `.png`, `.jpg` or `.jpeg`.

## Workspace

| Crate | Role |
| --- | --- |
| `crates/halftone-core` | The engine: sources, halftone algorithms, SVG writer, pipeline |
| `crates/halftone-cli` | `halftone`, the command line interface |
| `crates/halftone-gui` | `halftone-gui`, the iced desktop interface |

See `docs/index.md` for the documentation index and `docs/architecture.md` for the
design.

The bundled JetBrains Mono Bold font used by Glyph mode is licensed under the
SIL Open Font License 1.1; see
`crates/halftone-core/assets/JetBrainsMono-OFL.txt`.

## Build

```sh
cargo build --release
```

Binaries are written to `target/release/halftone` and
`target/release/halftone-gui`.

## Platforms

Halftone runs on Linux, Windows and macOS. The engine and CLI have no platform
specific code; the GUI uses iced, which renders with wgpu (Vulkan, Metal or
DirectX 12) and falls back to the tiny-skia software renderer when no GPU
adapter is available.

| | Status |
| --- | --- |
| Linux | Built and run locally, and covered by CI. Config and presets at `$XDG_CONFIG_HOME/halftone/`. |
| Windows | Covered by CI. Config and presets at `%APPDATA%\halftone\config\`. |
| macOS | Covered by CI. Config and presets at `~/Library/Application Support/halftone/`. |

Requirements:

- Rust 1.85 or newer (the workspace uses the 2024 edition).
- Windows: the MSVC toolchain.
- macOS: the Xcode Command Line Tools.
- Linux: a desktop session for the GUI. File dialogs use the XDG desktop
  portal, so an `xdg-desktop-portal` service must be running (it is present on
  GNOME and KDE by default).

Continuous integration builds, lints, and tests the workspace on all three
operating systems.

## Command line

Convert an image:

```sh
halftone image photo.png -o photo.svg --preset classic
```

Convert a mesh and choose a viewing angle:

```sh
halftone mesh model.obj -o model.svg --preset engraving --rot 25,35,0 --width 800 --height 800
```

Override any setting on top of a preset:

```sh
halftone image photo.png --style circle --cell-size 5 --angle 30 --color-mode cmyk
```

Quantize to a fixed palette and export a PNG:

```sh
halftone image photo.png -o photo.png --preset gameboy --color-set pico8 --cell-size 3
```

PNG and JPEG are selected by the output extension (`.png`, `.jpg`, `.jpeg`);
anything else writes SVG.

Manage presets:

```sh
halftone preset list
halftone preset show newsprint
halftone preset check
halftone preset save bold --preset classic --cell-size 8 --contrast 1.3
halftone preset save house --preset classic --project
```

Write a project baseline when starting a repository:

```sh
halftone init            # defaults/config.toml and defaults/presets.toml
halftone init --force    # replace an existing baseline
```

Run `halftone --help` or `halftone image --help` for the full flag list.

## Desktop interface

```sh
cargo run -p halftone-gui
# start with an image already loaded
cargo run -p halftone-gui -- --open photo.png
```

Without `--open`, the GUI starts empty and the Open image and Open mesh buttons load a source. The left panel holds the settings for the current pattern family; controls that do not affect it are hidden. Every slider has a text box next to it, so values can be typed exactly. The preview first shows a fast 720 px approximation, then replaces it with the exact export SVG rendered at the same size; the footer marks the fast image with `Fast preview`. With an image loaded, scroll over the preview to zoom (up to 8x) and drag to pan. With an OBJ loaded, drag rotates the model instead. `Export SVG` first opens a small dialog with an optional 0-margin tight crop for that export, then writes the full-resolution result. Loading, preview rendering and export run in the background: the footer shows Loading..., Rendering preview..., Rendering exact preview... or Exporting SVG... while they work, and a parameter changed during a render supersedes the result that finishes later.

## Configuration

Program settings and presets are separate files. From lowest to highest
precedence:

1. Built-in presets, compiled into the tool.
2. Project defaults in `./defaults/`: `config.toml` and `presets.toml`.
3. User settings:
   - Linux: `$XDG_CONFIG_HOME/halftone/`, usually `~/.config/halftone/`
   - macOS: `~/Library/Application Support/halftone/`
   - Windows: `%APPDATA%\halftone\config\`
4. Explicit `--config PATH` and `--presets PATH`.

Later layers win, so personal settings override the project defaults. Run
`halftone init` to write a `defaults/` baseline from the built-ins; use
`--force` to replace an existing one. A preset is a patch over the built-in
defaults, so it only lists what differs:

```toml
# defaults/presets.toml
[presets.blueprint]
style = "lines"
cell_size = 5.0
angle = 0.0
foreground = "#1b4f9c"
```

The family is implied by `style` and is not stored. The Palette family's output
palette is `color_set` (`ink`, `mono`, `game-boy`, `cga`, `pico8`, `auto`). The
old `palette` key is not accepted; `halftone preset check` reports stale keys
and fields ignored by the preset's family.

Program settings live in `config.toml`:

```toml
# defaults/config.toml
default_preset = "classic"

[gui]
theme = "dark"
```

The GUI theme defaults to the neutral `dark`. Other built-in iced themes are
accepted (`light`, `tokyo-night`, `nord`, `dracula`, the Solarized, Gruvbox and
Catppuccin families, Kanagawa, Moonfly, Nightfly, Oxocarbon and Ferra). A
neutral dark surround avoids colour shifts when judging the preview; an unknown
name warns and keeps the previous theme.

`cell_size` is in pixels at the 720 px reference long side. Canvases larger than that scale the cell up automatically, so a preset keeps the same number of dots across the image instead of turning into a finer pattern. See [decisions/0005](docs/decisions/0005-reference-scaled-cell-size.md).

Set `crop = true` (optionally with `crop_margin = 8.0`) on a preset to trim the canvas to the ink bounding box. Canvas Width/Height describe the pre-crop canvas, and the crop happens after halftoning, so the pattern is unchanged. See [decisions/0006](docs/decisions/0006-ink-bounding-box-crop.md).

Colors are hex strings (`#rrggbb` or `#rrggbbaa`, and `none` for transparent).

- `halftone init [--force] [--dir defaults]` writes a project baseline.
- `halftone preset path` prints all locations and the save target.
- `halftone preset save NAME` writes to the user `presets.toml`; add
  `--project` to write to `./defaults/presets.toml`.
- `halftone preset check` reports unknown keys and keys ignored by the family.
- `--config PATH` and `--presets PATH` replace the user and project layers for
  that category. A missing explicit file is an error.

## Development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI (`.github/workflows/ci.yml`) runs these and a build of both binaries on
Linux, Windows and macOS for every push and pull request.

## Website

The project site is generated into `site/` from `README.md`, the latest GitHub
release, and the mdBook documentation in `docs/`:

```sh
pip install -r website/requirements.txt
python3 scripts/build_site.py
```

It needs `mdbook` and the Python `Markdown` package. GitHub Pages deployment is
handled by `.github/workflows/deploy-pages.yml` on every push to `master`, on a
published release, and on manual dispatch. Enable it once under repository
Settings, Pages, Source: GitHub Actions.

Sample inputs live in `data/` and generated output goes to `results/`.
