//! Chat: players talking on a world.
//!
//! A player sends `C_CHAT, text` (UTF-8, at most `CHAT_MAX` bytes once cleaned). Everyone on
//! the world gets `S_CHAT, kind, class, speaker id (u16), name length, name, text`. The server
//! cleans the text (printable characters, trimmed) and limits how often each player may
//! speak. Filtering rude words is each player's own choice, done on their client.
//!
//! A line that starts with a command is not said aloud (see `command`): `/w name text`
//! whispers to one player, on this world or another on the same machine, and `/add name`,
//! `/del name` change the friends list. The server answers a friends list change, and any
//! change in a friend's whereabouts, with `S_FRIENDS` (see `encode_friends`).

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

/// What a line is: said aloud on the world, a whisper to you, your whisper to someone (the
/// name is theirs), or a notice from the server (no name).
pub const KIND_WORLD: u8 = 0;
pub const KIND_FROM: u8 = 1;
pub const KIND_TO: u8 = 2;
pub const KIND_NOTICE: u8 = 3;
/// A player (`id`, `name`) asks you to trade: clicking the line, or the card it brings up,
/// asks them back.
pub const KIND_TRADE: u8 = 4;
/// Said to your clan (`/c text`), from this world or another (then `id` is `NOBODY`).
pub const KIND_CLAN: u8 = 5;
/// A server announcement (an admin's, or the update heads-up): the client shows it once
/// across the top of the view, hiding the boss bar and banners while it stands, and never
/// puts it in chat (Austin, 2026-12-13).
pub const KIND_ANNOUNCE: u8 = 6;

/// A line of chat as the client gets it. `id` is the speaker's character (its entity id on
/// this world), or `NOBODY` for a whisper from another world or a notice.
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub kind: u8,
    pub class: u8,
    pub id: u16,
    pub name: String,
    pub text: String,
}

pub const NOBODY: u16 = u16::MAX;

pub fn encode_line(kind: u8, class: u8, id: u16, name: &str, text: &str) -> Vec<u8> {
    let name = cut(name, 32);
    let mut out = vec![S_CHAT, kind, class];
    out.extend_from_slice(&id.to_le_bytes());
    out.push(name.len() as u8);
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

pub fn decode_line(b: &[u8]) -> Option<Said> {
    if b.len() < 6 || b[0] != S_CHAT || b.len() < 6 + b[5] as usize {
        return None;
    }
    let n = 6 + b[5] as usize;
    Some(Said { kind: b[1], class: b[2], id: u16::from_le_bytes([b[3], b[4]]), name: String::from_utf8_lossy(&b[6..n]).into_owned(), text: String::from_utf8_lossy(&b[n..]).into_owned() })
}

/// The first `max` bytes of `s`, on a character boundary.
fn cut(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// A chat line that is a command rather than speech.
#[derive(Debug, PartialEq)]
pub enum Command<'a> {
    /// `/w name text` (also `/msg`, `/whisper`, `/t`).
    Whisper(&'a str, &'a str),
    /// `/add name`, `/friend name`.
    Add(&'a str),
    /// `/del name`, `/remove name`, `/unfriend name`.
    Remove(&'a str),
    /// `/tp name`, `/teleport name`: to a friend out in a realm of this world.
    Teleport(&'a str),
    /// `/ignore name`: hide their chat and whispers. `/unignore name` undoes it.
    Ignore(&'a str),
    Unignore(&'a str),
    /// `/c text`: say it to your clan, wherever its members are.
    ClanSay(&'a str),
    /// `/clan verb rest`: found, invite, join, leave and run a clan (see `server/src/clans.rs`).
    /// `/clan` alone asks what the commands are.
    Clan(&'a str, &'a str),
    /// `/admin`: open the admin panel. Only admin accounts get it; for anyone else the server
    /// answers as it does to `Unknown`.
    Admin,
    /// `/dps`: start the damage meter at the hideout's training dummies.
    Dps,
    /// A command nobody knows: the server says so rather than saying it aloud.
    Unknown,
}

pub fn command(text: &str) -> Option<Command<'_>> {
    let rest = text.strip_prefix('/')?;
    let (verb, rest) = rest.split_once(' ').unwrap_or((rest, ""));
    let (name, tail) = rest.trim_start().split_once(' ').unwrap_or((rest.trim(), ""));
    Some(match verb.to_ascii_lowercase().as_str() {
        "w" | "msg" | "whisper" | "t" | "tell" if !name.is_empty() && !tail.trim().is_empty() => Command::Whisper(name, tail.trim()),
        "add" | "friend" if !name.is_empty() => Command::Add(name),
        "del" | "remove" | "unfriend" if !name.is_empty() => Command::Remove(name),
        "tp" | "teleport" if !name.is_empty() => Command::Teleport(name),
        "ignore" | "block" if !name.is_empty() => Command::Ignore(name),
        "unignore" | "unblock" if !name.is_empty() => Command::Unignore(name),
        "admin" if name.is_empty() => Command::Admin,
        "dps" => Command::Dps,
        "c" | "cc" | "clanchat" if !rest.trim().is_empty() => Command::ClanSay(rest.trim()),
        "clan" | "guild" => {
            let (sub, arg) = rest.trim().split_once(' ').unwrap_or((rest.trim(), ""));
            Command::Clan(sub, arg.trim())
        }
        _ => Command::Unknown,
    })
}

// ---- Friends --------------------------------------------------------------------------------

pub const S_FRIENDS: u8 = 10;
/// The most friends one account keeps.
pub const FRIENDS_MAX: usize = 50;

/// Where a friend is: offline, on your world, or on another world (named).
pub const FRIEND_OFF: u8 = 0;
pub const FRIEND_HERE: u8 = 1;
pub const FRIEND_AWAY: u8 = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Friend {
    pub name: String,
    pub state: u8,
    pub world: String,
}

/// `S_FRIENDS, count, then each: state, name length, name, world length, world`.
pub fn encode_friends(list: &[Friend]) -> Vec<u8> {
    let mut out = vec![S_FRIENDS, list.len().min(FRIENDS_MAX) as u8];
    for f in list.iter().take(FRIENDS_MAX) {
        out.push(f.state);
        for s in [cut(&f.name, 32), cut(&f.world, 48)] {
            out.push(s.len() as u8);
            out.extend_from_slice(s.as_bytes());
        }
    }
    out
}

pub fn decode_friends(b: &[u8]) -> Option<Vec<Friend>> {
    if b.len() < 2 || b[0] != S_FRIENDS {
        return None;
    }
    let mut at = 2;
    let text = |at: &mut usize| -> Option<String> {
        let n = *b.get(*at)? as usize;
        let s = b.get(*at + 1..*at + 1 + n)?;
        *at += 1 + n;
        Some(String::from_utf8_lossy(s).into_owned())
    };
    let mut out = Vec::new();
    for _ in 0..b[1] {
        let state = *b.get(at)?;
        at += 1;
        let name = text(&mut at)?;
        let world = text(&mut at)?;
        out.push(Friend { name, state, world });
    }
    Some(out)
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
        let line = encode_line(KIND_WORLD, 3, 17, "Austin", "hello");
        assert_eq!(decode_line(&line), Some(Said { kind: KIND_WORLD, class: 3, id: 17, name: "Austin".into(), text: "hello".into() }));
    }

    #[test]
    fn commands() {
        assert_eq!(command("hello /w"), None);
        assert_eq!(command("/w Bob  hi there"), Some(Command::Whisper("Bob", "hi there")));
        assert_eq!(command("/W Bob"), Some(Command::Unknown));
        assert_eq!(command("/add  Bob"), Some(Command::Add("Bob")));
        assert_eq!(command("/del Bob"), Some(Command::Remove("Bob")));
        assert_eq!(command("/dance"), Some(Command::Unknown));
        assert_eq!(command("/ADMIN"), Some(Command::Admin));
        assert_eq!(command("/admin x"), Some(Command::Unknown));
        assert_eq!(command("/c  hello all"), Some(Command::ClanSay("hello all")));
        assert_eq!(command("/c"), Some(Command::Unknown));
        assert_eq!(command("/clan create  Iron Wolves"), Some(Command::Clan("create", "Iron Wolves")));
        assert_eq!(command("/clan"), Some(Command::Clan("", "")));
    }

    #[test]
    fn friends_round_trip() {
        let list = vec![Friend { name: "Bob".into(), state: FRIEND_AWAY, world: "World 2".into() }, Friend { name: "Cy".into(), state: FRIEND_OFF, world: String::new() }];
        assert_eq!(decode_friends(&encode_friends(&list)), Some(list));
    }
}

// ---- Ignore list and names -------------------------------------------------------------------

/// The account's ignore list, encoded like the friends list (state and world unused).
pub const S_IGNORES: u8 = 11;
/// The most names one account ignores.
pub const IGNORE_MAX: usize = 100;

pub fn encode_ignores(names: &[String]) -> Vec<u8> {
    let list: Vec<Friend> = names.iter().take(IGNORE_MAX.min(255)).map(|n| Friend { name: n.clone(), state: FRIEND_OFF, world: String::new() }).collect();
    let mut out = vec![S_IGNORES, list.len() as u8];
    for f in &list {
        out.push(f.state);
        for s in [cut(&f.name, 32), ""] {
            out.push(s.len() as u8);
            out.extend_from_slice(s.as_bytes());
        }
    }
    out
}

pub fn decode_ignores(b: &[u8]) -> Option<Vec<String>> {
    if b.first() != Some(&S_IGNORES) {
        return None;
    }
    let mut f = b.to_vec();
    f[0] = S_FRIENDS;
    Some(decode_friends(&f)?.into_iter().map(|f| f.name).collect())
}

/// The names of the characters on this world, by entity id: shown when the mouse is over
/// one, and how the client knows which characters are friends.
pub const S_NAMES: u8 = 12;

/// `S_NAMES, count (u16), then each: id (u16), name length, name`.
pub fn encode_names(names: &[(u16, String)]) -> Vec<u8> {
    let n = names.len().min(u16::MAX as usize);
    let mut out = vec![S_NAMES];
    out.extend_from_slice(&(n as u16).to_le_bytes());
    for (id, name) in names.iter().take(n) {
        let name = cut(name, 32);
        out.extend_from_slice(&id.to_le_bytes());
        out.push(name.len() as u8);
        out.extend_from_slice(name.as_bytes());
    }
    out
}

pub fn decode_names(b: &[u8]) -> Option<Vec<(u16, String)>> {
    if b.len() < 3 || b[0] != S_NAMES {
        return None;
    }
    let n = u16::from_le_bytes([b[1], b[2]]) as usize;
    let mut at = 3;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let id = u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]);
        let len = *b.get(at + 2)? as usize;
        let name = String::from_utf8_lossy(b.get(at + 3..at + 3 + len)?).into_owned();
        at += 3 + len;
        out.push((id, name));
    }
    Some(out)
}

/// The players on this world, by entity id: the title each wears (`lw_shared::feat::title`'s
/// number, 0 for none) and its character mode (bit 0 softcore, bit 1 converted from
/// permadeath). Everyone online is listed. Sent when it changes.
pub const S_TITLES: u8 = 0x28;

/// `S_TITLES, count (u16), then each: id (u16), title (u8), mode (u8)`.
pub fn encode_titles(titles: &[(u16, u8, u8)]) -> Vec<u8> {
    let n = titles.len().min(u16::MAX as usize);
    let mut out = vec![S_TITLES];
    out.extend_from_slice(&(n as u16).to_le_bytes());
    for (id, t, m) in titles.iter().take(n) {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&[*t, *m]);
    }
    out
}

pub fn decode_titles(b: &[u8]) -> Option<Vec<(u16, u8, u8)>> {
    if b.len() < 3 || b[0] != S_TITLES {
        return None;
    }
    let n = u16::from_le_bytes([b[1], b[2]]) as usize;
    let body = b.get(3..3 + n * 4)?;
    Some(body.chunks(4).map(|e| (u16::from_le_bytes([e[0], e[1]]), e[2], e[3])).collect())
}

/// Your friends and clan members out in the realm you are in, wherever they are in it, so
/// the minimap can show them even out of view; a click on one teleports you there (`/tp`).
/// Also how long until you may teleport again: one 10 s cooldown after any map teleport.
/// Sent about once a second when it changes; an empty list when you are not out in a realm.
pub const S_MATES: u8 = 0x29;

/// A friend or clan member on the minimap: entity id, the tile they stand on (whole tiles in a
/// u16 that wraps every 65,536, read back as the one nearest your own tile with `near_tile`, so
/// a realm of any size works), and bit 0 friend, bit 1 clan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mate {
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub flags: u8,
}

/// A kernel position (4,096 units a tile) as the whole tile it is on, as `Mate` sends it.
pub const fn mate_tile(v: i32) -> u16 {
    (v >> 12) as u16
}

/// A `Mate` tile read back as the one nearest the receiver's own tile.
pub const fn near_tile(w: u16, my_tile: i32) -> i32 {
    my_tile + w.wrapping_sub(my_tile as u16) as i16 as i32
}

pub const MATE_FRIEND: u8 = 1;
pub const MATE_CLAN: u8 = 2;

/// `S_MATES, seconds until you may teleport (u8), the waystones of your realm you have reached
/// (u64, bit i the realm's i-th; since protocol 103), count (u8), then each: id (u16), x (u16),
/// y (u16), flags (u8)`. At most 255 are listed.
pub fn encode_mates(wait: u8, reached: u64, mates: &[Mate]) -> Vec<u8> {
    let n = mates.len().min(u8::MAX as usize);
    let mut out = Vec::with_capacity(11 + n * 7);
    out.extend_from_slice(&[S_MATES, wait]);
    out.extend_from_slice(&reached.to_le_bytes());
    out.push(n as u8);
    for m in mates.iter().take(n) {
        out.extend_from_slice(&m.id.to_le_bytes());
        out.extend_from_slice(&m.x.to_le_bytes());
        out.extend_from_slice(&m.y.to_le_bytes());
        out.push(m.flags);
    }
    out
}

pub fn decode_mates(b: &[u8]) -> Option<(u8, u64, Vec<Mate>)> {
    if b.len() < 11 || b[0] != S_MATES {
        return None;
    }
    let reached = u64::from_le_bytes(b[2..10].try_into().ok()?);
    let n = b[10] as usize;
    let body = b.get(11..11 + n * 7)?;
    let le = |e: &[u8], i: usize| u16::from_le_bytes([e[i], e[i + 1]]);
    Some((b[1], reached, body.chunks(7).map(|e| Mate { id: le(e, 0), x: le(e, 2), y: le(e, 4), flags: e[6] }).collect()))
}

#[cfg(test)]
mod names_tests {
    use super::*;

    #[test]
    fn names_and_ignores_round_trip() {
        let v = vec![(3u16, "Austin".to_string()), (400, "Brakka".to_string())];
        assert_eq!(decode_names(&encode_names(&v)), Some(v));
        let t = vec![(3u16, 7u8, 0u8), (400, 250, 3)];
        assert_eq!(decode_titles(&encode_titles(&t)), Some(t));
        let m = vec![Mate { id: 3, x: 0, y: 65535, flags: MATE_FRIEND }, Mate { id: 400, x: 1234, y: 77, flags: MATE_FRIEND | MATE_CLAN }];
        assert_eq!(decode_mates(&encode_mates(7, 0x8000_0000_0000_0005, &m)), Some((7, 0x8000_0000_0000_0005, m)));
        assert_eq!(decode_mates(&encode_mates(0, 0, &[])), Some((0, 0, Vec::new())));
        // Tiles wrap every 65,536 and read back nearest the receiver, either way.
        for (me, them) in [(10, 3000), (3000, 10), (65_530, 65_545), (-20, 15)] {
            assert_eq!(near_tile(mate_tile(them * 4096 + 77), me), them);
        }
        assert_eq!(decode_mates(&encode_mates(0, 1, &[Mate { id: 1, x: 2, y: 3, flags: 1 }])[..17]), None, "a cut message is refused");
        let i = vec!["Rude".to_string(), "Spammer".to_string()];
        assert_eq!(decode_ignores(&encode_ignores(&i)), Some(i));
        assert_eq!(command("/ignore Bob"), Some(Command::Ignore("Bob")));
    }
}

// ---- Clans ----------------------------------------------------------------------------------

/// Your clan: its name, your rank, its members and where they are, and the clans that have
/// invited you. Sent when any of it changes.
pub const S_CLAN: u8 = 13;
/// The most members one clan has.
pub const CLAN_MAX: usize = 50;
/// A clan's name: letters, digits and single spaces, this many characters.
pub const CLAN_NAME_MIN: usize = 3;
pub const CLAN_NAME_MAX: usize = 20;
/// Ranks, lowest first. Officers invite and remove members; the leader also promotes,
/// demotes, hands the clan on and disbands it.
pub const RANK_MEMBER: u8 = 0;
pub const RANK_OFFICER: u8 = 1;
pub const RANK_LEADER: u8 = 2;
pub const RANK_NAMES: [&str; 3] = ["Member", "Officer", "Leader"];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClanView {
    /// Empty when you are in no clan.
    pub name: String,
    pub rank: u8,
    /// Each member: their rank, and where they are (`FRIEND_*`, world).
    pub members: Vec<(Friend, u8)>,
    /// Clans that have invited you.
    pub invites: Vec<String>,
}

/// Is `name` a fair clan name? Letters, digits and single spaces, no space at either end.
pub fn clan_name_ok(name: &str) -> bool {
    (CLAN_NAME_MIN..=CLAN_NAME_MAX).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b' ') && !name.starts_with(' ') && !name.ends_with(' ') && !name.contains("  ")
}

impl ClanView {
    /// `S_CLAN, name, rank, member count, each (rank, state, name, world), invite count, each name`.
    pub fn encode(&self) -> Vec<u8> {
        let text = |out: &mut Vec<u8>, s: &str, max: usize| {
            let s = cut(s, max);
            out.push(s.len() as u8);
            out.extend_from_slice(s.as_bytes());
        };
        let mut out = vec![S_CLAN];
        text(&mut out, &self.name, 32);
        out.push(self.rank);
        out.push(self.members.len().min(CLAN_MAX) as u8);
        for (f, rank) in self.members.iter().take(CLAN_MAX) {
            out.push(*rank);
            out.push(f.state);
            text(&mut out, &f.name, 32);
            text(&mut out, &f.world, 48);
        }
        out.push(self.invites.len().min(20) as u8);
        for i in self.invites.iter().take(20) {
            text(&mut out, i, 32);
        }
        out
    }

    pub fn decode(b: &[u8]) -> Option<ClanView> {
        if b.first() != Some(&S_CLAN) {
            return None;
        }
        let mut at = 1;
        let byte = |at: &mut usize| -> Option<u8> {
            *at += 1;
            b.get(*at - 1).copied()
        };
        let text = |at: &mut usize| -> Option<String> {
            let n = *b.get(*at)? as usize;
            let s = b.get(*at + 1..*at + 1 + n)?;
            *at += 1 + n;
            Some(String::from_utf8_lossy(s).into_owned())
        };
        let mut v = ClanView { name: text(&mut at)?, rank: byte(&mut at)?, ..ClanView::default() };
        for _ in 0..byte(&mut at)? {
            let rank = byte(&mut at)?;
            let state = byte(&mut at)?;
            let name = text(&mut at)?;
            let world = text(&mut at)?;
            v.members.push((Friend { name, state, world }, rank));
        }
        for _ in 0..byte(&mut at)? {
            v.invites.push(text(&mut at)?);
        }
        Some(v)
    }
}

#[cfg(test)]
mod clan_tests {
    use super::*;

    #[test]
    fn clan_round_trip_and_names() {
        let v = ClanView {
            name: "Iron Wolves".into(),
            rank: RANK_OFFICER,
            members: vec![(Friend { name: "Austin".into(), state: FRIEND_HERE, world: "US North East 1".into() }, RANK_LEADER), (Friend { name: "Bob".into(), state: FRIEND_OFF, world: String::new() }, RANK_MEMBER)],
            invites: vec!["Night Owls".into()],
        };
        assert_eq!(ClanView::decode(&v.encode()), Some(v));
        assert_eq!(ClanView::decode(&ClanView::default().encode()), Some(ClanView::default()));
        assert!(clan_name_ok("Iron Wolves") && clan_name_ok("abc"));
        assert!(!clan_name_ok("ab") && !clan_name_ok(" Iron") && !clan_name_ok("Iron  Wolves") && !clan_name_ok("Iron-Wolves") && !clan_name_ok(&"x".repeat(21)));
    }
}
