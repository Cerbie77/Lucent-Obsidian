//! Pure-Rust safe arithmetic calculator and unit converter for the Command Palette.
//! Zero `eval`, zero shelling out, bounded recursion depth.

const MAX_DEPTH: usize = 32;

/// Evaluates an arithmetic expression or unit conversion query. Pure.
pub fn eval(input: &str) -> Option<String> {
    let raw = input.trim();
    if raw.is_empty() || raw.len() > 160 {
        return None;
    }
    if let Some(conv) = convert_unit(raw) {
        return Some(conv);
    }
    // Must contain at least one digit and an operator/function to avoid matching plain words.
    let has_digit = raw.chars().any(|c| c.is_ascii_digit());
    let has_op = raw.chars().any(|c| "+-*/%^()".contains(c))
        || ["sqrt", "abs"].iter().any(|f| raw.to_ascii_lowercase().contains(f));
    if !has_digit || !has_op {
        return None;
    }
    let val = parse_expr(raw)?;
    if !val.is_finite() {
        return None;
    }
    Some(format_num(val))
}

fn format_num(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Converts simple queries like `10 km to mi`, `72 f in c`, `512 mb to gb`. Pure.
pub fn convert_unit(input: &str) -> Option<String> {
    let lower = input.trim().to_ascii_lowercase();
    let sep = [" to ", " in ", " -> "].into_iter().find(|s| lower.contains(s))?;
    let (left, right) = lower.split_once(sep)?;
    let to_unit = right.trim();
    let mut parts = left.split_whitespace();
    let num_str = parts.next()?;
    let from_unit = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let val: f64 = num_str.replace(',', ".").parse().ok()?;
    let (res, label) = match (norm_unit(from_unit)?, norm_unit(to_unit)?) {
        // Length
        ("km", "mi") => (val * 0.621_371_19, "mi"),
        ("mi", "km") => (val / 0.621_371_19, "km"),
        ("m", "ft") => (val * 3.280_839_9, "ft"),
        ("ft", "m") => (val / 3.280_839_9, "m"),
        ("cm", "in") => (val / 2.54, "in"),
        ("in", "cm") => (val * 2.54, "cm"),
        ("m", "cm") => (val * 100.0, "cm"),
        ("cm", "m") => (val / 100.0, "m"),
        // Mass
        ("kg", "lb") => (val * 2.204_622_6, "lb"),
        ("lb", "kg") => (val / 2.204_622_6, "kg"),
        // Temperature
        ("c", "f") => (val * 9.0 / 5.0 + 32.0, "F"),
        ("f", "c") => ((val - 32.0) * 5.0 / 9.0, "C"),
        ("c", "k") => (val + 273.15, "K"),
        ("k", "c") => (val - 273.15, "C"),
        // Volume
        ("l", "gal") => (val * 0.264_172_05, "gal"),
        ("gal", "l") => (val / 0.264_172_05, "L"),
        // Data (decimal/binary consistent 1024 steps for Windows storage intuition)
        ("tb", "gb") => (val * 1024.0, "GB"),
        ("gb", "tb") => (val / 1024.0, "TB"),
        ("gb", "mb") => (val * 1024.0, "MB"),
        ("mb", "gb") => (val / 1024.0, "GB"),
        ("mb", "kb") => (val * 1024.0, "KB"),
        ("kb", "mb") => (val / 1024.0, "MB"),
        _ => return None,
    };
    Some(format!("{} {label}", format_num(res)))
}

fn norm_unit(u: &str) -> Option<&'static str> {
    match u.trim_end_matches('s') {
        "km" | "kilometer" | "kilometre" => Some("km"),
        "mi" | "mile" => Some("mi"),
        "m" | "meter" | "metre" => Some("m"),
        "ft" | "foot" | "feet" => Some("ft"),
        "cm" | "centimeter" | "centimetre" => Some("cm"),
        "in" | "inch" | "inche" => Some("in"),
        "kg" | "kilogram" => Some("kg"),
        "lb" | "pound" => Some("lb"),
        "c" | "celsius" | "°c" => Some("c"),
        "f" | "fahrenheit" | "°f" => Some("f"),
        "k" | "kelvin" => Some("k"),
        "l" | "liter" | "litre" => Some("l"),
        "gal" | "gallon" => Some("gal"),
        "tb" => Some("tb"),
        "gb" => Some("gb"),
        "mb" => Some("mb"),
        "kb" => Some("kb"),
        _ => None,
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

fn parse_expr(s: &str) -> Option<f64> {
    let mut p = Parser { bytes: s.as_bytes(), pos: 0, depth: 0 };
    let v = p.add_sub()?;
    p.ws();
    (p.pos == p.bytes.len()).then_some(v)
}

impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn eat(&mut self, b: u8) -> bool {
        self.ws();
        if self.pos < self.bytes.len() && self.bytes[self.pos] == b {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn add_sub(&mut self) -> Option<f64> {
        let mut lhs = self.mul_div()?;
        loop {
            if self.eat(b'+') {
                lhs += self.mul_div()?;
            } else if self.eat(b'-') {
                lhs -= self.mul_div()?;
            } else {
                break;
            }
        }
        Some(lhs)
    }

    fn mul_div(&mut self) -> Option<f64> {
        let mut lhs = self.power()?;
        loop {
            if self.eat(b'*') {
                lhs *= self.power()?;
            } else if self.eat(b'/') {
                let rhs = self.power()?;
                if rhs == 0.0 {
                    return None;
                }
                lhs /= rhs;
            } else if self.eat(b'%') {
                let rhs = self.power()?;
                if rhs == 0.0 {
                    return None;
                }
                lhs %= rhs;
            } else {
                break;
            }
        }
        Some(lhs)
    }

    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.eat(b'^') {
            let exp = self.power()?;
            Some(base.powf(exp))
        } else {
            Some(base)
        }
    }

    fn unary(&mut self) -> Option<f64> {
        if self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let out = if self.eat(b'-') {
            self.unary().map(|v| -v)
        } else if self.eat(b'+') {
            self.unary()
        } else {
            self.primary()
        };
        self.depth -= 1;
        out
    }

    fn primary(&mut self) -> Option<f64> {
        self.ws();
        if self.eat(b'(') {
            let v = self.add_sub()?;
            return self.eat(b')').then_some(v);
        }
        if let Some(ident) = self.read_ident() {
            return match ident.to_ascii_lowercase().as_str() {
                "pi" => Some(std::f64::consts::PI),
                "e" => Some(std::f64::consts::E),
                "sqrt" => {
                    if !self.eat(b'(') {
                        return None;
                    }
                    let v = self.add_sub()?;
                    if !self.eat(b')') || v < 0.0 {
                        return None;
                    }
                    Some(v.sqrt())
                }
                "abs" => {
                    if !self.eat(b'(') {
                        return None;
                    }
                    let v = self.add_sub()?;
                    self.eat(b')').then_some(v.abs())
                }
                _ => None,
            };
        }
        self.read_number()
    }

    fn read_ident(&mut self) -> Option<&'a str> {
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
            self.pos += 1;
        }
        (self.pos > start).then(|| std::str::from_utf8(&self.bytes[start..self.pos]).ok()).flatten()
    }

    fn read_number(&mut self) -> Option<f64> {
        let start = self.pos;
        let mut dot = false;
        while self.pos < self.bytes.len() {
            let c = self.bytes[self.pos];
            if c.is_ascii_digit() {
                self.pos += 1;
            } else if (c == b'.' || c == b',') && !dot {
                dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).ok()?.replace(',', ".").parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_expressions_evaluate_safely() {
        assert_eq!(eval("2 + 3 * 4"), Some("14".into()));
        assert_eq!(eval("(2 + 3) * 4"), Some("20".into()));
        assert_eq!(eval("2^10"), Some("1024".into()));
        assert_eq!(eval("sqrt(144) + abs(-6)"), Some("18".into()));
        assert_eq!(eval("10 / 0"), None);
        assert_eq!(eval("dark souls"), None);
    }

    #[test]
    fn unit_conversions_work() {
        assert_eq!(eval("10 km to mi"), Some("6.213712 mi".into()));
        assert_eq!(eval("32 f in c"), Some("0 C".into()));
        assert_eq!(eval("100 c to f"), Some("212 F".into()));
        assert_eq!(eval("2 gb to mb"), Some("2048 MB".into()));
        assert_eq!(eval("10 cm to in"), Some("3.937008 in".into()));
    }
}
