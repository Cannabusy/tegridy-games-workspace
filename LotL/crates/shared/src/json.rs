//! A small JSON reader and writer: what the content files are written in.
//!
//! JSON because every tool reads it, including the ones art is exported from. This is the
//! whole format and nothing more: no comments, no trailing commas. Objects keep the order of
//! their keys, so a file read and written back does not reshuffle.

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(text: &str) -> Result<Json, String> {
        let mut p = Parser { s: text.as_bytes(), at: 0 };
        let v = p.value()?;
        p.space();
        if p.at != p.s.len() {
            return Err(p.fail("something follows the end of the document"));
        }
        Ok(v)
    }

    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(fields) => fields.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn num(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The items of an array; anything else has none.
    pub fn items(&self) -> &[Json] {
        match self {
            Json::Arr(a) => a,
            _ => &[],
        }
    }

    /// Text with two-space indents. A list or object of plain values that fits on a line is
    /// written on one, so a table of attacks reads as a table.
    pub fn write(&self) -> String {
        let mut out = String::new();
        self.put(&mut out, 0);
        out.push('\n');
        out
    }

    fn plain(&self) -> bool {
        !matches!(self, Json::Arr(_) | Json::Obj(_))
    }

    fn inline(&self) -> Option<String> {
        let mut s = String::new();
        match self {
            Json::Arr(a) if a.iter().all(Json::plain) => {
                s.push('[');
                for (i, v) in a.iter().enumerate() {
                    s.push_str(if i > 0 { ", " } else { "" });
                    v.put(&mut s, 0);
                }
                s.push(']');
            }
            Json::Obj(o) if o.iter().all(|(_, v)| v.plain() || matches!(v, Json::Arr(a) if a.len() <= 4 && a.iter().all(Json::plain))) => {
                s.push_str("{ ");
                for (i, (k, v)) in o.iter().enumerate() {
                    s.push_str(if i > 0 { ", " } else { "" });
                    quote(k, &mut s);
                    s.push_str(": ");
                    match v.inline() {
                        Some(text) => s.push_str(&text),
                        None => v.put(&mut s, 0),
                    }
                }
                s.push_str(" }");
            }
            _ => return None,
        }
        (s.len() <= 150).then_some(s)
    }

    fn put(&self, out: &mut String, depth: usize) {
        let pad = |out: &mut String, d: usize| out.extend(std::iter::repeat_n("  ", d));
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) if n.fract() == 0.0 && n.abs() < 1e15 => out.push_str(&format!("{}", *n as i64)),
            Json::Num(n) => out.push_str(format!("{n:.3}").trim_end_matches('0').trim_end_matches('.')),
            Json::Str(s) => quote(s, out),
            Json::Arr(_) | Json::Obj(_) => {
                if let Some(text) = self.inline() {
                    return out.push_str(&text);
                }
                let (open, close) = if matches!(self, Json::Arr(_)) { ('[', ']') } else { ('{', '}') };
                out.push(open);
                out.push('\n');
                let count = match self {
                    Json::Arr(a) => a.len(),
                    Json::Obj(o) => o.len(),
                    _ => 0,
                };
                for i in 0..count {
                    pad(out, depth + 1);
                    match self {
                        Json::Arr(a) => a[i].put(out, depth + 1),
                        Json::Obj(o) => {
                            quote(&o[i].0, out);
                            out.push_str(": ");
                            o[i].1.put(out, depth + 1);
                        }
                        _ => {}
                    }
                    out.push_str(if i + 1 < count { ",\n" } else { "\n" });
                }
                pad(out, depth);
                out.push(close);
            }
        }
    }
}

fn quote(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn fail(&self, what: &str) -> String {
        let line = 1 + self.s[..self.at.min(self.s.len())].iter().filter(|&&b| b == b'\n').count();
        format!("line {line}: {what}")
    }

    fn space(&mut self) {
        while self.at < self.s.len() && self.s[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn eat(&mut self, word: &str) -> bool {
        let hit = self.s[self.at..].starts_with(word.as_bytes());
        self.at += if hit { word.len() } else { 0 };
        hit
    }

    fn value(&mut self) -> Result<Json, String> {
        self.space();
        match self.s.get(self.at).copied() {
            Some(b'{') => {
                self.at += 1;
                let mut fields = Vec::new();
                loop {
                    self.space();
                    if self.eat("}") {
                        return Ok(Json::Obj(fields));
                    }
                    if !fields.is_empty() && !self.eat(",") {
                        return Err(self.fail("expected , or }"));
                    }
                    self.space();
                    let key = self.string()?;
                    self.space();
                    if !self.eat(":") {
                        return Err(self.fail("expected : after a key"));
                    }
                    fields.push((key, self.value()?));
                }
            }
            Some(b'[') => {
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.space();
                    if self.eat("]") {
                        return Ok(Json::Arr(items));
                    }
                    if !items.is_empty() && !self.eat(",") {
                        return Err(self.fail("expected , or ]"));
                    }
                    items.push(self.value()?);
                }
            }
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') if self.eat("true") => Ok(Json::Bool(true)),
            Some(b'f') if self.eat("false") => Ok(Json::Bool(false)),
            Some(b'n') if self.eat("null") => Ok(Json::Null),
            Some(c) if c == b'-' || c.is_ascii_digit() => {
                let start = self.at;
                while self.at < self.s.len() && matches!(self.s[self.at], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.at += 1;
                }
                std::str::from_utf8(&self.s[start..self.at]).ok().and_then(|t| t.parse().ok()).map(Json::Num).ok_or_else(|| self.fail("not a number"))
            }
            _ => Err(self.fail("expected a value")),
        }
    }

    fn string(&mut self) -> Result<String, String> {
        if !self.eat("\"") {
            return Err(self.fail("expected a string"));
        }
        let mut out = Vec::new();
        loop {
            let Some(&c) = self.s.get(self.at) else { return Err(self.fail("a string never ends")) };
            self.at += 1;
            match c {
                b'"' => return String::from_utf8(out).map_err(|_| self.fail("a string is not UTF-8")),
                b'\\' => {
                    let Some(&e) = self.s.get(self.at) else { return Err(self.fail("a string never ends")) };
                    self.at += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'u' => {
                            let hex = self.s.get(self.at..self.at + 4).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u32::from_str_radix(h, 16).ok());
                            self.at += 4;
                            hex.and_then(char::from_u32).ok_or_else(|| self.fail("a \\u escape is not a character"))?
                        }
                        other => other as char,
                    };
                    out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                }
                c => out.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes_and_reports_the_line() {
        let text = r#"{ "name": "Spitter \"Bile\"", "hp": 120, "speed": 1.5, "boss": false, "tags": ["a", "b"],
            "phases": [ { "below": 100, "attacks": [ { "shot": "bile", "count": 3 } ] }, { "below": 40, "attacks": [] } ], "none": null }"#;
        let v = Json::parse(text).unwrap();
        assert_eq!(v.get("name").and_then(Json::str), Some("Spitter \"Bile\""));
        assert_eq!(v.get("speed").and_then(Json::num), Some(1.5));
        assert_eq!(v.get("phases").map(|p| p.items().len()), Some(2));
        let written = v.write();
        assert_eq!(Json::parse(&written).unwrap(), v);
        assert!(written.contains("\"hp\": 120") && written.contains("\"speed\": 1.5"));
        assert!(Json::parse("{\n \"a\": 1,\n \"b\" 2 }").unwrap_err().starts_with("line 3"));
        assert!(Json::parse("[1, 2,]").is_err() && Json::parse("[1] x").is_err());
    }
}
