# Tramage

Convert an image or a 3D OBJ mesh into a vector halftone SVG.

Tramage reproduces a picture as a pattern of dots, lines or dither cells. This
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
- **Color**: single-ink mono, four-layer CMYK, or a fixed output palette. CMYK
  adds per-layer screen offsets of 15, 75, 0 and 45 degrees (cyan, magenta,
  yellow, black) to the base `angle`; set `angle = 0` for the classic process
  angles.
- **Tone controls**: brightness, contrast, gamma and inversion.
- **Presets**: shipped with the app, editable in `presets.toml`, and copyable
  with `tramage init`.
- **Output**: SVG by default; PNG and JPEG when the output path ends in
  `.png`, `.jpg` or `.jpeg`.

## Workspace

| Crate | Role |
| --- | --- |
| `crates/tramage-core` | The engine: sources, halftone algorithms, SVG writer, pipeline |
| `crates/tramage` | `tramage`, the command line interface |
| `crates/tramage-gui` | `tramage-gui`, the iced desktop interface |

See `docs/index.md` for the documentation index and `docs/architecture.md` for the
design.

The bundled JetBrains Mono Bold font used by Glyph mode is licensed under the
SIL Open Font License 1.1; see
`crates/tramage-core/assets/JetBrainsMono-OFL.txt`.

## Build

```sh
cargo build --release
```

This writes the `tramage` and `tramage-gui` binaries to Cargo's release target
directory.

## Platforms

Tramage runs on Linux, Windows and macOS. The engine and CLI have no platform
specific code; the GUI uses iced, which renders with wgpu (Vulkan, Metal or
DirectX 12) and falls back to the tiny-skia software renderer when no GPU
adapter is available.

| | Status |
| --- | --- |
| Linux | Built and run locally, and covered by CI. Config and presets at `$XDG_CONFIG_HOME/tramage/`. |
| Windows | Covered by CI. Config and presets at `%APPDATA%\tramage\config\`. |
| macOS | Covered by CI. Config and presets at `~/Library/Application Support/tramage/`. |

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
tramage image photo.png -o photo.svg --preset classic
```

Convert a mesh and choose a viewing angle:

```sh
tramage mesh model.obj -o model.svg --preset engraving --rot 25,35,0 --width 800 --height 800
```

Override any setting on top of a preset:

```sh
tramage image photo.png --style circle --cell-size 5 --angle 30 --color-mode cmyk
```

Quantize to a fixed palette and export a PNG:

```sh
tramage image photo.png -o photo.png --preset gameboy --color-set pico8 --cell-size 3
```

PNG and JPEG are selected by the output extension (`.png`, `.jpg`, `.jpeg`);
anything else writes SVG.

Manage presets:

```sh
tramage preset list
tramage preset show newsprint
tramage preset check
tramage preset save bold --preset classic --cell-size 8 --contrast 1.3
tramage preset save house --preset classic --project
```

Write a project baseline when starting a repository:

```sh
tramage init            # defaults/config.toml and defaults/presets.toml
tramage init --force    # replace an existing baseline
```

Run `tramage --help` or `tramage image --help` for the full flag list.

## Desktop interface

```sh
cargo run -p tramage-gui
# start with an image already loaded
cargo run -p tramage-gui -- --open photo.png
```

Without `--open`, the GUI starts empty and the Open image and Open mesh buttons load a source. The left panel holds the settings for the current pattern family; controls that do not affect it are hidden. Every slider has a text box next to it, so values can be typed exactly. The preview first shows a fast 720 px approximation, then replaces it with the exact export SVG rendered at the same size; the footer marks the fast image with `Fast preview`. With an image loaded, scroll over the preview to zoom (up to 8x) and drag to pan. With an OBJ loaded, drag rotates the model instead. `Export SVG` first opens a small dialog with an optional 0-margin tight crop for that export, then writes the full-resolution result. Loading, preview rendering and export run in the background: the footer shows Loading..., Rendering preview..., Rendering exact preview... or Exporting SVG... while they work, and a parameter changed during a render supersedes the result that finishes later.

## Configuration

Program settings (`config.toml`) and presets (`presets.toml`) are separate. They load from built-in presets, project defaults in `./defaults/`, user settings, then explicit `--config` and `--presets` paths, with later layers winning. See the [configuration reference](docs/config.md) for platform locations, all keys and defaults, accepted theme names, and preset validation rules.

Run `tramage init` to write a `defaults/` baseline from the built-ins; use `--force` to replace an existing baseline. A preset is a patch over the built-in defaults, so it only lists what differs. Manage presets with `tramage preset list`, `show NAME`, `check`, `save NAME` and `path`; add `--project` to `preset save` to write `./defaults/presets.toml`.

## Development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI (`.github/workflows/ci.yml`) runs these and a build of both binaries on
Linux, Windows and macOS for every push and pull request.

## Website

The project site is generated by `scripts/build_site.py` from `README.md`, the
latest GitHub release, and the mdBook documentation in `docs/`:

```sh
pip install -r website/requirements.txt
python3 scripts/build_site.py
```

It needs `mdbook` and the Python `Markdown` package. GitHub Pages deployment is
handled by `.github/workflows/deploy-pages.yml` on every push to `master`, on a
published release, and on manual dispatch. Enable it once under repository
Settings, Pages, Source: GitHub Actions.
