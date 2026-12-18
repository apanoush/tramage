# tramage

`tramage` is the command-line front end for `tramage-core`. It parses arguments with `clap`, resolves a preset and files, applies overrides, calls `pipeline::render`, and writes SVG, PNG or JPEG output.

## Design

The binary has four subcommands: `image` converts an image file, `mesh` renders an OBJ for a camera and converts it, `init` writes a project defaults directory, and `preset` inspects or edits presets. Conversion subcommands share `CommonArgs`, which holds output, preset, config and canvas options plus `SettingsOverrides`. Mesh conversion adds `CameraArgs`.

Settings resolution is ordered: load the layered configuration, resolve the selected preset (or `default_preset`) into complete settings, apply CLI overrides, apply width and height, then validate. Rendering happens only after validation succeeds. When `--output` is omitted, the default path comes from `output_name::default_svg_path` next to the input.

The output format is selected from the output extension: `.png`, `.jpg` and `.jpeg` (case-insensitive) use raster export with the requested format, while any other extension writes SVG. Raster output is rendered by the core `export` module and uses the same SVG string that SVG output would receive. JPEG is composited over the configured background because the format has no alpha channel. Parent directories are created before writing, and `--dry-run` reports dimensions and shape count without touching the filesystem.

Preset commands reuse the same configuration loader and audit as conversion. `preset check` prints warnings without failing, `preset path` prints resolved locations, and `preset save` applies overrides to a base preset and stores only fields relevant to the resolved family.

## Key interfaces

- `image` and `mesh` are the conversion entry points; both share `CommonArgs` and `SettingsOverrides`.
- `preset list`, `show`, `check`, `path` and `save` manage the layered `presets.toml` files.
- `init [--dir DIR] [--force]` writes the baseline `config.toml` and `presets.toml`.
- Output format selection lives in `OutputFormat::from_path`; file writing lives in `finish`.
- `resolve_settings` performs configuration loading, preset resolution, override application and validation.
