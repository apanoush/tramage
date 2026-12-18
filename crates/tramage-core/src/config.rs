//! Loading and saving configuration files.
//!
//! Program settings (`config.toml`) and presets (`presets.toml`) are separate
//! files. From lowest to highest precedence:
//!
//! 1. Built-in presets compiled into the crate.
//! 2. Project defaults: `./defaults/config.toml` and `./defaults/presets.toml`.
//! 3. User settings: the platform config directory.
//! 4. Explicit `--config` and `--presets` paths.
//!
//! A file with unknown keys or keys ignored by its pattern family is still
//! loaded; [`AppConfig::warnings`] describes what to fix.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use toml::Value;

use crate::error::{Error, Result};
use crate::palette::ColorSet;
use crate::preset::{AppConfig, builtin_presets};
use crate::settings::{Family, HalftoneSettings, PatternStyle, SettingsPatch};
use crate::theme::ThemeName;

const APP_QUALIFIER: &str = "";
const APP_ORGANIZATION: &str = "";
const APP_NAME: &str = "tramage";
const CONFIG_FILE: &str = "config.toml";
const PRESETS_FILE: &str = "presets.toml";
const PROJECT_DIR: &str = "defaults";

/// Canonical keys accepted in a preset table.
const PATCH_KEYS: &[&str] = &[
    "style",
    "color_set",
    "cell_size",
    "dot_shape",
    "angle",
    "invert",
    "contrast",
    "brightness",
    "gamma",
    "color_mode",
    "foreground",
    "background",
    "width",
    "height",
    "max_dot_scale",
    "bayer_size",
    "crop",
    "crop_margin",
];

/// Program settings file.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct ProgramFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    default_preset: Option<String>,
    #[serde(skip_serializing_if = "GuiFile::is_empty")]
    gui: GuiFile,
}

/// GUI settings table.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct GuiFile {
    #[serde(skip_serializing_if = "Option::is_none")]
    theme: Option<String>,
}

impl GuiFile {
    fn is_empty(&self) -> bool {
        self.theme.is_none()
    }
}

/// Presets file.
#[derive(Debug, Default, Serialize, Deserialize)]
struct PresetsFile {
    #[serde(default)]
    presets: BTreeMap<String, SettingsPatch>,
}

/// Path to the user program config, when the platform provides one.
pub fn user_config_path() -> Option<PathBuf> {
    ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME)
        .map(|dirs| dirs.config_dir().join(CONFIG_FILE))
}

/// Path to the user presets file, when the platform provides one.
pub fn user_presets_path() -> Option<PathBuf> {
    ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME)
        .map(|dirs| dirs.config_dir().join(PRESETS_FILE))
}

/// Directory holding the optional project baseline.
pub fn project_defaults_dir() -> PathBuf {
    PathBuf::from(PROJECT_DIR)
}

/// `./defaults/config.toml`, when present.
pub fn project_config_path() -> Option<PathBuf> {
    existing(project_defaults_dir().join(CONFIG_FILE))
}

/// `./defaults/presets.toml`, when present.
pub fn project_presets_path() -> Option<PathBuf> {
    existing(project_defaults_dir().join(PRESETS_FILE))
}

fn existing(path: PathBuf) -> Option<PathBuf> {
    path.exists().then_some(path)
}

/// Load the layered configuration.
///
/// Explicit paths replace the user and project layers for their category. A
/// missing explicit file is an error.
pub fn load(explicit_config: Option<&Path>, explicit_presets: Option<&Path>) -> Result<AppConfig> {
    if let Some(path) = explicit_config {
        require_file(path, "config")?;
    }
    if let Some(path) = explicit_presets {
        require_file(path, "presets")?;
    }

    let mut config = AppConfig::default();

    if explicit_config.is_none() {
        if let Some(path) = project_config_path() {
            apply_program(&mut config, &path)?;
        }
    }
    if explicit_presets.is_none() {
        if let Some(path) = project_presets_path() {
            apply_presets(&mut config, &path)?;
        }
    }
    if explicit_config.is_none() {
        if let Some(path) = user_config_path().filter(|path| path.exists()) {
            apply_program(&mut config, &path)?;
        }
    }
    if explicit_presets.is_none() {
        if let Some(path) = user_presets_path().filter(|path| path.exists()) {
            apply_presets(&mut config, &path)?;
        }
    }
    if let Some(path) = explicit_config {
        apply_program(&mut config, path)?;
    }
    if let Some(path) = explicit_presets {
        apply_presets(&mut config, path)?;
    }

    warn_legacy_project_files(&mut config);
    resolve_default(&mut config);
    Ok(config)
}

/// Load a specific set of layers, skipping any that do not exist.
///
/// Exposed for tests and callers that resolve paths themselves.
pub fn load_from_paths(
    project_config: Option<&Path>,
    project_presets: Option<&Path>,
    user_config: Option<&Path>,
    user_presets: Option<&Path>,
) -> Result<AppConfig> {
    let mut config = AppConfig::default();
    for path in [project_config, user_config].into_iter().flatten() {
        if path.exists() {
            apply_program(&mut config, path)?;
        }
    }
    for path in [project_presets, user_presets].into_iter().flatten() {
        if path.exists() {
            apply_presets(&mut config, path)?;
        }
    }
    resolve_default(&mut config);
    Ok(config)
}

/// Where presets are written when no explicit path is given.
///
/// Defaults to the user presets file, then the project defaults.
pub fn save_target(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        return Ok(path.to_path_buf());
    }
    Ok(user_presets_path().unwrap_or_else(|| project_defaults_dir().join(PRESETS_FILE)))
}

/// Write a project baseline into `dir`.
///
/// Both files must be absent unless `force` is set.
pub fn init_project(dir: &Path, force: bool) -> Result<Vec<PathBuf>> {
    let config = dir.join(CONFIG_FILE);
    let presets = dir.join(PRESETS_FILE);
    if !force {
        for path in [&config, &presets] {
            if path.exists() {
                return Err(Error::Config(format!(
                    "{} already exists; pass --force to overwrite",
                    path.display()
                )));
            }
        }
    }
    std::fs::create_dir_all(dir)?;
    write_program(&config, "classic", ThemeName::Dark)?;
    write_presets(&presets, &builtin_presets())?;
    Ok(vec![config, presets])
}

/// Persist one preset, creating the file when needed.
///
/// Only the presets in the target file are preserved; built-ins stay compiled
/// in and are not materialized.
pub fn save_preset(path: &Path, name: &str, settings: &HalftoneSettings) -> Result<()> {
    let mut presets = if path.exists() {
        read_presets_file(path)?.presets
    } else {
        BTreeMap::new()
    };
    presets.insert(name.to_string(), settings.to_patch());
    write_presets(path, &presets)
}

/// Parse a TOML value for diagnostics (used by `preset show`).
pub fn describe_patch(patch: &SettingsPatch) -> Result<String> {
    let value = Value::try_from(patch)
        .map_err(|e| Error::Config(format!("failed to inspect preset: {e}")))?;
    Ok(value.to_string())
}

fn apply_program(config: &mut AppConfig, path: &Path) -> Result<()> {
    let value = read_value(path)?;
    audit_program(path, &value, &mut config.warnings);
    let file: ProgramFile = value
        .try_into()
        .map_err(|e| Error::Config(format!("{}: {e}", path.display())))?;
    if let Some(default) = file.default_preset {
        config.default_preset = default;
    }
    if let Some(theme) = file.gui.theme {
        match theme.parse::<ThemeName>() {
            Ok(name) => config.theme = name,
            Err(_) => {
                let names = ThemeName::ALL
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                config.warnings.push(format!(
                    "{}: unknown theme '{theme}'; expected one of: {names}",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

fn apply_presets(config: &mut AppConfig, path: &Path) -> Result<()> {
    let value = read_value(path)?;
    audit_presets(path, &value, &mut config.warnings);
    let file: PresetsFile = value
        .try_into()
        .map_err(|e| Error::Config(format!("{}: {e}", path.display())))?;
    config.presets.extend(file.presets);
    Ok(())
}

fn read_value(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path)?;
    toml::from_str(&text).map_err(|e| Error::Config(format!("{}: {e}", path.display())))
}

fn read_presets_file(path: &Path) -> Result<PresetsFile> {
    let value = read_value(path)?;
    value
        .try_into()
        .map_err(|e| Error::Config(format!("{}: {e}", path.display())))
}

fn write_program(path: &Path, default_preset: &str, theme: ThemeName) -> Result<()> {
    let file = ProgramFile {
        default_preset: Some(default_preset.to_string()),
        gui: GuiFile {
            theme: Some(theme.to_string()),
        },
    };
    let text = toml::to_string_pretty(&file)
        .map_err(|e| Error::Config(format!("failed to serialize config: {e}")))?;
    write_text(path, &text)
}

fn write_presets(path: &Path, presets: &BTreeMap<String, SettingsPatch>) -> Result<()> {
    let file = PresetsFile {
        presets: presets.clone(),
    };
    let text = toml::to_string_pretty(&file)
        .map_err(|e| Error::Config(format!("failed to serialize presets: {e}")))?;
    write_text(path, &text)
}

fn write_text(path: &Path, text: &str) -> Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    Ok(())
}

fn require_file(path: &Path, label: &str) -> Result<()> {
    if path.exists() {
        Ok(())
    } else {
        Err(Error::Config(format!(
            "{label} file not found: {}",
            path.display()
        )))
    }
}

fn resolve_default(config: &mut AppConfig) {
    if config.presets.contains_key(&config.default_preset) {
        return;
    }
    let missing = config.default_preset.clone();
    let fallback = if config.presets.contains_key("classic") {
        "classic".to_string()
    } else {
        config
            .presets
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| "classic".to_string())
    };
    config.warnings.push(format!(
        "default preset '{missing}' is not defined; using '{fallback}'"
    ));
    config.default_preset = fallback;
}

fn warn_legacy_project_files(config: &mut AppConfig) {
    for name in [CONFIG_FILE, PRESETS_FILE] {
        if Path::new(name).exists() {
            config.warnings.push(format!(
                "./{name} is ignored; project configuration lives in {PROJECT_DIR}/"
            ));
        }
    }
}

fn audit_program(path: &Path, value: &Value, warnings: &mut Vec<String>) {
    let Some(table) = value.as_table() else {
        warnings.push(format!("{}: expected a table", path.display()));
        return;
    };
    for key in table.keys() {
        if key == "default_preset" || key == "gui" {
            continue;
        }
        let hint = if key == "presets" {
            " (presets now live in presets.toml)"
        } else {
            ""
        };
        warnings.push(format!("{}: unknown key `{key}`{hint}", path.display()));
    }
    if let Some(value) = table.get("default_preset") {
        if !value.is_str() {
            warnings.push(format!(
                "{}: `default_preset` must be a string",
                path.display()
            ));
        }
    }
    if let Some(gui) = table.get("gui") {
        let Some(gui) = gui.as_table() else {
            warnings.push(format!("{}: `gui` must be a table", path.display()));
            return;
        };
        for key in gui.keys() {
            if key != "theme" {
                warnings.push(format!("{}: unknown key `gui.{key}`", path.display()));
            }
        }
        if let Some(theme) = gui.get("theme") {
            if !theme.is_str() {
                warnings.push(format!("{}: `gui.theme` must be a string", path.display()));
            }
        }
    }
}

fn audit_presets(path: &Path, value: &Value, warnings: &mut Vec<String>) {
    let Some(table) = value.as_table() else {
        warnings.push(format!("{}: expected a table", path.display()));
        return;
    };
    for key in table.keys() {
        if key != "presets" {
            warnings.push(format!("{}: unknown top-level key `{key}`", path.display()));
        }
    }
    let Some(presets) = table.get("presets") else {
        return;
    };
    let Some(presets) = presets.as_table() else {
        warnings.push(format!("{}: `presets` must be a table", path.display()));
        return;
    };
    for (name, preset) in presets {
        let Some(patch) = preset.as_table() else {
            warnings.push(format!(
                "{}: preset '{name}' must be a table",
                path.display()
            ));
            continue;
        };
        audit_patch(path, name, patch, warnings);
    }
}

fn audit_patch(path: &Path, name: &str, patch: &toml::Table, warnings: &mut Vec<String>) {
    let mut warn = |message: &str| {
        warnings.push(format!("{}: preset '{name}': {message}", path.display()));
    };

    for key in patch.keys() {
        if PATCH_KEYS.contains(&key.as_str()) {
            continue;
        }
        let hint = match key.as_str() {
            "palette" => " (renamed to `color_set`)",
            "family" => " (the family is derived from `style`)",
            _ => "",
        };
        warn(&format!("unknown key `{key}`{hint}"));
    }

    if let Some(Value::String(style)) = patch.get("style") {
        let canonical = match style.as_str() {
            "dots" | "dot" => Some("circle"),
            "diffusion" | "floydsteinberg" => Some("floyd-steinberg"),
            "bayer" => Some("ordered"),
            "glyph" | "ascii" => Some("ramp"),
            "line" | "hatch" => Some("lines"),
            _ => None,
        };
        if let Some(canonical) = canonical {
            warn(&format!(
                "style `{style}` is a legacy alias; use `{canonical}`"
            ));
        }
    }

    let has = |key: &str| patch.contains_key(key);
    if has("dot_shape") {
        warn("`dot_shape` is deprecated; use a shape style such as `style = \"ellipse\"`");
    }

    let Ok(resolved) = Value::Table(patch.clone()).try_into::<SettingsPatch>() else {
        return;
    };
    let settings = resolved.apply(&HalftoneSettings::default());
    let family = settings.style.family();

    match family {
        Family::Dots => {
            if has("color_set") {
                warn("`color_set` is ignored for the Dots family");
            }
            if has("bayer_size") {
                warn("`bayer_size` only applies to Ordered");
            }
        }
        Family::Palette => {
            if has("angle") {
                warn("`angle` is ignored for the Palette family");
            }
            if has("max_dot_scale") {
                warn("`max_dot_scale` is ignored for the Palette family");
            }
            if settings.style != PatternStyle::Ordered && has("bayer_size") {
                warn("`bayer_size` only applies to Ordered");
            }
            if settings.color_set != ColorSet::Ink {
                if has("color_mode") {
                    warn("`color_mode` is ignored when a color set is selected");
                }
                if has("foreground") {
                    warn("`foreground` is ignored when a color set is selected");
                }
            }
        }
        Family::Glyph => {
            for key in ["color_set", "angle", "max_dot_scale", "bayer_size"] {
                if has(key) {
                    warn(&format!("`{key}` is ignored for the Glyph family"));
                }
            }
        }
    }
    if has("dot_shape") && family != Family::Dots {
        warn("`dot_shape` is ignored for this family");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::HalftoneSettings;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("tramage-config-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn init_writes_and_refuses_to_overwrite() {
        let dir = temp_dir("init");
        let paths = init_project(&dir, false).unwrap();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].exists() && paths[1].exists());

        let config: ProgramFile =
            toml::from_str(&std::fs::read_to_string(&paths[0]).unwrap()).unwrap();
        assert_eq!(config.default_preset.as_deref(), Some("classic"));
        assert_eq!(config.gui.theme.as_deref(), Some("dark"));

        let presets: PresetsFile =
            toml::from_str(&std::fs::read_to_string(&paths[1]).unwrap()).unwrap();
        assert!(presets.presets.contains_key("classic"));
        assert!(presets.presets.contains_key("blueprint"));
        assert!(!presets.presets.contains_key("test"));

        let error = init_project(&dir, false).unwrap_err();
        assert!(matches!(error, Error::Config(_)));
        assert!(error.to_string().contains("already exists"));
        assert!(init_project(&dir, true).is_ok());
    }

    #[test]
    fn layers_apply_project_then_user() {
        let dir = temp_dir("layers");
        let project_config = dir.join("project-config.toml");
        let project_presets = dir.join("project-presets.toml");
        let user_config = dir.join("user-config.toml");
        let user_presets = dir.join("user-presets.toml");
        write(&project_config, "default_preset = \"project\"\n");
        write(&user_config, "default_preset = \"user\"\n");
        write(
            &project_presets,
            "[presets.project]\nstyle = \"circle\"\ncell_size = 5.0\n",
        );
        write(
            &user_presets,
            "[presets.user]\nstyle = \"circle\"\ncell_size = 7.0\n",
        );

        let config = load_from_paths(
            Some(&project_config),
            Some(&project_presets),
            Some(&user_config),
            Some(&user_presets),
        )
        .unwrap();
        assert_eq!(config.default_preset, "user");
        assert_eq!(config.resolve("project").unwrap().cell_size, 5.0);
        assert_eq!(config.resolve("user").unwrap().cell_size, 7.0);
    }

    #[test]
    fn default_preset_falls_back_with_a_warning() {
        let dir = temp_dir("default");
        let config_path = dir.join("config.toml");
        write(&config_path, "default_preset = \"missing\"\n");
        let config = load_from_paths(None, None, Some(&config_path), None).unwrap();
        assert_eq!(config.default_preset, "classic");
        assert!(
            config
                .warnings
                .iter()
                .any(|warning| warning.contains("missing")),
            "{:?}",
            config.warnings
        );
    }

    #[test]
    fn theme_layers_override_and_invalid_values_keep_the_previous_theme() {
        let dir = temp_dir("theme");
        let project = dir.join("project.toml");
        let user = dir.join("user.toml");
        write(&project, "[gui]\ntheme = \"nord\"\n");
        write(&user, "[gui]\ntheme = \"tokyo-night\"\n");
        let config = load_from_paths(Some(&project), None, Some(&user), None).unwrap();
        assert_eq!(config.theme, ThemeName::TokyoNight);

        write(&user, "[gui]\ntheme = \"not-a-theme\"\n");
        let config = load_from_paths(Some(&project), None, Some(&user), None).unwrap();
        assert_eq!(config.theme, ThemeName::Nord);
        assert!(
            config
                .warnings
                .iter()
                .any(|warning| warning.contains("unknown theme")),
            "{:?}",
            config.warnings
        );
    }

    #[test]
    fn color_set_is_accepted_and_palette_is_reported() {
        let dir = temp_dir("color-set");
        let presets = dir.join("presets.toml");
        write(
            &presets,
            "[presets.ok]\nstyle = \"ordered\"\ncolor_set = \"game-boy\"\n\n\
             [presets.old]\nstyle = \"ordered\"\npalette = \"game-boy\"\n",
        );
        let config = load_from_paths(None, Some(&presets), None, None).unwrap();
        assert_eq!(config.resolve("ok").unwrap().color_set, ColorSet::GameBoy);
        assert!(
            config
                .warnings
                .iter()
                .any(|warning| warning.contains("palette") && warning.contains("color_set")),
            "{:?}",
            config.warnings
        );
    }

    #[test]
    fn ignored_keys_are_reported_by_family() {
        let dir = temp_dir("ignored");
        let presets = dir.join("presets.toml");
        write(
            &presets,
            "[presets.dots]\nstyle = \"circle\"\nbayer_size = 8\n\n\
             [presets.floyd]\nstyle = \"floyd-steinberg\"\nangle = 45.0\n\
             color_set = \"auto\"\ncolor_mode = \"cmyk\"\n\n\
             [presets.glyph]\nstyle = \"ramp\"\nangle = 12.0\ncolor_set = \"mono\"\n",
        );
        let config = load_from_paths(None, Some(&presets), None, None).unwrap();
        let warnings = config.warnings.join("\n");
        assert!(warnings.contains("bayer_size"), "{warnings}");
        assert!(warnings.contains("angle"), "{warnings}");
        assert!(warnings.contains("color_mode"), "{warnings}");
        assert!(warnings.contains("Glyph family"), "{warnings}");
    }

    #[test]
    fn program_config_ignores_a_legacy_presets_table() {
        let dir = temp_dir("legacy-presets");
        let config_path = dir.join("config.toml");
        write(
            &config_path,
            "default_preset = \"classic\"\n\n[presets.old]\nstyle = \"circle\"\n",
        );
        let config = load_from_paths(None, None, Some(&config_path), None).unwrap();
        assert!(
            config
                .warnings
                .iter()
                .any(|warning| warning.contains("presets now live in presets.toml")),
            "{:?}",
            config.warnings
        );
        assert!(config.resolve("old").is_none());
    }

    #[test]
    fn save_preset_keeps_only_file_presets() {
        let dir = temp_dir("save");
        let path = dir.join("presets.toml");
        let settings = HalftoneSettings {
            cell_size: 9.0,
            ..HalftoneSettings::default()
        };
        save_preset(&path, "mine", &settings).unwrap();
        let file = read_presets_file(&path).unwrap();
        assert_eq!(file.presets.len(), 1);
        assert!(file.presets.contains_key("mine"));
        assert!(!file.presets.contains_key("classic"));
    }

    #[test]
    fn missing_explicit_file_is_an_error() {
        let dir = temp_dir("missing");
        let config_error = load(Some(&dir.join("absent.toml")), None).unwrap_err();
        assert!(matches!(config_error, Error::Config(_)));
        assert!(config_error.to_string().contains("config file not found"));
        let presets_error = load(None, Some(&dir.join("absent.toml"))).unwrap_err();
        assert!(matches!(presets_error, Error::Config(_)));
        assert!(presets_error.to_string().contains("presets file not found"));
    }

    #[test]
    fn audit_program_reports_bad_shapes_and_types() {
        let path = Path::new("config.toml");
        let mut warnings = Vec::new();
        audit_program(path, &Value::Integer(1), &mut warnings);
        assert!(warnings.iter().any(|w| w.contains("expected a table")));

        warnings.clear();
        let value: Value =
            toml::from_str("default_preset = 7\nextra = 1\n[gui]\ntheme = 5\nother = 2\n").unwrap();
        audit_program(path, &value, &mut warnings);
        let text = warnings.join("\n");
        assert!(text.contains("unknown key `extra`"), "{text}");
        assert!(text.contains("`default_preset` must be a string"), "{text}");
        assert!(text.contains("unknown key `gui.other`"), "{text}");
        assert!(text.contains("`gui.theme` must be a string"), "{text}");

        warnings.clear();
        let value: Value = toml::from_str("gui = 3").unwrap();
        audit_program(path, &value, &mut warnings);
        assert!(warnings.iter().any(|w| w.contains("`gui` must be a table")));
    }

    #[test]
    fn audit_presets_reports_malformed_tables() {
        let path = Path::new("presets.toml");
        let mut warnings = Vec::new();
        audit_presets(path, &Value::Integer(1), &mut warnings);
        assert!(warnings.iter().any(|w| w.contains("expected a table")));

        warnings.clear();
        let value: Value = toml::from_str("presets = 3").unwrap();
        audit_presets(path, &value, &mut warnings);
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("`presets` must be a table"))
        );

        warnings.clear();
        let value: Value = toml::from_str("extra = 1").unwrap();
        audit_presets(path, &value, &mut warnings);
        assert!(warnings.iter().any(|w| w.contains("unknown top-level key")));

        warnings.clear();
        let value: Value = toml::from_str("bad = 3\n[presets]\nwrong = 4").unwrap();
        audit_presets(path, &value, &mut warnings);
        let text = warnings.join("\n");
        assert!(text.contains("unknown top-level key `bad`"), "{text}");
        assert!(text.contains("preset 'wrong' must be a table"), "{text}");
    }

    #[test]
    fn audit_patch_reports_legacy_aliases_and_family_warnings() {
        let path = Path::new("presets.toml");
        let value: Value = toml::from_str(
            r##"
            [presets.legacy]
            style = "dots"
            dot_shape = "circle"
            color_set = "game-boy"
            bayer_size = 8
            palette = "game-boy"
            family = "dots"
            mystery = 1

            [presets.palette]
            style = "ordered"
            color_set = "game-boy"
            angle = 30.0
            max_dot_scale = 1.2
            bayer_size = 4
            color_mode = "cmyk"
            foreground = "#000000"
            dot_shape = "circle"

            [presets.glyph]
            style = "ramp"
            angle = 12.0
            color_set = "mono"
            max_dot_scale = 1.2
            bayer_size = 4
            "##,
        )
        .unwrap();
        let mut warnings = Vec::new();
        audit_presets(path, &value, &mut warnings);
        let text = warnings.join("\n");
        for needle in [
            "unknown key `mystery`",
            "renamed to `color_set`",
            "family is derived from `style`",
            "legacy alias; use `circle`",
            "`dot_shape` is deprecated",
            "`color_set` is ignored for the Dots family",
            "`bayer_size` only applies to Ordered",
            "`angle` is ignored for the Palette family",
            "`max_dot_scale` is ignored for the Palette family",
            "`color_mode` is ignored when a color set is selected",
            "`foreground` is ignored when a color set is selected",
            "`dot_shape` is ignored for this family",
            "`color_set` is ignored for the Glyph family",
            "`max_dot_scale` is ignored for the Glyph family",
            "`bayer_size` is ignored for the Glyph family",
        ] {
            assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
        }
    }

    #[test]
    fn resolve_default_handles_empty_and_non_classic_presets() {
        let mut empty = AppConfig {
            default_preset: "missing".to_string(),
            presets: BTreeMap::new(),
            ..AppConfig::default()
        };
        resolve_default(&mut empty);
        assert_eq!(empty.default_preset, "classic");
        assert!(empty.warnings.iter().any(|w| w.contains("missing")));

        let mut custom_presets = BTreeMap::new();
        custom_presets.insert("only".to_string(), SettingsPatch::default());
        let mut custom = AppConfig {
            default_preset: "missing".to_string(),
            presets: custom_presets,
            ..AppConfig::default()
        };
        resolve_default(&mut custom);
        assert_eq!(custom.default_preset, "only");
    }

    #[test]
    fn describe_patch_and_save_target_help_callers() {
        let patch = SettingsPatch {
            cell_size: Some(9.0),
            ..SettingsPatch::default()
        };
        let text = describe_patch(&patch).unwrap();
        assert!(text.contains("cell_size"), "{text}");
        let explicit = Path::new("/tmp/custom-presets.toml");
        assert_eq!(save_target(Some(explicit)).unwrap(), explicit);
        let default = save_target(None).unwrap();
        assert_eq!(
            default.file_name().and_then(|n| n.to_str()),
            Some(PRESETS_FILE)
        );
        assert_eq!(project_defaults_dir(), PathBuf::from(PROJECT_DIR));
        if let Some(path) = user_config_path() {
            assert_eq!(path.file_name().and_then(|n| n.to_str()), Some(CONFIG_FILE));
        }
        if let Some(path) = user_presets_path() {
            assert_eq!(
                path.file_name().and_then(|n| n.to_str()),
                Some(PRESETS_FILE)
            );
        }
    }

    #[test]
    fn user_paths_end_in_the_expected_names() {
        let Some(config) = user_config_path() else {
            return;
        };
        let Some(presets) = user_presets_path() else {
            return;
        };
        assert_eq!(
            config.file_name().and_then(|n| n.to_str()),
            Some(CONFIG_FILE)
        );
        assert_eq!(
            presets.file_name().and_then(|n| n.to_str()),
            Some(PRESETS_FILE)
        );
        assert!(config.components().any(|c| c.as_os_str() == APP_NAME));
    }
}
