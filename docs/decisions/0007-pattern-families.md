# 0007 Pattern families

## Context

`HalftoneStyle` was a flat list: `Dots`, `Lines`, `Crosshatch`, `Ordered`,
`Diffusion`. The dot shape lived in a separate `dot_shape` setting, so one
visual style was spread across two fields. Adding palette quantization and
glyph rendering would make the flat list mix three different kinds of thing:
shape coverage, palette color and glyph identity.

## Decision

Split the taxonomy into two levels.

- `Family` names what a render varies to reproduce tone: `Dots` (shape
  coverage), `Palette` (cell color), `Glyph` (glyph identity).
- `PatternStyle` names a concrete recipe. Dot shapes are styles of their own:
  `circle`, `square`, `diamond`, `ellipse`, `cross`, `lines`, `crosshatch`,
  `ordered`, `floyd-steinberg`.

The config keeps the `style` key and derives the family from the style, so a
preset does not carry a redundant field. `SettingsPatch` still accepts the old
`style = "dots"` plus `dot_shape = ...` pair and translates it to the matching
shape style. `PatternStyle::family()` is the single place that maps a style to
its family.

## Alternatives considered

- **Keep the flat list with prefixed names** (`dots-circle`,
  `palette-floyd-steinberg`). No grouping in the GUI and no natural place to
  document what each family varies. Rejected.
- **Add a `mode` field to the config** next to `style`. Every preset would
  carry two fields that must stay consistent, and every old file would need
  migration. Family is a projection of the style, so store it once. Rejected.
- **Keep `dot_shape` as the only way to choose dots.** This is what made the
  flat list unable to grow a palette family without a second axis. Rejected.
- **Separate `Circle` from `Dots` only in the GUI label.** Cheap, but the
  public enum would still be misleading for API and config users. Rejected.

## Consequences

- Old presets resolve to the same shape: `style = "dots"` plus
  `dot_shape = "square"` becomes `style = "square"`. `style = "diffusion"` and
  `--style diffusion` are accepted as aliases for `floyd-steinberg`.
- Saved presets write the leaf style, so `dot_shape` disappears from newly
  written config.
- The GUI shows a Family picker and a Style picker filtered to that family;
  the standalone Dot shape picker is gone.
- `HalftoneStyle` is now `PatternStyle`, and `PatternOptions` no longer carries
  a shape. Rendered output for the existing styles is unchanged.
- `Family::Glyph` is declared with no styles yet; the GUI hides it until the
  family ships.

## Sources

- [tfuxu/Halftone](https://github.com/tfuxu/Halftone): palette quantization
  with Floyd-Steinberg, Riemersma and Bayer dithering.
- [halftone 0.10.1](https://docs.rs/halftone/0.10.1/halftone/): glyph cells
  chosen from a light-to-dense ramp, with Floyd-Steinberg in ramp space.
