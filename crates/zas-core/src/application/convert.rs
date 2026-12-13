//! Conversions typed in the search box: units, dates and currencies. Enter copies
//! the answer, like the calculator.

use std::sync::Arc;

use super::{CurrencyRates, Match, RateState, SearchSource};
use crate::domain::{
    answer_date, convert_units, format_number, is_date_word, parse_currency_query, Action,
    DateAnswer, Entry, EntryKind, LocalTime, Message, ResultId, Score,
};

/// Above every other match, as for a sum: nobody types `10 km to mi` to open an app.
const EXPRESSION: u32 = 20_000;
/// `today` alone could be the start of a search for something else.
const BARE_WORD: u32 = 9500;

/// The date and time on the user's clock.
pub trait Clock: Send + Sync {
    fn now(&self) -> LocalTime;
}

pub struct ConvertSource {
    clock: Arc<dyn Clock>,
    rates: Arc<CurrencyRates>,
}

impl ConvertSource {
    pub fn new(clock: Arc<dyn Clock>, rates: Arc<CurrencyRates>) -> Self {
        Self { clock, rates }
    }

    fn currency(&self, query: &str) -> Option<Match> {
        let asked = parse_currency_query(query)?;
        let entry = match self.rates.get() {
            RateState::Off => note(
                "convert.currencyOff",
                Message::new("convert.currencyOffHint"),
            ),
            RateState::Loading => note(
                "convert.currencyLoading",
                Message::new("convert.currencyLoadingHint"),
            ),
            RateState::Failed(reason) => note(
                "convert.currencyFailed",
                Message::new("convert.currencyFailedHint").with("reason", reason),
            ),
            RateState::Ready(table) => {
                let value = table.convert(&asked)?;
                // Money is read to the cent, or to four places for small amounts.
                let places = if value.abs() < 1.0 { 1e4 } else { 1e2 };
                let answer = format!(
                    "{} {}",
                    format_number((value * places).round() / places),
                    asked.to
                );
                let mut entry = Entry::new(
                    ResultId("convert".into()),
                    format!("= {answer}"),
                    EntryKind::Calculation,
                    Action::Copy { text: answer },
                );
                entry.hint = Some(Message::new("convert.rateHint").with("date", &table.date));
                entry.badge = Some("¤".into());
                entry
            }
        };
        Some(Match {
            entry,
            score: Score(EXPRESSION),
        })
    }

    fn date(&self, query: &str) -> Option<Match> {
        let now = self.clock.now();
        let answer = answer_date(query, &now)?;
        let (title, copied) = match answer {
            DateAnswer::Moment(text) => (None, text),
            DateAnswer::Days(count) => (Some(days_message(count)), count.abs().to_string()),
        };
        let mut entry = Entry::new(
            ResultId("convert".into()),
            format!("= {copied}"),
            EntryKind::Calculation,
            Action::Copy { text: copied },
        );
        entry.reason = title;
        entry.subtitle = Some(query.trim().to_owned());
        entry.badge = Some("📅".into());
        Some(Match {
            entry,
            score: Score(if is_date_word(query) {
                BARE_WORD
            } else {
                EXPRESSION
            }),
        })
    }
}

/// `19 days`, `1 day`, `12 days ago`.
fn days_message(count: i64) -> Message {
    let key = match (count < 0, count.abs() == 1) {
        (false, true) => "convert.day",
        (false, false) => "convert.days",
        (true, true) => "convert.dayAgo",
        (true, false) => "convert.daysAgo",
    };
    Message::new(key).with("count", count.abs())
}

/// A result that only explains something and opens the settings.
fn note(title: &'static str, hint: Message) -> Entry {
    let mut entry = Entry::new(
        ResultId("convert:note".into()),
        title.into(),
        EntryKind::Keyword,
        Action::Settings,
    );
    entry.reason = Some(Message::new(title));
    entry.hint = Some(hint);
    entry.badge = Some("¤".into());
    entry
}

impl SearchSource for ConvertSource {
    fn search(&self, query: &str) -> Vec<Match> {
        let found = convert_units(query)
            .map(|conversion| {
                let answer = format!("{} {}", format_number(conversion.value), conversion.unit);
                let mut entry = Entry::new(
                    ResultId("convert".into()),
                    format!("= {answer}"),
                    EntryKind::Calculation,
                    Action::Copy { text: answer },
                );
                entry.subtitle = Some(query.trim().to_owned());
                entry.badge = Some("⇄".into());
                Match {
                    entry,
                    score: Score(EXPRESSION),
                }
            })
            .or_else(|| self.date(query))
            .or_else(|| self.currency(query));
        found.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::translate;
    use crate::domain::{parse_rates, Locale};

    struct Fixed;

    impl Clock for Fixed {
        fn now(&self) -> LocalTime {
            LocalTime {
                year: 2026,
                month: 12,
                day: 13,
                hour: 14,
                minute: 5,
            }
        }
    }

    fn source(state: RateState) -> ConvertSource {
        let rates = Arc::new(CurrencyRates::default());
        rates.set(state);
        ConvertSource::new(Arc::new(Fixed), rates)
    }

    fn ready() -> RateState {
        RateState::Ready(
            parse_rates(
                "<Cube time='2026-12-12'><Cube currency='USD' rate='1.25'/><Cube currency='JPY' rate='160'/></Cube>",
            )
            .unwrap(),
        )
    }

    fn copied(found: &[Match]) -> Option<String> {
        match &found.first()?.entry.action {
            Action::Copy { text } => Some(text.clone()),
            _ => None,
        }
    }

    #[test]
    fn answers_a_unit_and_copies_it() {
        let found = source(RateState::Off).search("10 km to mi");
        assert_eq!(found[0].entry.title, "= 6.2137119224 mi");
        assert_eq!(copied(&found).as_deref(), Some("6.2137119224 mi"));
        assert_eq!(found[0].entry.kind, EntryKind::Calculation);
        assert_eq!(found[0].entry.subtitle.as_deref(), Some("10 km to mi"));
        assert_eq!(found[0].score, Score(20_000));
    }

    #[test]
    fn answers_dates_with_the_clock_it_was_given() {
        let source = source(RateState::Off);
        assert_eq!(
            copied(&source.search("today + 30 days")).as_deref(),
            Some("2027-01-12")
        );
        assert_eq!(
            copied(&source.search("hoy + 30 días")).as_deref(),
            Some("2027-01-12")
        );
        assert_eq!(
            copied(&source.search("now")).as_deref(),
            Some("2026-12-13 14:05")
        );
        assert_eq!(
            copied(&source.search("unix 1700000000")).as_deref(),
            Some("2023-11-14 22:13:20 UTC")
        );
        // The bare word ranks below an application of that name.
        assert!(source.search("today")[0].score < Score(10_000));
    }

    #[test]
    fn counts_days_with_a_translated_title() {
        let source = source(RateState::Off);
        let found = source.search("days until 2027-01-01");
        let title = found[0].entry.reason.clone().unwrap();
        assert_eq!(translate(Locale::En, &title), "19 days");
        assert_eq!(translate(Locale::Es, &title), "19 días");
        assert_eq!(copied(&found).as_deref(), Some("19"));
        let one = source.search("days until 2026-12-14")[0]
            .entry
            .reason
            .clone()
            .unwrap();
        assert_eq!(translate(Locale::En, &one), "1 day");
        let past = source.search("days until 2026-12-01")[0]
            .entry
            .reason
            .clone()
            .unwrap();
        assert_eq!(translate(Locale::En, &past), "12 days ago");
        assert_eq!(translate(Locale::Es, &past), "hace 12 días");
    }

    #[test]
    fn converts_currency_when_the_rates_are_in() {
        let found = source(ready()).search("20 usd to eur");
        assert_eq!(found[0].entry.title, "= 16 EUR");
        assert_eq!(copied(&found).as_deref(), Some("16 EUR"));
        let hint = found[0].entry.hint.clone().unwrap();
        assert!(translate(Locale::En, &hint).contains("2026-12-12"));
        let small = source(ready()).search("1 jpy to eur");
        assert_eq!(copied(&small).as_deref(), Some("0.0063 EUR"));
    }

    #[test]
    fn explains_how_to_turn_currency_on_instead_of_asking_the_network() {
        let found = source(RateState::Off).search("20 usd to eur");
        let entry = &found[0].entry;
        assert_eq!(entry.action, Action::Settings);
        let hint = translate(Locale::En, entry.hint.as_ref().unwrap());
        assert!(hint.contains("currency_rates"), "{hint}");
        assert!(translate(Locale::Es, entry.hint.as_ref().unwrap()).contains("currency_rates"));
        // A copy of nothing: the result must not put anything on the clipboard.
        assert!(!matches!(entry.action, Action::Copy { .. }));
    }

    #[test]
    fn says_when_the_rates_are_loading_or_failed() {
        let loading = source(RateState::Loading).search("20 usd to eur");
        assert_eq!(
            loading[0].entry.reason.as_ref().unwrap().key,
            "convert.currencyLoading"
        );
        let failed = source(RateState::Failed("timed out".into())).search("20 usd to eur");
        let hint = translate(Locale::En, failed[0].entry.hint.as_ref().unwrap());
        assert!(hint.contains("timed out"));
    }

    #[test]
    fn stays_quiet_for_anything_else() {
        let source = source(ready());
        for query in ["firefox", "2+2", "10 kg to km", "20 usd", "port 80", ""] {
            assert!(source.search(query).is_empty(), "{query}");
        }
    }
}
