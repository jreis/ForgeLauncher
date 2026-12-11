//! Indexes Windows Start Menu `.lnk` shortcuts as searchable apps.

use std::collections::HashSet;
use std::path::PathBuf;

use walkdir::WalkDir;

use crate::models::{ActionPayload, SearchItem};
use crate::providers::Provider;

pub const APPS_PROVIDER_ID: &str = "apps";

pub struct AppsProvider {
    enabled: bool,
    items: Vec<SearchItem>,
    last_error: Option<String>,
}

impl AppsProvider {
    pub fn new(enabled: bool) -> Self {
        let mut provider = Self {
            enabled,
            items: Vec::new(),
            last_error: None,
        };
        let _ = provider.refresh();
        provider
    }

    fn start_menu_roots() -> Vec<PathBuf> {
        let mut roots = Vec::new();
        if let Some(roaming) = dirs::data_dir() {
            roots.push(
                roaming
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs"),
            );
        }
        if let Ok(program_data) = std::env::var("ProgramData") {
            roots.push(
                PathBuf::from(program_data)
                    .join("Microsoft")
                    .join("Windows")
                    .join("Start Menu")
                    .join("Programs"),
            );
        }
        roots
    }

    fn scan(roots: &[PathBuf]) -> Vec<SearchItem> {
        let mut seen = HashSet::new();
        let mut items = Vec::new();

        for root in roots {
            if !root.exists() {
                continue;
            }
            for entry in WalkDir::new(root)
                .follow_links(false)
                .into_iter()
                .filter_map(|e| e.ok())
            {
                let path = entry.path();
                if !path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
                {
                    continue;
                }

                let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                    continue;
                };
                if stem.starts_with('.') || stem.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }

                let key = stem.to_ascii_lowercase();
                if !seen.insert(key.clone()) {
                    continue;
                }

                let relative = path
                    .strip_prefix(root)
                    .ok()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_string_lossy().replace('\\', " / "))
                    .filter(|s| !s.is_empty());

                let subtitle = match relative {
                    Some(folder) => format!("App · {folder}"),
                    None => "App".into(),
                };

                items.push(SearchItem {
                    id: format!("{APPS_PROVIDER_ID}:{key}"),
                    title: stem.to_string(),
                    subtitle: Some(subtitle),
                    keywords: vec!["app".into(), "start".into()],
                    provider_id: APPS_PROVIDER_ID.into(),
                    // Launch via ShellExecute on the .lnk (resolved by Windows).
                    payload: ActionPayload::Exec {
                        target: path.to_string_lossy().into_owned(),
                    },
                });
            }
        }

        items.sort_by(|a, b| a.title.to_ascii_lowercase().cmp(&b.title.to_ascii_lowercase()));
        items
    }
}

impl Provider for AppsProvider {
    fn id(&self) -> &str {
        APPS_PROVIDER_ID
    }

    fn name(&self) -> &str {
        "Windows Start Menu Apps"
    }

    fn refresh(&mut self) -> Result<(), String> {
        if !self.enabled {
            self.items.clear();
            self.last_error = None;
            return Ok(());
        }

        let roots = Self::start_menu_roots();
        self.items = Self::scan(&roots);
        self.last_error = None;
        tracing::info!(count = self.items.len(), "start menu apps indexed");
        Ok(())
    }

    fn get_items(&self) -> Vec<SearchItem> {
        self.items.clone()
    }

    fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

/// Pure helper for tests — builds items from a prepared directory of `.lnk` names.
#[cfg(test)]
pub fn items_from_lnk_paths(paths: &[&std::path::Path]) -> Vec<SearchItem> {
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    for path in paths {
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let key = stem.to_ascii_lowercase();
        if !seen.insert(key.clone()) {
            continue;
        }
        items.push(SearchItem {
            id: format!("{APPS_PROVIDER_ID}:{key}"),
            title: stem.to_string(),
            subtitle: Some("App".into()),
            keywords: vec!["app".into()],
            provider_id: APPS_PROVIDER_ID.into(),
            payload: ActionPayload::Exec {
                target: path.to_string_lossy().into_owned(),
            },
        });
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn indexes_lnk_stems_as_titles() {
        let paths = [
            Path::new(r"C:\Start\Programs\Visual Studio Code.lnk"),
            Path::new(r"C:\Start\Programs\Utilities\Terminal.lnk"),
        ];
        let items = items_from_lnk_paths(&paths);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Visual Studio Code");
        assert_eq!(items[0].id, "apps:visual studio code");
        assert!(matches!(
            items[0].payload,
            ActionPayload::Exec { .. }
        ));
    }

    #[test]
    fn dedupes_case_insensitive_names() {
        let paths = [
            Path::new(r"C:\A\Notepad.lnk"),
            Path::new(r"C:\B\notepad.lnk"),
        ];
        let items = items_from_lnk_paths(&paths);
        assert_eq!(items.len(), 1);
    }
}
