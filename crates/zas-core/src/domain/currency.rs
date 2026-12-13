//! Currency conversion with the daily reference rates of the European Central Bank.
//! This file only reads and calculates; fetching the rates is the job of
//! `application::currency`, and only when the user has turned it on.

use super::convert::parse_request;

/// The currencies the ECB publishes, and the euro. A query naming two of them is a
/// currency query, whether or not the rates are on.
const KNOWN: [&str; 31] = [
    "EUR", "USD", "JPY", "BGN", "CZK", "DKK", "GBP", "HUF", "PLN", "RON", "SEK", "CHF", "ISK",
    "NOK", "TRY", "AUD", "BRL", "CAD", "CNY", "HKD", "IDR", "ILS", "INR", "KRW", "MXN", "MYR",
    "NZD", "PHP", "SGD", "THB", "ZAR",
];

/// A question such as `20 usd to eur`.
#[derive(Debug, Clone, PartialEq)]
pub struct CurrencyQuery {
    pub amount: f64,
    /// Upper case, three letters.
    pub from: String,
    pub to: String,
}

/// `20 usd to eur`, when both words are currencies the ECB publishes.
pub fn parse_currency_query(text: &str) -> Option<CurrencyQuery> {
    let request = parse_request(text)?;
    let (from, to) = (request.from.to_uppercase(), request.to.to_uppercase());
    (KNOWN.contains(&from.as_str()) && KNOWN.contains(&to.as_str())).then_some(CurrencyQuery {
        amount: request.amount,
        from,
        to,
    })
}

/// The rates of one day: how much of each currency one euro buys.
#[derive(Debug, Clone, PartialEq)]
pub struct RateTable {
    /// `2026-12-12`, the day the ECB set them.
    pub date: String,
    rates: Vec<(String, f64)>,
}

impl RateTable {
    pub fn convert(&self, query: &CurrencyQuery) -> Option<f64> {
        let rate = |code: &str| {
            self.rates
                .iter()
                .find(|(c, _)| c == code)
                .map(|(_, rate)| *rate)
        };
        let value = query.amount / rate(&query.from)? * rate(&query.to)?;
        value.is_finite().then_some(value)
    }
}

/// The value of an attribute in the text of one tag: `rate='1.0856'` gives `1.0856`.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(found) = tag[from..].find(name) {
        let at = from + found;
        from = at + name.len();
        let preceded = tag[..at].ends_with(char::is_whitespace);
        let rest = tag[from..].trim_start().strip_prefix('=')?.trim_start();
        let quote = rest.chars().next().filter(|q| matches!(q, '\'' | '"'));
        if let (true, Some(quote)) = (preceded, quote) {
            let value = &rest[1..];
            return value.find(quote).map(|end| &value[..end]);
        }
    }
    None
}

/// Reads the ECB file `eurofxref-daily.xml`. `None` unless it has a date and at
/// least one rate, and every rate is a positive number.
pub fn parse_rates(xml: &str) -> Option<RateTable> {
    let mut date = None;
    let mut rates = vec![("EUR".to_owned(), 1.0)];
    for tag in xml.split("<Cube").skip(1) {
        let tag = tag.split('>').next()?;
        if let Some(day) = attribute(tag, "time") {
            let valid = day.len() == 10
                && day.bytes().enumerate().all(|(i, b)| {
                    if matches!(i, 4 | 7) {
                        b == b'-'
                    } else {
                        b.is_ascii_digit()
                    }
                });
            if !valid {
                return None;
            }
            date = Some(day.to_owned());
        }
        if let (Some(code), Some(rate)) = (attribute(tag, "currency"), attribute(tag, "rate")) {
            let rate: f64 = rate.parse().ok()?;
            let code_ok = code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase());
            if !code_ok || !rate.is_finite() || rate <= 0.0 {
                return None;
            }
            rates.push((code.to_owned(), rate));
        }
    }
    (rates.len() > 1).then_some(())?;
    Some(RateTable { date: date?, rates })
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<gesmes:Envelope xmlns:gesmes="http://www.gesmes.org/xml/2002-08-01" xmlns="http://www.ecb.int/vocabulary/2002-08-01/eurofxref">
	<gesmes:subject>Reference rates</gesmes:subject>
	<Cube>
		<Cube time='2026-12-12'>
			<Cube currency='USD' rate='1.25'/>
			<Cube currency='JPY' rate='160'/>
			<Cube currency="GBP" rate="0.8"/>
		</Cube>
	</Cube>
</gesmes:Envelope>"#;

    fn ask(table: &RateTable, text: &str) -> Option<f64> {
        table.convert(&parse_currency_query(text)?)
    }

    #[test]
    fn reads_the_ecb_file() {
        let table = parse_rates(XML).unwrap();
        assert_eq!(table.date, "2026-12-12");
        assert_eq!(ask(&table, "20 usd to eur"), Some(16.0));
        assert_eq!(ask(&table, "10 eur en usd"), Some(12.5));
        assert_eq!(ask(&table, "1,25 USD a GBP"), Some(0.8));
        assert_eq!(ask(&table, "160 jpy to usd"), Some(1.25));
        assert_eq!(ask(&table, "5 eur to eur"), Some(5.0));
    }

    #[test]
    fn a_currency_the_file_lacks_gives_no_answer() {
        let table = parse_rates(XML).unwrap();
        // Known to the ECB, but not in this file.
        assert_eq!(ask(&table, "5 chf to eur"), None);
    }

    #[test]
    fn refuses_a_file_that_is_not_the_rates() {
        for xml in [
            "",
            "<html>Not found</html>",
            "<Cube><Cube time='2026-12-12'></Cube></Cube>",
            "<Cube><Cube currency='USD' rate='1.25'/></Cube>",
            "<Cube time='2026-12-12'><Cube currency='USD' rate='abc'/></Cube>",
            "<Cube time='2026-12-12'><Cube currency='USD' rate='0'/></Cube>",
            "<Cube time='2026-12-12'><Cube currency='usd' rate='1.2'/></Cube>",
            "<Cube time='soon'><Cube currency='USD' rate='1.2'/></Cube>",
        ] {
            assert_eq!(parse_rates(xml), None, "{xml}");
        }
    }

    #[test]
    fn only_two_known_currencies_make_a_currency_query() {
        assert!(parse_currency_query("20 usd to eur").is_some());
        assert!(parse_currency_query("20 USD en EUR").is_some());
        for text in [
            "20 kg to lb",
            "20 usd to kg",
            "20 xyz to eur",
            "usd to eur",
            "20 usd",
        ] {
            assert_eq!(parse_currency_query(text), None, "{text}");
        }
    }
}
