//! Dates in the search box: `now`, `today + 30 days`, `days until 2027-01-01`,
//! `unix 1700000000`. The clock is given, never read here, so everything is
//! tested with a fixed moment.

use super::matching::normalize;
use super::LocalTime;

/// Days since 1970-01-01 of a civil date (proleptic Gregorian calendar).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted = (month + 9) % 12;
    let day_of_year = (153 * shifted + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The civil date `(year, month, day)` of a day count since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        _ => 28,
    }
}

/// `2027-01-01` as a day count. Impossible dates such as `2027-02-30` are refused.
fn parse_date(text: &str) -> Option<i64> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || year.len() != 4 || month.len() != 2 || day.len() != 2 {
        return None;
    }
    let all_digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if ![year, month, day].into_iter().all(all_digits) {
        return None;
    }
    let (year, month, day) = (year.parse().ok()?, month.parse().ok()?, day.parse().ok()?);
    ((1..=12).contains(&month) && (1..=days_in_month(year, month)).contains(&day))
        .then(|| days_from_civil(year, month, day))
}

fn date_text(days: i64) -> String {
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// A moment, in minutes since 1970-01-01 00:00 of the clock it came from.
fn minutes_of(now: &LocalTime) -> i64 {
    let days = days_from_civil(
        i64::from(now.year),
        i64::from(now.month),
        i64::from(now.day),
    );
    days * 1440 + i64::from(now.hour) * 60 + i64::from(now.minute)
}

fn moment_text(minutes: i64) -> String {
    let days = minutes.div_euclid(1440);
    let of_day = minutes.rem_euclid(1440);
    format!("{} {:02}:{:02}", date_text(days), of_day / 60, of_day % 60)
}

/// Adds calendar months; the day is kept, or cut back to the end of a shorter
/// month: one month after 31 January is 28 (or 29) February.
fn add_months(days: i64, months: i64) -> i64 {
    let (year, month, day) = civil_from_days(days);
    let total = year * 12 + (month - 1) + months;
    let (year, month) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    days_from_civil(year, month, day.min(days_in_month(year, month)))
}

/// What a date query is answered with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DateAnswer {
    /// A date or a date and time, as `2026-12-13` or `2026-12-13 14:05`.
    Moment(String),
    /// A number of days; negative when the date has passed.
    Days(i64),
}

/// The words that stand for the present. `now` and `ahora` include the time.
fn base_of(word: &str) -> Option<bool> {
    match word {
        "now" | "ahora" => Some(true),
        "today" | "hoy" => Some(false),
        _ => None,
    }
}

/// Whether the whole query is only one of the words `now`, `today`, `hoy`, `ahora`:
/// a short word that is also the start of other searches, so it ranks lower.
pub fn is_bare_word(text: &str) -> bool {
    base_of(&normalize(text.trim())).is_some()
}

/// The answer to `text` at the moment `now`, or `None` when it is not a date query.
pub fn answer(text: &str, now: &LocalTime) -> Option<DateAnswer> {
    let text = normalize(text.trim());
    arithmetic(&text, now)
        .or_else(|| count_days(&text, now))
        .or_else(|| timestamp(&text))
}

/// `today`, `now + 2 hours`, `hoy - 3 semanas`.
fn arithmetic(text: &str, now: &LocalTime) -> Option<DateAnswer> {
    let word_end = text
        .find(|c: char| !c.is_alphabetic())
        .unwrap_or(text.len());
    let with_time = base_of(&text[..word_end])?;
    let rest = text[word_end..].trim_start();
    let minutes = minutes_of(now);
    if rest.is_empty() {
        return Some(DateAnswer::Moment(if with_time {
            moment_text(minutes)
        } else {
            date_text(minutes.div_euclid(1440))
        }));
    }
    let sign = match rest.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let rest = rest[1..].trim_start();
    let digits_end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    let amount: i64 = rest[..digits_end].parse().ok()?;
    // Far beyond any calendar a person asks about, and safe from overflow.
    if amount > 1_000_000 {
        return None;
    }
    let amount = amount * sign;
    let unit = rest[digits_end..].trim();
    let day = minutes.div_euclid(1440);
    let moved = match unit {
        "d" | "day" | "days" | "dia" | "dias" => Moved::Days(amount),
        "w" | "week" | "weeks" | "semana" | "semanas" => Moved::Days(amount * 7),
        "month" | "months" | "mes" | "meses" => Moved::Months(amount),
        "y" | "year" | "years" | "ano" | "anos" => Moved::Months(amount * 12),
        // Hours and minutes make sense only for a moment that has a time.
        "h" | "hour" | "hours" | "hora" | "horas" if with_time => Moved::Minutes(amount * 60),
        "min" | "minute" | "minutes" | "minuto" | "minutos" if with_time => Moved::Minutes(amount),
        _ => return None,
    };
    Some(DateAnswer::Moment(match moved {
        Moved::Minutes(delta) => moment_text(minutes + delta),
        Moved::Days(delta) if with_time => moment_text(minutes + delta * 1440),
        Moved::Months(delta) if with_time => {
            moment_text(add_months(day, delta) * 1440 + minutes.rem_euclid(1440))
        }
        Moved::Days(delta) => date_text(day + delta),
        Moved::Months(delta) => date_text(add_months(day, delta)),
    }))
}

enum Moved {
    Minutes(i64),
    Days(i64),
    Months(i64),
}

/// `days until 2027-01-01`, `dias desde 2026-01-01`.
fn count_days(text: &str, now: &LocalTime) -> Option<DateAnswer> {
    let mut words = text.split_whitespace();
    if !matches!(words.next()?, "days" | "day" | "dias" | "dia") {
        return None;
    }
    let direction = words.next()?;
    let other = parse_date(words.next()?)?;
    if words.next().is_some() {
        return None;
    }
    let today = minutes_of(now).div_euclid(1440);
    match direction {
        "until" | "hasta" | "to" => Some(DateAnswer::Days(other - today)),
        "since" | "desde" | "from" => Some(DateAnswer::Days(today - other)),
        _ => None,
    }
}

/// `unix 1700000000`, `ts 1700000000000` (milliseconds), `1700000000 to date`.
fn timestamp(text: &str) -> Option<DateAnswer> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let number = match words[..] {
        ["unix" | "ts" | "timestamp" | "epoch", number] => number,
        [number, "to" | "en" | "a", "date" | "fecha"] => number,
        _ => return None,
    };
    let digits = number.strip_prefix('-').unwrap_or(number);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) || digits.len() > 15 {
        return None;
    }
    let value: i64 = number.parse().ok()?;
    // Past 100 billion it is not seconds (that is the year 5138) but milliseconds.
    let seconds = if value.abs() >= 100_000_000_000 {
        value.div_euclid(1000)
    } else {
        value
    };
    let days = seconds.div_euclid(86_400);
    let of_day = seconds.rem_euclid(86_400);
    Some(DateAnswer::Moment(format!(
        "{} {:02}:{:02}:{:02} UTC",
        date_text(days),
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sunday 13 December 2026, 14:05.
    const NOW: LocalTime = LocalTime {
        year: 2026,
        month: 12,
        day: 13,
        hour: 14,
        minute: 5,
    };

    fn moment(text: &str) -> Option<String> {
        match answer(text, &NOW)? {
            DateAnswer::Moment(text) => Some(text),
            DateAnswer::Days(_) => None,
        }
    }

    fn days(text: &str) -> Option<i64> {
        match answer(text, &NOW)? {
            DateAnswer::Days(count) => Some(count),
            DateAnswer::Moment(_) => None,
        }
    }

    #[test]
    fn the_calendar_round_trips() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 3, 1), 11_017);
        for day in [-800_000, -1, 0, 59, 60, 11_016, 20_000, 3_000_000] {
            let (y, m, d) = civil_from_days(day);
            assert_eq!(days_from_civil(y, m, d), day);
        }
    }

    #[test]
    fn shows_now_and_today() {
        assert_eq!(moment("now").as_deref(), Some("2026-12-13 14:05"));
        assert_eq!(moment("ahora").as_deref(), Some("2026-12-13 14:05"));
        assert_eq!(moment("today").as_deref(), Some("2026-12-13"));
        assert_eq!(moment("Hoy").as_deref(), Some("2026-12-13"));
        assert!(is_bare_word(" Today "));
        assert!(!is_bare_word("today + 1 day"));
    }

    #[test]
    fn adds_and_subtracts_in_both_languages() {
        assert_eq!(moment("today + 30 days").as_deref(), Some("2027-01-12"));
        assert_eq!(moment("hoy + 30 días").as_deref(), Some("2027-01-12"));
        assert_eq!(moment("today+30days").as_deref(), Some("2027-01-12"));
        assert_eq!(moment("today - 13 days").as_deref(), Some("2026-11-30"));
        assert_eq!(moment("today + 2 weeks").as_deref(), Some("2026-12-27"));
        assert_eq!(moment("hoy + 1 año").as_deref(), Some("2027-12-13"));
        assert_eq!(moment("today + 1 month").as_deref(), Some("2027-01-13"));
        assert_eq!(moment("now + 3 hours").as_deref(), Some("2026-12-13 17:05"));
        assert_eq!(
            moment("ahora + 10 horas").as_deref(),
            Some("2026-12-14 00:05")
        );
        assert_eq!(moment("now + 2 days").as_deref(), Some("2026-12-15 14:05"));
    }

    #[test]
    fn months_are_cut_back_to_the_end_of_a_shorter_month() {
        let end_of_january = LocalTime {
            month: 1,
            day: 31,
            ..NOW
        };
        let text = |query| match answer(query, &end_of_january) {
            Some(DateAnswer::Moment(text)) => Some(text),
            _ => None,
        };
        assert_eq!(text("today + 1 month").as_deref(), Some("2026-02-28"));
        assert_eq!(text("today + 13 months").as_deref(), Some("2027-02-28"));
        assert_eq!(text("today + 37 months").as_deref(), Some("2029-02-28"));
        assert_eq!(text("today - 2 months").as_deref(), Some("2025-11-30"));
        // 2028 is a leap year.
        assert_eq!(text("today + 25 months").as_deref(), Some("2028-02-29"));
    }

    #[test]
    fn hours_need_a_time() {
        assert_eq!(moment("today + 3 hours"), None);
        assert_eq!(moment("today + 3 minutes"), None);
    }

    #[test]
    fn counts_days_until_and_since() {
        assert_eq!(days("days until 2027-01-01"), Some(19));
        assert_eq!(days("días hasta 2027-01-01"), Some(19));
        assert_eq!(days("days until 2026-12-13"), Some(0));
        assert_eq!(days("days until 2026-12-01"), Some(-12));
        assert_eq!(days("days since 2026-12-01"), Some(12));
        assert_eq!(days("dias desde 2026-12-01"), Some(12));
        assert_eq!(days("days until 2028-03-01"), Some(444));
    }

    #[test]
    fn reads_a_unix_timestamp_as_utc() {
        assert_eq!(
            moment("unix 1700000000").as_deref(),
            Some("2023-11-14 22:13:20 UTC")
        );
        assert_eq!(
            moment("1700000000 to date").as_deref(),
            Some("2023-11-14 22:13:20 UTC")
        );
        assert_eq!(
            moment("ts 1700000000000").as_deref(),
            Some("2023-11-14 22:13:20 UTC")
        );
        assert_eq!(moment("unix 0").as_deref(), Some("1970-01-01 00:00:00 UTC"));
        assert_eq!(
            moment("unix -1").as_deref(),
            Some("1969-12-31 23:59:59 UTC")
        );
    }

    #[test]
    fn what_is_not_a_date_query_is_left_alone() {
        for text in [
            "",
            "nowhere",
            "today +",
            "today + x days",
            "today + 3 parsecs",
            "today * 2",
            "today + 99999999999 days",
            "days until 2027-02-30",
            "days until 2027-1-1",
            "days until tomorrow",
            "days until 2027-01-01 now",
            "unix",
            "unix abc",
            "unix 1700000000000000000",
            "1700000000",
            "2027-01-01",
        ] {
            assert_eq!(answer(text, &NOW), None, "{text}");
        }
    }
}
