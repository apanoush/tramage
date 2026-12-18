# tramage-core

`tramage-core` is the conversion engine shared by the CLI and desktop app. It turns an image file, an OBJ mesh, or an in-memory raster into a vector SVG, and can rasterize that SVG to PNG or JPEG when the `raster` feature is enabled.

## Modules

| Module | Responsibility |
| --- | --- |
| `color` | `Rgba` values with hex-string serde support |
| `config` | Load, audit and save `config.toml` and `presets.toml`; resolve platform paths |
| `coverage` | `CoverageMap`, mono and CMYK separation, block averages |
| `error` | `Error` and `Result` types for core operations |
| `export` | Feature-gated PNG/JPEG rendering through `resvg` |
| `halftone` | Pattern generators, grids and quantization algorithms |
| `image_source` | Image decoding, Lanczos resizing and canvas dimension resolution |
| `mesh` | OBJ loading and normalization into a unit bounding sphere |
| `output_name` | Default `<stem>.tramage.svg` export naming |
| `palette` | Fixed color sets and median-cut palette derivation |
| `pipeline` | `Job`, `Source`, `RenderOutput` and the end-to-end render entry point |
| `preset` | Built-in presets and `AppConfig` |
| `raster` | Row-major RGBA8 buffer with luminance sampling |
| `render3d` | Camera model and software triangle rasterizer |
| `settings` | `HalftoneSettings`, families, styles, patches and validation |
| `shape` | Vector primitives (`Shape`, `Layer`, `Mark`) |
| `svg` | SVG document model, serialization, bounds and cropping |
| `theme` | GUI theme names validated for the program config |
| `tone` | Brightness, contrast, gamma and inversion |

## Design

The engine is data oriented. A render moves through plain data structures: `Source` becomes a `Raster`, tone settings adjust it, and one of two branches turns it into ink shapes. Dots, Glyph, and Palette styles with `color_set = ink` use `CoverageMap` plus geometry generators. Palette styles with a non-ink `color_set` use `ColorGrid` and produce colored `Mark`s grouped into one `Layer` per color. `pipeline::render` wires the stages together and applies optional ink-bounding-box cropping after halftoning.

CMYK layers add fixed screen-angle offsets (cyan +15, magenta +75, yellow +0, black +45 degrees) to the base `angle`, so `angle = 0` produces the classic process angles. Mono and CMYK output both reduce to coverage maps, keeping color handling out of the dot, line, dither, diffusion and glyph generators.

Glyph mode compiles the bundled JetBrains Mono Bold font into the binary, flattens glyph outlines to polylines and emits them as `Shape::Path` with even-odd fill. Meshes are normalized into a unit sphere and rendered by a small CPU rasterizer with perspective projection, a z-buffer and Lambert-plus-ambient shading, so the image and mesh paths converge on the same `Raster` type without requiring a GPU.

`export` is optional behind the `raster` Cargo feature so library users that only need SVG do not depend on `resvg`. The module list mirrors the pipeline stages and keeps domain concerns separate rather than concentrating conversion logic in one file.

## Key interfaces

- `pipeline::render(&Job) -> Result<RenderOutput>` renders any `Source` and returns the SVG plus output dimensions and shape count.
- `settings::HalftoneSettings` holds the complete conversion settings; `validate`, `to_patch` and `with_tight_crop` guard ranges, persist family-relevant fields and build export-only crops.
- `config::load` resolves the layered configuration; `config::init_project` and `config::save_preset` write the project baseline and saved presets.
- `preset::AppConfig::resolve` applies a preset patch over the built-in defaults and returns complete settings.
- `export::render` converts an SVG string to PNG or JPEG bytes when the `raster` feature is enabled.
- `render3d::rasterize` renders a normalized mesh with a `Camera` into a `Raster`.
