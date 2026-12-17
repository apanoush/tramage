# 0014 Rename to Tramage

## Context

The application and workspace crates were named after the output technique,
`halftone`. The top-level `halftone` crate name is already taken on crates.io by
an unrelated terminal ASCII splash-art crate, so the project cannot publish
under that name. A rename should also satisfy the local naming note: short,
precise to the main action, memorable, easy to search, and not colliding with
similar software.

The core action is turning images and 3D meshes into vector halftone SVG.
`tramage` is the French term for the halftoning and dithering process. It is
short, names the action directly, sounds natural in French, and differs from
the existing `halftone` crate name. On 2026-12-17 the crates.io API returned not
found for `tramage`, `tramage-core`, `tramage-cli` and `tramage-gui`.

## Decision

- Rename the workspace crates and directories to `tramage-core`,
  `tramage-cli` and `tramage-gui`, with binaries `tramage` and `tramage-gui`.
- Use Tramage for application identity: CLI and window names, GUI app type and
  header, package descriptions, WiX product names, documentation and site
  templates.
- Keep `halftone` where it names the technique or code concept, including
  `HalftoneSettings`, the `halftone` pattern module, and the external
  `tfuxu/Halftone` and `halftone` crate references in decision records.
- Change `APP_NAME` from `halftone` to `tramage`, moving user configuration and
  presets to the platform paths under `tramage/`. There is no fallback to the
  old directory; users move their own config files.
- Change the default CLI and GUI export filename suffix from `.halftone.svg` to
  `.tramage.svg`.
- Keep the existing `github.com/apanoush/halftone` repository URLs until the
  GitHub repository itself is renamed.

## Alternatives considered

- **Keep Halftone and publish under another crate name.** Avoids a rename, but
  separates the package name from the application and documentation identity.
  Rejected because the top-level `halftone` name is unavailable.
- **Stipple, Benday or Trame.** Good domain terms, but all three crate names
  are taken on crates.io, and Stipple is also a Rust UI toolkit. Rejected.
- **Dotpress.** Free on crates.io, but existing Dotpress and Dot Press image
  tools already offer halftone and SVG export, directly colliding with the
  naming note's rule about similar software. Rejected.
- **Gravure, Dotgain or Aquatint.** Free printmaking terms, but Gravure leans
  toward engraving rather than halftoning, Dotgain is jargon with noisy search
  results, and Aquatint is less direct and harder to spell. `tramage` is the
  exact action term. Rejected.

## Consequences

- The app and crates can be published without colliding with the existing
  `halftone` crate. The names are not reserved until the first publish.
- Existing user config and presets under the old `halftone/` directories are
  ignored and must be moved to the new `tramage/` directories manually.
- Default exports are named `<stem>.tramage.svg`.
- Repository links remain pointed at the old repository name until the GitHub
  repository is renamed separately.

## Sources

- Local naming note: `../naming.md`
- crates.io API availability check for `tramage`, `tramage-core`,
  `tramage-cli` and `tramage-gui`, 2026-12-17:
  `https://crates.io/api/v1/crates/tramage`
- Existing conflicting crate: `https://crates.io/api/v1/crates/halftone`
