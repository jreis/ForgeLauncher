//! Azure DevOps repositories + wikis as searchable launcher items.

use crate::models::{ActionPayload, AzureDevOpsConfig, SearchItem};
use crate::providers::Provider;

pub const ADO_PROVIDER_ID: &str = "ado";

pub struct AzureDevOpsProvider {
    config: AzureDevOpsConfig,
    items: Vec<SearchItem>,
    last_error: Option<String>,
}

impl AzureDevOpsProvider {
    pub fn new(config: AzureDevOpsConfig) -> Self {
        let mut provider = Self {
            config,
            items: Vec::new(),
            last_error: None,
        };
        let _ = provider.refresh();
        provider
    }

    fn resolve_pat(&self) -> Option<String> {
        if let Ok(pat) = std::env::var("FORGE_ADO_PAT") {
            let pat = pat.trim().to_string();
            if !pat.is_empty() {
                return Some(pat);
            }
        }
        self.config
            .pat
            .as_ref()
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
    }

    fn fetch_items(&self, org: &str, pat: &str) -> Result<Vec<SearchItem>, String> {
        let auth = basic_auth(pat);
        let mut items = Vec::new();

        let repos = get_json(
            &format!("https://dev.azure.com/{org}/_apis/git/repositories?api-version=7.1"),
            &auth,
        )?;
        if let Some(array) = repos.get("value").and_then(|v| v.as_array()) {
            for repo in array {
                let name = repo
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("repo")
                    .to_string();
                let project = repo
                    .get("project")
                    .and_then(|p| p.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();

                if !self.config.projects.is_empty()
                    && !self
                        .config
                        .projects
                        .iter()
                        .any(|p| p.eq_ignore_ascii_case(&project))
                {
                    continue;
                }

                let web_url = repo
                    .get("webUrl")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        format!("https://dev.azure.com/{org}/{project}/_git/{name}")
                    });

                let slug = slugify(&format!("{project}-{name}"));
                items.push(SearchItem {
                    id: format!("{ADO_PROVIDER_ID}:repo:{slug}"),
                    title: format!("{name}"),
                    subtitle: Some(format!("ADO repo · {project}")),
                    keywords: vec![
                        "ado".into(),
                        "repo".into(),
                        "git".into(),
                        project.clone(),
                    ],
                    provider_id: ADO_PROVIDER_ID.into(),
                    payload: ActionPayload::Url { target: web_url },
                });
            }
        }

        // Project wiki list: enumerate projects first when filtered, else derive from repos.
        let projects: Vec<String> = if !self.config.projects.is_empty() {
            self.config.projects.clone()
        } else {
            let mut seen = std::collections::HashSet::new();
            let mut out = Vec::new();
            for item in &items {
                if let Some(sub) = &item.subtitle {
                    if let Some(project) = sub.strip_prefix("ADO repo · ") {
                        if seen.insert(project.to_string()) {
                            out.push(project.to_string());
                        }
                    }
                }
            }
            out
        };

        for project in projects {
            let url = format!(
                "https://dev.azure.com/{org}/{project}/_apis/wiki/wikis?api-version=7.1"
            );
            let Ok(wikis) = get_json(&url, &auth) else {
                continue;
            };
            if let Some(array) = wikis.get("value").and_then(|v| v.as_array()) {
                for wiki in array {
                    let name = wiki
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("wiki")
                        .to_string();
                    let wiki_url = format!(
                        "https://dev.azure.com/{org}/{project}/_wiki/wikis/{name}"
                    );
                    let slug = slugify(&format!("{project}-wiki-{name}"));
                    items.push(SearchItem {
                        id: format!("{ADO_PROVIDER_ID}:wiki:{slug}"),
                        title: name.clone(),
                        subtitle: Some(format!("ADO wiki · {project}")),
                        keywords: vec![
                            "ado".into(),
                            "wiki".into(),
                            project.clone(),
                        ],
                        provider_id: ADO_PROVIDER_ID.into(),
                        payload: ActionPayload::Url { target: wiki_url },
                    });
                }
            }
        }

        Ok(items)
    }
}

impl Provider for AzureDevOpsProvider {
    fn id(&self) -> &str {
        ADO_PROVIDER_ID
    }

    fn name(&self) -> &str {
        "Azure DevOps"
    }

    fn refresh(&mut self) -> Result<(), String> {
        self.items.clear();
        self.last_error = None;

        if !self.config.enabled {
            return Ok(());
        }

        let org = self.config.organization.trim();
        if org.is_empty() {
            self.last_error = Some(
                "Azure DevOps enabled but organization is empty — set [azure_devops] organization in config.toml"
                    .into(),
            );
            return Err(self.last_error.clone().unwrap());
        }

        let Some(pat) = self.resolve_pat() else {
            self.last_error = Some(
                "Azure DevOps enabled but no PAT found — set FORGE_ADO_PAT or azure_devops.pat"
                    .into(),
            );
            return Err(self.last_error.clone().unwrap());
        };

        match self.fetch_items(org, &pat) {
            Ok(items) => {
                tracing::info!(count = items.len(), org, "Azure DevOps items loaded");
                self.items = items;
                Ok(())
            }
            Err(err) => {
                self.last_error = Some(err.clone());
                Err(err)
            }
        }
    }

    fn get_items(&self) -> Vec<SearchItem> {
        self.items.clone()
    }

    fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

fn basic_auth(pat: &str) -> String {
    use base64::Engine;
    let token = base64::engine::general_purpose::STANDARD.encode(format!(":{pat}"));
    format!("Basic {token}")
}

fn get_json(url: &str, auth: &str) -> Result<serde_json::Value, String> {
    let response = ureq::get(url)
        .set("Authorization", auth)
        .set("Accept", "application/json")
        .call()
        .map_err(|e| format!("ADO request failed ({url}): {e}"))?;

    if !(200..300).contains(&response.status()) {
        return Err(format!(
            "ADO HTTP {} for {url}",
            response.status()
        ));
    }

    response
        .into_json()
        .map_err(|e| format!("ADO JSON parse failed ({url}): {e}"))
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

    #[test]
    fn slugify_project_repo() {
        assert_eq!(slugify("My Project-Repo Name"), "my-project-repo-name");
    }

    #[test]
    fn disabled_provider_is_empty() {
        let provider = AzureDevOpsProvider::new(AzureDevOpsConfig {
            enabled: false,
            ..Default::default()
        });
        assert!(provider.get_items().is_empty());
        assert!(provider.last_error().is_none());
    }

    #[test]
    fn enabled_without_org_sets_error() {
        let mut provider = AzureDevOpsProvider::new(AzureDevOpsConfig {
            enabled: true,
            organization: String::new(),
            ..Default::default()
        });
        let err = provider.refresh().unwrap_err();
        assert!(err.contains("organization"));
    }
}
