//! `tramage-gui` entry point.

mod app;
mod preview;
mod source;

use std::path::PathBuf;

use iced::Size;

/// Command-line options.
#[derive(Debug, clap::Parser)]
#[command(
    name = "tramage-gui",
    version,
    about = "Desktop interface for the tramage engine"
)]
struct Args {
    /// Image to open on startup.
    #[arg(long, value_name = "PATH")]
    open: Option<PathBuf>,
}

fn main() -> iced::Result {
    let args = <Args as clap::Parser>::parse();
    iced::application(
        move || app::Tramage::new(args.open.clone()),
        app::Tramage::update,
        app::Tramage::view,
    )
    .title("Tramage")
    .theme(app::Tramage::theme)
    .window_size(Size::new(1280.0, 840.0))
    .antialiasing(true)
    .run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_an_open_path() {
        let args = <Args as clap::Parser>::try_parse_from(["tramage-gui"]).unwrap();
        assert_eq!(args.open, None);
        let args =
            <Args as clap::Parser>::try_parse_from(["tramage-gui", "--open", "photo.png"]).unwrap();
        assert_eq!(
            args.open.as_deref(),
            Some(std::path::Path::new("photo.png"))
        );
    }
}
