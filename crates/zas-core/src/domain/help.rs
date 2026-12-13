//! The help pages: the wiki of the project, in English and Spanish.

use super::Locale;

/// Where the wiki lives. Every address is built from this and the table below,
/// never from what the user types or what the UI sends.
pub const WIKI: &str = "https://github.com/Darkvus/zas/wiki";

/// A page of the wiki.
pub struct HelpTopic {
    /// What the UI sends back to open it.
    pub id: &'static str,
    /// The message that names it in the results.
    pub title: &'static str,
    pub en: &'static str,
    pub es: &'static str,
}

const fn topic(
    id: &'static str,
    title: &'static str,
    en: &'static str,
    es: &'static str,
) -> HelpTopic {
    HelpTopic { id, title, en, es }
}

/// The first topic is the start page, which `help_url` also gives for an unknown id.
pub const HELP_TOPICS: [HelpTopic; 21] = [
    topic("home", "help.home", "Home", "Inicio"),
    topic(
        "installation",
        "help.installation",
        "Installation",
        "Instalacion",
    ),
    topic(
        "shortcuts",
        "help.shortcuts",
        "Keyboard-Shortcuts",
        "Atajos-de-teclado",
    ),
    topic(
        "applications",
        "help.applications",
        "Applications-and-Search",
        "Aplicaciones-y-busqueda",
    ),
    topic("projects", "help.projects", "Projects", "Proyectos"),
    topic("ports", "help.ports", "Ports", "Puertos"),
    topic("files", "help.files", "Files", "Archivos"),
    topic(
        "scripts",
        "help.scripts",
        "Script-Commands",
        "Comandos-de-script",
    ),
    topic(
        "screenshot",
        "help.screenshot",
        "Screenshot",
        "Captura-de-pantalla",
    ),
    topic(
        "clipboard",
        "help.clipboard",
        "Clipboard-History",
        "Historial-del-portapapeles",
    ),
    topic("snippets", "help.snippets", "Snippets", "Fragmentos"),
    topic("windows", "help.windows", "Windows", "Ventanas"),
    topic("web", "help.web", "Web-Searches", "Busquedas-web"),
    topic(
        "system",
        "help.system",
        "System-Commands",
        "Comandos-del-sistema",
    ),
    topic(
        "actions",
        "help.actions",
        "Actions-Menu",
        "Menu-de-acciones",
    ),
    topic("preview", "help.preview", "Preview", "Vista-previa"),
    topic(
        "themes",
        "help.themes",
        "Themes-and-Settings",
        "Temas-y-ajustes",
    ),
    topic(
        "converter",
        "help.converter",
        "Unit-Converter",
        "Conversor-de-unidades",
    ),
    topic("emoji", "help.emoji", "Emoji", "Emoji-es"),
    topic("privacy", "help.privacy", "Privacy", "Privacidad"),
    topic(
        "faq",
        "help.faq",
        "FAQ-and-Troubleshooting",
        "Preguntas-y-problemas",
    ),
];

/// The address of a topic's page in the language in use, or `None` for an id that
/// is not in the table.
pub fn help_url(id: &str, locale: Locale) -> Option<String> {
    let topic = HELP_TOPICS.iter().find(|t| t.id == id)?;
    let page = match locale {
        Locale::En => topic.en,
        Locale::Es => topic.es,
    };
    Some(format!("{WIKI}/{page}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_and_spanish_have_their_own_pages() {
        assert_eq!(
            help_url("ports", Locale::En).as_deref(),
            Some("https://github.com/Darkvus/zas/wiki/Ports")
        );
        assert_eq!(
            help_url("ports", Locale::Es).as_deref(),
            Some("https://github.com/Darkvus/zas/wiki/Puertos")
        );
        assert_eq!(
            help_url("home", Locale::Es).as_deref(),
            Some("https://github.com/Darkvus/zas/wiki/Inicio")
        );
    }

    #[test]
    fn an_id_that_is_not_in_the_table_has_no_address() {
        for id in [
            "",
            "Ports",
            "../x",
            "ports?x=1",
            "https://example.com",
            "home ",
        ] {
            assert_eq!(help_url(id, Locale::En), None, "{id:?}");
        }
    }

    #[test]
    fn the_table_is_sound() {
        let mut ids: Vec<_> = HELP_TOPICS.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), HELP_TOPICS.len());
        assert_eq!(HELP_TOPICS[0].id, "home");
        for t in &HELP_TOPICS {
            for page in [t.en, t.es] {
                assert!(
                    page.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
                    "{page}"
                );
            }
            assert_eq!(t.title, format!("help.{}", t.id));
        }
    }
}
