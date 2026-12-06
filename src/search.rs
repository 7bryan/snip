use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::Snippet;

const TITLE: usize = 0;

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

    /// Turn the query into pattern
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

        let tags = snippet.tags.join(" ");
        let fields = fields_of(snippet, &tags);

        let mut total = 0;
        for atom in &pattern.atoms {
            total += self.best_field(atom, &fields)?.1;
        }
        Some(total)
    }

    pub fn title_highlights(&mut self, pattern: &Pattern, snippet: &Snippet) -> Vec<usize> {
        let tags = snippet.tags.join(" ");
        let fields = fields_of(snippet, &tags);
        let mut positions: Vec<u32> = Vec::new();

        for atom in &pattern.atoms {
            if self.best_field(atom, &fields).map(|(field, _)| field) != Some(TITLE) {
                continue;
            }
            let haystack = Utf32Str::new(&snippet.title, &mut self.buf);
            atom.indices(haystack, &mut self.matcher, &mut positions);
        }

        positions.sort_unstable();
        positions.dedup();
        positions.into_iter().map(|p| p as usize).collect()
    }

    pub fn best_field(&mut self, atom: &Atom, fields: &[(&str, u32); 3]) -> Option<(usize, u32)> {
        let mut best: Option<(usize, u32)> = None;
        for (i, &(text, weight)) in fields.iter().enumerate() {
            let haystack = Utf32Str::new(text, &mut self.buf);
            if let Some(s) = atom.score(haystack, &mut self.matcher) {
                let weighted = u32::from(s) * weight;
                if best.is_none_or(|(_, b)| weighted > b) {
                    best = Some((i, weighted));
                }
            }
        }
        best
    }
}

fn fields_of<'a>(snippet: &'a Snippet, tags: &'a str) -> [(&'a str, u32); 3] {
    [
        (snippet.title.as_str(), 3),
        (tags, 2),
        (snippet.command.as_str(), 1),
    ]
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

    #[test]
    fn highlights_exact_word_in_title() {
        let s = snippet("Docker prune", "echo hi", &[]);
        let positions = Searcher::new().title_highlights(&Searcher::pattern("docker"), &s);
        assert_eq!(positions, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn highlights_empty_for_empty_query() {
        let s = snippet("Docker prune", "echo hi", &[]);
        let positions = Searcher::new().title_highlights(&Searcher::pattern(""), &s);
        assert!(positions.is_empty());
    }

    #[test]
    fn no_title_highlight_when_word_only_matches_a_tag() {
        // "docker" is only in the tags, the title has no match in this test
        let s = snippet("Prune everything", "echo hi", &["docker"]);
        let positions = Searcher::new().title_highlights(&Searcher::pattern("docker"), &s);
        assert!(positions.is_empty());
    }
}
