# tramage-gui

`tramage-gui` is the iced desktop interface for `tramage-core`. It loads an image or OBJ into memory, renders previews as settings change, and exports full-resolution SVG files.

## Design

The application keeps the loaded source in `LoadedSource`. Images are stored as `LoadedImage` with the full-resolution raster for exports plus a cached copy fitted to the 720 px reference for interactive previews. Meshes are stored as an `Arc<Mesh>` and rasterized directly for each preview. `build_job` constructs a `pipeline::Job` from the current settings and camera, optionally capping the preview canvas at `PREVIEW_MAX` (720 px).

Previews use two tracks. The fast track renders from the cached preview source and appears first; the exact track renders the export job at full resolution and replaces the fast image when ready. Each track allows one render in flight, results carry the revision they were rendered for, and a changed parameter supersedes older results. The footer marks the visible fast image with `Fast preview` and shows background work labels such as `Rendering preview...`, `Rendering exact preview...`, `Loading...` and `Exporting SVG...`.

The left panel shows controls that affect the current pattern family. Every slider has a numeric text box. Image previews use iced's image viewer with zoom up to 8x and drag-to-pan; meshes use mouse drag events to adjust camera rotation. `Export SVG` opens a small dialog with an optional zero-margin crop for that export. The dialog calls `HalftoneSettings::with_tight_crop`, leaving the stored canvas and preview settings untouched. Configuration and theme resolution come from `tramage-core`; `iced_theme` maps the configured `ThemeName` to an iced theme.

## Key interfaces

- `Tramage::new`, `Tramage::update` and `Tramage::view` implement the iced application lifecycle.
- `source::load_image`, `source::load_mesh`, `source::build_job` and `source::mesh_dimensions` prepare render jobs and preview caches.
- `preview::rasterize_svg` rasterizes the rendered SVG with `resvg` for display.
- `Tramage::schedule_preview`, `Tramage::finish_preview`, `Tramage::export_settings` and `Tramage::save_preset` handle preview scheduling, export options and preset saving.
