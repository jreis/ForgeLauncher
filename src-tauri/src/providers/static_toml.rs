use crate::config;
use crate::models::{ActionPayload, CommandsFile, SearchItem};
use crate::providers::{Provider, STATIC_PROVIDER_ID};

/// Loads commands from `%APPDATA%\ForgeLauncher\commands.toml`.
pub struct StaticTomlProvider {
    items: Vec<SearchItem>,
    last_error: Option<String>,
}

impl StaticTomlProvider {
    pub fn new() -> Self {
        let mut provider = Self {
            items: Vec::new(),
            last_error: None,
        };
        let _ = provider.refresh();
        provider
    }

    fn commands_to_items(file: &CommandsFile) -> Vec<SearchItem> {
        file.command
            .iter()
            .map(|cmd| {
                let slug = slugify(&cmd.name);
                let mut keywords = cmd.aliases.clone();
                keywords.push(cmd.kind.as_str().to_string());

                SearchItem {
                    id: format!("{STATIC_PROVIDER_ID}:{slug}"),
                    title: cmd.name.clone(),
                    subtitle: cmd
                        .subtitle
                        .clone()
                        .or_else(|| Some(format!("{} · {}", cmd.kind.as_str(), cmd.target))),
                    keywords,
                    provider_id: STATIC_PROVIDER_ID.to_string(),
                    payload: ActionPayload::from_command(cmd),
                }
            })
            .collect()
    }
}

impl Default for StaticTomlProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl Provider for StaticTomlProvider {
    fn id(&self) -> &str {
        STATIC_PROVIDER_ID
    }

    fn name(&self) -> &str {
        "Static TOML Commands"
    }

    fn refresh(&mut self) -> Result<(), String> {
        let (file, err) = config::load_commands_lenient();
        self.last_error = err;
        self.items = Self::commands_to_items(&file);
        tracing::info!(count = self.items.len(), "static commands loaded");
        if let Some(msg) = &self.last_error {
            Err(msg.clone())
        } else {
            Ok(())
        }
    }

    fn get_items(&self) -> Vec<SearchItem> {
        self.items.clone()
    }

    fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

fn slugify(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Command, CommandKind};

    #[test]
    fn maps_commands_to_search_items() {
        let file = CommandsFile {
            command: vec![Command {
                name: "repo watchlist".into(),
                kind: CommandKind::Url,
                target: "https://example.com".into(),
                aliases: vec!["rw".into()],
                subtitle: Some("ADO".into()),
            }],
        };
        let items = StaticTomlProvider::commands_to_items(&file);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "static:repo-watchlist");
        assert_eq!(items[0].title, "repo watchlist");
        assert!(items[0].keywords.contains(&"rw".into()));
        assert_eq!(items[0].payload.kind_label(), "url");
    }
}
