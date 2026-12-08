//! `halftone-gui` entry point.

mod app;
mod preview;
mod source;

use std::path::PathBuf;

use iced::{Size, Theme};

/// Command-line options.
#[derive(Debug, clap::Parser)]
#[command(
    name = "halftone-gui",
    version,
    about = "Desktop interface for the halftone engine"
)]
struct Args {
    /// Image to open on startup.
    #[arg(long, value_name = "PATH")]
    open: Option<PathBuf>,
}

fn main() -> iced::Result {
    let args = <Args as clap::Parser>::parse();
    iced::application(
        move || app::Halftone::new(args.open.clone()),
        app::Halftone::update,
        app::Halftone::view,
    )
    .title("Halftone")
    .theme(Theme::TokyoNight)
    .window_size(Size::new(1280.0, 840.0))
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_an_open_path() {
        let args = <Args as clap::Parser>::try_parse_from(["halftone-gui"]).unwrap();
        assert_eq!(args.open, None);
        let args = <Args as clap::Parser>::try_parse_from(["halftone-gui", "--open", "photo.png"])
            .unwrap();
        assert_eq!(
            args.open.as_deref(),
            Some(std::path::Path::new("photo.png"))
        );
    }
}
