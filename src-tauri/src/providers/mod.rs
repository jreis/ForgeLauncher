//! Provider abstraction for future data sources (ADO, Git, apps, scripts, plugins).

mod builtin;
mod static_toml;

pub use builtin::BuiltinProvider;
pub use static_toml::StaticTomlProvider;

use crate::models::SearchItem;

/// Identifier for the built-in static TOML command provider.
pub const STATIC_PROVIDER_ID: &str = "static";

/// A source of searchable items.
///
/// Future providers (Azure DevOps, Git, Windows apps, PowerShell scripts, plugins)
/// implement this trait without changing the search or UI layers.
pub trait Provider: Send {
    /// Stable provider id used in item ids and diagnostics.
    fn id(&self) -> &str;

    /// Human-readable label.
    fn name(&self) -> &str;

    /// Refresh underlying data (re-read files, hit APIs, etc.).
    fn refresh(&mut self) -> Result<(), String>;

    /// Current snapshot of searchable items.
    fn get_items(&self) -> Vec<SearchItem>;

    /// Optional user-facing error from the last refresh (e.g. malformed TOML).
    fn last_error(&self) -> Option<&str> {
        None
    }
}

/// Aggregates multiple providers into a single item catalog.
pub struct ProviderRegistry {
    providers: Vec<Box<dyn Provider>>,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    pub fn register(&mut self, provider: Box<dyn Provider>) {
        tracing::info!(id = provider.id(), name = provider.name(), "registered provider");
        self.providers.push(provider);
    }

    pub fn refresh_all(&mut self) {
        for provider in &mut self.providers {
            if let Err(err) = provider.refresh() {
                tracing::error!(provider = provider.id(), error = %err, "provider refresh failed");
            }
        }
    }

    pub fn all_items(&self) -> Vec<SearchItem> {
        self.providers
            .iter()
            .flat_map(|p| p.get_items())
            .collect()
    }

    pub fn provider_errors(&self) -> Vec<(String, String)> {
        self.providers
            .iter()
            .filter_map(|p| {
                p.last_error()
                    .map(|e| (p.id().to_string(), e.to_string()))
            })
            .collect()
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}
