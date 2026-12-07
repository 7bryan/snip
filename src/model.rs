use crate::search::Searcher;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snippet {
    pub title: String,
    pub command: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SnippetFile {
    pub snippets: Vec<Snippet>,
}

#[derive(Debug, PartialEq)]
pub enum AppMode {
    Normal,
    PromptingVars {
        vars: Vec<String>,
        values: Vec<String>,
        current_idx: usize,
        execute_after: bool,
    },
    Adding {
        step: usize,
        inputs: [String; 4],
    },
    ConfirmDelete {
        idx: usize, // index into all_snippets (real index, not filtered index)
    },
}

pub fn parse_tags(input: &str) -> Vec<String> {
    input
        .split(',')
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect()
}

pub struct App {
    pub all_snippets: Vec<Snippet>,
    pub filtered_indices: Vec<usize>,
    pub title_highlights: Vec<Vec<usize>>,
    pub search_query: String,
    pub selected: usize,
    pub mode: AppMode,
    pub status_message: Option<String>,
    searcher: Searcher,
}

impl App {
    pub fn new(snippets: Vec<Snippet>) -> Self {
        let filtered_indices = (0..snippets.len()).collect();
        let title_highlights = vec![Vec::new(); snippets.len()];
        Self {
            all_snippets: snippets,
            filtered_indices,
            title_highlights,
            search_query: String::new(),
            selected: 0,
            mode: AppMode::Normal,
            status_message: None,
            searcher: Searcher::new(),
        }
    }

    pub fn update_filter(&mut self) {
        let pattern = Searcher::pattern(&self.search_query);

        let mut scored: Vec<(usize, u32)> = self
            .all_snippets
            .iter()
            .enumerate()
            .filter_map(|(idx, snippet)| {
                self.searcher
                    .score(&pattern, snippet)
                    .map(|score| (idx, score))
            })
            .collect();

        scored.sort_by_key(|&(_, score)| std::cmp::Reverse(score));

        self.filtered_indices = scored.into_iter().map(|(idx, _)| idx).collect();

        self.title_highlights = self
            .filtered_indices
            .iter()
            .map(|&idx| {
                self.searcher
                    .title_highlights(&pattern, &self.all_snippets[idx])
            })
            .collect();

        if self.filtered_indices.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered_indices.len() {
            self.selected = self.filtered_indices.len() - 1;
        }
    }

    pub fn refresh_search(&mut self) {
        self.update_filter();
        self.selected = 0;
    }

    pub fn selected_snippet(&self) -> Option<&Snippet> {
        self.filtered_indices
            .get(self.selected)
            .and_then(|&idx| self.all_snippets.get(idx))
    }

    pub fn next(&mut self) {
        if !self.filtered_indices.is_empty() {
            self.selected = (self.selected + 1) % self.filtered_indices.len();
        }
    }

    pub fn previous(&mut self) {
        if !self.filtered_indices.is_empty() {
            if self.selected == 0 {
                self.selected = self.filtered_indices.len() - 1;
            } else {
                self.selected -= 1;
            }
        }
    }

    pub fn extract_variables(command: &str) -> Vec<String> {
        let mut vars = Vec::new();
        let mut rest = command;
        while let Some(start) = rest.find("{{") {
            let after_open = &rest[start + 2..];
            if let Some(end) = after_open.find("}}") {
                let name = after_open[..end].to_string();
                if !name.is_empty() && !vars.contains(&name) {
                    vars.push(name);
                }
                rest = &after_open[end + 2..];
            } else {
                break;
            }
        }
        vars
    }

    pub fn resolve_command(command: &str, vars: &[String], values: &[String]) -> String {
        let mut resolved = command.to_string();
        for (var, val) in vars.iter().zip(values.iter()) {
            let token = format!("{{{{{}}}}}", var);
            resolved = resolved.replace(&token, val);
        }
        resolved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_snippet(title: &str, command: &str, tags: &[&str]) -> Snippet {
        Snippet {
            title: title.into(),
            command: command.into(),
            description: String::new(),
            tags: tags.iter().map(|t| t.to_string()).collect(),
        }
    }

    fn sample_app() -> App {
        App::new(vec![
            make_snippet(
                "Kill process",
                "taskkill /PID {{pid}} /F",
                &["windows", "system"],
            ),
            make_snippet("Git undo", "git reset --soft HEAD~1", &["git"]),
            make_snippet("Docker prune", "docker system prune -af", &["docker"]),
        ])
    }

    // extract_variables

    #[test]
    fn extract_variables_none() {
        assert!(App::extract_variables("git status").is_empty());
    }

    #[test]
    fn extract_variables_single() {
        assert_eq!(
            App::extract_variables("taskkill /PID {{pid}} /F"),
            vec!["pid"]
        );
    }

    #[test]
    fn extract_variables_multiple_in_order() {
        assert_eq!(
            App::extract_variables("scp {{src}} {{host}}:{{dest}}"),
            vec!["src", "host", "dest"]
        );
    }

    #[test]
    fn extract_variables_dedupes() {
        assert_eq!(App::extract_variables("echo {{a}} {{a}}"), vec!["a"]);
    }

    #[test]
    fn extract_variables_ignores_empty_name() {
        assert!(App::extract_variables("echo {{}}").is_empty());
    }

    #[test]
    fn extract_variables_unclosed_braces() {
        assert!(App::extract_variables("echo {{oops").is_empty());
    }

    // resolve_command

    #[test]
    fn resolve_command_single() {
        let out = App::resolve_command(
            "taskkill /PID {{pid}} /F",
            &["pid".to_string()],
            &["1234".to_string()],
        );
        assert_eq!(out, "taskkill /PID 1234 /F");
    }

    #[test]
    fn resolve_command_repeated_variable() {
        let out = App::resolve_command("echo {{a}} {{a}}", &["a".to_string()], &["x".to_string()]);
        assert_eq!(out, "echo x x");
    }

    #[test]
    fn resolve_command_multiple() {
        let out = App::resolve_command(
            "scp {{src}} {{host}}",
            &["src".to_string(), "host".to_string()],
            &["a.txt".to_string(), "server".to_string()],
        );
        assert_eq!(out, "scp a.txt server");
    }

    // update_filter

    #[test]
    fn filter_empty_query_returns_all() {
        let mut app = sample_app();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![0, 1, 2]);
    }

    #[test]
    fn filter_matches_title_case_insensitive() {
        let mut app = sample_app();
        app.search_query = "DOCKER".into();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![2]);
    }

    #[test]
    fn filter_matches_tag() {
        let mut app = sample_app();
        app.search_query = "windows".into();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![0]);
    }

    #[test]
    fn filter_matches_command() {
        let mut app = sample_app();
        app.search_query = "soft".into(); // only appears in a command
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![1]);
    }

    #[test]
    fn filter_no_match() {
        let mut app = sample_app();
        app.search_query = "zzz".into();
        app.update_filter();
        assert!(app.filtered_indices.is_empty());
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn filter_clamps_selected() {
        let mut app = sample_app();
        app.selected = 2;
        app.search_query = "git".into(); // leaves only one result
        app.update_filter();
        assert_eq!(app.selected, 0);
    }

    //  navigation

    #[test]
    fn next_wraps_around() {
        let mut app = sample_app();
        app.selected = 2;
        app.next();
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn previous_wraps_around() {
        let mut app = sample_app();
        app.previous();
        assert_eq!(app.selected, 2);
    }

    #[test]
    fn navigation_on_empty_list_does_not_panic() {
        let mut app = sample_app();
        app.search_query = "zzz".into();
        app.update_filter();
        app.next();
        app.previous();
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn selected_snippet_follows_filter() {
        let mut app = sample_app();
        app.search_query = "docker".into();
        app.update_filter();
        assert_eq!(app.selected_snippet().unwrap().title, "Docker prune");
    }

    #[test]
    fn fuzzy_abbreviation_finds_snippet() {
        let mut app = sample_app();
        app.search_query = "dkr".into();
        app.update_filter();
        assert_eq!(app.filtered_indices.first(), Some(&2)); // "Docker prune"
    }

    #[test]
    fn result_are_sorted_best_first() {
        let mut app = App::new(vec![
            make_snippet("Misc", "docker cleanup", &[]),
            make_snippet("Docker cleanup", "echo hi", &[]),
        ]);
        app.search_query = "docker".into();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![1, 0]);
    }

    #[test]
    fn clearing_query_restore_original_order() {
        let mut app = sample_app();
        app.search_query = "docker".into();
        app.update_filter();
        app.search_query.clear();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![0, 1, 2]);
    }

    #[test]
    fn refresh_search_jumps_to_best_match() {
        let mut app = App::new(vec![
            make_snippet("Docker ps", "docker ps", &[]),
            make_snippet("Docker prune", "docker system prune", &[]),
        ]);
        app.selected = 1;
        app.search_query = "docker".into();
        app.refresh_search();
        assert_eq!(app.selected, 0);
    }

    #[test]
    fn parse_tags_on_commas_and_trims() {
        assert_eq!(parse_tags("python, venv"), vec!["python", "venv"]);
    }

    #[test]
    fn parse_tags_ignores_empty_entries() {
        assert_eq!(parse_tags("a,, b, "), vec!["a", "b"]);
        assert!(parse_tags("").is_empty());
    }

    #[test]
    fn highlights_stay_parallel_to_results() {
        let mut app = sample_app();
        app.search_query = "dkr".into();
        app.update_filter();
        assert_eq!(app.title_highlights.len(), app.filtered_indices.len());
        assert!(!app.title_highlights[0].is_empty());
    }

    #[test]
    fn clearing_query_clears_highlights() {
        let mut app = sample_app();
        app.search_query = "docker".into();
        app.update_filter();
        app.search_query.clear();
        app.update_filter();
        assert_eq!(app.title_highlights.len(), 3);
        assert!(app.title_highlights.iter().all(|h| h.is_empty()));
    }

    #[test]
    fn exact_tag_match_ranks_above_scattered_match() {
        // testing react snippet comes first but only matches "venv" as scattered letters
        let mut app = App::new(vec![
            make_snippet("Start react development server", "npm run dev", &["react"]),
            make_snippet(
                "Init Python virtual environment",
                "python -m venv venv",
                &["python", "venv"],
            ),
        ]);
        app.search_query = "venv".into();
        app.update_filter();
        assert_eq!(app.filtered_indices, vec![1, 0]);
    }

    #[test]
    fn trailing_space_does_not_change_results() {
        let mut app = sample_app();
        app.search_query = "docker ".into();
        app.update_filter();
        let before = app.filtered_indices.clone();

        app.search_query = "docker".into();
        app.update_filter();
        assert_eq!(app.filtered_indices, before);
    }
}
