//! A line a model wrote, read as JSON (decision 33): a whole number kept as its every digit, at any
//! size; any other number as 64-bit floating point; an object's members in the order written.

use super::Json;

/// The value `line` holds, or what's wrong with it: `not JSON: expected … at <n> of <line>`.
pub(crate) fn read(line: &str) -> Result<Json, String> {
    let mut reader = Reader {
        text: line.as_bytes(),
        line,
        at: 0,
    };
    let value = reader.value()?;
    reader.space();
    if reader.at != reader.text.len() {
        return Err(reader.wrong("the end of the line"));
    }
    Ok(value)
}

/// Where reading has got to in a line.
struct Reader<'a> {
    text: &'a [u8],
    line: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn value(&mut self) -> Result<Json, String> {
        self.space();
        match self.text.get(self.at) {
            Some(b'{') => self.object(),
            Some(b'[') => self.array(),
            Some(b'"') => self.string().map(Json::Text),
            Some(b't') => self.word("true", Json::Bool(true)),
            Some(b'f') => self.word("false", Json::Bool(false)),
            Some(b'n') => self.word("null", Json::Null),
            _ => self.number(),
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.at += 1;
        let mut members = Vec::new();
        self.space();
        if self.peek(b'}') {
            return Ok(Json::Object(members));
        }
        loop {
            self.space();
            let key = self.string()?;
            self.space();
            self.expect(b':')?;
            members.push((key, self.value()?));
            self.space();
            if !self.peek(b',') {
                break;
            }
        }
        self.expect(b'}')?;
        Ok(Json::Object(members))
    }

    fn array(&mut self) -> Result<Json, String> {
        self.at += 1;
        let mut items = Vec::new();
        self.space();
        if self.peek(b']') {
            return Ok(Json::Array(items));
        }
        loop {
            items.push(self.value()?);
            self.space();
            if !self.peek(b',') {
                break;
            }
        }
        self.expect(b']')?;
        Ok(Json::Array(items))
    }

    /// A string's text, its escapes undone: a `\u` pair of surrogates is the one character they
    /// make, and a lone one the replacement character.
    fn string(&mut self) -> Result<String, String> {
        self.expect(b'"')?;
        let mut units: Vec<u16> = Vec::new();
        let mut out = String::new();
        loop {
            let Some(&byte) = self.text.get(self.at) else {
                return Err(self.wrong("'\"'"));
            };
            if byte == b'"' {
                self.at += 1;
                break;
            }
            if byte == b'\\' {
                self.escape(&mut units, &mut out)?;
                continue;
            }
            flush(&mut units, &mut out);
            let rest = &self.line[self.at..];
            let c = rest.chars().next().unwrap_or(char::REPLACEMENT_CHARACTER);
            out.push(c);
            self.at += c.len_utf8();
        }
        flush(&mut units, &mut out);
        Ok(out)
    }

    /// The escape at the reader, after its `\`: a `\u` code unit is kept in `units`, to pair with
    /// the next, and anything else written to `out`.
    fn escape(&mut self, units: &mut Vec<u16>, out: &mut String) -> Result<(), String> {
        self.at += 1;
        let Some(&code) = self.text.get(self.at) else {
            return Err(self.wrong("an escape"));
        };
        self.at += 1;
        if code == b'u' {
            let hex = self.line.get(self.at..self.at + 4).unwrap_or("");
            let unit = u16::from_str_radix(hex, 16).map_err(|_| self.wrong("four hex digits"))?;
            self.at += 4;
            units.push(unit);
            return Ok(());
        }
        flush(units, out);
        out.push(match code {
            b'n' => '\n',
            b't' => '\t',
            b'r' => '\r',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            other => char::from(other),
        });
        Ok(())
    }

    /// A number: a whole one as its digits, with no leading zero and no `-0`; else a float.
    fn number(&mut self) -> Result<Json, String> {
        let start = self.at;
        while self
            .text
            .get(self.at)
            .is_some_and(|byte| b"+-0123456789.eE".contains(byte))
        {
            self.at += 1;
        }
        let line = self.line;
        let digits = &line[start..self.at];
        if let Some(whole) = whole(digits) {
            return Ok(Json::Whole(whole));
        }
        match digits.parse::<f64>() {
            Ok(number) => Ok(Json::Float(number)),
            Err(_) => Err(self.wrong("a value")),
        }
    }

    fn word(&mut self, word: &str, value: Json) -> Result<Json, String> {
        if !self.line[self.at..].starts_with(word) {
            return Err(self.wrong(word));
        }
        self.at += word.len();
        Ok(value)
    }

    fn space(&mut self) {
        while self
            .text
            .get(self.at)
            .is_some_and(|byte| byte.is_ascii_whitespace())
        {
            self.at += 1;
        }
    }

    /// Steps over `wanted` when it's next, and says whether it was.
    fn peek(&mut self, wanted: u8) -> bool {
        let here = self.text.get(self.at) == Some(&wanted);
        if here {
            self.at += 1;
        }
        here
    }

    fn expect(&mut self, wanted: u8) -> Result<(), String> {
        if self.peek(wanted) {
            Ok(())
        } else {
            Err(self.wrong(&format!("'{}'", char::from(wanted))))
        }
    }

    fn wrong(&self, expected: &str) -> String {
        format!(
            "not JSON: expected {expected} at {} of {}",
            self.at, self.line
        )
    }
}

/// A whole number's digits, `-?[0-9]+`, without leading zeros, and `0` for `-0`; none for any
/// other text.
fn whole(text: &str) -> Option<String> {
    let (minus, digits) = match text.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None => ("", text),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let digits = digits.trim_start_matches('0');
    if digits.is_empty() {
        return Some("0".to_string());
    }
    Some(format!("{minus}{digits}"))
}

/// The code units kept from `\u` escapes, as the characters they make.
fn flush(units: &mut Vec<u16>, out: &mut String) {
    out.extend(
        char::decode_utf16(units.drain(..)).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER)),
    );
}
