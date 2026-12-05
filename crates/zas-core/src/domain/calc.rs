//! A small calculator. It reads the text itself: nothing is evaluated by a shell,
//! a script engine or `eval`.

/// The value of `text`, or `None` when it is not an arithmetic expression or has
/// no operator to calculate (a lone number is not worth an answer).
pub fn calculate(text: &str) -> Option<f64> {
    let text = text.trim().replace(',', ".");
    // A lone number or word is a search, not a sum.
    if !text
        .chars()
        .any(|c| matches!(c, '+' | '-' | '*' | '/' | '^' | '%' | '(' | '×' | '÷'))
    {
        return None;
    }
    let mut parser = Parser {
        chars: text.chars().filter(|c| !c.is_whitespace()).collect(),
        at: 0,
        depth: 0,
    };
    let value = parser.sum()?;
    (parser.at == parser.chars.len() && value.is_finite()).then_some(value)
}

/// `14`, `0.3333333333`, `1000000`: no exponent, no trailing zeros.
pub fn format_number(value: f64) -> String {
    let rounded = format!("{value:.10}");
    let trimmed = rounded.trim_end_matches('0').trim_end_matches('.');
    if trimmed == "-0" {
        "0".into()
    } else {
        trimmed.to_owned()
    }
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    depth: u32,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn eat(&mut self, wanted: &[char]) -> Option<char> {
        let c = self.peek().filter(|c| wanted.contains(c))?;
        self.at += 1;
        Some(c)
    }

    fn sum(&mut self) -> Option<f64> {
        let mut value = self.product()?;
        while let Some(op) = self.eat(&['+', '-']) {
            let right = self.product()?;
            value = if op == '+' {
                value + right
            } else {
                value - right
            };
        }
        Some(value)
    }

    fn product(&mut self) -> Option<f64> {
        let mut value = self.power()?;
        while let Some(op) = self.eat(&['*', 'x', '×', '/', '÷', '%']) {
            let right = self.power()?;
            value = match op {
                '/' | '÷' => value / right,
                '%' => value % right,
                _ => value * right,
            };
        }
        Some(value)
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.eat(&['^']).is_some() {
            // Right associative: 2^3^2 is 2^(3^2).
            return Some(base.powf(self.power()?));
        }
        Some(base)
    }

    fn unary(&mut self) -> Option<f64> {
        if self.eat(&['-']).is_some() {
            return Some(-self.unary()?);
        }
        if self.eat(&['+']).is_some() {
            return self.unary();
        }
        self.atom()
    }

    fn atom(&mut self) -> Option<f64> {
        if self.eat(&['(']).is_some() {
            self.depth += 1;
            if self.depth > 50 {
                return None;
            }
            let value = self.sum()?;
            self.depth -= 1;
            return self.eat(&[')']).map(|_| value);
        }
        if self.peek()?.is_alphabetic() {
            let start = self.at;
            while self.peek().is_some_and(char::is_alphabetic) {
                self.at += 1;
            }
            let name: String = self.chars[start..self.at].iter().collect();
            return match name.to_lowercase().as_str() {
                "pi" => Some(std::f64::consts::PI),
                "e" => Some(std::f64::consts::E),
                function => {
                    let arg = self.atom()?;
                    match function {
                        "sqrt" => Some(arg.sqrt()),
                        "abs" => Some(arg.abs()),
                        "round" => Some(arg.round()),
                        "floor" => Some(arg.floor()),
                        "ceil" => Some(arg.ceil()),
                        "sin" => Some(arg.sin()),
                        "cos" => Some(arg.cos()),
                        "tan" => Some(arg.tan()),
                        "ln" => Some(arg.ln()),
                        "log" => Some(arg.log10()),
                        _ => None,
                    }
                }
            };
        }
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            self.at += 1;
        }
        self.chars[start..self.at]
            .iter()
            .collect::<String>()
            .parse()
            .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn show(text: &str) -> Option<String> {
        calculate(text).map(format_number)
    }

    #[test]
    fn follows_the_usual_precedence() {
        assert_eq!(show("2*(3+4)").as_deref(), Some("14"));
        assert_eq!(show("2+3*4").as_deref(), Some("14"));
        assert_eq!(show("2^3^2").as_deref(), Some("512"));
        assert_eq!(show("-2^2").as_deref(), Some("4"));
        assert_eq!(show("10 % 4").as_deref(), Some("2"));
    }

    #[test]
    fn decimals_and_functions() {
        assert_eq!(show("1/3").as_deref(), Some("0.3333333333"));
        assert_eq!(show("0,1+0,2").as_deref(), Some("0.3"));
        assert_eq!(show("sqrt(16)+2").as_deref(), Some("6"));
        assert_eq!(show("2*pi").as_deref(), Some("6.2831853072"));
    }

    #[test]
    fn what_is_not_a_calculation_is_left_alone() {
        for text in [
            "", "42", "pi", "e", "firefox", "2+", "(1+2", "1+2)", "foo(3)", "1/0", "sqrt(-1)",
            "1..2",
        ] {
            assert_eq!(show(text), None, "{text}");
        }
    }

    #[test]
    fn deep_nesting_does_not_overflow_the_stack() {
        let text = format!("{}1{}", "(".repeat(5000), ")".repeat(5000));
        assert_eq!(calculate(&text), None);
    }
}
