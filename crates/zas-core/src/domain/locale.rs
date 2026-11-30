//! The languages Zas speaks.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    Es,
}

impl Locale {
    pub const ALL: [Locale; 2] = [Locale::En, Locale::Es];

    pub fn tag(self) -> &'static str {
        match self {
            Locale::En => "en",
            Locale::Es => "es",
        }
    }
}

/// What the user chose in the settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LanguagePreference {
    /// Follow the display language of the host.
    #[default]
    System,
    Fixed(Locale),
}

impl LanguagePreference {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            _ => Locale::ALL
                .into_iter()
                .find(|locale| locale.tag() == value)
                .map(Self::Fixed),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Fixed(locale) => locale.tag(),
        }
    }

    /// The language to use, given the host's language tag, such as `es-ES`.
    pub fn resolve(self, system: Option<&str>) -> Locale {
        match self {
            Self::Fixed(locale) => locale,
            Self::System => {
                let language = system
                    .and_then(|tag| tag.split(['-', '_']).next())
                    .unwrap_or_default();
                Locale::ALL
                    .into_iter()
                    .find(|locale| locale.tag().eq_ignore_ascii_case(language))
                    .unwrap_or(Locale::En)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_the_setting() {
        for value in ["system", "en", "es"] {
            let preference = LanguagePreference::parse(value).unwrap();
            assert_eq!(preference.as_str(), value);
        }
        assert_eq!(LanguagePreference::parse("fr"), None);
    }

    #[test]
    fn follows_the_system_language() {
        let system = LanguagePreference::System;
        for tag in ["es", "es-ES", "es-419", "ES_mx"] {
            assert_eq!(system.resolve(Some(tag)), Locale::Es, "{tag}");
        }
        for tag in [Some("en-US"), Some("fr-FR"), Some("est-EE"), Some(""), None] {
            assert_eq!(system.resolve(tag), Locale::En, "{tag:?}");
        }
    }

    #[test]
    fn a_fixed_choice_ignores_the_system() {
        let preference = LanguagePreference::Fixed(Locale::Es);
        assert_eq!(preference.resolve(Some("en-US")), Locale::Es);
    }
}
