//! Answers a sum typed in the search box. Enter copies the answer.

use super::{Match, SearchSource};
use crate::domain::{calculate, format_number, Action, Entry, EntryKind, ResultId, Score};

pub struct Calculator;

impl SearchSource for Calculator {
    fn search(&self, query: &str) -> Vec<Match> {
        let Some(value) = calculate(query) else {
            return Vec::new();
        };
        let answer = format_number(value);
        let mut entry = Entry::new(
            ResultId("calc".into()),
            format!("= {answer}"),
            EntryKind::Calculation,
            Action::Copy {
                text: answer.clone(),
            },
        );
        entry.subtitle = Some(query.trim().to_owned());
        entry.badge = Some("=".into());
        // Above every kind of match: nobody types a sum to open an application.
        vec![Match {
            entry,
            score: Score(20_000),
        }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_a_sum_and_copies_the_answer() {
        let found = Calculator.search("2*(3+4)");
        assert_eq!(found[0].entry.title, "= 14");
        assert_eq!(found[0].entry.action, Action::Copy { text: "14".into() });
    }

    #[test]
    fn stays_quiet_for_anything_else() {
        assert!(Calculator.search("firefox").is_empty());
        assert!(Calculator.search("port 80").is_empty());
    }
}
