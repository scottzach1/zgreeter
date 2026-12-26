//! What can be set in `zgreeter.toml`.

use serde::Deserialize;

/// Red, green, blue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Colour(pub [u8; 3]);

impl TryFrom<String> for Colour {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let digits = text
            .strip_prefix('#')
            .filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit()));
        digits
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .map(|value| {
                let [_, red, green, blue] = value.to_be_bytes();
                Self([red, green, blue])
            })
            .ok_or_else(|| format!("{text:?} is not a colour such as \"#cba6f7\""))
    }
}

/// `1920x1080`, or `1920x1080@60` for the highest rate up to 60 Hz.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub hertz: Option<u32>,
}

impl TryFrom<String> for Mode {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let number = |text: &str| {
            let value = text.parse().ok()?;
            (1..=16384).contains(&value).then_some(value)
        };
        let parse = || {
            let (size, hertz) = match text.split_once('@') {
                Some((size, hertz)) => (size, Some(number(hertz)?)),
                None => (text.as_str(), None),
            };
            let (width, height) = size.split_once('x')?;
            Some(Self {
                width: number(width)?,
                height: number(height)?,
                hertz,
            })
        };
        parse().ok_or_else(|| format!("{text:?} is not a mode such as \"1920x1080@60\""))
    }
}

/// Catppuccin Mocha, with the names that hyprlock's config uses.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Colours {
    pub accent: Colour,
    pub base: Colour,
    pub text: Colour,
    pub clock: Colour,
    pub user: Colour,
    pub red: Colour,
    pub green: Colour,
}

impl Default for Colours {
    fn default() -> Self {
        Self {
            accent: Colour([0xcb, 0xa6, 0xf7]),
            base: Colour([0x1e, 0x1e, 0x2e]),
            text: Colour([0xcd, 0xd6, 0xf4]),
            clock: Colour([0xcd, 0xd6, 0xf4]),
            user: Colour([0xa6, 0xad, 0xc8]),
            red: Colour([0xf3, 0x8b, 0xa8]),
            green: Colour([0xa6, 0xe3, 0xa1]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub user: String,
    /// greetd gives it to a shell.
    pub session: String,
    #[serde(default)]
    pub environment: Vec<String>,
    pub mode: Option<Mode>,
    #[serde(default = "default_wallpaper")]
    pub wallpaper: String,
    pub picture: Option<String>,
    #[serde(default = "default_clock_font")]
    pub clock_font: String,
    #[serde(default = "default_font")]
    pub font: String,
    #[serde(default = "default_italic_font")]
    pub italic_font: String,
    #[serde(default)]
    pub colors: Colours,
}

fn default_wallpaper() -> String {
    "/usr/share/backgrounds/falseWallpaper.png".into()
}
fn default_clock_font() -> String {
    "/usr/share/fonts/TTF/FiraCodeNerdFont-Regular.ttf".into()
}
fn default_font() -> String {
    "/usr/share/fonts/TTF/DejaVuSans.ttf".into()
}
fn default_italic_font() -> String {
    "/usr/share/fonts/TTF/DejaVuSans-Oblique.ttf".into()
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Self = toml::from_str(text).map_err(|error| error.to_string())?;
        for (name, value) in [("user", &config.user), ("session", &config.session)] {
            if value.trim().is_empty() || value.contains(char::is_control) {
                return Err(format!("{name} is empty or has a control character"));
            }
        }
        for variable in &config.environment {
            let is_name = |name: &str| {
                !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            };
            if variable.contains(char::is_control)
                || !variable
                    .split_once('=')
                    .is_some_and(|(name, _)| is_name(name))
            {
                return Err(format!("{variable:?} in environment is not NAME=value"));
            }
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALLEST: &str = "user = \"me\"\nsession = \"sway\"\n";

    #[test]
    fn reads_the_example_in_the_scope() {
        let scope = include_str!("../../../docs/scope.md");
        let example = scope.split("```toml\n").nth(1).unwrap();
        let example = Config::parse(example.split("```").next().unwrap()).unwrap();
        assert_eq!(
            example.mode,
            Some(Mode {
                width: 5120,
                height: 1440,
                hertz: Some(120)
            })
        );
        let defaults = Config::parse(SMALLEST).unwrap();
        let rest = Config {
            user: defaults.user.clone(),
            session: defaults.session.clone(),
            environment: vec![],
            mode: None,
            picture: None,
            ..example
        };
        assert_eq!(rest, defaults, "the example shows the defaults");
    }

    #[test]
    fn refuses_mistakes() {
        for text in [
            "",
            "user = \"me\"",
            "user = \"\"\nsession = \"sway\"",
            "user = \"me\"\nsession = \"a\\nb\"",
        ] {
            assert!(Config::parse(text).is_err(), "{text}");
        }
        for line in [
            "sesion = \"x\"",
            "mode = \"5120\"",
            "mode = \"5120x\"",
            "mode = \"0x1440\"",
            "mode = \"5120x1440@\"",
            "mode = \"99999x1440\"",
            "environment = [\"A\"]",
            "environment = [\"=b\"]",
            "environment = [\"A B=c\"]",
            "environment = [\"A=b\\n\"]",
            "[colors]\nred = \"f38ba8\"",
            "[colors]\nred = \"#f38b\"",
            "[colors]\nred = \"#+38ba8\"",
            "[colors]\nblue = \"#000000\"",
        ] {
            assert!(
                Config::parse(&format!("{SMALLEST}{line}")).is_err(),
                "{line}"
            );
        }
    }
}
