# 0005 Reference-scaled cell size

## Context

Version 1 defined `cell_size` in output pixels (0003). The GUI preview caps the canvas at 720 px on the long side for interactive speed, while export renders at the source resolution. For sources larger than 720 px the preview and the export therefore laid out a different number of cells. A 1920x1440 image with the `amend` preset (cell 28.5) had 25 x 19 cells in the preview but 67 x 50 in the export, so the exported SVG looked like a much finer preset even though angle, gamma, dot scale and shape were applied. Small images at or below 720 px were unaffected.

The README promised that the preview is rasterized from the exact SVG that is exported, and that `Export SVG` writes the full-resolution result.

## Decision

Express `cell_size` against a reference canvas whose long side is `SCREEN_REFERENCE = 720` px. `pipeline::build_layers` scales the effective cell by `max(1, long_side / 720)`:

- Canvases at or below 720 px keep the literal cell size, so small images stay sharp.
- Larger canvases scale the cell up, so the number of cells across the image stays constant at `720 / cell_size`.

The GUI uses the same 720 as its preview cap (`PREVIEW_MAX`), so the preview is a true downscale of the export at every source size. Presets now keep the same screen frequency across images above 720 px.

## Alternatives considered

- **Scale the preview down to the export.** Keeps literal pixels, but a large image at a small cell size produces hundreds of thousands of shapes in the preview, making every slider move slow. Rejected.
- **Scale only in the GUI export path.** Minimal and leaves the CLI alone, but GUI and CLI would emit different SVGs from the same preset, and the export would depend on a UI constant. Rejected.
- **Relative units everywhere (fraction of the canvas).** Cleaner semantics but changes every existing config value and the CLI and API surface. Deferred; reference scaling can later be expressed as a fraction without changing the pipeline.
- **Physical units (mm plus LPI).** Still deferred per 0003.

## Consequences

- Exported SVGs for canvases above 720 px have larger absolute dot sizes. Displayed at the same width they now match the preview.
- CLI output changes for canvases above 720 px: it now matches the GUI preview. `cell_size` is documented as reference pixels, not output pixels.
- Canvases at or below 720 px are unchanged, including the small rasters used in tests.
- `SCREEN_REFERENCE` is shared between core and GUI, so the preview cap cannot drift from the engine reference without a visible change.

## Sources

- [0003 Pixel-based canvas for v1](0003-pixel-based-canvas.md)
- README, Desktop interface section (WYSIWYG claim)
- Reproduced locally: a 1920x1440 gradient with the `amend` preset went from 3502 export shapes vs 529 preview shapes to 529 vs 529. The export rendered at 720 px was pixel-identical to the preview.
