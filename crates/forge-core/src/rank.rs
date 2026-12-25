//! Deterministic ranking. No recency and no network.

use crate::Item;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Exact,
    Prefix,
    Substring,
    Subsequence,
}

/// Rank `items` for a trimmed, case-insensitive query.
///
/// The best tier wins: exact, then prefix, then substring, then subsequence.
/// A match is against one title or one tag, not a join of fields. Ties break
/// by lowercased title, then id. An empty query returns every item in that
/// tie-break order.
pub fn rank<'a>(query: &str, items: &'a [Item]) -> Vec<&'a Item> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        let mut ranked: Vec<(String, &Item)> = items
            .iter()
            .map(|item| (item.title.to_lowercase(), item))
            .collect();
        ranked.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.id.cmp(&right.1.id))
        });
        return ranked.into_iter().map(|(_, item)| item).collect();
    }

    let mut matched = Vec::new();
    for item in items {
        let title = item.title.to_lowercase();
        let mut best = field_tier(&query, &title);
        for tag in &item.tags {
            if let Some(tier) = field_tier(&query, &tag.to_lowercase()) {
                best = Some(prefer(best, tier));
            }
        }
        if let Some(tier) = best {
            matched.push((tier, title, item));
        }
    }
    matched.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then_with(|| left.1.cmp(&right.1))
            .then_with(|| left.2.id.cmp(&right.2.id))
    });
    matched.into_iter().map(|(_, _, item)| item).collect()
}

fn prefer(current: Option<Tier>, next: Tier) -> Tier {
    match current {
        Some(current) if current <= next => current,
        _ => next,
    }
}

fn field_tier(query: &str, field: &str) -> Option<Tier> {
    if field == query {
        Some(Tier::Exact)
    } else if field.starts_with(query) {
        Some(Tier::Prefix)
    } else if field.contains(query) {
        Some(Tier::Substring)
    } else if is_subsequence(query, field) {
        Some(Tier::Subsequence)
    } else {
        None
    }
}

/// Every query character appears in `field` in order. Characters need not be contiguous.
fn is_subsequence(query: &str, field: &str) -> bool {
    let mut rest = field.chars();
    for wanted in query.chars() {
        loop {
            match rest.next() {
                Some(got) if got == wanted => break,
                Some(_) => {}
                None => return false,
            }
        }
    }
    true
}
