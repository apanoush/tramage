# 0012 Configuration files and project defaults

## Context

One `config.toml` mixed program settings, the default preset and every preset.
Saving a preset rewrote the whole file, and a project layer at the repository
root made personal and project configuration hard to separate. The `palette`
key also lagged behind the GUI's "Color set" label, and unknown keys were
silently ignored.

Conventions in similar tools keep the preset library separate from the active
selection: HandBrake stores presets in `presets.json` and the default preset as
a preference; LM Studio uses a `config-presets` directory; Wave uses
`presets.json`; Renovate references separate preset files from the main config;
Alacritty imports separate theme files and selects one in `alacritty.toml`.

## Decision

- Split program settings (`config.toml`) from presets (`presets.toml`).
  `default_preset` lives in `config.toml`; `presets.toml` contains only
  `[presets.*]`.
- Project defaults live in `./defaults/config.toml` and
  `./defaults/presets.toml`. `halftone init [--force]` writes them from the
  built-ins.
- Precedence: built-in presets, project defaults, user files, explicit
  `--config` / `--presets`. Explicit paths replace the user and project layers
  for their category.
- No fallback from the old combined files. A root `./config.toml` or
  `./presets.toml` triggers a warning and is not loaded.
- Rename the preset key `palette` to `color_set`, with no alias. The old key is
  reported as unknown.
- Load problems are warnings, not hard errors: unknown keys, legacy `style`
  aliases, deprecated `dot_shape`, and keys ignored by the resolved family
  (angle/dot scale outside Dots, Bayer size outside Ordered, color mode or
  foreground with a real color set, color set on Dots/Glyph).
- `preset save` writes only the target `presets.toml`; `--project` targets
  `./defaults/presets.toml`. Built-ins are not materialized on save.
- Promote `blueprint`, `bold`, `duotone` and `sparse` to built-ins; drop the
  one-off `test` preset.

## Alternatives considered

- **Keep one file and add a `[gui]` table.** Simpler migration, but saving a
  preset would still rewrite program settings and shared presets would carry
  personal preferences. Rejected.
- **A `presets/` directory with one file per preset.** Better for large
  libraries, but more files to manage; the single `presets.toml` is enough for
  the current set. Deferred.
- **Hard errors for unknown keys.** Catches typos, but blocks loading a whole
  configuration for one stale key. Warnings keep the tool usable while pointing
  at the fix. Rejected.
- **Project defaults override the user.** The old behaviour, but a folder named
  `defaults/` should be a baseline the user can override. A project that must
  enforce settings can pass explicit paths. Rejected.
- **Migrate the old user file automatically.** There are no existing users and
  automatic rewrites are risky; `init` and the warnings are the migration path.
  Rejected.

## Consequences

- Saving a preset cannot disturb program settings.
- `halftone init` gives every project the same reproducible baseline.
- Stale configs still load and show a warning instead of failing.
- A user config from an older version is ignored; its presets must be moved to
  `presets.toml` (or recreated) manually.
- `default_preset` must name a preset in the resolved set; otherwise the loader
  warns and falls back to `classic`.

## Sources

- [HandBrake custom presets](https://handbrake.fr/docs/en/latest/advanced/custom-presets.html)
- [LM Studio config presets](https://lmstudio.ai/docs/app/basics/presets)
- [Wave presets](https://docs.waveterm.dev/presets)
- [Renovate shareable config presets](https://docs.renovatebot.com/config-presets/)
- [Alacritty configuration](https://alacritty.org/config-alacritty.html)
- `docs/decisions/0004-config-locations.md` (superseded for the file layout)
