//! Unit conversion: `10 km to mi`, `100 f to c`, `1.5 gb in mb`. Everything is
//! computed from a table in this file; nothing is evaluated and nothing is read
//! from the network.

use super::matching::normalize;

/// What a quantity measures. Units convert only within their own dimension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dimension {
    Length,
    Mass,
    Volume,
    Temperature,
    Data,
    Time,
    Speed,
}

/// `base = value * scale + offset`, where the base is metre, gram, litre, kelvin,
/// byte, second or metre per second.
struct Unit {
    names: &'static [&'static str],
    dimension: Dimension,
    scale: f64,
    offset: f64,
    /// How the result shows it.
    label: &'static str,
}

const fn unit(
    names: &'static [&'static str],
    dimension: Dimension,
    scale: f64,
    label: &'static str,
) -> Unit {
    Unit {
        names,
        dimension,
        scale,
        offset: 0.0,
        label,
    }
}

const MILE: f64 = 1609.344;
const POUND: f64 = 453.592_37;
const OUNCE: f64 = POUND / 16.0;
const GALLON: f64 = 3.785_411_784;
const FOOT: f64 = 0.3048;
const KNOT: f64 = 1852.0 / 3600.0;

use Dimension::{Data, Length, Mass, Speed, Temperature, Time, Volume};

const UNITS: &[Unit] = &[
    // Length
    unit(
        &["mm", "millimeter", "millimetre", "milimetro"],
        Length,
        0.001,
        "mm",
    ),
    unit(
        &["cm", "centimeter", "centimetre", "centimetro"],
        Length,
        0.01,
        "cm",
    ),
    unit(&["m", "meter", "metre", "metro"], Length, 1.0, "m"),
    unit(
        &["km", "kilometer", "kilometre", "kilometro"],
        Length,
        1000.0,
        "km",
    ),
    unit(
        &["in", "inch", "inche", "pulgada", "pulg"],
        Length,
        0.0254,
        "in",
    ),
    unit(&["ft", "foot", "feet", "pie"], Length, FOOT, "ft"),
    unit(&["yd", "yard", "yarda"], Length, 0.9144, "yd"),
    unit(&["mi", "mile", "milla"], Length, MILE, "mi"),
    unit(&["nmi", "nauticalmile"], Length, 1852.0, "nmi"),
    // Mass
    unit(&["mg", "milligram", "miligramo"], Mass, 0.001, "mg"),
    unit(&["g", "gram", "gramo"], Mass, 1.0, "g"),
    unit(&["kg", "kilogram", "kilogramo", "kilo"], Mass, 1000.0, "kg"),
    unit(&["t", "tonne", "tonelada"], Mass, 1_000_000.0, "t"),
    unit(&["oz", "ounce", "onza"], Mass, OUNCE, "oz"),
    unit(&["lb", "lbs", "pound", "libra"], Mass, POUND, "lb"),
    unit(&["st", "stone"], Mass, POUND * 14.0, "st"),
    // Volume
    unit(
        &["ml", "milliliter", "millilitre", "mililitro"],
        Volume,
        0.001,
        "ml",
    ),
    unit(
        &["cl", "centiliter", "centilitre", "centilitro"],
        Volume,
        0.01,
        "cl",
    ),
    unit(&["l", "liter", "litre", "litro"], Volume, 1.0, "l"),
    unit(
        &["tsp", "teaspoon", "cucharadita"],
        Volume,
        0.004_928_921_593_75,
        "tsp",
    ),
    unit(
        &["tbsp", "tablespoon", "cucharada"],
        Volume,
        0.014_786_764_781_25,
        "tbsp",
    ),
    unit(&["floz"], Volume, GALLON / 128.0, "fl oz"),
    unit(&["cup", "taza"], Volume, GALLON / 16.0, "cup"),
    unit(&["pt", "pint", "pinta"], Volume, GALLON / 8.0, "pt"),
    unit(&["qt", "quart"], Volume, GALLON / 4.0, "qt"),
    unit(&["gal", "gallon", "galon"], Volume, GALLON, "gal"),
    // Temperature, in kelvin
    Unit {
        names: &["c", "°c", "celsius", "centigrade"],
        dimension: Temperature,
        scale: 1.0,
        offset: 273.15,
        label: "°C",
    },
    Unit {
        names: &["f", "°f", "fahrenheit"],
        dimension: Temperature,
        scale: 5.0 / 9.0,
        offset: 273.15 - 32.0 * 5.0 / 9.0,
        label: "°F",
    },
    unit(&["k", "kelvin"], Temperature, 1.0, "K"),
    // Data: the decimal prefixes are powers of 1000, the binary ones of 1024.
    unit(&["b", "byte"], Data, 1.0, "B"),
    unit(&["kb", "kilobyte"], Data, 1e3, "KB"),
    unit(&["mb", "megabyte"], Data, 1e6, "MB"),
    unit(&["gb", "gigabyte"], Data, 1e9, "GB"),
    unit(&["tb", "terabyte"], Data, 1e12, "TB"),
    unit(&["pb", "petabyte"], Data, 1e15, "PB"),
    unit(&["kib", "kibibyte"], Data, 1024.0, "KiB"),
    unit(&["mib", "mebibyte"], Data, 1_048_576.0, "MiB"),
    unit(&["gib", "gibibyte"], Data, 1_073_741_824.0, "GiB"),
    unit(&["tib", "tebibyte"], Data, 1_099_511_627_776.0, "TiB"),
    unit(&["pib", "pebibyte"], Data, 1_125_899_906_842_624.0, "PiB"),
    // Time
    unit(&["ms", "millisecond", "milisegundo"], Time, 0.001, "ms"),
    unit(&["s", "sec", "second", "segundo", "seg"], Time, 1.0, "s"),
    unit(&["min", "minute", "minuto"], Time, 60.0, "min"),
    unit(&["h", "hr", "hrs", "hour", "hora"], Time, 3600.0, "h"),
    unit(&["d", "day", "dia"], Time, 86_400.0, "d"),
    unit(&["w", "wk", "week", "semana"], Time, 604_800.0, "wk"),
    // Speed
    unit(&["m/s", "mps"], Speed, 1.0, "m/s"),
    unit(&["km/h", "kmh", "kph"], Speed, 1000.0 / 3600.0, "km/h"),
    unit(&["mph", "mi/h"], Speed, MILE / 3600.0, "mph"),
    unit(&["kn", "kt", "knot", "nudo"], Speed, KNOT, "kn"),
    unit(&["ft/s", "fps"], Speed, FOOT, "ft/s"),
];

/// The unit a word names. `km`, `Kilómetros` and `miles` are all found.
fn find_unit(word: &str) -> Option<&'static Unit> {
    let word = normalize(word);
    let exact = |name: &str| UNITS.iter().find(|u| u.names.contains(&name));
    if let found @ Some(_) = exact(&word) {
        return found;
    }
    // A plural, but only of a word long enough not to be another unit: `cs` is not
    // `c`. `inches` and `galones` lose `es`; `miles` and `metros` lose `s`.
    if word.chars().count() >= 4 {
        if let Some(found) = word.strip_suffix('s').and_then(exact) {
            return Some(found);
        }
        if let Some(found) = word.strip_suffix("es").and_then(exact) {
            return Some(found);
        }
    }
    None
}

/// An amount and two words that name what it is and what it should become, as in
/// `10 km to mi`. The words are not checked here.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub amount: f64,
    pub from: String,
    pub to: String,
}

const SEPARATORS: [&str; 5] = ["to", "en", "in", "a", "→"];

/// Reads `<number> <word> to|en|in|a <word>`. The number may use a comma or a
/// point, and may touch the first word (`10km to mi`).
pub fn parse_request(text: &str) -> Option<Request> {
    let mut words = text.split_whitespace();
    let first = words.next()?;
    let end = first
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+')))
        .unwrap_or(first.len());
    let (number, attached) = first.split_at(end);
    if !number.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let amount: f64 = number.replace(',', ".").parse().ok()?;
    let rest: Vec<&str> = (!attached.is_empty())
        .then_some(attached)
        .into_iter()
        .chain(words)
        .collect();
    let [from, separator, to] = rest[..] else {
        return None;
    };
    let separator = separator.to_lowercase();
    (amount.is_finite() && SEPARATORS.contains(&separator.as_str())).then(|| Request {
        amount,
        from: from.into(),
        to: to.into(),
    })
}

/// The answer of a conversion.
#[derive(Debug, Clone, PartialEq)]
pub struct Conversion {
    pub value: f64,
    /// The unit as it is shown: `km`, `°C`, `GiB`.
    pub unit: &'static str,
}

/// `10 km to mi`. `None` when the text is not that, when a word is not a unit Zas
/// knows, or when the two units measure different things.
pub fn convert_units(text: &str) -> Option<Conversion> {
    let request = parse_request(text)?;
    let from = find_unit(&request.from)?;
    let to = find_unit(&request.to)?;
    if from.dimension != to.dimension {
        return None;
    }
    let base = request.amount * from.scale + from.offset;
    let value = (base - to.offset) / to.scale;
    value.is_finite().then_some(Conversion {
        value,
        unit: to.label,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::format_number;

    fn show(text: &str) -> Option<String> {
        convert_units(text).map(|c| format!("{} {}", format_number(c.value), c.unit))
    }

    #[test]
    fn converts_length_mass_and_volume() {
        assert_eq!(show("10 km to mi").as_deref(), Some("6.2137119224 mi"));
        assert_eq!(show("1 mi to km").as_deref(), Some("1.609344 km"));
        assert_eq!(show("5 kg in lb").as_deref(), Some("11.0231131092 lb"));
        assert_eq!(show("12 in to cm").as_deref(), Some("30.48 cm"));
        assert_eq!(show("1 gal to l").as_deref(), Some("3.785411784 l"));
        assert_eq!(show("500 ml to l").as_deref(), Some("0.5 l"));
    }

    #[test]
    fn converts_temperature_both_ways() {
        assert_eq!(show("100 f to c").as_deref(), Some("37.7777777778 °C"));
        assert_eq!(show("0 c to f").as_deref(), Some("32 °F"));
        assert_eq!(show("-40 c to f").as_deref(), Some("-40 °F"));
        assert_eq!(show("0 c to k").as_deref(), Some("273.15 K"));
        assert_eq!(show("0 k to c").as_deref(), Some("-273.15 °C"));
    }

    #[test]
    fn data_sizes_keep_decimal_and_binary_apart() {
        assert_eq!(show("1.5 gb in mb").as_deref(), Some("1500 MB"));
        assert_eq!(show("1 gib to mib").as_deref(), Some("1024 MiB"));
        assert_eq!(show("1 kib to b").as_deref(), Some("1024 B"));
        assert_eq!(show("1 kb to b").as_deref(), Some("1000 B"));
    }

    #[test]
    fn converts_time_and_speed() {
        assert_eq!(show("2 h to min").as_deref(), Some("120 min"));
        assert_eq!(show("1 week to days").as_deref(), Some("7 d"));
        assert_eq!(show("36 km/h to m/s").as_deref(), Some("10 m/s"));
        assert_eq!(show("60 mph to km/h").as_deref(), Some("96.56064 km/h"));
    }

    #[test]
    fn accepts_comma_decimals_spanish_words_and_a_touching_number() {
        assert_eq!(show("1,5 kg en g").as_deref(), Some("1500 g"));
        assert_eq!(show("10km to mi").as_deref(), Some("6.2137119224 mi"));
        assert_eq!(show("3 Kilómetros a Metros").as_deref(), Some("3000 m"));
        assert_eq!(show("2 libras en onzas").as_deref(), Some("32 oz"));
        assert_eq!(show("5 inches to cm").as_deref(), Some("12.7 cm"));
        // `in` is both the separator and the inch.
        assert_eq!(show("5 in in cm").as_deref(), Some("12.7 cm"));
    }

    #[test]
    fn what_is_not_a_conversion_is_left_alone() {
        for text in [
            "",
            "10",
            "km to mi",
            "10 km",
            "10 km to",
            "10 kg to km",
            "10 foo to bar",
            "10 km mi",
            "firefox",
            "10 km to mi now",
            "cs to c",
            "5 cs to c",
        ] {
            assert_eq!(show(text), None, "{text}");
        }
    }
}
