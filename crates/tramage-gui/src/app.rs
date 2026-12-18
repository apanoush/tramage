//! Application state, messages and view.

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use iced::widget::{
    Stack, button, checkbox, column, container, image, mouse_area, pick_list, row, scrollable,
    slider, space, text, text_input,
};
use iced::{Alignment, Background, Color, ContentFit, Element, Length, Point, Task, Theme, mouse};
use tramage_core::config;
use tramage_core::mesh::Mesh;
use tramage_core::output_name;
use tramage_core::pipeline::{self, Job};
use tramage_core::render3d::Camera;
use tramage_core::{
    AppConfig, ColorMode, ColorSet, Family, HalftoneSettings, PatternStyle, Rgba, SCREEN_REFERENCE,
    ThemeName,
};

use crate::preview::{self, PreviewImage};
use crate::source::{self, LoadedSource};

/// Longest side of the preview canvas, in pixels.
///
/// Must match the engine's screen reference so the preview stays a faithful
/// downscale of the exported SVG.
const PREVIEW_MAX: u32 = SCREEN_REFERENCE;

/// Families offered in the UI.
const FAMILIES: [Family; 3] = Family::ALL;
const COLOR_SETS: [ColorSet; 6] = [
    ColorSet::Ink,
    ColorSet::Mono,
    ColorSet::GameBoy,
    ColorSet::Cga,
    ColorSet::Pico8,
    ColorSet::Auto,
];
const COLOR_MODES: [ColorMode; 2] = [ColorMode::Mono, ColorMode::Cmyk];
const BAYER_SIZES: [u8; 2] = [4, 8];

/// A numeric parameter controlled by a slider and a text box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    CellSize,
    Angle,
    MaxDotScale,
    Contrast,
    Brightness,
    Gamma,
    RotX,
    RotY,
    RotZ,
    Zoom,
    Ambient,
    Fov,
    CropMargin,
}

/// Number of variants in [`Param`].
const PARAM_COUNT: usize = 13;

impl Param {
    /// Every numeric parameter, in display order.
    const ALL: [Self; PARAM_COUNT] = [
        Self::CellSize,
        Self::Angle,
        Self::MaxDotScale,
        Self::Contrast,
        Self::Brightness,
        Self::Gamma,
        Self::RotX,
        Self::RotY,
        Self::RotZ,
        Self::Zoom,
        Self::Ambient,
        Self::Fov,
        Self::CropMargin,
    ];

    /// Array index for per-parameter state.
    fn index(self) -> usize {
        self as usize
    }

    /// Whether the parameter belongs to the mesh camera.
    fn is_camera(self) -> bool {
        matches!(
            self,
            Self::RotX | Self::RotY | Self::RotZ | Self::Zoom | Self::Ambient | Self::Fov
        )
    }

    /// Label shown above the control.
    fn label(self) -> &'static str {
        match self {
            Self::CellSize => "Cell size",
            Self::Angle => "Angle",
            Self::MaxDotScale => "Dot scale",
            Self::Contrast => "Contrast",
            Self::Brightness => "Brightness",
            Self::Gamma => "Gamma",
            Self::RotX => "Rotate X",
            Self::RotY => "Rotate Y",
            Self::RotZ => "Rotate Z",
            Self::Zoom => "Zoom",
            Self::Ambient => "Ambient",
            Self::Fov => "FOV",
            Self::CropMargin => "Crop margin",
        }
    }

    /// Whether the parameter changes the output for the current settings.
    ///
    /// Palette quantization and glyph rendering are axis-aligned and have no
    /// dot size, so Angle and Dot scale only apply to the Dots family.
    fn is_relevant(self, settings: &HalftoneSettings) -> bool {
        match self {
            Self::Angle | Self::MaxDotScale => settings.style.family() == Family::Dots,
            _ => true,
        }
    }

    /// Slider range.
    fn range(self) -> RangeInclusive<f32> {
        match self {
            Self::CellSize => 1.0..=40.0,
            Self::Angle | Self::RotX | Self::RotY | Self::RotZ => -180.0..=180.0,
            Self::MaxDotScale => 0.2..=1.6,
            Self::Contrast => 0.2..=2.5,
            Self::Brightness => -0.5..=0.5,
            Self::Gamma => 0.3..=3.0,
            Self::Zoom => 0.2..=3.0,
            Self::Ambient => 0.0..=1.0,
            Self::Fov => 20.0..=90.0,
            Self::CropMargin => 0.0..=40.0,
        }
    }

    /// Slider step, also used to snap typed values.
    fn step(self) -> f32 {
        match self {
            Self::CellSize | Self::CropMargin => 0.5,
            Self::Angle | Self::RotX | Self::RotY | Self::RotZ | Self::Fov => 1.0,
            Self::MaxDotScale | Self::Contrast | Self::Gamma | Self::Zoom => 0.05,
            Self::Brightness => 0.01,
            Self::Ambient => 0.02,
        }
    }

    /// Current value.
    fn value(self, settings: &HalftoneSettings, camera: &Camera) -> f32 {
        match self {
            Self::CellSize => settings.cell_size,
            Self::Angle => settings.angle,
            Self::MaxDotScale => settings.max_dot_scale,
            Self::Contrast => settings.contrast,
            Self::Brightness => settings.brightness,
            Self::Gamma => settings.gamma,
            Self::RotX => camera.rotation[0],
            Self::RotY => camera.rotation[1],
            Self::RotZ => camera.rotation[2],
            Self::Zoom => camera.zoom,
            Self::Ambient => camera.ambient,
            Self::Fov => camera.fov,
            Self::CropMargin => settings.crop_margin,
        }
    }

    /// Store a value, clamped to [`Param::range`].
    fn set(self, settings: &mut HalftoneSettings, camera: &mut Camera, value: f32) {
        let range = self.range();
        let value = value.clamp(*range.start(), *range.end());
        match self {
            Self::CellSize => settings.cell_size = value,
            Self::Angle => settings.angle = value,
            Self::MaxDotScale => settings.max_dot_scale = value,
            Self::Contrast => settings.contrast = value,
            Self::Brightness => settings.brightness = value,
            Self::Gamma => settings.gamma = value,
            Self::RotX => camera.rotation[0] = value,
            Self::RotY => camera.rotation[1] = value,
            Self::RotZ => camera.rotation[2] = value,
            Self::Zoom => camera.zoom = value,
            Self::Ambient => camera.ambient = value,
            Self::Fov => camera.fov = value,
            Self::CropMargin => settings.crop_margin = value,
        }
    }

    /// Round a typed value to the slider step.
    fn snap(self, value: f32) -> f32 {
        let step = self.step();
        (value / step).round() * step
    }
}

/// All events the UI can produce.
#[derive(Clone, Debug)]
pub enum Message {
    OpenImage,
    OpenMesh,
    ImageChosen(Option<PathBuf>),
    MeshChosen(Option<PathBuf>),
    ImageLoaded(u64, PathBuf, Result<Arc<source::LoadedImage>, String>),
    MeshLoaded(u64, PathBuf, Result<Mesh, String>),
    Export,
    ExportChosen(Option<PathBuf>, bool),
    ExportReady(ExportOutcome),
    ExportDialogCancel,
    ExportDialogCropToggled(bool),
    ExportDialogConfirm,

    PresetSelected(String),
    PresetNameChanged(String),
    SavePreset,

    FamilySelected(Family),
    ColorSetSelected(ColorSet),
    StyleSelected(PatternStyle),
    ColorModeSelected(ColorMode),
    BayerSizeSelected(u8),
    InvertToggled(bool),
    CropToggled(bool),
    ParamSlider(Param, f32),
    ParamText(Param, String),
    ParamSubmit(Param),
    ForegroundChanged(String),
    BackgroundChanged(String),
    WidthChanged(String),
    HeightChanged(String),

    PreviewPressed,
    PreviewReleased,
    PreviewMoved(Point),
    PreviewReady(u64, PreviewQuality, PreviewOutcome),
}

/// Which render produced the visible preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewQuality {
    /// Fast interactive render from the cached 720 px source.
    Fast,
    /// Exact render of the export job, rasterized at preview size.
    Exact,
}

/// Result of a background preview render.
#[derive(Clone, Debug)]
pub struct PreviewOutcome {
    preview: Option<PreviewImage>,
    status: String,
    error: Option<String>,
}

/// Result of a background export.
#[derive(Clone, Debug)]
pub struct ExportOutcome {
    status: String,
    error: Option<String>,
}

/// The application.
pub struct Tramage {
    config: AppConfig,
    presets: Vec<String>,
    settings: HalftoneSettings,
    theme: iced::Theme,
    camera: Camera,
    source: LoadedSource,
    source_label: String,
    preview: Option<PreviewImage>,
    /// Bumped by every change that invalidates the preview.
    revision: u64,
    /// Revision the fast and exact tracks were last started for.
    fast_started: Option<u64>,
    exact_started: Option<u64>,
    fast_in_flight: bool,
    exact_in_flight: bool,
    /// Quality of the visible preview, when one is shown.
    preview_quality: Option<PreviewQuality>,
    /// Revision of the visible preview.
    preview_revision: u64,
    /// Generation of the source load in flight, used to drop stale results.
    load_id: u64,
    loading: bool,
    exporting: bool,
    export_dialog_open: bool,
    export_crop: bool,
    dragging: bool,
    last_point: Option<Point>,

    preset_name: Option<String>,
    preset_field: String,
    foreground_text: String,
    background_text: String,
    width_text: String,
    height_text: String,
    param_text: [String; PARAM_COUNT],
    config_path: Option<PathBuf>,
    status: String,
    error: Option<String>,
    warnings: Vec<String>,
}

impl Tramage {
    /// Build the application and start the initial preview, if any.
    pub fn new(initial: Option<PathBuf>) -> (Self, Task<Message>) {
        let mut app = match config::load(None, None) {
            Ok(config) => {
                for warning in &config.warnings {
                    eprintln!("warning: {warning}");
                }
                Self::from_config(config)
            }
            Err(error) => {
                let mut app = Self::from_config(AppConfig::default());
                app.error = Some(error.to_string());
                app
            }
        };
        let task = match initial {
            Some(path) => app.begin_image_load(path),
            None => Task::none(),
        };
        (app, task)
    }

    /// Start decoding an image in the background.
    fn begin_image_load(&mut self, path: PathBuf) -> Task<Message> {
        self.load_id = self.load_id.wrapping_add(1);
        self.loading = true;
        self.error = None;
        let load_id = self.load_id;
        let message_path = path.clone();
        Task::perform(decode_image(path), move |result| {
            Message::ImageLoaded(load_id, message_path, result)
        })
    }

    /// Start loading a mesh in the background.
    fn begin_mesh_load(&mut self, path: PathBuf) -> Task<Message> {
        self.load_id = self.load_id.wrapping_add(1);
        self.loading = true;
        self.error = None;
        let load_id = self.load_id;
        let message_path = path.clone();
        Task::perform(decode_mesh(path), move |result| {
            Message::MeshLoaded(load_id, message_path, result)
        })
    }

    /// Install a decoded image, replacing any current source.
    fn install_image(&mut self, path: &Path, image: Arc<source::LoadedImage>) {
        self.source = LoadedSource::image(image);
        self.source_label = file_label(path);
        self.sync_text_fields();
        self.error = None;
        self.mark_dirty();
    }

    /// Install a loaded mesh, replacing any current source.
    fn install_mesh(&mut self, path: &Path, mesh: Mesh) {
        self.source = LoadedSource::mesh(mesh);
        self.source_label = file_label(path);
        self.sync_text_fields();
        self.error = None;
        self.mark_dirty();
    }

    /// Build the application around a specific configuration.
    ///
    /// Used by tests so they do not depend on the ambient user config.
    pub fn from_config(config: AppConfig) -> Self {
        let settings = config.resolve(&config.default_preset).unwrap_or_default();
        let camera = Camera::default();
        let theme = iced_theme(config.theme);
        let param_text = Param::ALL.map(|param| format_number(param.value(&settings, &camera)));
        let presets = config
            .preset_names()
            .into_iter()
            .map(str::to_string)
            .collect();
        let warnings = config.warnings.clone();
        let mut app = Self {
            preset_name: Some(config.default_preset.clone()),
            config,
            presets,
            settings,
            theme,
            camera,
            source: LoadedSource::None,
            source_label: String::from("no source"),
            preview: None,
            revision: 0,
            fast_started: None,
            exact_started: None,
            fast_in_flight: false,
            exact_in_flight: false,
            preview_quality: None,
            preview_revision: 0,
            load_id: 0,
            loading: false,
            exporting: false,
            export_dialog_open: false,
            export_crop: false,
            dragging: false,
            last_point: None,
            preset_field: String::new(),
            foreground_text: String::new(),
            background_text: String::new(),
            width_text: String::new(),
            height_text: String::new(),
            param_text,
            config_path: config::user_config_path(),
            status: String::from("Open an image or an OBJ mesh to begin."),
            error: None,
            warnings,
        };
        app.sync_text_fields();
        app
    }

    /// Current GUI theme, read by the iced application builder.
    pub fn theme(&self) -> iced::Theme {
        self.theme.clone()
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        let mut task = Task::none();
        match message {
            Message::OpenImage => {
                task = Task::perform(pick_image(), Message::ImageChosen);
            }
            Message::OpenMesh => {
                task = Task::perform(pick_mesh(), Message::MeshChosen);
            }
            Message::ImageChosen(path) => {
                if let Some(path) = path {
                    task = self.begin_image_load(path);
                }
            }
            Message::MeshChosen(path) => {
                if let Some(path) = path {
                    task = self.begin_mesh_load(path);
                }
            }
            Message::ImageLoaded(load_id, path, result) => {
                if load_id == self.load_id {
                    self.loading = false;
                    match result {
                        Ok(image) => self.install_image(&path, image),
                        Err(message) => self.error = Some(message),
                    }
                }
            }
            Message::MeshLoaded(load_id, path, result) => {
                if load_id == self.load_id {
                    self.loading = false;
                    match result {
                        Ok(mesh) => self.install_mesh(&path, mesh),
                        Err(message) => self.error = Some(message),
                    }
                }
            }
            Message::Export => {
                if self.source.is_loaded() && !self.exporting {
                    self.export_dialog_open = true;
                    self.export_crop = false;
                }
            }
            Message::ExportDialogCropToggled(value) => self.export_crop = value,
            Message::ExportDialogCancel => self.export_dialog_open = false,
            Message::ExportDialogConfirm => {
                self.export_dialog_open = false;
                let name = self.export_name();
                let crop = self.export_crop;
                task = Task::perform(save_svg(name), move |path| {
                    Message::ExportChosen(path, crop)
                });
            }
            Message::ExportChosen(path, tight_crop) => {
                if let Some(path) = path {
                    if !self.exporting {
                        self.exporting = true;
                        self.error = None;
                        task = Task::perform(
                            export_svg(
                                self.source.clone(),
                                self.export_settings(tight_crop),
                                self.camera.clone(),
                                path,
                            ),
                            Message::ExportReady,
                        );
                    }
                }
            }
            Message::ExportReady(outcome) => {
                self.exporting = false;
                if let Some(error) = outcome.error {
                    self.error = Some(error);
                } else {
                    self.status = outcome.status;
                    self.error = None;
                }
            }
            Message::PreviewReady(revision, quality, outcome) => {
                self.finish_preview(revision, quality, outcome);
            }

            Message::PresetSelected(name) => {
                if let Some(settings) = self.config.resolve(&name) {
                    self.settings = settings;
                    self.preset_name = Some(name);
                    self.sync_text_fields();
                    self.error = None;
                    self.mark_dirty();
                }
            }
            Message::PresetNameChanged(name) => self.preset_field = name,
            Message::SavePreset => self.save_preset(),

            Message::FamilySelected(value) => self.edit(|s| s.style = value.default_style()),
            Message::ColorSetSelected(value) => self.edit(|s| s.color_set = value),
            Message::StyleSelected(value) => self.edit(|s| s.style = value),
            Message::ColorModeSelected(value) => self.edit(|s| s.color_mode = value),
            Message::BayerSizeSelected(value) => self.edit(|s| s.bayer_size = value),
            Message::InvertToggled(value) => self.edit(|s| s.invert = value),
            Message::CropToggled(value) => self.edit(|s| s.crop = value),
            Message::ParamSlider(param, value) => {
                self.apply_param(param, value);
                self.param_text[param.index()] =
                    format_number(param.value(&self.settings, &self.camera));
            }
            Message::ParamText(param, text) => {
                self.param_text[param.index()] = text.clone();
                if let Ok(value) = text.trim().parse::<f32>() {
                    if value.is_finite() {
                        self.apply_param(param, param.snap(value));
                    }
                }
            }
            Message::ParamSubmit(param) => {
                self.param_text[param.index()] =
                    format_number(param.value(&self.settings, &self.camera));
            }
            Message::ForegroundChanged(value) => {
                self.foreground_text = value;
                if let Some(color) = Rgba::from_hex(&self.foreground_text) {
                    self.edit(|s| s.foreground = color);
                }
            }
            Message::BackgroundChanged(value) => {
                self.background_text = value;
                if let Some(color) = Rgba::from_hex(&self.background_text) {
                    self.edit(|s| s.background = color);
                }
            }
            Message::WidthChanged(value) => {
                self.width_text = value;
                self.settings.width = parse_dimension(&self.width_text);
                self.preset_name = None;
                self.mark_dirty();
            }
            Message::HeightChanged(value) => {
                self.height_text = value;
                self.settings.height = parse_dimension(&self.height_text);
                self.preset_name = None;
                self.mark_dirty();
            }

            Message::PreviewPressed => {
                self.dragging = self.source.is_mesh();
                self.last_point = None;
            }
            Message::PreviewReleased => {
                self.dragging = false;
                self.last_point = None;
            }
            Message::PreviewMoved(point) => {
                if self.dragging {
                    if let Some(last) = self.last_point {
                        let dx = point.x - last.x;
                        let dy = point.y - last.y;
                        self.camera.rotation[1] += dx * 0.4;
                        self.camera.rotation[0] =
                            (self.camera.rotation[0] - dy * 0.4).clamp(-89.0, 89.0);
                        self.param_text[Param::RotX.index()] =
                            format_number(self.camera.rotation[0]);
                        self.param_text[Param::RotY.index()] =
                            format_number(self.camera.rotation[1]);
                        self.mark_dirty();
                    }
                    self.last_point = Some(point);
                }
            }
        }

        Task::batch([task, self.schedule_preview()])
    }

    /// Apply a settings mutation and mark the preview stale.
    fn edit(&mut self, mutate: impl FnOnce(&mut HalftoneSettings)) {
        mutate(&mut self.settings);
        self.preset_name = None;
        self.mark_dirty();
    }

    /// Apply a numeric parameter and mark the preview stale.
    ///
    /// Editing a settings field drops the preset selection; moving the mesh
    /// camera does not, because camera state is not part of a preset.
    fn apply_param(&mut self, param: Param, value: f32) {
        param.set(&mut self.settings, &mut self.camera, value);
        if !param.is_camera() {
            self.preset_name = None;
        }
        self.mark_dirty();
    }

    fn mark_dirty(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    fn sync_text_fields(&mut self) {
        self.foreground_text = self.settings.foreground.to_hex();
        self.background_text = self.settings.background.to_hex();
        self.width_text = self
            .settings
            .width
            .map(|v| v.to_string())
            .unwrap_or_default();
        self.height_text = self
            .settings
            .height
            .map(|v| v.to_string())
            .unwrap_or_default();
        self.sync_param_texts();
    }

    /// Refresh every numeric text box from the current settings and camera.
    fn sync_param_texts(&mut self) {
        for param in Param::ALL {
            let value = param.value(&self.settings, &self.camera);
            self.param_text[param.index()] = format_number(value);
        }
    }

    /// Start the fast and exact preview tracks for the current revision.
    ///
    /// The fast track renders from the cached 720 px source and appears
    /// quickly. The exact track renders the export job at full resolution and
    /// replaces it when ready. Each track allows one render in flight, so a
    /// slow exact render never blocks a newer fast one.
    fn schedule_preview(&mut self) -> Task<Message> {
        if !self.source.is_loaded() {
            self.fast_started = Some(self.revision);
            self.exact_started = Some(self.revision);
            self.fast_in_flight = false;
            self.exact_in_flight = false;
            self.preview = None;
            self.preview_quality = None;
            return Task::none();
        }

        let mut tasks = Vec::new();
        if !self.fast_in_flight && self.fast_started != Some(self.revision) {
            self.fast_started = Some(self.revision);
            self.fast_in_flight = true;
            tasks.push(self.start_preview(self.revision, PreviewQuality::Fast));
        }
        if !self.exact_in_flight && self.exact_started != Some(self.revision) {
            self.exact_started = Some(self.revision);
            self.exact_in_flight = true;
            tasks.push(self.start_preview(self.revision, PreviewQuality::Exact));
        }
        Task::batch(tasks)
    }

    /// Build one preview task for `revision` at the requested quality.
    fn start_preview(&self, revision: u64, quality: PreviewQuality) -> Task<Message> {
        let source = self.source.clone();
        let settings = self.settings.clone();
        let camera = self.camera.clone();
        let preview_max = match quality {
            PreviewQuality::Fast => Some(PREVIEW_MAX),
            PreviewQuality::Exact => None,
        };
        Task::perform(
            async move {
                let Some(job) = source::build_job(&source, &settings, &camera, preview_max) else {
                    return PreviewOutcome {
                        preview: None,
                        status: String::new(),
                        error: Some("nothing to render".to_string()),
                    };
                };
                render_preview(job).await
            },
            move |outcome| Message::PreviewReady(revision, quality, outcome),
        )
    }

    /// Apply a finished render, unless the settings moved on while it ran.
    ///
    /// Exact results win over fast results for the same revision, and a late
    /// fast result never replaces an exact image.
    fn finish_preview(&mut self, revision: u64, quality: PreviewQuality, outcome: PreviewOutcome) {
        match quality {
            PreviewQuality::Fast => self.fast_in_flight = false,
            PreviewQuality::Exact => self.exact_in_flight = false,
        }
        if revision != self.revision {
            return;
        }
        if quality == PreviewQuality::Fast
            && self.preview_quality == Some(PreviewQuality::Exact)
            && self.preview_revision == revision
        {
            return;
        }
        if let Some(error) = outcome.error {
            // Keep the visible preview; the error is reported in the footer.
            self.error = Some(error);
            return;
        }
        self.preview = outcome.preview;
        self.preview_quality = self.preview.as_ref().map(|_| quality);
        self.preview_revision = revision;
        self.status = outcome.status;
        self.error = None;
    }

    /// Whether the visible preview is the fast approximation.
    fn preview_is_fast(&self) -> bool {
        self.preview_quality == Some(PreviewQuality::Fast)
    }

    /// Label for the footer while background work is running.
    fn busy_label(&self) -> Option<&'static str> {
        if self.loading {
            Some("Loading...")
        } else if self.exporting {
            Some("Exporting SVG...")
        } else if self.exact_in_flight {
            Some("Rendering exact preview...")
        } else if self.fast_in_flight
            && !(self.preview_quality == Some(PreviewQuality::Exact)
                && self.preview_revision == self.revision)
        {
            // The extra fast render is redundant once the exact image for this
            // revision is already on screen.
            Some("Rendering preview...")
        } else {
            None
        }
    }

    fn save_preset(&mut self) {
        let name = self.preset_field.trim().to_string();
        if name.is_empty() {
            self.error = Some("Enter a preset name before saving.".to_string());
            return;
        }
        let target = match config::save_target(None) {
            Ok(path) => path,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        match config::save_preset(&target, &name, &self.settings) {
            Ok(()) => {
                self.config = config::load(None, None).unwrap_or_default();
                self.warnings = self.config.warnings.clone();
                self.theme = iced_theme(self.config.theme);
                self.presets = self
                    .config
                    .preset_names()
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                self.preset_name = Some(name.clone());
                self.preset_field.clear();
                self.status = format!("saved preset '{name}' to {}", target.display());
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn export_name(&self) -> String {
        output_name::default_svg_file_name(Path::new(&self.source_label))
    }

    /// Settings for one export.
    ///
    /// The export dialog's tight crop overrides the canvas crop with a zero
    /// margin for that export only; the app settings are left untouched.
    fn export_settings(&self, tight_crop: bool) -> HalftoneSettings {
        if tight_crop {
            self.settings.with_tight_crop()
        } else {
            self.settings.clone()
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let body = row![scrollable(self.sidebar()).width(340), self.canvas()].height(Length::Fill);
        let base = column![self.header(), body, self.footer()]
            .spacing(10)
            .padding(12);
        if !self.export_dialog_open {
            return base.into();
        }
        let backdrop = mouse_area(
            container(space::vertical())
                .width(Length::Fill)
                .height(Length::Fill)
                .style(dialog_backdrop_style),
        )
        .on_press(Message::ExportDialogCancel);
        let card = container(self.export_dialog())
            .padding(20)
            .style(dialog_card_style);
        Stack::new()
            .push(base)
            .push(backdrop)
            .push(
                container(card)
                    .center(Length::Fill)
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .into()
    }

    /// The modal shown before choosing an export path.
    fn export_dialog(&self) -> Element<'_, Message> {
        column![
            text("Export SVG").size(20),
            text(self.source_label.as_str()).size(13),
            text("Crop empty space trims to the ink bounding box with no margin for this export. The canvas settings and preview are unchanged.")
                .size(12),
            checkbox(self.export_crop)
                .label("Crop empty space")
                .on_toggle(Message::ExportDialogCropToggled),
            row![
                button("Cancel").on_press(Message::ExportDialogCancel),
                button("Export...").on_press(Message::ExportDialogConfirm),
            ]
            .spacing(8),
        ]
        .spacing(14)
        .width(360)
        .into()
    }

    fn header(&self) -> Element<'_, Message> {
        let open_image = button("Open image").on_press(Message::OpenImage);
        let open_mesh = button("Open mesh").on_press(Message::OpenMesh);
        let export = button("Export SVG").on_press_maybe(
            (self.source.is_loaded() && !self.exporting).then_some(Message::Export),
        );

        row![
            text("Tramage").size(22),
            text(self.source_label.as_str()).size(14),
            space::horizontal(),
            open_image,
            open_mesh,
            export,
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }

    fn footer(&self) -> Element<'_, Message> {
        let message: Element<'_, Message> = match &self.error {
            Some(error) => text(format!("Error: {error}"))
                .color(Color::from_rgb(1.0, 0.45, 0.45))
                .into(),
            None => match self.busy_label() {
                Some(label) => text(label).color(Color::from_rgb(0.55, 0.78, 1.0)).into(),
                None => text(self.status.as_str()).into(),
            },
        };
        let mut line = row![message].spacing(8).align_y(Alignment::Center);
        if self.preview_is_fast() {
            line = line.push(
                text("Fast preview")
                    .size(12)
                    .color(Color::from_rgb(0.95, 0.75, 0.4)),
            );
        }
        let config_line = match (&self.config_path, config::user_presets_path()) {
            (Some(config), Some(presets)) => format!(
                "config: {} | presets: {}",
                config.display(),
                presets.display()
            ),
            (Some(config), None) => format!("config: {}", config.display()),
            (None, _) => String::from("config: built-ins only"),
        };
        let mut details = column![line].spacing(2).width(Length::Fill);
        if let Some(warning) = self.warnings.first() {
            let count = self.warnings.len();
            let prefix = if count > 1 {
                format!("config warning ({count}): ")
            } else {
                String::from("config warning: ")
            };
            details = details.push(
                text(format!("{prefix}{warning}"))
                    .size(12)
                    .color(Color::from_rgb(0.95, 0.75, 0.4)),
            );
        }
        details = details.push(text(config_line).size(12));
        container(details).width(Length::Fill).into()
    }

    fn sidebar(&self) -> Element<'_, Message> {
        let mut sections = column![].spacing(14).padding(2);

        // Source.
        let source_info = match self.source.dimensions() {
            Some((width, height)) => format!("{} ({}x{})", self.source_label, width, height),
            None if self.source.is_loaded() => self.source_label.clone(),
            None => String::from("none"),
        };
        sections = sections.push(section("Source", text(source_info).into()));

        // Presets.
        let preset_picker = pick_list(
            &self.presets[..],
            self.preset_name.clone(),
            Message::PresetSelected,
        )
        .width(Length::Fill)
        .placeholder("custom");
        let save_row = row![
            text_input("new preset name", self.preset_field.as_str())
                .on_input(Message::PresetNameChanged)
                .width(Length::Fill),
            button("Save").on_press(Message::SavePreset),
        ]
        .spacing(6);
        sections = sections.push(section(
            "Preset",
            column![preset_picker, save_row].spacing(6).into(),
        ));

        // Pattern.
        let mut pattern = column![
            labeled(
                "Family",
                pick_list(
                    &FAMILIES[..],
                    Some(self.settings.style.family()),
                    Message::FamilySelected
                )
                .width(Length::Fill)
            ),
            labeled(
                "Style",
                pick_list(
                    self.settings.style.family().styles(),
                    Some(self.settings.style),
                    Message::StyleSelected
                )
                .width(Length::Fill)
            ),
        ]
        .spacing(8);
        if self.settings.style.family() == Family::Palette {
            pattern = pattern.push(labeled(
                "Color set",
                pick_list(
                    &COLOR_SETS[..],
                    Some(self.settings.color_set),
                    Message::ColorSetSelected,
                )
                .width(Length::Fill),
            ));
        }
        if self.settings.color_set == ColorSet::Ink {
            pattern = pattern.push(labeled(
                "Color mode",
                pick_list(
                    &COLOR_MODES[..],
                    Some(self.settings.color_mode),
                    Message::ColorModeSelected,
                )
                .width(Length::Fill),
            ));
        }
        pattern = pattern.push(self.param_row(Param::CellSize));
        for param in [Param::Angle, Param::MaxDotScale] {
            if param.is_relevant(&self.settings) {
                pattern = pattern.push(self.param_row(param));
            }
        }
        if self.settings.style == PatternStyle::Ordered {
            pattern = pattern.push(labeled(
                "Matrix",
                pick_list(
                    &BAYER_SIZES[..],
                    Some(self.settings.bayer_size),
                    Message::BayerSizeSelected,
                )
                .width(Length::Fill),
            ));
        }
        sections = sections.push(section("Pattern", pattern.into()));

        // Tone.
        sections = sections.push(section(
            "Tone",
            column![
                self.param_row(Param::Contrast),
                self.param_row(Param::Brightness),
                self.param_row(Param::Gamma),
                checkbox(self.settings.invert)
                    .label("Invert source")
                    .on_toggle(Message::InvertToggled),
            ]
            .spacing(8)
            .into(),
        ));

        // Ink.
        sections = sections.push(section(
            "Ink",
            column![
                labeled(
                    "Foreground",
                    text_input("#000000", self.foreground_text.as_str())
                        .on_input(Message::ForegroundChanged)
                ),
                labeled(
                    "Background",
                    text_input("none", self.background_text.as_str())
                        .on_input(Message::BackgroundChanged)
                ),
            ]
            .spacing(8)
            .into(),
        ));

        // Canvas.
        let mut canvas = column![
            labeled(
                "Width",
                text_input("auto", self.width_text.as_str()).on_input(Message::WidthChanged)
            ),
            labeled(
                "Height",
                text_input("auto", self.height_text.as_str()).on_input(Message::HeightChanged)
            ),
            text("Leave empty to use the source size.").size(12),
            checkbox(self.settings.crop)
                .label("Crop empty space")
                .on_toggle(Message::CropToggled),
        ]
        .spacing(8);
        if self.settings.crop {
            canvas = canvas.push(self.param_row(Param::CropMargin));
        }
        sections = sections.push(section("Canvas", canvas.into()));

        // Camera.
        if self.source.is_mesh() {
            sections = sections.push(section(
                "Camera",
                column![
                    text("Drag the preview to rotate.").size(12),
                    self.param_row(Param::RotX),
                    self.param_row(Param::RotY),
                    self.param_row(Param::RotZ),
                    self.param_row(Param::Zoom),
                    self.param_row(Param::Ambient),
                    self.param_row(Param::Fov),
                ]
                .spacing(8)
                .into(),
            ));
        }

        sections.into()
    }

    /// A slider paired with an editable numeric text box.
    fn param_row(&self, param: Param) -> Element<'_, Message> {
        let value = param.value(&self.settings, &self.camera);
        column![
            text(param.label()).size(13),
            row![
                slider(param.range(), value, move |v| Message::ParamSlider(
                    param, v
                ))
                .step(param.step())
                .width(Length::Fill),
                text_input("", self.param_text[param.index()].as_str())
                    .on_input(move |text| Message::ParamText(param, text))
                    .on_submit(Message::ParamSubmit(param))
                    .width(68),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(3)
        .into()
    }

    fn canvas(&self) -> Element<'_, Message> {
        let mesh = self.source.is_mesh();
        let inner: Element<'_, Message> = match &self.preview {
            Some(preview) if mesh => image(preview.handle.clone())
                .content_fit(ContentFit::Contain)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            Some(preview) => image::viewer(preview.handle.clone())
                .content_fit(ContentFit::Contain)
                .min_scale(1.0)
                .max_scale(8.0)
                .scale_step(0.15)
                .width(Length::Fill)
                .height(Length::Fill)
                .into(),
            None if self.loading => text("Loading...").into(),
            None => text("Open an image or an OBJ mesh to begin.").into(),
        };
        let canvas = container(inner)
            .center(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(12)
            .style(canvas_style);
        if mesh {
            mouse_area(canvas)
                .on_press(Message::PreviewPressed)
                .on_release(Message::PreviewReleased)
                .on_move(Message::PreviewMoved)
                .interaction(mouse::Interaction::Grab)
                .into()
        } else {
            canvas.into()
        }
    }
}

impl Default for Tramage {
    fn default() -> Self {
        Self::new(None).0
    }
}

fn section<'a>(title: &'a str, body: Element<'a, Message>) -> Element<'a, Message> {
    column![text(title).size(16), body].spacing(6).into()
}

fn labeled<'a>(label: &'a str, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![text(label).size(13), control.into()]
        .spacing(3)
        .into()
}

fn canvas_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb(0.07, 0.07, 0.09))),
        border: iced::Border {
            color: Color::from_rgb(0.2, 0.2, 0.24),
            width: 1.0,
            radius: 6.0_f32.into(),
        },
        ..container::Style::default()
    }
}

fn dialog_backdrop_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))),
        ..container::Style::default()
    }
}

fn dialog_card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(Color::from_rgb(0.1, 0.1, 0.13))),
        border: iced::Border {
            color: Color::from_rgb(0.3, 0.3, 0.36),
            width: 1.0,
            radius: 8.0_f32.into(),
        },
        ..container::Style::default()
    }
}

/// Format a parameter value for its text box, trimming trailing zeros.
/// Render and rasterize a preview job.
///
/// This is CPU work, so [`Tramage::schedule_preview`] runs it through
/// `Task::perform` on the executor thread pool.
async fn render_preview(job: Job) -> PreviewOutcome {
    match pipeline::render(&job) {
        Ok(result) => PreviewOutcome {
            status: format!(
                "{}x{} px, {} shapes",
                result.width, result.height, result.shapes
            ),
            preview: preview::rasterize_svg(&result.svg, PREVIEW_MAX),
            error: None,
        },
        Err(error) => PreviewOutcome {
            preview: None,
            status: String::new(),
            error: Some(error.to_string()),
        },
    }
}

/// Decode an image and build its preview cache off the UI thread.
async fn decode_image(path: PathBuf) -> Result<Arc<source::LoadedImage>, String> {
    source::load_image(&path).map(Arc::new)
}

/// Parse an OBJ mesh off the UI thread.
async fn decode_mesh(path: PathBuf) -> Result<Mesh, String> {
    source::load_mesh(&path)
}

/// Render at full resolution and write the SVG off the UI thread.
async fn export_svg(
    source: LoadedSource,
    settings: HalftoneSettings,
    camera: Camera,
    path: PathBuf,
) -> ExportOutcome {
    let Some(job) = source::build_job(&source, &settings, &camera, None) else {
        return ExportOutcome {
            status: String::new(),
            error: Some("nothing to export".to_string()),
        };
    };
    match pipeline::render(&job) {
        Ok(result) => match std::fs::write(&path, &result.svg) {
            Ok(()) => ExportOutcome {
                status: format!("exported {} ({} shapes)", path.display(), result.shapes),
                error: None,
            },
            Err(error) => ExportOutcome {
                status: String::new(),
                error: Some(error.to_string()),
            },
        },
        Err(error) => ExportOutcome {
            status: String::new(),
            error: Some(error.to_string()),
        },
    }
}

/// Map a configured theme name to the iced built-in.
fn iced_theme(name: ThemeName) -> Theme {
    match name {
        ThemeName::Light => Theme::Light,
        ThemeName::Dark => Theme::Dark,
        ThemeName::Dracula => Theme::Dracula,
        ThemeName::Nord => Theme::Nord,
        ThemeName::SolarizedLight => Theme::SolarizedLight,
        ThemeName::SolarizedDark => Theme::SolarizedDark,
        ThemeName::GruvboxLight => Theme::GruvboxLight,
        ThemeName::GruvboxDark => Theme::GruvboxDark,
        ThemeName::CatppuccinLatte => Theme::CatppuccinLatte,
        ThemeName::CatppuccinFrappe => Theme::CatppuccinFrappe,
        ThemeName::CatppuccinMacchiato => Theme::CatppuccinMacchiato,
        ThemeName::CatppuccinMocha => Theme::CatppuccinMocha,
        ThemeName::TokyoNight => Theme::TokyoNight,
        ThemeName::TokyoNightStorm => Theme::TokyoNightStorm,
        ThemeName::TokyoNightLight => Theme::TokyoNightLight,
        ThemeName::KanagawaWave => Theme::KanagawaWave,
        ThemeName::KanagawaDragon => Theme::KanagawaDragon,
        ThemeName::KanagawaLotus => Theme::KanagawaLotus,
        ThemeName::Moonfly => Theme::Moonfly,
        ThemeName::Nightfly => Theme::Nightfly,
        ThemeName::Oxocarbon => Theme::Oxocarbon,
        ThemeName::Ferra => Theme::Ferra,
    }
}

fn format_number(value: f32) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text.is_empty() || text == "-0" {
        "0".to_string()
    } else {
        text.to_string()
    }
}

fn parse_dimension(value: &str) -> Option<u32> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        value.parse().ok()
    }
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

async fn pick_image() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter(
            "Images",
            &["png", "jpg", "jpeg", "webp", "bmp", "tiff", "ppm", "gif"],
        )
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn pick_mesh() -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("Wavefront OBJ", &["obj"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

async fn save_svg(default_name: String) -> Option<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("SVG", &["svg"])
        .set_file_name(default_name)
        .save_file()
        .await
        .map(|handle| handle.path().to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tramage_core::color::Rgba;
    use tramage_core::raster::Raster;

    fn solid(value: u8, size: u32) -> Raster {
        let mut raster = Raster::new(size, size);
        for y in 0..size {
            for x in 0..size {
                raster.set_pixel(x, y, Rgba::rgb(value, value, value));
            }
        }
        raster
    }

    fn loaded_source(raster: Raster) -> LoadedSource {
        LoadedSource::image(Arc::new(source::LoadedImage::new(raster)))
    }

    fn sample_mesh() -> Mesh {
        Mesh {
            positions: vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [0.0, 1.0, 0.0]],
            indices: vec![[0, 1, 2]],
        }
    }

    /// A white canvas with a black square in the middle.
    fn framed(size: u32, inner: u32) -> Raster {
        let mut raster = Raster::new(size, size);
        for y in 0..size {
            for x in 0..size {
                raster.set_pixel(x, y, Rgba::rgb(255, 255, 255));
            }
        }
        let start = (size - inner) / 2;
        for y in start..start + inner {
            for x in start..start + inner {
                raster.set_pixel(x, y, Rgba::BLACK);
            }
        }
        raster
    }

    fn tiny_preview() -> PreviewImage {
        PreviewImage {
            handle: iced::widget::image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]),
        }
    }

    /// Render the current state synchronously, as the background task would.
    fn render_now(app: &mut Tramage) {
        let source = app.source.clone();
        let settings = app.settings.clone();
        let camera = app.camera.clone();
        let revision = app.revision;
        app.fast_started = Some(revision);
        app.exact_started = Some(revision);
        app.fast_in_flight = true;
        app.exact_in_flight = true;
        for (quality, preview_max) in [
            (PreviewQuality::Fast, Some(PREVIEW_MAX)),
            (PreviewQuality::Exact, None),
        ] {
            let Some(job) = source::build_job(&source, &settings, &camera, preview_max) else {
                continue;
            };
            let outcome = iced::futures::executor::block_on(render_preview(job));
            app.finish_preview(revision, quality, outcome);
        }
        app.fast_in_flight = false;
        app.exact_in_flight = false;
    }

    #[test]
    fn opening_a_path_renders_a_preview() {
        let path = std::env::temp_dir().join(format!("tramage-open-{}.ppm", std::process::id()));
        std::fs::write(
            &path,
            "P3\n2 2\n255\n255 0 0  0 255 0  0 0 255  255 255 255\n",
        )
        .unwrap();
        let mut app = Tramage::from_config(AppConfig::default());
        let image = source::load_image(&path).unwrap();
        app.install_image(&path, Arc::new(image));
        render_now(&mut app);
        assert!(app.preview.is_some());
        assert_eq!(
            app.source_label,
            path.file_name().unwrap().to_string_lossy()
        );
        assert!(app.error.is_none(), "error: {:?}", app.error);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn changing_settings_regenerates_preview() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 32));
        let _ = app.update(Message::ParamSlider(Param::CellSize, 8.0));
        render_now(&mut app);
        assert!(app.preview.is_some());
        assert!(app.status.contains("shapes"), "status: {}", app.status);
        assert!(app.error.is_none(), "error: {:?}", app.error);
    }

    #[test]
    fn selecting_a_preset_updates_settings() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(120, 32));
        let _ = app.update(Message::PresetSelected("ink".to_string()));
        assert_eq!(app.settings.style, PatternStyle::Lines);
        render_now(&mut app);
        assert!(app.preview.is_some());
    }

    #[test]
    fn selecting_a_color_set_updates_settings() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(120, 32));
        let _ = app.update(Message::ColorSetSelected(ColorSet::GameBoy));
        assert_eq!(app.settings.color_set, ColorSet::GameBoy);
    }

    #[test]
    fn invalid_color_text_keeps_previous_value() {
        let mut app = Tramage::from_config(AppConfig::default());
        let before = app.settings.foreground;
        let _ = app.update(Message::ForegroundChanged("nope".to_string()));
        assert_eq!(app.settings.foreground, before);
        let _ = app.update(Message::ForegroundChanged("#ff0000".to_string()));
        assert_eq!(app.settings.foreground, Rgba::rgb(255, 0, 0));
    }

    #[test]
    fn dragging_rotates_only_meshes() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(255, 8));
        let _ = app.update(Message::PreviewPressed);
        assert!(!app.dragging);
    }

    #[test]
    fn family_relevance_hides_angle_and_dot_scale() {
        let dots = HalftoneSettings::default();
        assert!(Param::Angle.is_relevant(&dots));
        assert!(Param::MaxDotScale.is_relevant(&dots));

        for style in [
            PatternStyle::Ordered,
            PatternStyle::FloydSteinberg,
            PatternStyle::Riemersma,
            PatternStyle::Atkinson,
            PatternStyle::Ramp,
        ] {
            let settings = HalftoneSettings {
                style,
                ..HalftoneSettings::default()
            };
            assert!(!Param::Angle.is_relevant(&settings), "{style}");
            assert!(!Param::MaxDotScale.is_relevant(&settings), "{style}");
            assert!(Param::CellSize.is_relevant(&settings), "{style}");
            assert!(Param::Contrast.is_relevant(&settings), "{style}");
        }
    }

    #[test]
    fn palette_family_allows_one_pixel_cells() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(120, 32));
        let _ = app.update(Message::FamilySelected(Family::Palette));
        let _ = app.update(Message::ParamSlider(Param::CellSize, 0.5));
        assert_eq!(app.settings.cell_size, 1.0);
    }

    #[test]
    fn view_builds_for_every_family() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(120, 32));
        for family in Family::ALL {
            let _ = app.update(Message::FamilySelected(family));
            let _ = app.view();
        }
    }

    #[test]
    fn formats_numbers_without_trailing_zeros() {
        assert_eq!(format_number(6.0), "6");
        assert_eq!(format_number(12.5), "12.5");
        assert_eq!(format_number(-0.0), "0");
        assert_eq!(format_number(f32::NAN), "0");
    }

    #[test]
    fn numeric_text_starts_from_settings() {
        let app = Tramage::from_config(AppConfig::default());
        // The default preset resolves to a 6 px cell and a 45 degree screen.
        assert_eq!(app.param_text[Param::CellSize.index()], "6");
        assert_eq!(app.param_text[Param::Angle.index()], "45");
    }

    #[test]
    fn typed_numbers_update_settings_and_preview() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 32));
        let _ = app.update(Message::ParamText(Param::CellSize, "8".to_string()));
        assert_eq!(app.settings.cell_size, 8.0);
        assert_eq!(app.param_text[Param::CellSize.index()], "8");
        render_now(&mut app);
        assert!(app.preview.is_some());
        assert!(app.preset_name.is_none());
    }

    #[test]
    fn invalid_numbers_keep_the_previous_value() {
        let mut app = Tramage::from_config(AppConfig::default());
        let before = app.settings.cell_size;
        for text in ["", "abc", "-", "1.2.3"] {
            let _ = app.update(Message::ParamText(Param::CellSize, text.to_string()));
            assert_eq!(app.settings.cell_size, before, "text {text:?}");
        }
    }

    #[test]
    fn typed_numbers_are_snapped_and_clamped() {
        let mut app = Tramage::from_config(AppConfig::default());
        let _ = app.update(Message::ParamText(Param::CellSize, "12.34".to_string()));
        assert_eq!(app.settings.cell_size, 12.5);
        let _ = app.update(Message::ParamSubmit(Param::CellSize));
        assert_eq!(app.param_text[Param::CellSize.index()], "12.5");
        let _ = app.update(Message::ParamText(Param::CellSize, "999".to_string()));
        assert_eq!(app.settings.cell_size, 40.0);
        let _ = app.update(Message::ParamText(Param::Contrast, "-5".to_string()));
        assert_eq!(app.settings.contrast, 0.2);
    }

    #[test]
    fn slider_moves_refresh_the_number_box() {
        let mut app = Tramage::from_config(AppConfig::default());
        let _ = app.update(Message::ParamSlider(Param::Angle, 30.0));
        assert_eq!(app.param_text[Param::Angle.index()], "30");
    }

    #[test]
    fn camera_moves_keep_the_preset_selection() {
        let mut app = Tramage::from_config(AppConfig::default());
        let _ = app.update(Message::PresetSelected("classic".to_string()));
        let _ = app.update(Message::ParamSlider(Param::RotX, 10.0));
        assert_eq!(app.camera.rotation[0], 10.0);
        assert_eq!(app.preset_name.as_deref(), Some("classic"));
    }

    #[test]
    fn selecting_a_preset_refreshes_numbers_and_keeps_its_name() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(120, 32));
        let _ = app.update(Message::PresetSelected("ink".to_string()));
        assert_eq!(app.preset_name.as_deref(), Some("ink"));
        assert_eq!(app.param_text[Param::CellSize.index()], "6");
    }

    #[test]
    fn crop_toggle_updates_settings_and_margin() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 32));
        let _ = app.update(Message::CropToggled(true));
        assert!(app.settings.crop);
        assert!(app.preset_name.is_none());
        assert_eq!(app.param_text[Param::CropMargin.index()], "0");
        let _ = app.update(Message::ParamText(Param::CropMargin, "12".to_string()));
        assert_eq!(app.settings.crop_margin, 12.0);
        let _ = app.update(Message::CropToggled(false));
        assert!(!app.settings.crop);
    }

    #[test]
    fn crop_shrinks_the_preview() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(framed(48, 16));
        let _ = app.update(Message::CropToggled(true));
        render_now(&mut app);
        let dims = app.status.split(' ').next().unwrap();
        let (width, _) = dims.split_once('x').unwrap();
        assert!(width.parse::<u32>().unwrap() < 48, "status: {}", app.status);
        assert!(app.preview.is_some());
    }

    #[test]
    fn async_preview_renders_an_image() {
        let source = loaded_source(solid(0, 32));
        let job = source::build_job(
            &source,
            &HalftoneSettings::default(),
            &Camera::default(),
            Some(PREVIEW_MAX),
        )
        .unwrap();
        let outcome = iced::futures::executor::block_on(render_preview(job));
        assert!(outcome.preview.is_some());
        assert!(outcome.error.is_none());
        assert!(outcome.status.contains("shapes"));
    }

    fn preview_outcome(status: &str) -> PreviewOutcome {
        PreviewOutcome {
            preview: Some(tiny_preview()),
            status: status.to_string(),
            error: None,
        }
    }

    #[test]
    fn config_warnings_are_kept_for_the_footer() {
        let mut config = AppConfig::default();
        config.warnings.push("example warning".to_string());
        let app = Tramage::from_config(config);
        assert_eq!(app.warnings, vec!["example warning".to_string()]);
    }

    #[test]
    fn default_theme_is_neutral_dark() {
        let app = Tramage::from_config(AppConfig::default());
        assert_eq!(app.theme(), iced::Theme::Dark);
    }

    #[test]
    fn fresh_preview_results_apply() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.fast_in_flight = true;
        app.finish_preview(app.revision, PreviewQuality::Fast, preview_outcome("fresh"));
        assert!(app.preview.is_some());
        assert_eq!(app.preview_quality, Some(PreviewQuality::Fast));
        assert_eq!(app.status, "fresh");
        assert!(!app.fast_in_flight);
        assert_eq!(app.busy_label(), None);
    }

    #[test]
    fn exact_preview_replaces_fast() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.fast_in_flight = true;
        app.finish_preview(app.revision, PreviewQuality::Fast, preview_outcome("fast"));
        assert_eq!(app.preview_quality, Some(PreviewQuality::Fast));

        app.exact_in_flight = true;
        app.finish_preview(
            app.revision,
            PreviewQuality::Exact,
            preview_outcome("exact"),
        );
        assert_eq!(app.preview_quality, Some(PreviewQuality::Exact));
        assert_eq!(app.status, "exact");
        assert!(!app.exact_in_flight);
    }

    #[test]
    fn late_fast_does_not_replace_exact() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.exact_in_flight = true;
        app.finish_preview(
            app.revision,
            PreviewQuality::Exact,
            preview_outcome("exact"),
        );

        app.fast_in_flight = true;
        app.finish_preview(app.revision, PreviewQuality::Fast, preview_outcome("fast"));
        assert_eq!(app.preview_quality, Some(PreviewQuality::Exact));
        assert_eq!(app.status, "exact");
        assert!(!app.fast_in_flight);
    }

    #[test]
    fn fast_preview_is_marked_until_exact_arrives() {
        let mut app = Tramage::from_config(AppConfig::default());
        assert!(!app.preview_is_fast());
        app.fast_in_flight = true;
        app.finish_preview(app.revision, PreviewQuality::Fast, preview_outcome("fast"));
        assert!(app.preview_is_fast());
        app.exact_in_flight = true;
        app.finish_preview(
            app.revision,
            PreviewQuality::Exact,
            preview_outcome("exact"),
        );
        assert!(!app.preview_is_fast());
    }

    #[test]
    fn redundant_fast_render_does_not_show_busy_label() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.preview_quality = Some(PreviewQuality::Exact);
        app.preview_revision = app.revision;
        app.fast_in_flight = true;
        assert_eq!(app.busy_label(), None);
    }

    #[test]
    fn stale_preview_results_are_dropped() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.status = "before".to_string();
        let stale = app.revision;
        app.mark_dirty();
        app.fast_in_flight = true;
        app.finish_preview(stale, PreviewQuality::Fast, preview_outcome("stale"));
        assert!(app.preview.is_none());
        assert_eq!(app.status, "before");
        assert!(!app.fast_in_flight);
    }

    #[test]
    fn changes_during_a_render_schedule_one_follow_up() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 32));
        app.mark_dirty();
        let _ = app.schedule_preview();
        assert!(app.fast_in_flight);
        assert!(app.exact_in_flight);
        assert_eq!(app.busy_label(), Some("Rendering exact preview..."));
        let first = app.revision;

        app.mark_dirty();
        let _ = app.schedule_preview();
        // Both tracks are busy; the change waits for the running renders.
        assert_eq!(app.fast_started, Some(first));
        assert_eq!(app.exact_started, Some(first));
        assert!(app.fast_in_flight);
        assert!(app.exact_in_flight);

        // A stale fast result frees the fast track, which restarts at the
        // latest revision even though the exact render is still running.
        app.finish_preview(first, PreviewQuality::Fast, preview_outcome("stale"));
        assert!(!app.fast_in_flight);
        let _ = app.schedule_preview();
        assert!(app.fast_in_flight);
        assert_eq!(app.fast_started, Some(app.revision));

        // The stale exact result frees the exact track, which catches up too.
        app.finish_preview(first, PreviewQuality::Exact, preview_outcome("stale"));
        assert!(!app.exact_in_flight);
        let _ = app.schedule_preview();
        assert!(app.exact_in_flight);
        assert_eq!(app.exact_started, Some(app.revision));

        app.finish_preview(app.revision, PreviewQuality::Fast, preview_outcome("fast"));
        app.finish_preview(
            app.revision,
            PreviewQuality::Exact,
            preview_outcome("exact"),
        );
        assert_eq!(app.busy_label(), None);
        assert_eq!(app.preview_quality, Some(PreviewQuality::Exact));
        assert!(app.preview.is_some());
    }

    #[test]
    fn async_image_load_decodes_a_file() {
        let path = std::env::temp_dir().join(format!("tramage-decode-{}.ppm", std::process::id()));
        std::fs::write(
            &path,
            "P3\n2 2\n255\n255 0 0  0 255 0  0 0 255  255 255 255\n",
        )
        .unwrap();
        let image = iced::futures::executor::block_on(decode_image(path.clone())).unwrap();
        assert_eq!((image.full.width, image.full.height), (2, 2));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn loaded_image_installs_the_source_and_schedules_a_render() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.loading = true;
        app.load_id = 1;
        let image = source::LoadedImage::new(solid(0, 32));
        let _ = app.update(Message::ImageLoaded(
            1,
            PathBuf::from("photo.png"),
            Ok(Arc::new(image)),
        ));
        assert!(app.source.is_loaded());
        assert!(!app.loading);
        assert_eq!(app.source_label, "photo.png");
        assert!(app.fast_in_flight);
        assert!(app.exact_in_flight);
        assert_eq!(app.busy_label(), Some("Rendering exact preview..."));
    }

    #[test]
    fn stale_loads_are_ignored() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.loading = true;
        app.load_id = 2;
        let image = source::LoadedImage::new(solid(0, 32));
        let _ = app.update(Message::ImageLoaded(
            1,
            PathBuf::from("old.png"),
            Ok(Arc::new(image)),
        ));
        assert!(!app.source.is_loaded());
        assert!(app.loading);
        assert!(app.error.is_none());
    }

    #[test]
    fn failed_load_keeps_the_previous_source() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 32));
        app.loading = true;
        app.load_id = 1;
        let _ = app.update(Message::ImageLoaded(
            1,
            PathBuf::from("bad.png"),
            Err("boom".to_string()),
        ));
        assert!(app.source.is_loaded());
        assert!(!app.loading);
        assert_eq!(app.error.as_deref(), Some("boom"));
    }

    #[test]
    fn busy_label_prioritizes_loading_and_exporting() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.fast_in_flight = true;
        assert_eq!(app.busy_label(), Some("Rendering preview..."));
        app.exact_in_flight = true;
        assert_eq!(app.busy_label(), Some("Rendering exact preview..."));
        app.exporting = true;
        assert_eq!(app.busy_label(), Some("Exporting SVG..."));
        app.loading = true;
        assert_eq!(app.busy_label(), Some("Loading..."));
    }

    #[test]
    fn async_export_writes_an_svg() {
        let source = loaded_source(solid(0, 16));
        let settings = HalftoneSettings {
            width: Some(16),
            height: Some(16),
            ..HalftoneSettings::default()
        };
        let path = std::env::temp_dir().join(format!("tramage-export-{}.svg", std::process::id()));
        let outcome = iced::futures::executor::block_on(export_svg(
            source,
            settings,
            Camera::default(),
            path.clone(),
        ));
        assert!(outcome.error.is_none());
        assert!(outcome.status.contains("shapes"));
        let svg = std::fs::read_to_string(&path).unwrap();
        assert!(svg.contains("<svg"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn export_dialog_opens_with_crop_off() {
        let mut app = Tramage::from_config(AppConfig::default());
        let _ = app.update(Message::Export);
        assert!(!app.export_dialog_open);

        app.source = loaded_source(solid(0, 16));
        let _ = app.update(Message::ExportDialogCropToggled(true));
        let _ = app.update(Message::Export);
        assert!(app.export_dialog_open);
        assert!(!app.export_crop, "the tight crop resets for each dialog");

        let _ = app.update(Message::ExportDialogCropToggled(true));
        assert!(app.export_crop);
        let _ = app.update(Message::ExportDialogCancel);
        assert!(!app.export_dialog_open);
    }

    #[test]
    fn export_dialog_confirm_keeps_canvas_settings() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 16));
        let _ = app.update(Message::Export);
        let _ = app.update(Message::ExportDialogCropToggled(true));
        // The returned save task is not run, so no native dialog appears.
        let _ = app.update(Message::ExportDialogConfirm);
        assert!(!app.export_dialog_open);
        assert!(!app.settings.crop);
        assert_eq!(app.settings.crop_margin, 0.0);
    }

    #[test]
    fn export_name_uses_the_source_stem() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source_label = "photo.png".to_string();
        assert_eq!(app.export_name(), "photo.tramage.svg");
    }

    #[test]
    fn tight_export_crop_overrides_the_margin() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.settings.crop = false;
        app.settings.crop_margin = 7.0;
        let normal = app.export_settings(false);
        assert!(!normal.crop);
        assert_eq!(normal.crop_margin, 7.0);
        let tight = app.export_settings(true);
        assert!(tight.crop);
        assert_eq!(tight.crop_margin, 0.0);
        // The app settings are untouched.
        assert!(!app.settings.crop);
        assert_eq!(app.settings.crop_margin, 7.0);
    }

    #[test]
    fn export_failure_reports_an_error() {
        let source = loaded_source(solid(0, 16));
        let path =
            std::env::temp_dir().join(format!("tramage-missing-{}/x.svg", std::process::id()));
        let outcome = iced::futures::executor::block_on(export_svg(
            source,
            HalftoneSettings::default(),
            Camera::default(),
            path,
        ));
        assert!(outcome.error.is_some());
    }

    #[test]
    fn mesh_loading_and_dragging_update_state() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = LoadedSource::mesh(sample_mesh());
        let _ = app.update(Message::PreviewPressed);
        assert!(app.dragging);
        let _ = app.update(Message::PreviewMoved(Point::new(10.0, 10.0)));
        assert_eq!(app.last_point, Some(Point::new(10.0, 10.0)));
        let start = app.camera.rotation;
        let _ = app.update(Message::PreviewMoved(Point::new(15.0, 8.0)));
        assert!((app.camera.rotation[1] - (start[1] + 2.0)).abs() < 1e-4);
        assert!((app.camera.rotation[0] - (start[0] + 0.8)).abs() < 1e-4);
        assert_eq!(
            app.param_text[Param::RotY.index()],
            format_number(app.camera.rotation[1])
        );
        let _ = app.update(Message::PreviewReleased);
        assert!(!app.dragging);
        assert_eq!(app.last_point, None);
        let stopped = app.camera.rotation;
        let _ = app.update(Message::PreviewMoved(Point::new(50.0, 50.0)));
        assert_eq!(app.camera.rotation, stopped);

        app.loading = true;
        app.load_id = 3;
        let _ = app.update(Message::MeshLoaded(
            3,
            PathBuf::from("model.obj"),
            Ok(sample_mesh()),
        ));
        assert!(app.source.is_mesh());
        assert!(!app.loading);
        assert_eq!(app.source_label, "model.obj");
        assert!(app.error.is_none());
        assert!(app.fast_in_flight);

        app.loading = true;
        app.load_id = 4;
        let _ = app.update(Message::MeshLoaded(
            3,
            PathBuf::from("old.obj"),
            Ok(sample_mesh()),
        ));
        assert!(app.loading);
        let _ = app.update(Message::MeshLoaded(
            4,
            PathBuf::from("bad.obj"),
            Err("bad mesh".to_string()),
        ));
        assert!(!app.loading);
        assert_eq!(app.error.as_deref(), Some("bad mesh"));
    }

    #[test]
    fn chosen_paths_start_loads_and_none_is_ignored() {
        let mut app = Tramage::from_config(AppConfig::default());
        let _ = app.update(Message::ImageChosen(None));
        let _ = app.update(Message::MeshChosen(None));
        assert!(!app.loading);

        let _ = app.update(Message::ImageChosen(Some(PathBuf::from("photo.png"))));
        assert!(app.loading);
        let first_id = app.load_id;
        assert!(first_id > 0);
        let _ = app.update(Message::MeshChosen(Some(PathBuf::from("model.obj"))));
        assert_eq!(app.load_id, first_id + 1);
        assert!(app.loading);

        // These construct picker tasks without running a native dialog.
        let _ = app.update(Message::OpenImage);
        let _ = app.update(Message::OpenMesh);
    }

    #[test]
    fn dimension_style_and_color_messages_update_settings() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 32));
        let _ = app.update(Message::WidthChanged("120".to_string()));
        assert_eq!(app.settings.width, Some(120));
        assert_eq!(app.width_text, "120");
        assert!(app.preset_name.is_none());
        let _ = app.update(Message::WidthChanged(String::new()));
        assert_eq!(app.settings.width, None);
        let _ = app.update(Message::HeightChanged("not-a-number".to_string()));
        assert_eq!(app.settings.height, None);
        let _ = app.update(Message::HeightChanged(" 64 ".to_string()));
        assert_eq!(app.settings.height, Some(64));

        let _ = app.update(Message::StyleSelected(PatternStyle::Square));
        assert_eq!(app.settings.style, PatternStyle::Square);
        let _ = app.update(Message::ColorModeSelected(ColorMode::Cmyk));
        assert_eq!(app.settings.color_mode, ColorMode::Cmyk);
        let _ = app.update(Message::BayerSizeSelected(8));
        assert_eq!(app.settings.bayer_size, 8);
        let _ = app.update(Message::InvertToggled(true));
        assert!(app.settings.invert);
        let _ = app.update(Message::BackgroundChanged("#ffffff".to_string()));
        assert_eq!(app.settings.background, Rgba::WHITE);
        let _ = app.update(Message::BackgroundChanged("bad".to_string()));
        assert_eq!(app.settings.background, Rgba::WHITE);
        let _ = app.update(Message::PresetNameChanged("draft".to_string()));
        assert_eq!(app.preset_field, "draft");
    }

    #[test]
    fn export_messages_track_state_and_errors() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 16));
        let path = std::env::temp_dir().join(format!("tramage-flow-{}.svg", std::process::id()));
        let _ = app.update(Message::ExportChosen(None, false));
        assert!(!app.exporting);
        let _ = app.update(Message::ExportChosen(Some(path.clone()), true));
        assert!(app.exporting);
        assert!(app.error.is_none());
        let _ = app.update(Message::ExportChosen(Some(path), false));
        assert!(app.exporting);
        let _ = app.update(Message::ExportReady(ExportOutcome {
            status: "done".to_string(),
            error: None,
        }));
        assert!(!app.exporting);
        assert_eq!(app.status, "done");
        assert!(app.error.is_none());
        let _ = app.update(Message::ExportChosen(None, false));
        assert!(!app.exporting);
        let _ = app.update(Message::ExportReady(ExportOutcome {
            status: String::new(),
            error: Some("failed".to_string()),
        }));
        assert_eq!(app.error.as_deref(), Some("failed"));
    }

    #[test]
    fn preview_errors_keep_the_visible_image() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.preview = Some(tiny_preview());
        app.preview_quality = Some(PreviewQuality::Fast);
        app.preview_revision = app.revision;
        app.status = "ok".to_string();
        app.exact_in_flight = true;
        app.finish_preview(
            app.revision,
            PreviewQuality::Exact,
            PreviewOutcome {
                preview: None,
                status: String::new(),
                error: Some("render failed".to_string()),
            },
        );
        assert!(!app.exact_in_flight);
        assert_eq!(app.error.as_deref(), Some("render failed"));
        assert!(app.preview.is_some());
        assert_eq!(app.status, "ok");

        let settings = HalftoneSettings {
            cell_size: 0.0,
            ..HalftoneSettings::default()
        };
        let job = source::build_job(
            &loaded_source(solid(0, 8)),
            &settings,
            &Camera::default(),
            Some(PREVIEW_MAX),
        )
        .unwrap();
        let outcome = iced::futures::executor::block_on(render_preview(job));
        assert!(outcome.preview.is_none());
        assert!(outcome.error.is_some());
    }

    #[test]
    fn export_svg_reports_missing_source_and_render_errors() {
        let none = iced::futures::executor::block_on(export_svg(
            LoadedSource::None,
            HalftoneSettings::default(),
            Camera::default(),
            PathBuf::from("unused.svg"),
        ));
        assert_eq!(none.error.as_deref(), Some("nothing to export"));

        let bad_settings = HalftoneSettings {
            cell_size: 0.0,
            ..HalftoneSettings::default()
        };
        let outcome = iced::futures::executor::block_on(export_svg(
            loaded_source(solid(0, 16)),
            bad_settings,
            Camera::default(),
            PathBuf::from("unused.svg"),
        ));
        assert!(
            outcome
                .error
                .as_deref()
                .is_some_and(|error| error.contains("cell_size"))
        );
    }

    #[test]
    fn saving_a_preset_requires_a_name() {
        let mut app = Tramage::from_config(AppConfig::default());
        let _ = app.update(Message::PresetNameChanged("   ".to_string()));
        let _ = app.update(Message::SavePreset);
        assert!(
            app.error
                .as_deref()
                .is_some_and(|error| error.contains("Enter a preset name"))
        );
    }

    #[test]
    fn every_theme_name_maps_to_an_iced_theme() {
        let mapping = [
            (ThemeName::Light, Theme::Light),
            (ThemeName::Dark, Theme::Dark),
            (ThemeName::Dracula, Theme::Dracula),
            (ThemeName::Nord, Theme::Nord),
            (ThemeName::SolarizedLight, Theme::SolarizedLight),
            (ThemeName::SolarizedDark, Theme::SolarizedDark),
            (ThemeName::GruvboxLight, Theme::GruvboxLight),
            (ThemeName::GruvboxDark, Theme::GruvboxDark),
            (ThemeName::CatppuccinLatte, Theme::CatppuccinLatte),
            (ThemeName::CatppuccinFrappe, Theme::CatppuccinFrappe),
            (ThemeName::CatppuccinMacchiato, Theme::CatppuccinMacchiato),
            (ThemeName::CatppuccinMocha, Theme::CatppuccinMocha),
            (ThemeName::TokyoNight, Theme::TokyoNight),
            (ThemeName::TokyoNightStorm, Theme::TokyoNightStorm),
            (ThemeName::TokyoNightLight, Theme::TokyoNightLight),
            (ThemeName::KanagawaWave, Theme::KanagawaWave),
            (ThemeName::KanagawaDragon, Theme::KanagawaDragon),
            (ThemeName::KanagawaLotus, Theme::KanagawaLotus),
            (ThemeName::Moonfly, Theme::Moonfly),
            (ThemeName::Nightfly, Theme::Nightfly),
            (ThemeName::Oxocarbon, Theme::Oxocarbon),
            (ThemeName::Ferra, Theme::Ferra),
        ];
        for (name, expected) in mapping {
            assert_eq!(iced_theme(name), expected, "{name}");
        }
    }

    #[test]
    fn helper_functions_handle_edges() {
        assert_eq!(parse_dimension(" 64 "), Some(64));
        assert_eq!(parse_dimension(""), None);
        assert_eq!(parse_dimension("nope"), None);
        assert_eq!(file_label(Path::new("dir/photo.png")), "photo.png");
        let root = std::path::MAIN_SEPARATOR_STR;
        assert_eq!(file_label(Path::new(root)), root);
    }

    #[test]
    fn view_covers_dialog_warnings_and_mesh_panels() {
        let mut app = Tramage::from_config(AppConfig::default());
        app.source = loaded_source(solid(0, 16));
        render_now(&mut app);
        let _ = app.view();
        app.warnings = vec!["one".to_string(), "two".to_string()];
        let _ = app.view();
        app.warnings = vec!["only".to_string()];
        let _ = app.view();
        app.config_path = Some(PathBuf::from("/tmp/config.toml"));
        let _ = app.view();
        app.config_path = None;
        app.warnings.clear();

        let _ = app.update(Message::Export);
        assert!(app.export_dialog_open);
        let _ = app.view();
        let _ = app.update(Message::ExportDialogCancel);
        app.settings.crop = true;
        let _ = app.view();

        app.source = LoadedSource::mesh(sample_mesh());
        app.settings.width = Some(32);
        app.settings.height = Some(32);
        render_now(&mut app);
        let _ = app.view();
        app.preview = None;
        app.loading = true;
        let _ = app.view();
    }

    #[test]
    fn async_mesh_load_parses_a_file() {
        let path = std::env::temp_dir().join(format!("tramage-mesh-{}.obj", std::process::id()));
        std::fs::write(&path, "v 0 0 0\nv 1 0 0\nv 0 1 0\nf 1 2 3\n").unwrap();
        let mesh = iced::futures::executor::block_on(decode_mesh(path.clone())).unwrap();
        assert_eq!(mesh.triangle_count(), 1);
        let _ = std::fs::remove_file(path);
    }
}
