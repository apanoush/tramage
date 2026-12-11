# 0006 Ink bounding box crop

## Context

Halftone output often carries empty margins, especially for logos and graphics on white or transparent backgrounds, and for meshes rendered inside a square canvas. Users want an optional trim to the drawn content without changing the halftone pattern. The source image may also have faint, noisy, or transparent edges that are not truly empty.

## Decision

Add an optional `crop` setting. When enabled, `SvgDoc::cropped(margin)` trims the document to the union bounding box of the generated ink shapes, expanded by `crop_margin` pixels. "Empty" means no rendered ink, not a source luminance or alpha threshold.

The crop is applied after the halftone is rendered, so the cell size, lattice alignment, and screen frequency are unchanged. The ink box is clamped to the original canvas first, so cropping cannot reveal content that was previously clipped; the margin may extend past the original canvas. Documents without ink keep their canvas.

The GUI keeps a persisted canvas crop with a margin slider. Its export dialog additionally offers a per-export crop with zero margin: the settings are cloned for that export only, so the preview and future exports keep the canvas settings.

## Alternatives considered

- **Trim the source before halftoning.** The canvas long side would change, and with reference-scaled cell sizes the pattern would change too. Rejected.
- **Threshold the source luminance or alpha.** It would trim faint content that still renders, or keep noise that does not, and it would behave differently for mono and CMYK. Rejected in favor of the actual ink geometry.
- **Crop always.** It changes the aspect ratio and can surprise users; the setting is opt-in.
- **Physical paper trim in millimeters.** Needs a DPI assumption; deferred with 0003.

## Consequences

- The output aspect ratio can differ from the source. Canvas Width and Height describe the pre-crop canvas.
- A single stray dot keeps the full canvas. Photos with gradients or noise usually do not shrink.
- Cropping removes empty margins, not shapes, so the file size barely changes.
- Presets can persist `crop` and `crop_margin`. The CLI exposes `--crop`, `--no-crop`, and `--crop-margin`.

## Sources

- [0003 Pixel-based canvas for v1](0003-pixel-based-canvas.md)
- [0005 Reference-scaled cell size](0005-reference-scaled-cell-size.md)
- `crates/halftone-core/src/shape.rs`, `svg.rs`, and `pipeline.rs` tests
