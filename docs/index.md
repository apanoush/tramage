# Documentation index

Tramage converts images and 3D OBJ meshes into vector halftone SVG.

## Overview

- [Architecture](architecture.md): the rendering pipeline and crate layout.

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
| `output` | Default export file naming shared by the CLI and GUI |
| `pipeline` | End-to-end render entry point |

### tramage-cli

The `tramage` binary. Parses arguments with `clap`, resolves a preset, applies
overrides, and calls `pipeline::render`.

### tramage-gui

The `tramage-gui` binary. iced desktop UI. Keeps the loaded source in memory, rebuilds the SVG on every change, and rasterizes it with `resvg` for an exact preview. The panel shows only the controls that affect the current family. Every slider has a numeric text box. A fast 720 px render appears first; the exact export render replaces it and the footer marks the fast image. Image previews scroll-zoom and drag-pan; for meshes it calls the rasterizer directly and supports drag rotation.
