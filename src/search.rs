use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};

use crate::model::Snippet;

/// Index of the title in the array returned by [`fields_of`].
const TITLE: usize = 0;

/// Added once for every query word that matches as an exact substring.
/// Large on purpose: any exact match outranks any scattered fuzzy match,
/// and the fuzzy score only breaks ties between them.
const EXACT_BONUS: u32 = 1_000_000;

pub struct Query {
    fuzzy: Pattern, // letters in order
    exact: Pattern, // contiguous substring only
}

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

    /// Turn the user's text into a query.
    pub fn pattern(query: &str) -> Query {
        let build = |kind| Pattern::new(query, CaseMatching::Ignore, Normalization::Smart, kind);
        Query {
            fuzzy: build(AtomKind::Fuzzy),
            exact: build(AtomKind::Substring),
        }
    }

    /// `None` = no match. `Some(score)` = match, higher is better.
    pub fn score(&mut self, query: &Query, snippet: &Snippet) -> Option<u32> {
        if query.fuzzy.atoms.is_empty() {
            return Some(0);
        }

        let tags = snippet.tags.join(" ");
        let fields = fields_of(snippet, &tags);

        let mut total = 0;
        for (fuzzy, exact) in query.fuzzy.atoms.iter().zip(&query.exact.atoms) {
            let (_, is_exact, weighted) = self.best_field(fuzzy, exact, &fields)?;
            total += weighted;
            if is_exact {
                total += EXACT_BONUS;
            }
        }
        Some(total)
    }

    /// Character positions in the title to highlight for this query.
    /// A word only highlights the title when the title is where it matched best.
    pub fn title_highlights(&mut self, query: &Query, snippet: &Snippet) -> Vec<usize> {
        let tags = snippet.tags.join(" ");
        let fields = fields_of(snippet, &tags);
        let mut positions: Vec<u32> = Vec::new();

        for (fuzzy, exact) in query.fuzzy.atoms.iter().zip(&query.exact.atoms) {
            let Some((field, is_exact, _)) = self.best_field(fuzzy, exact, &fields) else {
                continue;
            };
            if field != TITLE {
                continue;
            }
            let atom = if is_exact { exact } else { fuzzy };
            let haystack = Utf32Str::new(&snippet.title, &mut self.buf);
            atom.indices(haystack, &mut self.matcher, &mut positions);
        }

        positions.sort_unstable();
        positions.dedup();
        positions.into_iter().map(|p| p as usize).collect()
    }

    /// Where one word matches best: (field index, matched exactly?, weighted fuzzy score).
    fn best_field(
        &mut self,
        fuzzy: &Atom,
        exact: &Atom,
        fields: &[(&str, u32); 3],
    ) -> Option<(usize, bool, u32)> {
        let mut best: Option<(usize, bool, u32)> = None;
        for (i, &(text, weight)) in fields.iter().enumerate() {
            let Some(s) = fuzzy.score(Utf32Str::new(text, &mut self.buf), &mut self.matcher) else {
                continue; // an exact match is always also a fuzzy match, so nothing is lost
            };
            let is_exact = exact
                .score(Utf32Str::new(text, &mut self.buf), &mut self.matcher)
                .is_some();
            let weighted = u32::from(s) * weight;

            if best.is_none_or(|(_, e, b)| (is_exact, weighted) > (e, b)) {
                best = Some((i, is_exact, weighted));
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

    #[test]
    fn special_characters_match_literally() {
        let s = snippet("Git undo", "git reset --soft HEAD~1", &[]);
        assert!(score("--soft", &s).is_some());
        assert!(score("~1", &s).is_some());
        assert_eq!(score("{{", &s), None);
    }

    #[test]
    fn braces_match_placeholder_commands() {
        let s = snippet("Kill process", "taskkill /PID {{pid}} /F", &[]);
        assert!(score("{{", &s).is_some());
        assert!(score("/PID", &s).is_some());
    }

    #[test]
    fn extra_whitespace_in_query_is_ignored() {
        let s = snippet("Docker prune", "docker system prune -af", &["docker"]);
        assert_eq!(score("docker", &s), score("docker ", &s));
        assert_eq!(score("docker prune", &s), score("  docker    prune  ", &s));
    }

    #[test]
    fn very_long_query_does_not_panic() {
        let s = snippet("Docker prune", "docker system prune -af", &["docker"]);
        assert_eq!(score(&"a".repeat(500), &s), None);
    }

    #[test]
    fn exact_tag_match_beats_scattered_title_match() {
        // scattered v-e-n-v letters in the title, exact "venv" in the tags
        let tagged = snippet(
            "Init Python virtual environment",
            "python -m venv venv",
            &["python", "venv"],
        );
        let scattered = snippet(
            "Start or Run react local development server",
            "npm run dev",
            &["react"],
        );
        assert!(score("venv", &tagged).unwrap() > score("venv", &scattered).unwrap());
    }

    #[test]
    fn no_title_highlight_when_tag_match_is_exact() {
        let s = snippet(
            "Init Python virtual environment",
            "python -m venv venv",
            &["python", "venv"],
        );
        let positions = Searcher::new().title_highlights(&Searcher::pattern("venv"), &s);
        assert!(positions.is_empty());
    }

    #[test]
    fn exact_word_outranks_scattered_match() {
        let exact = snippet("Find process using a port (Windows)", "netstat -ano", &[]);
        let scattered = snippet(
            "Init Python virtual environment",
            "python -m venv venv",
            &[],
        );
        assert!(score("port", &exact).unwrap() > score("port", &scattered).unwrap());
    }

    #[test]
    fn highlights_exact_word_inside_longer_title() {
        let s = snippet("Find process using a port (Windows)", "netstat -ano", &[]);
        let positions = Searcher::new().title_highlights(&Searcher::pattern("port"), &s);
        assert_eq!(positions, vec![21, 22, 23, 24]);
    }

    #[test]
    fn accented_titles_match_plain_queries() {
        let s = snippet("Café déploiement", "echo hi", &[]);
        assert!(score("cafe", &s).is_some());
        let positions = Searcher::new().title_highlights(&Searcher::pattern("cafe"), &s);
        assert!(!positions.is_empty());
    }
}
