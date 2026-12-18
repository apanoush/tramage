# Architecture

## Data flow

```
Source (image file | OBJ mesh | in-memory raster)
   |
   v
Raster (RGBA8) + Tone                      image_source / render3d / tone
   |
   +--> CoverageMap (0 = paper, 1 = full ink)   coverage (mono or CMYK)
   |       |
   |       v
   |    Vec<Shape> per ink layer            halftone (Dots, Glyph, Palette ink)
   |
   +--> ColorGrid (tone-adjusted RGB blocks)    halftone::quantize
           |
           v
        Vec<Mark> -> Layer per color            Palette (non-ink color_set)
   |
   v
SvgDoc -> SVG string                        svg
   |
   v
PNG / JPEG                                  export (raster feature)
```

The pipeline is data oriented: each stage is a plain data structure, and each
transform is a function over it. `pipeline::render` wires the stages together
and is the single entry point shared by the CLI and the GUI. The tone-adjusted
raster is the shared input; each family reduces it differently.

## Why coverage maps

The Dots and Glyph families, and Palette styles with `color_set = ink`, consume a `CoverageMap`, a single channel where `0` means no ink and `1` means full ink. Color handling therefore lives in one place (`CoverageMap::mono` and `CoverageMap::cmyk`), and the dot, line, dither, diffusion and glyph generators never need to know about color. Mono reduces to `1 - luminance`; CMYK separates the tone-adjusted RGB into four ink amounts, with per-layer screen offsets of 15, 75, 0 and 45 degrees added to the base `angle` (so `angle = 0` gives the classic 15/75/0/45 process angles).

Palette styles with any non-ink `color_set` instead quantize each cell's tone-adjusted RGB to a fixed or derived palette. They produce `Mark`s with the chosen color and group them into one `Layer` per color, so the SVG writer still paints one group per ink.

## Pattern taxonomy

`PatternStyle` names one concrete recipe and `Family` groups styles by what the
recipe varies to reproduce tone. Dot shapes are styles of their own, so the old
`style = "dots"` plus `dot_shape` pair is now a single style such as `square`.
The config keeps one `style` key and derives the family from it.

## Screen geometry

Dot and line patterns are laid out on a lattice rotated by the screen angle.

`cell_size` is expressed in pixels at the `SCREEN_REFERENCE` (720 px) long side. `pipeline::build_layers` scales it by `max(1, long_side / 720)`, so canvases larger than the reference keep the same number of cells across the image and the GUI preview stays a downscale of the export. Canvases at or below the reference use the literal cell size.

- `halftone::grid::CellGrid` maps every source pixel to a rotated square cell,
  accumulates coverage, and reports the mean per cell. The dot radius is derived
  from the cell area, so the printed density tracks the image without any manual
  calibration.
- `halftone::grid::LineGrid` does the same in one dimension for parallel line
  bands. Line width is proportional to band coverage.

Ink-based ordered and diffusion styles use an axis-aligned `BlockGrid`: Floyd-Steinberg and Atkinson propagate errors in row order (Floyd-Steinberg alternating direction), while Riemersma follows a Hilbert curve. The Palette quantization path uses an axis-aligned `ColorGrid` over the tone-adjusted RGB cells.

## Palette quantization

With a non-ink `color_set`, the Palette family replaces the ink model with a fixed or derived color set. `color_set` selects the set (`ink`, `mono`, `game-boy`, `cga`, `pico8`, `auto`); `halftone::quantize` averages each block's tone-adjusted RGB and picks the nearest palette color in sRGB. `auto` derives 16 colors from the image with median cut. `cell_size` is the pixel-block size, so `cell = 1` quantizes individual pixels. The ordered kernel offsets each block by a Bayer threshold scaled to the palette size before the lookup; Floyd-Steinberg, Riemersma and Atkinson diffuse the RGB error to later blocks (alternating row order, a Hilbert curve, and Atkinson's six neighbours respectively). `ink` keeps the coverage-based ink behavior for the same styles.

## Glyph rendering

The Glyph family maps each cell to a character from a density ramp. The font
(JetBrains Mono Bold, OFL) is compiled into the binary, and glyph outlines are
parsed with `ttf-parser`, flattened to polylines and emitted as
`Shape::Path` with `fill-rule="evenodd"`, so counters such as the hole in
`o` stay empty and the SVG needs no viewer font. Cell height is twice the width;
a glyph is scaled so its advance fills the cell width and its baseline sits at
the font ascender. A dark source maps to a dense glyph because print ink is
dark. Outlines and metrics are cached per character.

## 3D rendering

`render3d::rasterize` normalizes the mesh into a unit bounding sphere, applies
an Euler rotation, projects with a perspective matrix, and fills triangles with
a z-buffer. Shading is Lambert plus an ambient term. The result is an ordinary
`Raster`, so the mesh path and the image path converge before halftoning.

## Output

`SvgDoc` holds a background color and a list of `Layer`s, each with one ink
color and a list of `Shape` primitives (circle, rect, ellipse, polygon).
`to_svg` serializes them with compact number formatting. Dot shapes that are not
circles are emitted as rotated polygons.

`SvgDoc::cropped(margin)` trims the document to the union bounding box of the ink shapes. `pipeline::render` applies it when the `crop` setting is on, after halftoning, so the pattern and screen frequency are unchanged. The GUI export dialog can request a tight, zero-margin crop for a single export.

`export` rasterizes the same SVG string with resvg and encodes PNG or JPEG. It is behind the `raster` feature so library users that only need SVG do not pull in resvg. The CLI selects the format from the output extension; JPEG is composited over the background because it has no alpha channel.

The `output_name` module owns the default `<stem>.tramage.svg` export name used by the CLI and GUI. The tight-crop export rule lives on `HalftoneSettings::with_tight_crop`, which the GUI export dialog uses to request a zero-margin ink crop without mutating stored settings.

## Configuration

`AppConfig` holds the resolved default preset, a map of `SettingsPatch` and any
warnings from the audit. A patch only lists the fields that differ from
`HalftoneSettings::default`, so files stay readable.

Program settings (`config.toml`) and presets (`presets.toml`) are separate.
Locations are resolved by `config` from lowest to highest precedence:

1. built-in presets,
2. project defaults in `./defaults/`,
3. user files from `ProjectDirs` (`~/.config/tramage/` on Linux),
4. explicit `--config` and `--presets` paths.

`tramage init` writes the project baseline. The audit reports unknown keys and
keys ignored by the resolved family without failing the load. `save_target`
selects the user presets file unless an explicit path is given. Program settings
also carry the GUI theme; `theme::ThemeName` validates the name in core and the
GUI maps it to an iced theme (default `dark`). See the [configuration reference](config.md) for file paths, keys and defaults.
