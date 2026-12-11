//! A warning that the server is about to restart (usually for an update).
//!
//! The release puts a file named `restart` beside `users.tsv` holding the Unix time of the
//! restart. Every world on the machine notices it, saves everyone just before that time, and
//! tells its players `S_RESTART, seconds left (u16)` every few seconds, so a player who joins
//! late, or whose last line was a while ago, still gets a countdown that is right to within a
//! few seconds. Zero seconds left means the warning was called off.
//!
//! Clients that do not know the message ignore it; it needs no protocol bump.

pub const S_RESTART: u8 = 0x32;
/// How often the warning is sent again while it stands, in seconds.
pub const RESTART_REPEAT_SECS: u64 = 5;
/// The longest warning a client shows (a file asking for more is shown at this).
pub const RESTART_MAX_SECS: u64 = 3600;
/// The name of the trigger file, beside `users.tsv`.
pub const RESTART_FILE: &str = "restart";
/// A heads-up file, beside `users.tsv`: the release writes it (its first line a Unix time)
/// as soon as a build starts, about ten minutes before the countdown; each world tells its
/// players in chat that an update is coming, and again every `SOON_REPEAT_SECS` while it
/// stands. The release removes it when the server restarts.
pub const SOON_FILE: &str = "update-soon";
pub const SOON_REPEAT_SECS: u64 = 180;
/// What players are told.
pub const SOON_TEXT: &str = "[Server] An update is on its way: the server restarts in about 10 minutes. A countdown follows a minute before.";

pub fn encode(secs_left: u16) -> Vec<u8> {
    let mut out = vec![S_RESTART];
    out.extend_from_slice(&secs_left.to_le_bytes());
    out
}

/// Seconds left (0: called off).
pub fn decode(b: &[u8]) -> Option<u16> {
    (b.len() >= 3 && b[0] == S_RESTART).then(|| u16::from_le_bytes([b[1], b[2]]))
}

/// The restart time in a trigger file's text: a Unix time on its first line.
pub fn parse_file(text: &str) -> Option<u64> {
    text.lines().next()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        assert_eq!(decode(&encode(97)), Some(97));
        assert_eq!(decode(&encode(0)), Some(0));
        assert_eq!(decode(&[S_RESTART, 1]), None);
        assert_eq!(parse_file("1765450000\n"), Some(1765450000));
        assert_eq!(parse_file("soon"), None);
    }
}
