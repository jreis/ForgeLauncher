use std::collections::HashMap;

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::models::{HistoryEntry, SearchItem, SearchResult};

/// High-performance fuzzy search over provider items.
///
/// Uses **nucleo-matcher** (Helix/skim lineage): SIMD-friendly, abbreviation-aware,
/// and designed for embedding in editors and launchers. Prefer this over full `skim`
/// (a TUI app) when you only need the matcher.
pub struct SearchEngine {
    matcher: Matcher,
}

impl SearchEngine {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
        }
    }

    /// Rank items for `query`.
    ///
    /// Ordering:
    /// 1. Fuzzy score (desc)
    /// 2. Usage frequency (desc)
    /// 3. Recent usage (desc)
    pub fn search(
        &mut self,
        query: &str,
        items: &[SearchItem],
        history: &HashMap<String, HistoryEntry>,
        max_results: usize,
    ) -> Vec<SearchResult> {
        let query = query.trim();
        if query.is_empty() {
            return self.empty_query_results(items, history, max_results);
        }

        let pattern = Pattern::new(
            query,
            CaseMatching::Ignore,
            Normalization::Smart,
            AtomKind::Fuzzy,
        );
        let mut scored: Vec<SearchResult> = Vec::with_capacity(items.len());
        let mut haystack_buf = Vec::new();

        for item in items {
            let haystack = match_haystack(item);
            haystack_buf.clear();
            let hay = Utf32Str::new(&haystack, &mut haystack_buf);

            // Pattern scoring handles multi-word / abbreviation queries.
            let Some(score) = pattern.score(hay, &mut self.matcher) else {
                continue;
            };

            let hist = history.get(&item.id);
            scored.push(SearchResult {
                item: item.clone(),
                score: score as u32,
                execution_count: hist.map(|h| h.execution_count).unwrap_or(0),
                last_executed: hist.map(|h| h.last_executed),
            });
        }

        scored.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.execution_count.cmp(&a.execution_count))
                .then_with(|| b.last_executed.cmp(&a.last_executed))
                .then_with(|| a.item.title.cmp(&b.item.title))
        });

        scored.truncate(max_results);
        scored
    }

    fn empty_query_results(
        &self,
        items: &[SearchItem],
        history: &HashMap<String, HistoryEntry>,
        max_results: usize,
    ) -> Vec<SearchResult> {
        let mut results: Vec<SearchResult> = items
            .iter()
            .map(|item| {
                let hist = history.get(&item.id);
                SearchResult {
                    item: item.clone(),
                    score: 0,
                    execution_count: hist.map(|h| h.execution_count).unwrap_or(0),
                    last_executed: hist.map(|h| h.last_executed),
                }
            })
            .collect();

        results.sort_by(|a, b| {
            b.execution_count
                .cmp(&a.execution_count)
                .then_with(|| b.last_executed.cmp(&a.last_executed))
                .then_with(|| a.item.title.cmp(&b.item.title))
        });
        results.truncate(max_results);
        results
    }
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn match_haystack(item: &SearchItem) -> String {
    let mut parts = Vec::with_capacity(2 + item.keywords.len());
    parts.push(item.title.clone());
    if let Some(sub) = &item.subtitle {
        parts.push(sub.clone());
    }
    parts.extend(item.keywords.iter().cloned());
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ActionPayload;
    use chrono::Utc;

    fn item(id: &str, title: &str, keywords: &[&str]) -> SearchItem {
        SearchItem {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            keywords: keywords.iter().map(|s| (*s).to_string()).collect(),
            provider_id: "static".into(),
            payload: ActionPayload::Url {
                target: "https://example.com".into(),
            },
        }
    }

    #[test]
    fn abbreviation_matches_repo_watchlist() {
        let items = vec![
            item("static:repo-watchlist", "repo watchlist", &["rw"]),
            item("static:wiki-dlq", "wiki dlq", &["wi dlq"]),
            item("static:pwsh", "pwsh", &[]),
        ];
        let mut engine = SearchEngine::new();
        let history = HashMap::new();

        let results = engine.search("rw", &items, &history, 10);
        assert!(!results.is_empty());
        assert_eq!(results[0].item.id, "static:repo-watchlist");
    }

    #[test]
    fn multi_word_matches_wiki_dlq() {
        let items = vec![
            item("static:repo-watchlist", "repo watchlist", &["rw"]),
            item("static:wiki-dlq", "wiki dlq", &["wi dlq", "dlq"]),
        ];
        let mut engine = SearchEngine::new();
        let history = HashMap::new();

        let results = engine.search("wi dlq", &items, &history, 10);
        assert!(!results.is_empty());
        assert_eq!(results[0].item.id, "static:wiki-dlq");
    }

    #[test]
    fn usage_frequency_breaks_ties_after_fuzzy() {
        let items = vec![
            item("static:a", "alpha tool", &[]),
            item("static:b", "alpha util", &[]),
        ];
        let mut history = HashMap::new();
        history.insert(
            "static:b".into(),
            HistoryEntry {
                command_id: "static:b".into(),
                execution_count: 20,
                last_executed: Utc::now(),
            },
        );
        history.insert(
            "static:a".into(),
            HistoryEntry {
                command_id: "static:a".into(),
                execution_count: 1,
                last_executed: Utc::now(),
            },
        );

        let mut engine = SearchEngine::new();
        let results = engine.search("alpha", &items, &history, 10);
        assert!(results.len() >= 2);
        // Same fuzzy neighborhood: higher frequency should rank first when scores equal-ish.
        // We assert frequency is applied in the sort key for equal scores by checking
        // that the more-used item is not after a lower-used one with equal/lower score.
        let pos_b = results.iter().position(|r| r.item.id == "static:b").unwrap();
        let pos_a = results.iter().position(|r| r.item.id == "static:a").unwrap();
        if results[pos_a].score == results[pos_b].score {
            assert!(pos_b < pos_a);
        }
    }

    #[test]
    fn empty_query_orders_by_usage() {
        let items = vec![
            item("static:rare", "rare", &[]),
            item("static:often", "often", &[]),
        ];
        let mut history = HashMap::new();
        history.insert(
            "static:often".into(),
            HistoryEntry {
                command_id: "static:often".into(),
                execution_count: 50,
                last_executed: Utc::now(),
            },
        );

        let mut engine = SearchEngine::new();
        let results = engine.search("", &items, &history, 10);
        assert_eq!(results[0].item.id, "static:often");
    }
}
