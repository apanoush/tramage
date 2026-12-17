# Documentation index

Tramage converts images and 3D OBJ meshes into vector halftone SVG.

## Overview

- [Architecture](architecture.md): the rendering pipeline and crate layout.
- [Decisions](decisions/0001-software-rasterizer.md): records of significant design choices.
  - [0001 Software rasterizer](decisions/0001-software-rasterizer.md)
  - [0002 Hand-written SVG writer](decisions/0002-hand-written-svg-writer.md)
  - [0003 Pixel-based canvas for v1](decisions/0003-pixel-based-canvas.md)
  - [0004 Configuration locations](decisions/0004-config-locations.md)
  - [0005 Reference-scaled cell size](decisions/0005-reference-scaled-cell-size.md)
  - [0006 Ink bounding box crop](decisions/0006-ink-bounding-box-crop.md)
  - [0007 Pattern families](decisions/0007-pattern-families.md)
  - [0008 Palette quantization](decisions/0008-palette-quantization.md)
  - [0009 Derived palettes and diffusion kernels](decisions/0009-derived-palettes-and-kernels.md)
  - [0010 Glyph rendering](decisions/0010-glyph-rendering.md)
  - [0011 Two-tier preview](decisions/0011-two-tier-preview.md)
  - [0012 Configuration files and project defaults](decisions/0012-config-files-and-defaults.md)
  - [0013 GUI theme](decisions/0013-gui-theme.md)
  - [0014 Rename to Tramage](decisions/0014-rename-to-tramage.md)

## Packages

### tramage-core

The engine. One module per concern:

| Module | Responsibility |
| --- | --- |
| `color` | `Rgba` with hex string serde |
| `settings` | `HalftoneSettings`, `Family`, `PatternStyle`, `SettingsPatch` |
| `theme` | GUI theme names validated from the program config |
| `preset` | Built-in presets and `AppConfig` |
| `config` | `config.toml` / `presets.toml` load, save and audit |
| `raster` | RGBA8 buffer with luminance sampling |
| `image_source` | Decode, resize, canvas resolution |
| `tone` | Brightness, contrast, gamma, invert |
| `coverage` | Ink coverage maps, mono and CMYK separation |
| `palette` | Fixed and median-cut derived palettes, nearest-color quantization |
| `halftone` | Pattern algorithms (dots, lines, crosshatch, ordered, error diffusion, glyphs) |
| `mesh` | OBJ loading and normalization |
| `render3d` | Software rasterizer and camera |
| `shape` | Vector primitives (`Geometry`, `Layer`, `Mark`) |
| `svg` | SVG document and writer |
| `export` | PNG/JPEG export, behind the `raster` feature |
| `pipeline` | End-to-end render entry point |

### tramage-cli

The `tramage` binary. Parses arguments with `clap`, resolves a preset, applies
overrides, and calls `pipeline::render`.

### tramage-gui

The `tramage-gui` binary. iced desktop UI. Keeps the loaded source in memory, rebuilds the SVG on every change, and rasterizes it with `resvg` for an exact preview. The panel shows only the controls that affect the current family. Every slider has a numeric text box. A fast 720 px render appears first; the exact export render replaces it and the footer marks the fast image. Image previews scroll-zoom and drag-pan; for meshes it calls the rasterizer directly and supports drag rotation.
