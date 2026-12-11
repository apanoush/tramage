# 0008 Palette quantization

## Context

The Palette family needs its real feature: reduce an image to a small fixed
color set with dithering. The existing `ordered` and `floyd-steinberg` styles
consumed a `CoverageMap`, one scalar per cell and one ink color, so they could
not express a per-cell color. The 3D and image paths already converge on a
`Raster` plus `Tone`, which is what quantization needs.

## Decision

- Add `palette::PaletteName` with fixed sets: `mono` (black/white), `game-boy`
  (DMG four greens), `cga` (16 colors), `pico8` (16 colors). `ink` is the
  default sentinel and keeps the older coverage-based behavior.
- Quantize in sRGB with squared Euclidean distance. A `Quantizer` precomputes
  the palette in `0..=1`, so per-cell lookups are cheap.
- `halftone::quantize` averages each block's tone-adjusted RGB. `cell_size` is
  the pixel-block size: `cell = 1` quantizes pixels, larger cells give a
  coarser pixel-art look.
- Ordered dithering offsets the block color by a Bayer threshold scaled to the
  palette size, then snaps to the nearest color. Floyd-Steinberg diffuses the
  RGB error to later blocks in serpentine order and bounds the carried error.
- Palette renders produce `Mark { geometry, color }`. `layers_from_marks`
  groups marks into one `Layer` per color, first-seen order, so the SVG writer
  still emits one group per ink and shapes inherit the fill.
- Add `export` behind the `raster` feature: resvg rasterizes the same SVG string
  and the `image` crate encodes PNG or JPEG. The CLI picks the format from the
  output extension. JPEG is composited over the background because it has no
  alpha.

## Alternatives considered

- **Quantize in a perceptual space (Oklab).** Better hue accuracy, but needs
  color-space conversion code and changes the error metric the dither kernels
  use. Deferred; sRGB keeps the kernels simple and matches the source values.
- **Always quantize, drop the `ink` sentinel.** Simpler enum, but it changes
  every existing `ordered`/`floyd-steinberg` preset and the mono/CMYK output.
  Rejected.
- **Raster-first palette pipeline.** Render pixels directly instead of vector
  marks. Faster for pixel art, but it bypasses `SvgDoc` and gives up vector
  output. Rejected; raster export already covers the raster use case.
- **Derive palettes with median cut or k-means.** Useful, but a separate
  concern from fixed palettes. Median cut and two more kernels landed in
  [0009](0009-derived-palettes-and-kernels.md).

## Consequences

- `style = "ordered"` or `"floyd-steinberg"` with `palette = "ink"` is
  byte-identical to before.
- A palette render can emit as many layers as the palette has used colors; the
  SVG group id is `ink-<rrggbb>`.
- `color_mode` and `foreground` are ignored when a palette other than `ink` is
  selected.
- PNG export preserves alpha; JPEG composites over `background`, or white when
  the background is transparent.
- The CLI selects raster formats by output extension; unknown extensions still
  write SVG.

## Sources

- [tfuxu/Halftone](https://github.com/tfuxu/Halftone): palette quantization with
  Floyd-Steinberg, Riemersma and Bayer dithering.
- [halftone 0.10.1](https://docs.rs/halftone/0.10.1/halftone/): color error
  diffusion with a bounded error, used as a reference for the clamp.
