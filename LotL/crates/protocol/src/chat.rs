//! Chat: players talking on a world.
//!
//! A player sends `C_CHAT, text` (UTF-8, at most `CHAT_MAX` bytes once cleaned). Everyone on
//! the world gets `S_CHAT, class, name length, name, text`. The server cleans the text
//! (printable characters, trimmed) and limits how often each player may speak. Filtering
//! rude words is each player's own choice, done on their client.

pub const C_CHAT: u8 = 9;
pub const S_CHAT: u8 = 9;
/// The most bytes of text in one line.
pub const CHAT_MAX: usize = 120;
/// A player may send one line this often, in seconds.
pub const CHAT_GAP_SECS: f64 = 0.8;

/// Keep printable characters, squash runs of spaces, trim, and cut to `CHAT_MAX` bytes on a
/// character boundary. Empty if nothing is left.
pub fn clean(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        let ch = if ch.is_whitespace() { ' ' } else { ch };
        if ch.is_control() || (ch == ' ' && (out.is_empty() || out.ends_with(' '))) {
            continue;
        }
        if out.len() + ch.len_utf8() > CHAT_MAX {
            break;
        }
        out.push(ch);
    }
    out.trim_end().to_string()
}

pub fn encode_say(text: &str) -> Vec<u8> {
    let mut out = vec![C_CHAT];
    out.extend_from_slice(clean(text).as_bytes());
    out
}

pub fn decode_say(b: &[u8]) -> Option<String> {
    (b.first() == Some(&C_CHAT)).then(|| clean(&String::from_utf8_lossy(&b[1..]))).filter(|t| !t.is_empty())
}

pub fn encode_line(class: u8, name: &str, text: &str) -> Vec<u8> {
    let name = &name.as_bytes()[..name.len().min(32)];
    let mut out = vec![S_CHAT, class, name.len() as u8];
    out.extend_from_slice(name);
    out.extend_from_slice(text.as_bytes());
    out
}

/// (class, name, text).
pub fn decode_line(b: &[u8]) -> Option<(u8, String, String)> {
    if b.len() < 3 || b[0] != S_CHAT || b.len() < 3 + b[2] as usize {
        return None;
    }
    let n = 3 + b[2] as usize;
    Some((b[1], String::from_utf8_lossy(&b[3..n]).into_owned(), String::from_utf8_lossy(&b[n..]).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_clean() {
        assert_eq!(clean("  hi\t\tthere \u{7}  "), "hi there");
        assert_eq!(decode_say(&encode_say("   ")), None);
        assert_eq!(decode_say(&encode_say("gg wp")), Some("gg wp".into()));
        let long = "é".repeat(200);
        assert!(clean(&long).len() <= CHAT_MAX);
        let line = encode_line(3, "Austin", "hello");
        assert_eq!(decode_line(&line), Some((3, "Austin".into(), "hello".into())));
    }
}
