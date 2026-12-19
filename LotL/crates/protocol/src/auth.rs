//! Accounts on the wire: password hashing (SHA-256, HMAC, PBKDF2, written out here because
//! the game uses no downloaded libraries) and the login, character and world-list messages.
//!
//! The password itself never leaves the client. The client sends a *login key*,
//! `SHA-256("lotl-login:" + lowercase username + ":" + password)`, so the same password typed
//! for two accounts gives two keys, and a key seen on the wire is useless on any other site.
//! The server never stores the key either: it stores `PBKDF2-HMAC-SHA256(key, salt, ITERATIONS)`
//! with a random salt per account. There is no TLS yet, so a key read off the network would let
//! someone sign in to that one account: run the server on a network you trust until there is.

/// SHA-256 (FIPS 180-4).
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finish()
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Clone)]
pub struct Sha256 {
    state: [u32; 8],
    block: [u8; 64],
    fill: usize,
    total: u64,
}

impl Sha256 {
    pub fn new() -> Self {
        Sha256 { state: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], block: [0; 64], fill: 0, total: 0 }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total += data.len() as u64;
        while !data.is_empty() {
            let take = (64 - self.fill).min(data.len());
            self.block[self.fill..self.fill + take].copy_from_slice(&data[..take]);
            self.fill += take;
            data = &data[take..];
            if self.fill == 64 {
                let block = self.block;
                self.compress(&block);
                self.fill = 0;
            }
        }
    }

    pub fn finish(mut self) -> [u8; 32] {
        let bits = self.total * 8;
        self.update(&[0x80]);
        while self.fill != 56 {
            self.update(&[0]);
        }
        self.update(&bits.to_be_bytes());
        let mut out = [0u8; 32];
        for (i, v) in self.state.iter().enumerate() {
            out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([block[i * 4], block[i * 4 + 1], block[i * 4 + 2], block[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            (h, g, f, e, d, c, b, a) = (g, f, e, d.wrapping_add(t1), c, b, a, t1.wrapping_add(t2));
        }
        for (s, v) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *s = s.wrapping_add(v);
        }
    }
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

/// HMAC-SHA256 with the key's inner and outer states prepared once, for PBKDF2's many rounds.
struct Hmac {
    inner: Sha256,
    outer: Sha256,
}

impl Hmac {
    fn new(key: &[u8]) -> Self {
        let mut k = [0u8; 64];
        if key.len() > 64 {
            k[..32].copy_from_slice(&sha256(key));
        } else {
            k[..key.len()].copy_from_slice(key);
        }
        let (mut inner, mut outer) = (Sha256::new(), Sha256::new());
        inner.update(&k.map(|b| b ^ 0x36));
        outer.update(&k.map(|b| b ^ 0x5c));
        Hmac { inner, outer }
    }

    fn mac(&self, parts: &[&[u8]]) -> [u8; 32] {
        let mut i = self.inner.clone();
        for p in parts {
            i.update(p);
        }
        let mut o = self.outer.clone();
        o.update(&i.finish());
        o.finish()
    }
}

pub fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    Hmac::new(key).mac(&[data])
}

/// PBKDF2-HMAC-SHA256, one 32-byte block (RFC 8018).
pub fn pbkdf2(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let prf = Hmac::new(password);
    let mut u = prf.mac(&[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..iterations.max(1) {
        u = prf.mac(&[&u]);
        for (o, x) in out.iter_mut().zip(u) {
            *o ^= x;
        }
    }
    out
}

/// How many PBKDF2 rounds a stored password gets. Saved beside each hash, so raising it later
/// only affects accounts made (or passwords changed) afterwards.
pub const ITERATIONS: u32 = 12_000;

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0).then_some(())?;
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

/// What the client sends instead of the password. See the top of this file.
pub fn login_key(username: &str, password: &str) -> [u8; 32] {
    sha256(format!("lotl-login:{}:{}", username.to_ascii_lowercase(), password).as_bytes())
}

/// `valid_name` in words, for the create-account screen (NPE-05: one rule, one text).
pub const NAME_RULE: &str = "3-16 letters, digits, _ or -, starting with a letter";

/// Usernames and character names: 3 to 16 letters, digits, `_` or `-`, starting with a letter.
pub fn valid_name(name: &str) -> bool {
    (3..=16).contains(&name.len()) && name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub const MIN_PASSWORD: usize = 6;
pub const MAX_PASSWORD: usize = 64;

// ---- Messages ----------------------------------------------------------------------------------

/// `C_LOGIN, protocol, mode, username length, username, key[32]`.
pub const C_LOGIN: u8 = 20;
/// `C_PLAY, mode, class, name`: enter the world as one of your characters on this world.
/// A new character (`PLAY_NEW`) takes the account's name; the name sent is ignored.
pub const C_PLAY: u8 = 21;
/// `C_DELETE, class, name`: delete one of your characters on this world.
pub const C_DELETE: u8 = 22;

pub const LOGIN_SIGN_IN: u8 = 0;
pub const LOGIN_CREATE: u8 = 1;
/// Sign in, creating the account if the name is free. For bots and automatic tests.
pub const LOGIN_ANY: u8 = 2;

pub const PLAY_EXISTING: u8 = 0;
pub const PLAY_NEW: u8 = 1;
/// Play the character, creating it first if it does not exist. For bots and automatic tests.
pub const PLAY_ANY: u8 = 2;
/// A new character in softcore: `PLAY_NEW`, but death is not for good (`World::fall_soft`),
/// drops are far rarer and experience is halved.
pub const PLAY_NEW_SOFT: u8 = 3;

/// The answer to a login, a failed play or a delete:
/// `S_ACCOUNT, result`, and when signed in, the account and this world's roster (see `Roster`).
pub const S_ACCOUNT: u8 = 20;

pub const ACC_OK: u8 = 0;
pub const ACC_WRONG: u8 = 1;
pub const ACC_TAKEN: u8 = 2;
pub const ACC_BAD_NAME: u8 = 3;
pub const ACC_LOCKED: u8 = 4;
pub const ACC_VERSION: u8 = 5;
pub const ACC_CHAR_TAKEN: u8 = 6;
pub const ACC_SLOTS: u8 = 7;
pub const ACC_CHAR_BAD_NAME: u8 = 8;
pub const ACC_NO_CHAR: u8 = 9;
pub const ACC_BUSY: u8 = 10;
pub const ACC_DELETED: u8 = 11;
pub const ACC_ONLINE: u8 = 12;
/// The account is banned from this server.
pub const ACC_BANNED: u8 = 13;
/// The account's characters are in play on another world (log out there first).
pub const ACC_ELSEWHERE: u8 = 14;

/// Characters an account may have (the same ones on every world).
pub const SLOTS: usize = 8;

pub fn account_message(code: u8) -> &'static str {
    match code {
        ACC_OK => "",
        ACC_WRONG => "Wrong username or password.",
        ACC_TAKEN => "That username is taken.",
        ACC_BAD_NAME => "Usernames are 3 to 16 letters, digits, _ or -, starting with a letter.",
        ACC_LOCKED => "Too many wrong passwords. Wait a minute and try again.",
        ACC_VERSION => "A new version of LotL is out. Close the game and open the LotL Launcher to update.",
        ACC_CHAR_TAKEN => "You already have a character of that class.",
        ACC_SLOTS => "No free character slot.",
        ACC_CHAR_BAD_NAME => "Names are 3 to 16 letters, digits, _ or -, starting with a letter.",
        ACC_NO_CHAR => "That character is not on this account.",
        ACC_BUSY => "The server is busy. Try again in a moment.",
        ACC_DELETED => "Character deleted.",
        ACC_ONLINE => "That character is still in the world.",
        ACC_BANNED => "This account is banned.",
        ACC_ELSEWHERE => "Your characters are still in play on another world. Log out there first.",
        _ => "The server refused.",
    }
}

/// Which build this is: the commit a release was built from (`LOTL_BUILD`, set by the release
/// workflow), or empty for a build made by hand. A released server lets in only clients of its
/// own build, so a player on an old client is told to update instead of playing out of step.
pub const BUILD: &str = match option_env!("LOTL_BUILD") {
    Some(b) => b,
    None => "",
};

pub fn encode_login(out: &mut Vec<u8>, mode: u8, user: &str, key: &[u8; 32]) {
    encode_login_as(out, mode, user, key, BUILD)
}

/// A login naming `build` (the dev client sends `DEV_BUILD`).
pub fn encode_login_as(out: &mut Vec<u8>, mode: u8, user: &str, key: &[u8; 32], build: &str) {
    let user = &user.as_bytes()[..user.len().min(32)];
    out.extend_from_slice(&[C_LOGIN, crate::PROTOCOL, mode, user.len() as u8]);
    out.extend_from_slice(user);
    out.extend_from_slice(key);
    let build = &build.as_bytes()[..build.len().min(64)];
    out.push(build.len() as u8);
    out.extend_from_slice(build);
}

/// The build a `C_LOGIN` came from (empty if it does not say: a hand-made or older client).
pub fn login_build(b: &[u8]) -> &str {
    let at = 4 + b.get(3).copied().unwrap_or(0) as usize + 32;
    let n = b.get(at).copied().unwrap_or(0) as usize;
    b.get(at + 1..at + 1 + n).and_then(|s| std::str::from_utf8(s).ok()).unwrap_or("")
}

/// Whether a server of build `server` lets in a client of build `client`: a released server
/// only its own build; a hand-made one (testing) anything.
/// What the dev client (`lotl-dev`) sends as its build: it never plays, so the server lets it
/// sign in whatever build it runs, and only for `C_DEV`.
pub const DEV_BUILD: &str = "dev";

pub fn build_ok(server: &str, client: &str) -> bool {
    server.is_empty() || server == client
}

/// `(mode, username, key)` from a `C_LOGIN` whose protocol byte was already checked.
pub fn decode_login(b: &[u8]) -> Option<(u8, String, [u8; 32])> {
    let n = *b.get(3)? as usize;
    let user = std::str::from_utf8(b.get(4..4 + n)?).ok()?.to_string();
    let key = b.get(4 + n..4 + n + 32)?.try_into().ok()?;
    Some((b[2], user, key))
}

pub fn encode_play(out: &mut Vec<u8>, mode: u8, class: u8, name: &str) {
    out.extend_from_slice(&[C_PLAY, mode, class]);
    out.extend_from_slice(&name.as_bytes()[..name.len().min(16)]);
}

pub fn encode_delete(out: &mut Vec<u8>, class: u8, name: &str) {
    out.extend_from_slice(&[C_DELETE, class]);
    out.extend_from_slice(&name.as_bytes()[..name.len().min(16)]);
}

/// One world in the list a server hands out after login.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WorldEntry {
    /// The heading the world is listed under (folds open and shut on the world screen).
    pub group: String,
    pub name: String,
    /// `host:port`, or `:port` for "the same host as the login server".
    pub address: String,
    pub note: String,
}

/// One of the account's characters on this world.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharEntry {
    pub name: String,
    pub class: u8,
    pub level: u8,
    /// What it holds in its weapon slot, for the picture on its card.
    pub weapon: u64,
    pub gold: u32,
    /// Its mode: bit 0 softcore, bit 1 converted from permadeath.
    pub mode: u8,
    /// Protocol 139 (UX-124): everything it wears, as worn (weapon, ability, armour, ring,
    /// rarity and enchantments kept), for the gear row and tooltips on its card. Sent in a
    /// block after the Graveyard, so a roster without it still reads (all zero).
    pub gear: [u64; 4],
}

/// A character of the account that died for good (a permadeath at the highest level): one
/// line of the Graveyard.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FallenEntry {
    pub class: u8,
    pub level: u8,
    /// Prestige picks and elixirs it had.
    pub prestige: u8,
    pub elixirs: u16,
    pub kills: u32,
    /// Unix seconds.
    pub when: i64,
    /// Where it fell, in words.
    pub place: String,
}

/// Everything after `S_ACCOUNT, result` when signed in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roster {
    /// The account's name as it was typed when it was made.
    pub account: String,
    /// Which entry of `worlds` this server is, or `u8::MAX` if it is not listed.
    pub here: u8,
    pub worlds: Vec<WorldEntry>,
    pub chars: Vec<CharEntry>,
    pub slots: u8,
    /// The account's Graveyard, newest first (an older server sends none).
    pub fallen: Vec<FallenEntry>,
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    let b = &s.as_bytes()[..s.len().min(255)];
    out.push(b.len() as u8);
    out.extend_from_slice(b);
}

fn get_str(b: &[u8], at: &mut usize) -> Option<String> {
    let n = *b.get(*at)? as usize;
    let s = String::from_utf8_lossy(b.get(*at + 1..*at + 1 + n)?).into_owned();
    *at += 1 + n;
    Some(s)
}

impl Roster {
    pub fn encode(&self, out: &mut Vec<u8>) {
        put_str(out, &self.account);
        out.push(self.here);
        out.push(self.worlds.len().min(255) as u8);
        for w in self.worlds.iter().take(255) {
            for s in [&w.group, &w.name, &w.address, &w.note] {
                put_str(out, s);
            }
        }
        out.push(self.slots);
        out.push(self.chars.len().min(255) as u8);
        for c in self.chars.iter().take(255) {
            out.extend_from_slice(&[c.class, c.level]);
            out.extend_from_slice(&c.weapon.to_le_bytes());
            out.extend_from_slice(&c.gold.to_le_bytes());
            out.push(c.mode);
            put_str(out, &c.name);
        }
        out.push(self.fallen.len().min(255) as u8);
        for f in self.fallen.iter().take(255) {
            out.extend_from_slice(&[f.class, f.level, f.prestige]);
            out.extend_from_slice(&f.elixirs.to_le_bytes());
            out.extend_from_slice(&f.kills.to_le_bytes());
            out.extend_from_slice(&f.when.to_le_bytes());
            put_str(out, &f.place);
        }
        // Protocol 139: each character's worn gear, in roster order.
        out.push(self.chars.len().min(255) as u8);
        for c in self.chars.iter().take(255) {
            for g in c.gear {
                out.extend_from_slice(&g.to_le_bytes());
            }
        }
    }

    pub fn decode(b: &[u8]) -> Option<Roster> {
        let mut at = 0;
        let mut r = Roster { account: get_str(b, &mut at)?, here: *b.get(at)?, ..Roster::default() };
        let n = *b.get(at + 1)? as usize;
        at += 2;
        for _ in 0..n {
            r.worlds.push(WorldEntry { group: get_str(b, &mut at)?, name: get_str(b, &mut at)?, address: get_str(b, &mut at)?, note: get_str(b, &mut at)? });
        }
        r.slots = *b.get(at)?;
        let n = *b.get(at + 1)? as usize;
        at += 2;
        for _ in 0..n {
            let f = b.get(at..at + 15)?;
            at += 15;
            r.chars.push(CharEntry { class: f[0], level: f[1], weapon: u64::from_le_bytes(f[2..10].try_into().ok()?), gold: u32::from_le_bytes([f[10], f[11], f[12], f[13]]), mode: f[14], name: get_str(b, &mut at)?, ..CharEntry::default() });
        }
        let n = b.get(at).copied().unwrap_or(0) as usize;
        at += 1;
        for _ in 0..n {
            let f = b.get(at..at + 17)?;
            at += 17;
            r.fallen.push(FallenEntry {
                class: f[0],
                level: f[1],
                prestige: f[2],
                elixirs: u16::from_le_bytes([f[3], f[4]]),
                kills: u32::from_le_bytes(f[5..9].try_into().ok()?),
                when: i64::from_le_bytes(f[9..17].try_into().ok()?),
                place: get_str(b, &mut at)?,
            });
        }
        // Protocol 139: worn gear per character, when the block is there.
        let n = b.get(at).copied().unwrap_or(0) as usize;
        at += 1;
        for k in 0..n.min(r.chars.len()) {
            let Some(f) = b.get(at..at + 32) else { break };
            at += 32;
            for (s, g) in r.chars[k].gear.iter_mut().enumerate() {
                *g = u64::from_le_bytes(f[s * 8..s * 8 + 8].try_into().ok()?);
            }
        }
        Some(r)
    }
}

/// Where to reach a listed world: `:port` takes the host of the server the player signed in to.
pub fn world_address(listed: &str, login_server: &str) -> String {
    match listed.strip_prefix(':') {
        Some(port) => {
            let host = login_server.rsplit_once(':').map_or(login_server, |(h, _)| h);
            format!("{host}:{port}")
        }
        None if listed.is_empty() => login_server.to_string(),
        None => listed.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_published_vectors() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(hex(&sha256(long)), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
        // RFC 4231 test case 2.
        assert_eq!(hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        // PBKDF2-HMAC-SHA256 vectors (RFC 7914 section 11 and the widely used c=4096 vector).
        assert_eq!(hex(&pbkdf2(b"password", b"salt", 1)), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
        assert_eq!(hex(&pbkdf2(b"password", b"salt", 4096)), "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a");
        assert_eq!(unhex(&hex(&[0, 1, 254, 255])), Some(vec![0, 1, 254, 255]));
    }

    #[test]
    fn login_and_roster_round_trip() {
        let key = login_key("Austin", "hunter22");
        assert_eq!(key, login_key("austin", "hunter22"));
        assert_ne!(key, login_key("austin", "hunter23"));
        let mut b = Vec::new();
        encode_login(&mut b, LOGIN_CREATE, "Austin", &key);
        assert_eq!(decode_login(&b), Some((LOGIN_CREATE, "Austin".to_string(), key)));
        assert_eq!(login_build(&b), BUILD);
        assert_eq!(login_build(&b[..b.len() - 1 - BUILD.len()]), "");
        assert!(build_ok("", "") && build_ok("", "abc") && build_ok("abc", "abc"));
        assert!(!build_ok("abc", "") && !build_ok("abc", "abd"));
        let r = Roster {
            account: "Austin".into(),
            here: 1,
            worlds: vec![WorldEntry { group: "Main".into(), name: "World 1".into(), address: ":7777".into(), note: "".into() }, WorldEntry { group: "Main".into(), name: "World 2".into(), address: "10.0.0.2:7778".into(), note: "quiet".into() }],
            chars: vec![CharEntry { name: "Austin".into(), class: 2, level: 14, weapon: 18, gold: 4000, mode: 3, gear: [18, 7, 0, 99] }],
            slots: SLOTS as u8,
            fallen: vec![FallenEntry { class: 1, level: 20, prestige: 3, elixirs: 12, kills: 4321, when: 1_797_000_000, place: "Realm 1".into() }],
        };
        let mut b = Vec::new();
        r.encode(&mut b);
        assert_eq!(Roster::decode(&b), Some(r));
        assert_eq!(world_address(":7778", "192.168.1.5:7777"), "192.168.1.5:7778");
        assert_eq!(world_address("", "h:1"), "h:1");
        assert!(valid_name("Austin_2") && !valid_name("2fast") && !valid_name("ab") && !valid_name("bad name"));
    }
}
