# 0009 Derived palettes and diffusion kernels

## Context

Palette quantization (0008) shipped with fixed palettes and two kernels and
deferred derived palettes, Riemersma and Atkinson. The Palette family needs
more output variety without turning the config into a per-image tuning
exercise.

## Decision

- Add `palette = "auto"`: derive a 16-color palette from the tone-adjusted cell
  colors with median cut. Each split takes the box with the widest channel
  range, sorts that box along the channel and cuts at the median. Stable sort,
  first-box ties and a fixed split point make the result deterministic.
- Add `style = "riemersma"`: diffuse error along a Hilbert curve. The curve is
  generated on the fly over the next power-of-two square and out-of-grid points
  are skipped, so no ordering vector is stored. Each cell reads the weighted
  sum of the last 16 errors (`1/2, 1/4, ...`) before snapping to the nearest
  color, then pushes its own error.
- Add `style = "atkinson"`: raster order, diffuse `1/8` of the error to each of
  six neighbours `(1,0)`, `(2,0)`, `(-1,1)`, `(0,1)`, `(1,1)`, `(0,2)`. Only
  `6/8` of the error is carried, which raises contrast.
- Both kernels work in both modes: the scalar coverage path in
  `halftone::diffusion` and the RGB palette path in `halftone::quantize`.

## Alternatives considered

- **k-means instead of median cut.** Better cluster centers, but iterative and
  sensitive to initialization, so deterministic output would need a fixed seed
  and iteration count. Median cut is one pass over sorted boxes and is already
  good enough for a 16-color palette. Deferred.
- **Store the Hilbert order in a vector.** Simpler inner loop, but a 4096 x 4096
  cell grid would allocate tens of megabytes for the order alone. Generating
  `d2xy` on the fly keeps memory flat.
- **Palette-only Riemersma and Atkinson.** Less code, but the same styles would
  silently fall back to Floyd-Steinberg in `ink` mode, and the GUI would show
  options that do nothing. Rejected.

## Consequences

- Auto palettes depend on the cell grid: changing `cell_size` changes the block
  colors and therefore the derived palette. This is expected, but it means two
  renders at different cell sizes do not share a palette.
- Riemersma cost grows with the next power-of-two square, not the grid itself.
  A 5000 x 100 grid still walks an 8192 x 8192 curve, skipping most points. That
  is the price of the simple on-the-fly generator.
- Atkinson leaves 2/8 of the error behind, so flat areas keep more contrast
  than Floyd-Steinberg at the same cell size.
- Existing fixed-palette and `ink` output is unchanged.

## Sources

- [tfuxu/Halftone](https://github.com/tfuxu/Halftone): Riemersma and Bayer
  dithering alongside Floyd-Steinberg.
- [Hilbert curve](https://en.wikipedia.org/wiki/Hilbert_curve): the `d2xy`
  index-to-point mapping used by the on-the-fly traversal.
- [Atkinson dithering](https://en.wikipedia.org/wiki/Atkinson_dithering): the
  `6/8` error distribution over six neighbours.
- [Median cut](https://en.wikipedia.org/wiki/Median_cut): the box-splitting
  algorithm used for `auto`.
