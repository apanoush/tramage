//! GUI theme names stored in the program configuration.
//!
//! The engine has no GUI dependency; this enum only validates the configured
//! name. The GUI maps it to an `iced::Theme`.

use std::fmt;
use std::str::FromStr;

/// A built-in iced theme name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeName {
    Light,
    /// The neutral dark default.
    #[default]
    Dark,
    Dracula,
    Nord,
    SolarizedLight,
    SolarizedDark,
    GruvboxLight,
    GruvboxDark,
    CatppuccinLatte,
    CatppuccinFrappe,
    CatppuccinMacchiato,
    CatppuccinMocha,
    TokyoNight,
    TokyoNightStorm,
    TokyoNightLight,
    KanagawaWave,
    KanagawaDragon,
    KanagawaLotus,
    Moonfly,
    Nightfly,
    Oxocarbon,
    Ferra,
}

impl ThemeName {
    /// Every selectable theme, in display order.
    pub const ALL: [Self; 22] = [
        Self::Light,
        Self::Dark,
        Self::Dracula,
        Self::Nord,
        Self::SolarizedLight,
        Self::SolarizedDark,
        Self::GruvboxLight,
        Self::GruvboxDark,
        Self::CatppuccinLatte,
        Self::CatppuccinFrappe,
        Self::CatppuccinMacchiato,
        Self::CatppuccinMocha,
        Self::TokyoNight,
        Self::TokyoNightStorm,
        Self::TokyoNightLight,
        Self::KanagawaWave,
        Self::KanagawaDragon,
        Self::KanagawaLotus,
        Self::Moonfly,
        Self::Nightfly,
        Self::Oxocarbon,
        Self::Ferra,
    ];
}

impl FromStr for ThemeName {
    type Err = String;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            "dracula" => Ok(Self::Dracula),
            "nord" => Ok(Self::Nord),
            "solarized-light" => Ok(Self::SolarizedLight),
            "solarized-dark" => Ok(Self::SolarizedDark),
            "gruvbox-light" => Ok(Self::GruvboxLight),
            "gruvbox-dark" => Ok(Self::GruvboxDark),
            "catppuccin-latte" => Ok(Self::CatppuccinLatte),
            "catppuccin-frappe" => Ok(Self::CatppuccinFrappe),
            "catppuccin-macchiato" => Ok(Self::CatppuccinMacchiato),
            "catppuccin-mocha" => Ok(Self::CatppuccinMocha),
            "tokyo-night" => Ok(Self::TokyoNight),
            "tokyo-night-storm" => Ok(Self::TokyoNightStorm),
            "tokyo-night-light" => Ok(Self::TokyoNightLight),
            "kanagawa-wave" => Ok(Self::KanagawaWave),
            "kanagawa-dragon" => Ok(Self::KanagawaDragon),
            "kanagawa-lotus" => Ok(Self::KanagawaLotus),
            "moonfly" => Ok(Self::Moonfly),
            "nightfly" => Ok(Self::Nightfly),
            "oxocarbon" => Ok(Self::Oxocarbon),
            "ferra" => Ok(Self::Ferra),
            other => Err(format!("unknown theme '{other}'")),
        }
    }
}

impl fmt::Display for ThemeName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Dracula => "dracula",
            Self::Nord => "nord",
            Self::SolarizedLight => "solarized-light",
            Self::SolarizedDark => "solarized-dark",
            Self::GruvboxLight => "gruvbox-light",
            Self::GruvboxDark => "gruvbox-dark",
            Self::CatppuccinLatte => "catppuccin-latte",
            Self::CatppuccinFrappe => "catppuccin-frappe",
            Self::CatppuccinMacchiato => "catppuccin-macchiato",
            Self::CatppuccinMocha => "catppuccin-mocha",
            Self::TokyoNight => "tokyo-night",
            Self::TokyoNightStorm => "tokyo-night-storm",
            Self::TokyoNightLight => "tokyo-night-light",
            Self::KanagawaWave => "kanagawa-wave",
            Self::KanagawaDragon => "kanagawa-dragon",
            Self::KanagawaLotus => "kanagawa-lotus",
            Self::Moonfly => "moonfly",
            Self::Nightfly => "nightfly",
            Self::Oxocarbon => "oxocarbon",
            Self::Ferra => "ferra",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_neutral_dark() {
        assert_eq!(ThemeName::default(), ThemeName::Dark);
    }

    #[test]
    fn every_theme_round_trips_through_text() {
        for theme in ThemeName::ALL {
            assert_eq!(theme.to_string().parse::<ThemeName>().unwrap(), theme);
        }
    }

    #[test]
    fn unknown_names_are_rejected() {
        assert!("nope".parse::<ThemeName>().is_err());
    }
}
