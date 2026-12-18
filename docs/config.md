# Configuration

Tramage reads program settings from `config.toml` and presets from `presets.toml`. Run `tramage preset path` to print the resolved paths and the preset save target for the current platform.

## Precedence and locations

Layers load from lowest to highest precedence, and later layers win:

1. Built-in presets compiled into the application.
2. Project defaults in `./defaults/config.toml` and `./defaults/presets.toml`.
3. User files in the platform configuration directory:
   - Linux: `$XDG_CONFIG_HOME/tramage/`, usually `~/.config/tramage/`
   - macOS: `~/Library/Application Support/tramage/`
   - Windows: `%APPDATA%\tramage\config\`
4. Explicit files passed with `--config PATH` or `--presets PATH`.

`--config` replaces the project and user `config.toml` layers for that run, and `--presets` replaces the project and user `presets.toml` layers. A missing explicit file is an error. Files with unknown keys, deprecated aliases or keys ignored by the resolved preset family still load; `tramage preset check` reports the warnings.

## Program settings (`config.toml`)

```toml
default_preset = "classic"

[gui]
theme = "dark"
```

| Key | Type | Default | Notes |
| --- | --- | --- | --- |
| `default_preset` | string | `"classic"` | Preset used when no `--preset` is given. If the name is missing from the loaded presets, Tramage warns and falls back to `classic`, or to the first available preset when `classic` is absent. |
| `gui.theme` | string | `"dark"` | Theme name for the desktop interface. An unknown name warns and keeps the previous theme. |

Unknown top-level keys and unknown keys inside `[gui]` are reported by the audit. A legacy `[presets]` table inside `config.toml` is ignored with a warning; presets belong in `presets.toml`.

### GUI theme names

The accepted theme names are `light`, `dark`, `dracula`, `nord`, `solarized-light`, `solarized-dark`, `gruvbox-light`, `gruvbox-dark`, `catppuccin-latte`, `catppuccin-frappe`, `catppuccin-macchiato`, `catppuccin-mocha`, `tokyo-night`, `tokyo-night-storm`, `tokyo-night-light`, `kanagawa-wave`, `kanagawa-dragon`, `kanagawa-lotus`, `moonfly`, `nightfly`, `oxocarbon` and `ferra`.

The default `dark` is neutral, which avoids colour shifts when judging the preview.

## Presets (`presets.toml`)

Presets are tables under `[presets.NAME]`:

```toml
[presets.blueprint]
style = "lines"
cell_size = 5.0
angle = 0.0
foreground = "#1b4f9c"
```

A preset is a patch over `HalftoneSettings::default()`, so it only needs the fields that differ. The family is derived from `style` and is not stored; a `family` key is reported as unknown. The old `palette` key is not accepted and is reported with a hint to use `color_set`. The `dot_shape` key is deprecated; use a shape style such as `style = "ellipse"` instead.

### Preset fields

| Key | Default | Notes |
| --- | --- | --- |
| `style` | `"circle"` | One of `circle`, `square`, `diamond`, `ellipse`, `cross`, `lines`, `crosshatch`, `ordered`, `floyd-steinberg`, `riemersma`, `atkinson`, `ramp`. Legacy aliases such as `dots`, `diffusion`, `bayer`, `glyph`, `ascii` and `line` still load, but `tramage preset check` suggests the canonical name. |
| `color_set` | `"ink"` | Palette family output: `ink`, `mono`, `game-boy`, `cga`, `pico8` or `auto`. `ink` renders through the mono/CMYK coverage path; `mono` is black and white; `auto` derives up to 16 colors from the image with median cut. Ignored for Dots and Glyph styles. |
| `cell_size` | `6.0` | Cell size in pixels at the 720 px reference long side, minimum `0.5`. Canvas dimensions above 720 px scale the cell up automatically to preserve the dot count. Palette quantization clamps blocks to at least 1 px. |
| `angle` | `45.0` | Screen angle in degrees. Dots family only. For CMYK output, the per-layer offsets cyan +15, magenta +75, yellow +0 and black +45 degrees are added to this value. |
| `invert` | `false` | Invert the source before halftoning. |
| `contrast` | `1.0` | Contrast multiplier around mid-gray; must be greater than `0`. |
| `brightness` | `0.0` | Brightness offset in `-1..=1`; `0.0` is neutral. |
| `gamma` | `1.0` | Display gamma; must be greater than `0`. Values above `1` lighten. |
| `color_mode` | `"mono"` | `mono` or `cmyk`. Used by Dots, Glyph, and Palette styles with `color_set = "ink"`. Ignored when a Palette style selects a non-ink color set. |
| `foreground` | `"#000000"` | Ink color for mono output. CMYK output uses fixed cyan, magenta, yellow and black colors. Ignored when a Palette style selects a non-ink color set. |
| `background` | `"#00000000"` | SVG background color. Transparent by default, which emits no background rectangle. |
| `width` | unset | Output width in pixels, from `1` to `16384`. If only one dimension is set for an image, the other follows the source aspect ratio. Meshes default to `1024x1024` when both are unset, and use the single value for both axes when only one is set. |
| `height` | unset | Output height in pixels, from `1` to `16384`. |
| `max_dot_scale` | `1.0` | Coverage multiplier for dot and line ink, from `0.05` to `2.0`. Dots family only. |
| `bayer_size` | `8` | Ordered dither matrix size: `4` or `8`. Applies only to `ordered`. |
| `crop` | `false` | Trim the canvas to the bounding box of the rendered ink after halftoning. |
| `crop_margin` | `0.0` | Padding around the cropped ink in pixels; must be `0` or greater. |
| `dot_shape` | deprecated | Legacy dot shape selector. Use a shape style such as `style = "square"` instead. Ignored for non-dot styles. |

`tramage preset check` reports unknown keys and fields ignored by the resolved family, including `color_set` for Dots and Glyph, `angle` for Palette and Glyph, `max_dot_scale` for Palette and Glyph, `bayer_size` outside `ordered`, and `color_mode` or `foreground` when a Palette style uses a non-ink color set.

## Colors

Color values are hex strings such as `#rrggbb` or `#rrggbbaa`. The leading `#` is optional, and `none` or `transparent` selects a transparent color. Tramage serializes colors as lowercase hex, adding alpha only when it is not opaque.

## Commands

- `tramage init [--dir DIR] [--force]` writes `config.toml` and `presets.toml` into the target directory, defaulting to `defaults`. Existing files are not overwritten unless `--force` is passed.
- `tramage preset list [--config PATH] [--presets PATH]` lists available presets and marks the default with `*`.
- `tramage preset show NAME [--config PATH] [--presets PATH]` prints one preset as TOML.
- `tramage preset check [--config PATH] [--presets PATH]` reports unknown keys, deprecated aliases and fields ignored by each preset family.
- `tramage preset path [--config PATH] [--presets PATH]` prints the resolved locations and save target.
- `tramage preset save NAME [--preset BASE] [--project] [--config PATH] [--presets PATH] [overrides]` saves a preset. It writes to the user presets file by default, or to `./defaults/presets.toml` with `--project`. `--preset` selects the base preset instead of the configured default. `--project` cannot be combined with `--presets`.
- `tramage preset save` accepts the same setting overrides as `tramage image` and stores only fields used by the resolved family.

Common conversion options:

| Option | Effect |
| --- | --- |
| `-o, --output PATH` | Write the result to `PATH`. The extension `.png`, `.jpg` or `.jpeg` selects raster output; anything else writes SVG. |
| `--preset NAME` | Resolve settings from `NAME` instead of `default_preset`. |
| `--config PATH`, `--presets PATH` | Replace the project and user layers for that file category. |
| `--width N`, `--height N` | Set the output canvas size. |
| `--style STYLE`, `--color-set SET`, `--cell-size N`, `--angle DEG` | Override pattern and palette settings. |
| `--color-mode mono|cmyk`, `--fg COLOR`, `--bg COLOR` | Override output colors. |
| `--invert`, `--no-invert`, `--contrast N`, `--brightness N`, `--gamma N` | Override tone controls. |
| `--max-dot-scale N`, `--bayer-size N` | Override dot coverage scale and ordered matrix size. |
| `--crop`, `--no-crop`, `--crop-margin N` | Override ink bounding-box cropping. |
| `--dot-shape SHAPE` | Deprecated way to select a dot shape style. |
| `--dry-run` | Render and report dimensions and shape count without writing a file. |

The `mesh` subcommand also accepts `--rot X,Y,Z`, `--zoom N`, `--light X,Y,Z`, `--ambient N` and `--fov DEG` for the camera and lighting. Run `tramage --help` or `tramage image --help` for the complete option list.
