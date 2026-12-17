//! Default export names shared by the CLI and GUI.

use std::path::{Path, PathBuf};

/// Fallback stem when a source path has no file stem.
pub const DEFAULT_STEM: &str = "output";

/// Default SVG file name for a source path.
///
/// The source file stem is kept and the `tramage.svg` suffix is appended.
pub fn default_svg_file_name(source: &Path) -> String {
    let stem = source
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_else(|| DEFAULT_STEM.to_string());
    format!("{stem}.tramage.svg")
}

/// Default SVG output path next to the source file.
pub fn default_svg_path(source: &Path) -> PathBuf {
    source.with_file_name(default_svg_file_name(source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_stem_and_appends_the_svg_suffix() {
        assert_eq!(
            default_svg_file_name(Path::new("photo.png")),
            "photo.tramage.svg"
        );
        assert_eq!(
            default_svg_file_name(Path::new("photo")),
            "photo.tramage.svg"
        );
        assert_eq!(
            default_svg_file_name(Path::new("archive.tar.gz")),
            "archive.tar.tramage.svg"
        );
    }

    #[test]
    fn falls_back_when_there_is_no_file_name() {
        assert_eq!(
            default_svg_file_name(Path::new("/")),
            format!("{DEFAULT_STEM}.tramage.svg")
        );
        assert_eq!(
            default_svg_file_name(Path::new("")),
            format!("{DEFAULT_STEM}.tramage.svg")
        );
    }

    #[test]
    fn path_sits_next_to_the_source() {
        assert_eq!(
            default_svg_path(Path::new("dir/photo.png")),
            PathBuf::from("dir/photo.tramage.svg")
        );
        assert_eq!(
            default_svg_path(Path::new("photo.png")),
            PathBuf::from("photo.tramage.svg")
        );
    }
}
