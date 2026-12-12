# 0013 GUI theme

## Context

The GUI hardcoded the stylized Tokyo Night theme. With program settings split
from presets (0012), the theme belongs in `config.toml`. The default matters
for judging halftones: a strongly tinted surround shifts perceived colour and
contrast.

Colour-viewing guidance recommends a neutral grey surround: Photoshop and
Lightroom users are advised to use neutral grey rather than a dark tinted
interface, Krita notes that mid-grey is a common canvas background, and print
viewing standards use Munsell N8 neutral grey.

The iced built-in `Dark` theme has a near-neutral background (`#2B2D31`).
Tokyo Night (`#1A1B26`) is blue, Moonfly (`#080808`) is near-black, and Nord
(`#2E3440`) is blue-grey.

## Decision

- Add `[gui] theme` to `config.toml`.
- Default to `dark` (`Theme::Dark`), the most neutral built-in dark.
- Accept every built-in iced theme except `Custom`: `light`, `dark`, `dracula`,
  `nord`, the Solarized, Gruvbox and Catppuccin families, Tokyo Night variants,
  Kanagawa variants, Moonfly, Nightfly, Oxocarbon and Ferra.
- Keep `theme::ThemeName` in the core crate so the engine can validate the name
  without an iced dependency. The GUI maps the name to `iced::Theme`.
- An unknown name warns and keeps the previous layer's theme (or `dark` if none
  was set).
- The theme is read when the app builds and when the config is reloaded after a
  preset save. A live theme picker is out of scope for this pass.

## Alternatives considered

- **Keep Tokyo Night.** It looks good, but the blue surround biases perception
  of the preview, which matters for a tonal tool. Rejected as a default.
- **Use `Theme::Light`.** Bright surrounds can cause glare and make light
  halftones harder to judge. Available, not default.
- **A custom 18% / Munsell N8 palette.** Closer to print viewing standards, but
  iced only accepts a custom `Palette` with hand-picked colours; the built-in
  `Dark` is close enough and maintenance-free. Deferred.
- **A runtime theme picker.** Needs a control and a message that updates the
  app theme; the config setting is enough for now. Deferred.

## Consequences

- The default UI is neutral dark, with the artwork's white/transparent preview
  as the focal point.
- Invalid theme names do not break startup; they warn and fall back.
- Users can select any built-in theme in `config.toml`, including light and
  stylized palettes.
- Changing the theme requires restarting the GUI or reloading the config; no
  live picker yet.

## Sources

- [Want Better Color? Use Neutral Gray Themes in Photoshop and Lightroom](https://photography.tutsplus.com/tutorials/want-better-color-use-neutral-gray-themes-in-adobe-photoshop-and-lightroom--cms-23342)
- [Krita: Color managed workflow](https://docs.krita.org/en/general_concepts/colors/color_managed_workflow.html)
- [Neutral Gray and ISO 3664 viewing conditions](https://kdvlabel.com/neutral-gray)
- iced built-in palettes: `iced_core::theme::palette` (`DARK`, `TOKYO_NIGHT`,
  `MOONFLY`, `NIGHTFLY`, `NORD`).
