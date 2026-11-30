use std::collections::HashSet;
use std::sync::{PoisonError, RwLock, RwLockReadGuard};

use super::{Match, SearchSource};
use crate::domain::{match_score, Action, Entry, EntryKind, ResultId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    /// Application user model id, or the shell parsing name for classic apps.
    pub id: String,
    pub name: String,
}

/// The installed applications. The list is replaced when the host re-scans it,
/// so searching never waits for the scan.
#[derive(Default)]
pub struct AppCatalog {
    apps: RwLock<Vec<InstalledApp>>,
}

impl AppCatalog {
    pub fn replace(&self, apps: Vec<InstalledApp>) {
        let mut seen = HashSet::new();
        let apps = apps
            .into_iter()
            .filter(|app| !app.id.trim().is_empty() && !app.name.trim().is_empty())
            .filter(|app| seen.insert(app.id.clone()))
            .collect();
        // The list is replaced as a whole, so it is consistent even after a panic.
        *self.apps.write().unwrap_or_else(PoisonError::into_inner) = apps;
    }

    pub fn len(&self) -> usize {
        self.read().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn read(&self) -> RwLockReadGuard<'_, Vec<InstalledApp>> {
        self.apps.read().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SearchSource for AppCatalog {
    fn search(&self, query: &str) -> Vec<Match> {
        self.read()
            .iter()
            .filter_map(|app| {
                let score = match_score(query, &app.name)?;
                Some(Match {
                    entry: Entry {
                        id: ResultId(format!("app:{}", app.id)),
                        title: app.name.clone(),
                        kind: EntryKind::Application,
                        action: Action::LaunchApp {
                            app_id: app.id.clone(),
                        },
                    },
                    score,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    fn app(id: &str, name: &str) -> InstalledApp {
        InstalledApp {
            id: id.into(),
            name: name.into(),
        }
    }

    #[test]
    fn finds_apps_and_builds_a_launch_action() {
        let catalog = AppCatalog::default();
        catalog.replace(vec![
            app("calc!App", "Calculadora"),
            app("paint!App", "Paint"),
        ]);
        let matches = catalog.search("calc");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].entry.id, ResultId("app:calc!App".into()));
        assert_eq!(matches[0].entry.title, "Calculadora");
        assert_eq!(
            matches[0].entry.action,
            Action::LaunchApp {
                app_id: "calc!App".into()
            }
        );
    }

    #[test]
    fn replacing_drops_old_apps_duplicates_and_blank_entries() {
        let catalog = AppCatalog::default();
        catalog.replace(vec![app("old", "Old")]);
        catalog.replace(vec![
            app("a", "Alpha"),
            app("a", "Alpha"),
            app("", "No id"),
            app("b", "  "),
        ]);
        assert_eq!(catalog.len(), 1);
        assert!(catalog.search("old").is_empty());
    }

    /// Requirement Q2: under 50 ms per keystroke with 500 apps.
    #[test]
    fn searches_500_apps_within_the_budget() {
        let catalog = AppCatalog::default();
        catalog.replace(
            (0..500)
                .map(|i| {
                    app(
                        &format!("id{i}"),
                        &format!("Aplicación de ejemplo número {i}"),
                    )
                })
                .collect(),
        );
        let start = Instant::now();
        for query in ["a", "apl", "ejemplo 42", "adn", "zzz"] {
            catalog.search(query);
        }
        let per_query = start.elapsed() / 5;
        println!("average search over 500 apps: {per_query:?}");
        assert!(per_query.as_millis() < 50, "{per_query:?}");
    }
}
