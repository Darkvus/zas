//! How Zas looks: the colour scheme, the accent colour and the window backdrop.

/// Which colours the windows use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ThemePreference {
    /// Follow the light or dark mode of Windows.
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// What is behind the launcher panel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    Solid,
    /// The Windows 11 material that tints itself with the wallpaper.
    Mica,
    /// A blurred, see-through panel.
    Acrylic,
}

impl Backdrop {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "solid" => Some(Self::Solid),
            "mica" => Some(Self::Mica),
            "acrylic" => Some(Self::Acrylic),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Mica => "mica",
            Self::Acrylic => "acrylic",
        }
    }
}

/// The colour of the selection and the buttons, as `#RRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Accent {
    red: u8,
    green: u8,
    blue: u8,
}

/// The text colours that go on an accent: the same pair the themes use.
const LIGHT_TEXT: Accent = Accent::rgb(0xff, 0xff, 0xff);
const DARK_TEXT: Accent = Accent::rgb(0x0f, 0x12, 0x26);

impl Accent {
    const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Reads `#RRGGBB`; nothing else is accepted.
    pub fn parse(value: &str) -> Option<Self> {
        let digits = value.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
        Some(Self::rgb(channel(0)?, channel(2)?, channel(4)?))
    }

    /// Lower case, so the same colour always reads the same.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }

    /// The colour of text on top of this one that is easier to read.
    pub fn readable_text(self) -> Self {
        if self.contrast(LIGHT_TEXT) >= self.contrast(DARK_TEXT) {
            LIGHT_TEXT
        } else {
            DARK_TEXT
        }
    }

    /// WCAG relative luminance.
    fn luminance(self) -> f64 {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.red) + 0.7152 * linear(self.green) + 0.0722 * linear(self.blue)
    }

    /// WCAG contrast ratio, from 1 to 21.
    fn contrast(self, other: Self) -> f64 {
        let (one, two) = (self.luminance(), other.luminance());
        (one.max(two) + 0.05) / (one.min(two) + 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_colour() {
        assert_eq!(
            Accent::parse("#5b4cdb"),
            Some(Accent::rgb(0x5b, 0x4c, 0xdb))
        );
        assert_eq!(Accent::parse("#FFAA00").unwrap().to_hex(), "#ffaa00");
    }

    #[test]
    fn rejects_what_is_not_rrggbb() {
        for value in [
            "",
            "#",
            "5b4cdb",
            "#5b4cd",
            "#5b4cdbaa",
            "#abc",
            "#gggggg",
            "#+b4cdb",
            "red",
            " #5b4cdb",
            "#5b4cdé",
        ] {
            assert_eq!(Accent::parse(value), None, "{value:?}");
        }
    }

    #[test]
    fn light_text_on_a_dark_accent_and_the_other_way_round() {
        assert_eq!(
            Accent::parse("#5b4cdb").unwrap().readable_text(),
            LIGHT_TEXT
        );
        assert_eq!(
            Accent::parse("#000000").unwrap().readable_text(),
            LIGHT_TEXT
        );
        assert_eq!(Accent::parse("#ffd60a").unwrap().readable_text(), DARK_TEXT);
        assert_eq!(Accent::parse("#ffffff").unwrap().readable_text(), DARK_TEXT);
    }

    #[test]
    fn the_text_is_always_readable() {
        for red in (0..=255).step_by(15) {
            for green in (0..=255).step_by(15) {
                for blue in (0..=255).step_by(15) {
                    let accent = Accent::rgb(red, green, blue);
                    assert!(
                        accent.contrast(accent.readable_text()) >= 4.0,
                        "{}",
                        accent.to_hex()
                    );
                }
            }
        }
    }

    #[test]
    fn theme_and_backdrop_names() {
        for name in ["system", "light", "dark"] {
            assert_eq!(ThemePreference::parse(name).unwrap().as_str(), name);
        }
        for name in ["solid", "mica", "acrylic"] {
            assert_eq!(Backdrop::parse(name).unwrap().as_str(), name);
        }
        assert_eq!(ThemePreference::parse("Dark"), None);
        assert_eq!(Backdrop::parse("glass"), None);
        assert_eq!(ThemePreference::default(), ThemePreference::System);
        assert_eq!(Backdrop::default(), Backdrop::Solid);
    }
}
