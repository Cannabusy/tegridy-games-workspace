//! The dev client (`lotl-dev`): an admin's live control of a running world.
//!
//! The dev client signs in like the game (`C_LOGIN`) but never picks a character. Its
//! requests (`C_DEV`) go to the kernel thread, which checks the account is on the admin list
//! (`admins.txt`) before anything happens and answers with the world as it is now (`S_DEV`).
//! Anyone else gets no answer at all. The dev client asks again about once a second, so what
//! it shows is live.
//!
//! What it changes (knobs, boosts, projectile and enemy edits: `lw_shared::tune`,
//! `lw_shared::live`) goes to every player at once as `S_LIVE`, the same text the server
//! saves in `tuning.cfg`.

/// `C_DEV, op, a (u16), b (i32), text`.
pub const C_DEV: u8 = 0x40;
/// `S_DEV`: see `DevState::encode`.
pub const S_DEV: u8 = 0x40;
/// `S_LIVE, text`: the live tuning and content edits (`lw_shared::live::Live::to_text`).
pub const S_LIVE: u8 = 0x41;
pub const DEV_HEAD: usize = 8;

/// Send the state again (nothing else).
pub const DV_STATE: u8 = 1;
/// Set knob `a` to `b`.
pub const DV_KNOB: u8 = 2;
/// Boost `a` to `b` percent for `text` minutes (0 or `b` = 100: stop it).
pub const DV_BOOST: u8 = 3;
/// A projectile or enemy edit: `text` is `key=value`.
pub const DV_EDIT: u8 = 4;
/// Put back to the pack or the defaults: `text` is `shot.<id>`, `enemy.<id>`, `tab.<n>`
/// (one tab of knobs), `classes` or `all`.
pub const DV_RESET: u8 = 5;
/// A moderation request: `a` is the target character, `b` the argument, and the admin op
/// (`lw_protocol::admin::AD_*`) is the first byte of `text`, the rest its text.
pub const DV_ADMIN: u8 = 6;
/// A realm: `a` the realm, `b` one of `RA_*`.
pub const DV_REALM: u8 = 7;
/// Open dungeon kind `a` beside character `b`.
pub const DV_DUNGEON: u8 = 8;
/// Spawn enemy kind `a` beside character `b`, at the tier written in `text` (protocol 89).
pub const DV_SPAWN: u8 = 9;

/// The dev op's name, for the admin log (OPS-04).
pub fn op_name(op: u8) -> &'static str {
    const NAMES: [&str; 10] = ["unknown", "state", "knob", "boost", "edit", "reset", "admin", "realm", "dungeon", "spawn"];
    NAMES.get(op as usize).copied().unwrap_or("unknown")
}

pub const RA_OPEN: i32 = 1;
pub const RA_CLOSE: i32 = 2;
pub const RA_COLLAPSE: i32 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct DevReq {
    pub op: u8,
    pub a: u16,
    pub b: i32,
    pub text: String,
}

impl DevReq {
    pub fn new(op: u8, a: u16, b: i32, text: &str) -> DevReq {
        DevReq { op, a, b, text: text.to_string() }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![C_DEV, self.op];
        out.extend_from_slice(&self.a.to_le_bytes());
        out.extend_from_slice(&self.b.to_le_bytes());
        out.extend_from_slice(self.text.as_bytes());
        out
    }

    pub fn decode(b: &[u8]) -> Option<DevReq> {
        if b.len() < DEV_HEAD || b[0] != C_DEV {
            return None;
        }
        let text: String = String::from_utf8_lossy(&b[DEV_HEAD..]).chars().filter(|c| !c.is_control()).collect();
        Some(DevReq { op: b[1], a: u16::from_le_bytes([b[2], b[3]]), b: i32::from_le_bytes([b[4], b[5], b[6], b[7]]), text })
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct DevPlayer {
    pub ch: u16,
    pub class: u8,
    pub level: u16,
    pub muted: bool,
    pub name: String,
    pub account: String,
    pub place: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct DevRealm {
    pub up: bool,
    pub open: bool,
    pub players: u16,
    pub elites: u16,
    /// Seconds until it closes (0: not closing), or until it may open again after an Abyss.
    pub closing: u32,
    pub shut: u32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct DevDungeon {
    pub kind: u8,
    pub players: u16,
    pub secs_left: u32,
}

/// What the dev client shows: the world now.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct DevState {
    pub world: String,
    pub uptime: u32,
    pub tick_ms_x100: u32,
    pub load_pct: u16,
    pub players: u16,
    pub residents: u16,
    pub content_hash: u64,
    /// The answer to the last request, if it has one.
    pub note: String,
    pub realms: Vec<DevRealm>,
    pub dungeons: Vec<DevDungeon>,
    pub online: Vec<DevPlayer>,
    /// `Live::to_text`: knobs, boosts and edits.
    pub live: String,
}

struct W<'a>(&'a mut Vec<u8>);

impl W<'_> {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn s(&mut self, v: &str) {
        let b = &v.as_bytes()[..v.len().min(u16::MAX as usize)];
        self.u16(b.len() as u16);
        self.0.extend_from_slice(b);
    }
}

struct R<'a>(&'a [u8], usize);

impl R<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.0.get(self.1..self.1 + n)?;
        self.1 += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn s(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        Some(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
}

impl DevState {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![S_DEV];
        let mut w = W(&mut out);
        w.s(&self.world);
        w.u32(self.uptime);
        w.u32(self.tick_ms_x100);
        w.u16(self.load_pct);
        w.u16(self.players);
        w.u16(self.residents);
        w.u32(self.content_hash as u32);
        w.u32((self.content_hash >> 32) as u32);
        w.s(&self.note);
        w.u8(self.realms.len() as u8);
        for r in &self.realms {
            w.u8(r.up as u8 | (r.open as u8) << 1);
            w.u16(r.players);
            w.u16(r.elites);
            w.u32(r.closing);
            w.u32(r.shut);
            w.s(&r.name);
        }
        w.u8(self.dungeons.len().min(255) as u8);
        for d in self.dungeons.iter().take(255) {
            w.u8(d.kind);
            w.u16(d.players);
            w.u32(d.secs_left);
        }
        w.u16(self.online.len().min(u16::MAX as usize) as u16);
        for p in &self.online {
            w.u16(p.ch);
            w.u8(p.class);
            w.u16(p.level);
            w.u8(p.muted as u8);
            w.s(&p.name);
            w.s(&p.account);
            w.s(&p.place);
        }
        w.u32(self.live.len() as u32);
        w.0.extend_from_slice(self.live.as_bytes());
        out
    }

    pub fn decode(b: &[u8]) -> Option<DevState> {
        if b.first() != Some(&S_DEV) {
            return None;
        }
        let mut r = R(b, 1);
        let mut st = DevState { world: r.s()?, uptime: r.u32()?, tick_ms_x100: r.u32()?, load_pct: r.u16()?, players: r.u16()?, residents: r.u16()?, ..Default::default() };
        st.content_hash = r.u32()? as u64 | (r.u32()? as u64) << 32;
        st.note = r.s()?;
        for _ in 0..r.u8()? {
            let f = r.u8()?;
            st.realms.push(DevRealm { up: f & 1 != 0, open: f & 2 != 0, players: r.u16()?, elites: r.u16()?, closing: r.u32()?, shut: r.u32()?, name: r.s()? });
        }
        for _ in 0..r.u8()? {
            st.dungeons.push(DevDungeon { kind: r.u8()?, players: r.u16()?, secs_left: r.u32()? });
        }
        for _ in 0..r.u16()? {
            st.online.push(DevPlayer { ch: r.u16()?, class: r.u8()?, level: r.u16()?, muted: r.u8()? != 0, name: r.s()?, account: r.s()?, place: r.s()? });
        }
        let n = r.u32()? as usize;
        st.live = String::from_utf8_lossy(r.take(n)?).into_owned();
        Some(st)
    }
}

/// `S_LIVE` for players.
pub fn live_msg(text: &str) -> Vec<u8> {
    let mut out = vec![S_LIVE];
    out.extend_from_slice(text.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_and_state_round_trip() {
        let r = DevReq::new(DV_EDIT, 3, -7, "shot.arrow.speed=200");
        assert_eq!(DevReq::decode(&r.encode()), Some(r));
        let st = DevState {
            world: "US North East 1".into(),
            uptime: 99,
            tick_ms_x100: 61,
            load_pct: 7,
            players: 2,
            residents: 170,
            content_hash: 0x1234_5678_9ABC_DEF0,
            note: "Set XP to 200%".into(),
            realms: vec![DevRealm { up: true, open: true, players: 40, elites: 12, closing: 0, shut: 0, name: "Emberfall".into() }],
            dungeons: vec![DevDungeon { kind: 3, players: 5, secs_left: 400 }],
            online: vec![DevPlayer { ch: 4, class: 1, level: 20, muted: true, name: "Austin".into(), account: "owner".into(), place: "Pocket Dim".into() }],
            live: "xp = 200\n".into(),
        };
        assert_eq!(DevState::decode(&st.encode()), Some(st));
    }
}
