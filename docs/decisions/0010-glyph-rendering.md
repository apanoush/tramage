# 0010 Glyph rendering

## Context

The Glyph family renders ASCII-art style output. It could emit SVG `<text>` or
rasterize glyphs, but the project promises vector output and self-contained
files. The reference `halftone` crate bundles JetBrains Mono and rasterizes it;
we need outlines instead.

## Decision

- Bundle JetBrains Mono Bold under the SIL Open Font License 1.1
  (`crates/halftone-core/assets/`), the same family the reference crate uses.
- Parse outlines with `ttf-parser` 0.25. Its `OutlineBuilder` yields move, line,
  quadratic and cubic commands without rasterizing.
- Flatten curves to polylines (6 segments per quadratic or cubic) and drop
  near-duplicate points. Store each contour as a subpath of a new
  `Geometry::Path`, emitted with `fill-rule="evenodd"` so counters stay empty.
- Use a 2:1 cell (height is twice the width), matching a terminal cell. Scale a
  glyph so its advance fills the cell width; place the baseline at the font
  ascender.
- Use a light-to-dense ramp (` .:-=+*#%@`) indexed by ink coverage, so a dark
  source becomes a dense glyph, which is the print convention.
- Cache the parsed font data and per-character outlines in a `OnceLock`; only
  the per-cell scale and translation run for each mark.

## Alternatives considered

- **SVG `<text>` elements.** Smallest output and no dependency, but the result
  depends on the viewer's fonts and is not reproducible vector art. Rejected.
- **Rasterize glyphs to images or rects.** Simple, but loses the vector output
  and bypasses `SvgDoc`. Rejected.
- **Embed the font in the SVG (`@font-face`).** Self-contained, but a large
  base64 blob per file and uneven renderer support. Rejected.
- **Cache outlines per `(char, size)`.** Cell size is a float and changes often,
  so the cache would thrash; font-unit outlines transformed per cell are
  cheaper and exact.
- **Unicode block elements (`░▒▓█`).** Denser and often better for print, but
  JetBrains Mono does not cover all of them. The ASCII ramp keeps the bundled
  font sufficient; other ramps can be added once a covering font is chosen.

## Consequences

- Glyph SVGs are self-contained: no font is required to view them.
- Output size grows with the glyph complexity; a dense `@` becomes a path with
  tens of points. Cell size is the lever: larger cells mean fewer glyphs.
- Only the ramp characters in the bundled font are available. The ramp is a
  constant today; making it configurable is future work.
- CMYK glyph layers each render their own glyphs, because the family reuses the
  existing coverage path.

## Sources

- [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono): the bundled
  font, licensed under the SIL Open Font License 1.1.
- [ttf-parser](https://docs.rs/ttf-parser/0.25.1/ttf_parser/): `Face::parse`,
  `outline_glyph` and the `OutlineBuilder` trait.
- [halftone 0.10.1](https://docs.rs/halftone/0.10.1/halftone/): bundles the same
  font and uses a 2:1 cell aspect for terminal glyphs.
