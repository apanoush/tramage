# 0011 Two-tier preview

## Context

The GUI preview rendered from a cached 720 px downsample of the source with a
literal cell size, while the export rendered from the full source with a
reference-scaled cell size. Reference scaling keeps the number of cells equal,
but not the block values. A local comparison on a synthetic 1600 x 1200 image,
rendering the export at 720 px and diffing it against the fast preview, showed:

| Style | Pixels differing >8 | Mean diff |
| --- | --- | --- |
| Dots | 2.9% | 0.47 |
| Ordered | 0.14% | 0.36 |
| Game Boy | 0.60% | 0.24 |
| Glyph | 0.64% | 0.32 |
| Floyd-Steinberg ink | 37.9% | 96.7 |
| Auto palette + FS | 47.1% | 14.3 |

Error diffusion propagates small block differences across the image, and
`auto` derives a different palette. The preview was therefore not reliable for
those families. Rendering only the exact export job would fix it but makes
every slider move pay the full-resolution cost.

## Decision

Run two preview tracks per revision:

- **Fast**: the cached 720 px job, rendered and rasterized at 720. Appears
  quickly and may be approximate.
- **Exact**: the export job built from the full source and canvas, rendered at
  full resolution and rasterized to 720 for display. It is the export SVG.

Both start together with `Task::batch`. Each has its own in-flight flag, so a
slow exact render never blocks a newer fast one. Results are revision-checked;
an exact result replaces a fast result for the same revision, and a late fast
result never replaces an exact image. The footer shows `Rendering exact
preview...` while the exact track runs and a `Fast preview` badge whenever the
visible image is the fast approximation.

There is no debounce: the exact track starts immediately. The fast track keeps
interaction responsive; if large images make the exact track too heavy, a
debounce can be added without changing the visible contract.

## Alternatives considered

- **Exact only.** Simplest guarantee, but every slider move pays the full
  pipeline cost (75-200 ms release on the test image, more for 4K or CMYK) and
  leaves the panel without feedback while it runs.
- **Fast only with a warning.** Keeps interaction cheap, but 38-47% of pixels
  can be wrong for diffusion and `auto`; a warning does not fix the image.
- **Sequential fast then exact.** Same visible behaviour and less CPU overlap,
  but the exact starts later for no benefit on the measured sizes. Parallel
  matches the requested behaviour; the flags keep the fast track responsive.
- **Debounce the exact track.** Useful for huge images, but adds a timer and a
  third state. Deferred.

## Consequences

- The exact preview is the export SVG downscaled, so crop margins, `auto`
  palettes, diffusion kernels, aspect handling and meshes all match the export.
- The fast preview can be visibly different and is always labelled.
- The two pipelines can overlap on the CPU; the fast one is short.
- Transparency is still shown over white; the exported SVG keeps alpha. A
  checkerboard would be a separate representational change.
- The tight-crop export option is a deliberate per-export override, so that
  specific file differs from the preview by design.

## Sources

- [0005 Reference-scaled cell size](0005-reference-scaled-cell-size.md)
- Local measurement with the release CLI and `resvg`, 2026-12-11, synthetic
  1600 x 1200 source, six pattern configurations.
