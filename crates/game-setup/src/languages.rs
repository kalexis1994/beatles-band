//! Shared installation messages from the embedded WiX catalogs.
//! The selection affects this install session only, never the game profile.
use std::{collections::BTreeMap, io};

struct Language {
    tag: &'static str,
    primary_id: u16,
    xml: &'static str,
}

macro_rules! catalog {
    ($tag:literal, $id:literal) => {
        Language {
            tag: $tag,
            primary_id: $id,
            xml: include_str!(concat!("../../../installer/windows/", $tag, ".wxl")),
        }
    };
}

const LANGUAGES: &[Language] = &[
    catalog!("en-US", 9),
    catalog!("es-ES", 10),
    catalog!("fr-FR", 12),
    catalog!("de-DE", 7),
    catalog!("it-IT", 16),
    catalog!("pt-BR", 22),
];

fn choose(requested: &str, windows_id: &str) -> &'static Language {
    // LANGID's low ten bits identify the language across regional variants.
    let primary = windows_id.parse::<u16>().unwrap_or_default() & 0x3ff;
    LANGUAGES
        .iter()
        .find(|item| item.tag.eq_ignore_ascii_case(requested))
        .or_else(|| LANGUAGES.iter().find(|item| item.primary_id == primary))
        .unwrap_or(&LANGUAGES[0])
}

pub(crate) fn messages(
    requested: &str,
    windows_id: &str,
) -> io::Result<(&'static str, BTreeMap<String, String>)> {
    let selected = choose(requested, windows_id);
    let document = roxmltree::Document::parse(selected.xml).map_err(io::Error::other)?;
    let mut labels = BTreeMap::new();
    for entry in document
        .root_element()
        .children()
        .filter(|node| node.is_element())
    {
        let (Some(id), Some(value)) = (entry.attribute("Id"), entry.attribute("Value")) else {
            return Err(io::Error::other("Invalid setup translation"));
        };
        if value.is_empty() || labels.insert(id.to_owned(), value.to_owned()).is_some() {
            return Err(io::Error::other(format!("Invalid setup label {id}")));
        }
    }
    Ok((selected.tag, labels))
}

/// Desktop setup runs before the player has selected a game language.
#[cfg(any(target_os = "linux", test))]
pub struct DiscMessages {
    pub title: String,
    pub copying: String,
    pub invalid: String,
    pub failure: String,
}

#[cfg(any(target_os = "linux", test))]
impl DiscMessages {
    pub fn for_locale(locale: &str) -> io::Result<Self> {
        let language = locale
            .split(['_', '-', '.', '@'])
            .next()
            .unwrap_or_default();
        let tag = LANGUAGES
            .iter()
            .find(|entry| {
                entry
                    .tag
                    .split('-')
                    .next()
                    .is_some_and(|value| value.eq_ignore_ascii_case(language))
            })
            .map_or("en-US", |entry| entry.tag);
        let (_, mut labels) = messages(tag, "")?;
        let mut take = |id: &str| {
            labels
                .remove(id)
                .ok_or_else(|| io::Error::other(format!("Missing setup label {id}")))
        };
        Ok(Self {
            title: take("SourceTitle")?,
            copying: take("Copy")?,
            invalid: take("WrongDisc")?,
            failure: take("Failure")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn desktop_disc_messages_follow_the_os_language() -> io::Result<()> {
        for (locale, tag) in [
            ("es_AR.UTF-8", "es-ES"),
            ("pt_PT", "pt-BR"),
            ("de-DE", "de-DE"),
            ("C", "en-US"),
        ] {
            let text = DiscMessages::for_locale(locale)?;
            let (_, catalog) = messages(tag, "")?;
            assert_eq!(text.title, catalog["SourceTitle"]);
            assert_eq!(text.copying, catalog["Copy"]);
            assert_eq!(text.invalid, catalog["WrongDisc"]);
            assert_eq!(text.failure, catalog["Failure"]);
        }
        Ok(())
    }

    #[test]
    fn recognizes_windows_variants_and_manual_selection() {
        for (id, tag) in [
            ("11274", "es-ES"),
            ("2057", "en-US"),
            ("3084", "fr-FR"),
            ("2070", "pt-BR"),
            ("1040", "it-IT"),
            ("3079", "de-DE"),
            ("1041", "en-US"),
            ("", "en-US"),
        ] {
            assert_eq!(choose("", id).tag, tag);
        }
        assert_eq!(choose("de-DE", "3082").tag, "de-DE");
    }

    #[test]
    fn every_language_has_the_same_labels_and_placeholders() -> io::Result<()> {
        let (_, english) = messages("en-US", "")?;
        let dialogs = include_str!("../../../installer/windows/Dialogs.wxs");
        let package = include_str!("../../../installer/windows/Package.wxs");
        for source in [dialogs, package] {
            assert!(!source.contains("GAMEELF") && !source.contains("ChooseExecutable"));
            assert!(source.contains("DISCIMAGE"));
        }
        for language in LANGUAGES {
            let (tag, labels) = messages(language.tag, "")?;
            assert_eq!(tag, language.tag);
            assert!(dialogs.contains(&format!("Value=\"{tag}\"")));
            assert!(labels.keys().eq(english.keys()), "{tag}");
            assert!(!labels["ModuleIncluded"].contains("ELF"));
            assert!(labels.values().all(|text| !text.contains("EBOOT")));
            assert!(labels["Error"].contains("[2]"));
            for (category, _) in crate::user_cleanup::CATEGORIES {
                assert!(labels.contains_key(category), "{tag} missing {category}");
            }
            for key in ["EraseIntro", "EraseReview", "EraseQuestion", "KeepAll"] {
                assert!(labels.contains_key(key), "{tag} missing {key}");
            }
            assert_eq!(choose("", &labels["Language"]).tag, tag);
        }
        for token in dialogs
            .split("[Band")
            .skip(1)
            .filter_map(|text| text.split_once(']'))
        {
            assert!(english.contains_key(token.0), "Missing label {}", token.0);
        }
        Ok(())
    }
}
