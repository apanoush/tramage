//! `tramage` command line interface.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use clap::{Args, Parser, Subcommand, ValueEnum};
use tramage_core::config;
use tramage_core::export::{self, Format};
use tramage_core::output_name;
use tramage_core::pipeline::{self, Job, RenderOutput};
use tramage_core::render3d::Camera;
use tramage_core::{
    AppConfig, ColorMode, ColorSet, DotShape, HalftoneSettings, PatternStyle, Rgba,
};

#[derive(Parser)]
#[command(
    name = "tramage",
    version,
    about = "Convert images and 3D OBJ meshes to vector halftone SVG"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert an image file.
    Image(ImageArgs),
    /// Render an OBJ mesh, rotate it, and convert the result.
    Mesh(MeshArgs),
    /// Write a project defaults/ folder from the built-ins.
    Init(InitArgs),
    /// Inspect and edit presets.
    Preset(PresetArgs),
}

#[derive(Args)]
struct InitArgs {
    /// Folder to write.
    #[arg(long, default_value = "defaults", value_name = "DIR")]
    dir: PathBuf,
    /// Overwrite existing files.
    #[arg(long)]
    force: bool,
}

#[derive(Args)]
struct ImageArgs {
    /// Input image file.
    input: PathBuf,
    #[command(flatten)]
    common: CommonArgs,
}

#[derive(Args)]
struct MeshArgs {
    /// Input OBJ file.
    input: PathBuf,
    #[command(flatten)]
    common: CommonArgs,
    #[command(flatten)]
    camera: CameraArgs,
}

#[derive(Args)]
struct CommonArgs {
    /// Output path. `.svg` (default), `.png` or `.jpg` selects the format.
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Preset name. Defaults to the config's `default_preset`.
    #[arg(long)]
    preset: Option<String>,
    /// Program config file. Replaces the user and project settings.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,
    /// Presets file. Replaces the user and project presets.
    #[arg(long, value_name = "PATH")]
    presets: Option<PathBuf>,
    /// Output width in pixels.
    #[arg(long)]
    width: Option<u32>,
    /// Output height in pixels.
    #[arg(long)]
    height: Option<u32>,
    /// Render but do not write the SVG.
    #[arg(long)]
    dry_run: bool,
    #[command(flatten)]
    overrides: SettingsOverrides,
}

#[derive(Args, Default)]
struct SettingsOverrides {
    /// Pattern style. Dot shapes are styles of their own; `dots` and
    /// `diffusion` are accepted as aliases for `circle` and `floyd-steinberg`.
    #[arg(long, value_enum)]
    style: Option<StyleArg>,
    /// Fixed output color set for palette styles.
    #[arg(long, value_enum)]
    color_set: Option<ColorSetArg>,
    /// Cell size in reference pixels (720 px canvas long side).
    #[arg(long)]
    cell_size: Option<f32>,
    /// Deprecated: select a dot-shaped style instead.
    #[arg(long, value_enum)]
    dot_shape: Option<ShapeArg>,
    /// Screen angle in degrees.
    #[arg(long)]
    angle: Option<f32>,
    /// Invert the source.
    #[arg(long)]
    invert: bool,
    /// Force inversion off, overriding the preset.
    #[arg(long)]
    no_invert: bool,
    /// Contrast multiplier around mid-gray.
    #[arg(long)]
    contrast: Option<f32>,
    /// Brightness offset in -1..=1.
    #[arg(long)]
    brightness: Option<f32>,
    /// Display gamma. Values above 1 lighten.
    #[arg(long)]
    gamma: Option<f32>,
    /// Color handling.
    #[arg(long, value_enum)]
    color_mode: Option<ColorModeArg>,
    /// Ink color, as #rrggbb.
    #[arg(long, value_name = "#RRGGBB")]
    fg: Option<Rgba>,
    /// Background color, or `none` for transparent.
    #[arg(long, value_name = "#RRGGBB|none")]
    bg: Option<Rgba>,
    /// Coverage multiplier for dot size.
    #[arg(long)]
    max_dot_scale: Option<f32>,
    /// Ordered dither matrix size (4 or 8).
    #[arg(long)]
    bayer_size: Option<u8>,
    /// Crop the canvas to the ink bounding box.
    #[arg(long)]
    crop: bool,
    /// Force cropping off, overriding the preset.
    #[arg(long)]
    no_crop: bool,
    /// Padding around the cropped ink, in pixels.
    #[arg(long)]
    crop_margin: Option<f32>,
}

impl SettingsOverrides {
    fn apply(&self, settings: &mut HalftoneSettings) {
        if let Some(v) = self.style {
            settings.style = v.into();
        }
        if let Some(v) = self.color_set {
            settings.color_set = v.into();
        }
        if let Some(v) = self.cell_size {
            settings.cell_size = v;
        }
        if let Some(v) = self.dot_shape {
            if settings.style.dot_shape().is_some() {
                settings.style = PatternStyle::from_dot_shape(v.into());
            }
        }
        if let Some(v) = self.angle {
            settings.angle = v;
        }
        if self.invert {
            settings.invert = true;
        }
        if self.no_invert {
            settings.invert = false;
        }
        if let Some(v) = self.contrast {
            settings.contrast = v;
        }
        if let Some(v) = self.brightness {
            settings.brightness = v;
        }
        if let Some(v) = self.gamma {
            settings.gamma = v;
        }
        if let Some(v) = self.color_mode {
            settings.color_mode = v.into();
        }
        if let Some(v) = self.fg {
            settings.foreground = v;
        }
        if let Some(v) = self.bg {
            settings.background = v;
        }
        if let Some(v) = self.max_dot_scale {
            settings.max_dot_scale = v;
        }
        if let Some(v) = self.bayer_size {
            settings.bayer_size = v;
        }
        if self.crop {
            settings.crop = true;
        }
        if self.no_crop {
            settings.crop = false;
        }
        if let Some(v) = self.crop_margin {
            settings.crop_margin = v;
        }
    }
}

#[derive(Args, Default)]
struct CameraArgs {
    /// Euler rotation in degrees, as X,Y,Z.
    #[arg(long, value_name = "X,Y,Z")]
    rot: Option<String>,
    /// Camera zoom, 1.0 fits the object.
    #[arg(long)]
    zoom: Option<f32>,
    /// Light direction, as X,Y,Z.
    #[arg(long, value_name = "X,Y,Z")]
    light: Option<String>,
    /// Ambient light intensity in 0..=1.
    #[arg(long)]
    ambient: Option<f32>,
    /// Vertical field of view in degrees.
    #[arg(long)]
    fov: Option<f32>,
}

impl CameraArgs {
    fn apply(&self, camera: &mut Camera) -> Result<()> {
        if let Some(raw) = &self.rot {
            camera.rotation = parse_vec3(raw).context("invalid --rot")?;
        }
        if let Some(v) = self.zoom {
            camera.zoom = v;
        }
        if let Some(raw) = &self.light {
            camera.light = parse_vec3(raw).context("invalid --light")?;
        }
        if let Some(v) = self.ambient {
            camera.ambient = v;
        }
        if let Some(v) = self.fov {
            camera.fov = v;
        }
        Ok(())
    }
}

#[derive(Args)]
struct PresetArgs {
    #[command(subcommand)]
    command: PresetCommand,
}

#[derive(Subcommand)]
enum PresetCommand {
    /// List available presets.
    List {
        /// Program config file. Replaces the user and project settings.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Presets file. Replaces the user and project presets.
        #[arg(long, value_name = "PATH")]
        presets: Option<PathBuf>,
    },
    /// Print one preset as TOML.
    Show {
        name: String,
        /// Program config file. Replaces the user and project settings.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Presets file. Replaces the user and project presets.
        #[arg(long, value_name = "PATH")]
        presets: Option<PathBuf>,
    },
    /// Print where configuration is loaded from and saved to.
    Path {
        /// Program config file that overrides the defaults.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Presets file that overrides the defaults.
        #[arg(long, value_name = "PATH")]
        presets: Option<PathBuf>,
    },
    /// Report unknown or ignored preset fields.
    Check {
        /// Program config file. Replaces the user and project settings.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Presets file. Replaces the user and project presets.
        #[arg(long, value_name = "PATH")]
        presets: Option<PathBuf>,
    },
    /// Save settings as a preset.
    Save {
        name: String,
        /// Presets file to write. Defaults to the user presets.
        #[arg(long, value_name = "PATH")]
        presets: Option<PathBuf>,
        /// Write into ./defaults/presets.toml.
        #[arg(long, conflicts_with = "presets")]
        project: bool,
        /// Program config used to resolve the base default preset.
        #[arg(long, value_name = "PATH")]
        config: Option<PathBuf>,
        /// Base preset to copy before applying overrides.
        #[arg(long)]
        preset: Option<String>,
        #[command(flatten)]
        overrides: SettingsOverrides,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum StyleArg {
    #[value(alias = "dots")]
    Circle,
    Square,
    Diamond,
    Ellipse,
    Cross,
    Lines,
    Crosshatch,
    Ordered,
    #[value(alias = "diffusion")]
    FloydSteinberg,
    Riemersma,
    Atkinson,
    #[value(alias = "glyph", alias = "ascii")]
    Ramp,
}

impl From<StyleArg> for PatternStyle {
    fn from(value: StyleArg) -> Self {
        match value {
            StyleArg::Circle => Self::Circle,
            StyleArg::Square => Self::Square,
            StyleArg::Diamond => Self::Diamond,
            StyleArg::Ellipse => Self::Ellipse,
            StyleArg::Cross => Self::Cross,
            StyleArg::Lines => Self::Lines,
            StyleArg::Crosshatch => Self::Crosshatch,
            StyleArg::Ordered => Self::Ordered,
            StyleArg::FloydSteinberg => Self::FloydSteinberg,
            StyleArg::Riemersma => Self::Riemersma,
            StyleArg::Atkinson => Self::Atkinson,
            StyleArg::Ramp => Self::Ramp,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ColorSetArg {
    Ink,
    Mono,
    #[value(alias = "gameboy")]
    GameBoy,
    Cga,
    Pico8,
    Auto,
}

impl From<ColorSetArg> for ColorSet {
    fn from(value: ColorSetArg) -> Self {
        match value {
            ColorSetArg::Ink => Self::Ink,
            ColorSetArg::Mono => Self::Mono,
            ColorSetArg::GameBoy => Self::GameBoy,
            ColorSetArg::Cga => Self::Cga,
            ColorSetArg::Pico8 => Self::Pico8,
            ColorSetArg::Auto => Self::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ShapeArg {
    Circle,
    Square,
    Diamond,
    Ellipse,
    Cross,
}

impl From<ShapeArg> for DotShape {
    fn from(value: ShapeArg) -> Self {
        match value {
            ShapeArg::Circle => Self::Circle,
            ShapeArg::Square => Self::Square,
            ShapeArg::Diamond => Self::Diamond,
            ShapeArg::Ellipse => Self::Ellipse,
            ShapeArg::Cross => Self::Cross,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ColorModeArg {
    Mono,
    Cmyk,
}

impl From<ColorModeArg> for ColorMode {
    fn from(value: ColorModeArg) -> Self {
        match value {
            ColorModeArg::Mono => Self::Mono,
            ColorModeArg::Cmyk => Self::Cmyk,
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::Image(args) => run_image(args),
        Command::Mesh(args) => run_mesh(args),
        Command::Init(args) => run_init(args),
        Command::Preset(args) => run_preset(args),
    }
}

fn run_init(args: InitArgs) -> Result<()> {
    let paths = config::init_project(&args.dir, args.force)?;
    for path in paths {
        println!("wrote {}", path.display());
    }
    Ok(())
}

fn run_image(args: ImageArgs) -> Result<()> {
    let (settings, config) = resolve_settings(&args.common)?;
    print_warnings(&config);
    let job = Job::image(&args.input, settings.clone());
    let result = pipeline::render(&job).context("rendering failed")?;
    finish(&args.input, &args.common, &settings, &result)
}

fn run_mesh(args: MeshArgs) -> Result<()> {
    let (settings, config) = resolve_settings(&args.common)?;
    print_warnings(&config);
    let mut job = Job::mesh(&args.input, settings.clone());
    args.camera.apply(&mut job.camera)?;
    let result = pipeline::render(&job).context("rendering failed")?;
    finish(&args.input, &args.common, &settings, &result)
}

fn run_preset(args: PresetArgs) -> Result<()> {
    match args.command {
        PresetCommand::List {
            config: config_path,
            presets,
        } => {
            let cfg = config::load(config_path.as_deref(), presets.as_deref())?;
            print_warnings(&cfg);
            for name in cfg.preset_names() {
                let marker = if name == cfg.default_preset { " *" } else { "" };
                println!("{name}{marker}");
            }
            Ok(())
        }
        PresetCommand::Show {
            name,
            config: config_path,
            presets,
        } => {
            let cfg = config::load(config_path.as_deref(), presets.as_deref())?;
            print_warnings(&cfg);
            let patch = cfg
                .presets
                .get(&name)
                .ok_or_else(|| anyhow!("unknown preset '{name}'"))?;
            print!("{}", config::describe_patch(patch)?);
            Ok(())
        }
        PresetCommand::Path {
            config: config_path,
            presets,
        } => {
            let target = config::save_target(presets.as_deref())?;
            println!(
                "user config:     {}",
                path_label(config::user_config_path().as_deref())
            );
            println!(
                "user presets:    {}",
                path_label(config::user_presets_path().as_deref())
            );
            println!(
                "project config:  {}",
                path_label(config::project_config_path().as_deref())
            );
            println!(
                "project presets: {}",
                path_label(config::project_presets_path().as_deref())
            );
            if let Some(path) = config_path {
                println!("config override: {}", path.display());
            }
            if let Some(path) = presets {
                println!("presets override: {}", path.display());
            }
            println!("save target:     {}", target.display());
            Ok(())
        }
        PresetCommand::Check {
            config: config_path,
            presets,
        } => {
            let cfg = config::load(config_path.as_deref(), presets.as_deref())?;
            if cfg.warnings.is_empty() {
                println!("configuration is clean");
            } else {
                for warning in &cfg.warnings {
                    eprintln!("warning: {warning}");
                }
                println!("{} warning(s)", cfg.warnings.len());
            }
            Ok(())
        }
        PresetCommand::Save {
            name,
            presets,
            project,
            config: config_path,
            preset,
            overrides,
        } => {
            // The target file may not exist yet; only use it as a layer when it
            // does.
            let existing_presets = presets.as_deref().filter(|path| path.exists());
            let cfg = config::load(config_path.as_deref(), existing_presets)?;
            print_warnings(&cfg);
            let base_name = preset.unwrap_or_else(|| cfg.default_preset.clone());
            let mut settings = cfg
                .resolve(&base_name)
                .ok_or_else(|| anyhow!("unknown base preset '{base_name}'"))?;
            overrides.apply(&mut settings);
            settings.validate().map_err(|e| anyhow!(e))?;
            let target = if project {
                PathBuf::from("defaults").join("presets.toml")
            } else {
                config::save_target(presets.as_deref())?
            };
            config::save_preset(&target, &name, &settings)?;
            println!("saved preset '{name}' to {}", target.display());
            Ok(())
        }
    }
}

fn path_label(path: Option<&Path>) -> String {
    match path {
        Some(path) => path.display().to_string(),
        None => "<none>".to_string(),
    }
}

fn print_warnings(config: &AppConfig) {
    for warning in &config.warnings {
        eprintln!("warning: {warning}");
    }
}

fn resolve_settings(common: &CommonArgs) -> Result<(HalftoneSettings, AppConfig)> {
    let cfg: AppConfig = config::load(common.config.as_deref(), common.presets.as_deref())?;
    let name = common
        .preset
        .clone()
        .unwrap_or_else(|| cfg.default_preset.clone());
    let mut settings = cfg
        .resolve(&name)
        .ok_or_else(|| anyhow!("unknown preset '{name}'; run `tramage preset list`"))?;
    common.overrides.apply(&mut settings);
    if common.width.is_some() {
        settings.width = common.width;
    }
    if common.height.is_some() {
        settings.height = common.height;
    }
    settings.validate().map_err(|e| anyhow!(e))?;
    Ok((settings, cfg))
}

/// Output encoding, selected by the output path extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputFormat {
    Svg,
    Png,
    Jpeg,
}

impl OutputFormat {
    fn from_path(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("png") => Self::Png,
            Some("jpg" | "jpeg") => Self::Jpeg,
            _ => Self::Svg,
        }
    }
}

fn finish(
    input: &Path,
    common: &CommonArgs,
    settings: &HalftoneSettings,
    result: &RenderOutput,
) -> Result<()> {
    if common.dry_run {
        println!(
            "{}x{}, {} shapes (dry run)",
            result.width, result.height, result.shapes
        );
        return Ok(());
    }
    let output = output_path(input, common.output.as_deref());
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    match OutputFormat::from_path(&output) {
        OutputFormat::Svg => fs::write(&output, &result.svg)
            .with_context(|| format!("failed to write {}", output.display()))?,
        format => {
            let format = match format {
                OutputFormat::Png => Format::Png,
                _ => Format::Jpeg,
            };
            let bytes = export::render(
                &result.svg,
                result.width,
                result.height,
                format,
                settings.background,
            )
            .with_context(|| format!("failed to rasterize {}", output.display()))?;
            fs::write(&output, bytes)
                .with_context(|| format!("failed to write {}", output.display()))?;
        }
    }
    println!(
        "wrote {} ({}x{}, {} shapes)",
        output.display(),
        result.width,
        result.height,
        result.shapes
    );
    Ok(())
}

fn output_path(input: &Path, output: Option<&Path>) -> PathBuf {
    output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| output_name::default_svg_path(input))
}

fn parse_vec3(raw: &str) -> Result<[f32; 3]> {
    let parts: Vec<_> = raw.split(',').map(str::trim).collect();
    if parts.len() != 3 {
        bail!("expected three comma-separated numbers, got '{raw}'");
    }
    let mut out = [0.0f32; 3];
    for (slot, part) in out.iter_mut().zip(parts) {
        *slot = part
            .parse::<f32>()
            .with_context(|| format!("'{}' is not a number", part))?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_overrides_apply_to_settings() {
        let mut settings = HalftoneSettings::default();
        SettingsOverrides {
            crop: true,
            crop_margin: Some(12.0),
            ..SettingsOverrides::default()
        }
        .apply(&mut settings);
        assert!(settings.crop);
        assert_eq!(settings.crop_margin, 12.0);

        SettingsOverrides {
            no_crop: true,
            ..SettingsOverrides::default()
        }
        .apply(&mut settings);
        assert!(!settings.crop);
    }

    #[test]
    fn default_output_path_uses_tramage_suffix() {
        assert_eq!(
            output_path(Path::new("photo.ppm"), None),
            PathBuf::from("photo.tramage.svg")
        );
    }

    #[test]
    fn explicit_output_path_overrides_the_default() {
        assert_eq!(
            output_path(Path::new("photo.ppm"), Some(Path::new("custom.png"))),
            PathBuf::from("custom.png")
        );
    }
}
