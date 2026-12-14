//! The languages the game speaks.

/// A supported language.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Language {
    /// English.
    English,
    /// Spanish.
    Spanish,
    /// French.
    French,
    /// German.
    German,
    /// Portuguese.
    Portuguese,
    /// Russian.
    Russian,
}

impl Language {
    /// Every supported language, in the order the settings list them.
    pub const ALL: [Self; 6] = [
        Self::English,
        Self::Spanish,
        Self::French,
        Self::German,
        Self::Portuguese,
        Self::Russian,
    ];

    /// The language's BCP 47 tag, which is also the `lang` of the page.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
            Self::French => "fr",
            Self::German => "de",
            Self::Portuguese => "pt",
            Self::Russian => "ru",
        }
    }

    /// The language's name in that language, for the button that picks it.
    #[must_use]
    pub const fn endonym(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Spanish => "Español",
            Self::French => "Français",
            Self::German => "Deutsch",
            Self::Portuguese => "Português",
            Self::Russian => "Русский",
        }
    }

    /// The language a BCP 47 tag names, matched on its primary subtag so
    /// every region (`pt-BR`, `pt-PT`) reaches the same text.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        let primary = tag.split(['-', '_']).next()?;
        Self::ALL
            .into_iter()
            .find(|l| l.tag().eq_ignore_ascii_case(primary))
    }
}

#[cfg(test)]
mod tests {
    use super::Language;

    #[test]
    fn every_language_has_its_own_tag_and_name() {
        for (i, a) in Language::ALL.iter().enumerate() {
            for b in &Language::ALL[i + 1..] {
                assert_ne!(a.tag(), b.tag());
                assert_ne!(a.endonym(), b.endonym());
            }
        }
    }

    #[test]
    fn a_tag_names_a_language_by_its_primary_subtag() {
        assert_eq!(Language::from_tag("pt-BR"), Some(Language::Portuguese));
        assert_eq!(Language::from_tag("pt_PT"), Some(Language::Portuguese));
        assert_eq!(Language::from_tag("RU"), Some(Language::Russian));
        assert_eq!(Language::from_tag("fr-CA"), Some(Language::French));
        // Other languages that merely start with the same letters.
        for tag in ["est", "et", "deu", "p", ""] {
            assert_eq!(Language::from_tag(tag), None, "{tag}");
        }
    }
}
