//! Fuzzy search over snippets, powered by nucleo-matcher.

use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::Snippet;

/// Owns the reusable matcher state. Create one and keep it for the whole session.
pub struct Searcher {
    matcher: Matcher,
    buf: Vec<char>, // scratch space for converting &str -> Utf32Str
}

impl Searcher {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
        }
    }

    /// Turn the query into patterbn
    pub fn pattern(query: &str) -> Pattern {
        Pattern::new(
            query,
            CaseMatching::Ignore,
            Normalization::Smart,
            AtomKind::Fuzzy,
        )
    }

    /// `None` = no match. `Some(score)` = match, higher is better.
    ///
    /// Every word of the query must match at least one field (title, tags or
    /// command). Each word is matched against ONE field at a time, so letters
    /// can't be scattered across fields. A word's score is its best weighted
    /// field score: title hits count more than tag hits, which count more than
    /// command hits.
    pub fn score(&mut self, pattern: &Pattern, snippet: &Snippet) -> Option<u32> {
        if pattern.atoms.is_empty() {
            return Some(0);
        }

        let tags = snippet.tags.join(" ");
        let fields: [(&str, u32); 3] = [
            (snippet.title.as_str(), 3),
            (tags.as_str(), 2),
            (snippet.command.as_str(), 1),
        ];

        let mut total = 0;
        for atom in &pattern.atoms {
            let mut best: Option<u32> = None;
            for &(text, weight) in &fields {
                let haystack = Utf32Str::new(text, &mut self.buf);
                if let Some(s) = atom.score(haystack, &mut self.matcher) {
                    let weighted = u32::from(s) * weight;
                    best = Some(best.map_or(weighted, |b| b.max(weighted)));
                }
            }
            total += best?; // a word that matches no field rejects the whole snippet
        }
        Some(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snippet(title: &str, command: &str, tags: &[&str]) -> Snippet {
        Snippet {
            title: title.into(),
            command: command.into(),
            description: String::new(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
        }
    }

    fn score(query: &str, s: &Snippet) -> Option<u32> {
        Searcher::new().score(&Searcher::pattern(query), s)
    }

    #[test]
    fn empty_query_matches_everything_with_zero_score() {
        let s = snippet("Docker prune", "docker system prune -af", &["docker"]);
        assert_eq!(score("", &s), Some(0));
        assert_eq!(score("   ", &s), Some(0));
    }

    #[test]
    fn abbreviation_matches_title() {
        let s = snippet("Docker prune", "docker system prune -af", &["docker"]);
        assert!(score("dkr", &s).is_some());
    }

    #[test]
    fn unrelated_query_returns_none() {
        let s = snippet("Docker prune", "docker system prune -af", &["docker"]);
        assert_eq!(score("zzz", &s), None);
    }

    #[test]
    fn matching_is_case_insensitive() {
        let s = snippet("Docker prune", "docker system prune -af", &["docker"]);
        assert!(score("DOCKER", &s).is_some());
    }

    #[test]
    fn words_match_in_any_order() {
        let s = snippet("Docker prune", "echo hi", &[]);
        assert!(score("prune docker", &s).is_some());
    }

    #[test]
    fn words_can_match_across_fields() {
        // "prune" is in the title, "docker" only in the tags for this test
        let s = snippet("Prune everything", "echo hi", &["docker"]);
        assert!(score("docker prune", &s).is_some());
    }

    #[test]
    fn title_match_outranks_command_only_match() {
        let in_title = snippet("Docker cleanup", "echo hi", &[]);
        let in_command = snippet("Misc", "docker cleanup", &[]);
        let a = score("docker", &in_title).unwrap();
        let b = score("docker", &in_command).unwrap();
        assert!(a > b, "title score {a} should beat command score {b}");
    }

    #[test]
    fn letters_do_not_scatter_across_fields() {
        let s = snippet(
            "Find process using a port (Windows)",
            "netstat -ano | findstr :{{port}}",
            &["windows", "network"],
        );
        assert_eq!(score("dkr", &s), None);
    }

    #[test]
    fn words_must_each_match_a_single_field() {
        let s = snippet(
            "Find process using a port (Windows)",
            "netstat -ano | findstr :{{port}}",
            &["windows", "network"],
        );
        assert_eq!(score("prune docker", &s), None);
    }
}
