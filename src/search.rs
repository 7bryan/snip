#![allow(dead_code)]
use nucleo_matcher::pattern::{AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::Snippet;

pub struct Searcher {
    matcher: Matcher,
    buf: Vec<char>,
}

impl Searcher {
    pub fn new() -> Self {
        Self {
            matcher: Matcher::new(Config::DEFAULT),
            buf: Vec::new(),
        }
    }

    // turn the user query into a pattern
    pub fn pattern(query: &str) -> Pattern {
        Pattern::new(
            query,
            CaseMatching::Ignore,
            Normalization::Smart,
            AtomKind::Fuzzy,
        )
    }

    pub fn score(&mut self, pattern: &Pattern, snippet: &Snippet) -> Option<u32> {
        if pattern.atoms.is_empty() {
            return Some(0);
        }

        let haystack = build_haystack(snippet);
        let combined = pattern.score(Utf32Str::new(&haystack, &mut self.buf), &mut self.matcher)?;

        let title = pattern
            .score(
                Utf32Str::new(&snippet.title, &mut self.buf),
                &mut self.matcher,
            )
            .unwrap_or(0);

        Some(combined + title)
    }
}

pub fn build_haystack(snippet: &Snippet) -> String {
    format!(
        "{} {} {}",
        snippet.title,
        snippet.tags.join(" "),
        snippet.command
    )
}

#[cfg(test)]
mod test {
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
        // "prune" is in the title, "docker" only in the tags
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
}
