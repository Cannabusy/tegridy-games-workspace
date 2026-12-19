//! The admin panel and bug reports.
//!
//! **Admin panel.** Typing `/admin` in chat asks the server for the panel. The server answers
//! with `S_ADMIN` only if the signed-in account is on its admin list (`admins.txt` beside
//! `users.tsv`); anyone else gets the same answer as any unknown command, so the panel's
//! existence is not even confirmed. Every `C_ADMIN` request is checked against that list again
//! on the server before anything happens: the client's panel grants nothing by itself.
//!
//! **Bug reports.** `C_REPORT` carries a short description and a few numbers from the
//! client (frame rate, frame time, download rate). The server adds where and who, rate-limits
//! per connection, per account and for the whole world, and appends one line to a log that
//! rotates at a fixed size (see `server/src/reports.rs`).

use crate::chat::clean;

/// `C_ADMIN, op, target (u16, a character on this world), arg (u32), text`.
pub const C_ADMIN: u8 = 0x30;
/// `S_ADMIN, then players, bans and recent reports`: see `Panel::encode`.
pub const S_ADMIN: u8 = 0x30;
/// `C_REPORT, fps, frame ms, KB/s (u16), text`.
pub const C_REPORT: u8 = 0x31;
pub const ADMIN_HEAD: usize = 8;
pub const REPORT_HEAD: usize = 5;

/// Send the panel again (players, bans and reports as they are now).
pub const AD_REFRESH: u8 = 1;
/// Disconnect the target.
pub const AD_KICK: u8 = 2;
/// Ban the target's account (and disconnect it). `text`: a reason, for the log.
pub const AD_BAN: u8 = 3;
/// Lift the ban on the account named in `text`.
pub const AD_UNBAN: u8 = 4;
/// Go to where the target stands.
pub const AD_GOTO: u8 = 5;
/// Bring the target to where you stand.
pub const AD_BRING: u8 = 6;
/// Put `arg` gold in the target's bank (at most `GOLD_MAX` at once).
pub const AD_GOLD: u8 = 7;
/// Fill the target's health and mana.
pub const AD_HEAL: u8 = 8;
/// Say `text` to everyone on this world as a server notice.
pub const AD_ANNOUNCE: u8 = 9;
/// Put the item with base id `arg` in the target's first free pack slot.
pub const AD_ITEM: u8 = 10;
/// Spawn enemy kind `arg & 0xFFFF` at tier `arg >> 16` beside you (protocol 89; a byte each before).
pub const AD_SPAWN: u8 = 11;
/// Mute the target's account: no world chat, whispers or clan chat for `arg` minutes (0:
/// until lifted). `text`: a reason, for the log and the player. Staff only; players have
/// their own ignore lists.
pub const AD_MUTE: u8 = 12;
/// Lift the mute on the account named in `text`.
pub const AD_UNMUTE: u8 = 13;
/// Rename the target's character (every class of it on the account) to `text`.
pub const AD_RENAME: u8 = 14;
/// Give (`arg` 1) or take away (`arg` 0) admin from the target's account, or from the
/// account named in `text`. Writes `admins.txt`.
pub const AD_SET_ADMIN: u8 = 15;
/// Bring up to `arg` bots (residents) to the dungeon or realm you stand in, up to its cap.
pub const AD_SUMMON: u8 = 16;
/// Send every bot in your dungeon or realm home to Pocket Dim.
pub const AD_SEND_HOME: u8 = 17;
/// Live tuning, as the dev client does it: set knob `target` to `arg` (an `i32`).
pub const AD_KNOB: u8 = 18;
/// Boost `target` to `arg` percent for `text` minutes (0 minutes or 100%: stop it).
pub const AD_BOOST: u8 = 19;
/// Put knobs back to their defaults: `text` is `tab.<n>` or `all`.
pub const AD_RESET: u8 = 20;
/// Open a portal to dungeon kind `arg` beside you.
pub const AD_DUNGEON: u8 = 21;
/// List the target's quarantined items (copies whose instance id something else also
/// claimed): the reply names each with its number.
pub const AD_QUARANTINE: u8 = 22;
/// Give the target's quarantined item number `arg` back, into their pack.
pub const AD_RELEASE: u8 = 23;
/// Remove the target's quarantined item number `arg` for good (the false copy).
pub const AD_DISCARD: u8 = 24;
/// Turn the target's god mode on (`arg` 1) or off (0): nothing hurts them, health and mana
/// stay full. For testing.
pub const AD_GOD: u8 = 25;
/// The free shop: put design `arg & 0xFFFFF` (`item::DefId`) in the target's pack,
/// `(arg >> 20) + 1` of it where it stacks.
pub const AD_GIVE: u8 = 26;
/// The live dungeon editor (EDIT-004, protocol 129), on the dungeon instance the admin stands
/// in. Add the edit in `text` (`layout::Edit::to_line`) to its layout, laid at once for everyone
/// inside.
pub const AD_LAYOUT_EDIT: u8 = 27;
/// Take back the last change (`arg` `LAYOUT_LAST`), or remove the edits covering the dungeon's
/// local tile `arg & 0xFF`, `(arg >> 8) & 0xFF`: all of them, or only ground edits with
/// `LAYOUT_GROUND`, only prop edits (placed or cleared) with `LAYOUT_PROPS`.
pub const AD_LAYOUT_UNDO: u8 = 28;
pub const LAYOUT_LAST: u32 = u32::MAX;
pub const LAYOUT_GROUND: u32 = 1 << 16;
pub const LAYOUT_PROPS: u32 = 1 << 17;
/// Save the instance's layout as the dungeon's live layout (the server's data folder, with a
/// dated backup of the one before): every later opening is laid with it.
pub const AD_LAYOUT_SAVE: u8 = 29;
/// `arg` 0: drop this opening's unsaved edits (back to the saved layout). `arg` 1: put back
/// the live layout saved before the last save.
pub const AD_LAYOUT_REVERT: u8 = 30;
/// The admin op's name, for the admin log (OPS-04): `op 9 announce` reads better than `op 9`.
pub fn op_name(op: u8) -> &'static str {
    const NAMES: [&str; 31] = [
        "unknown", "refresh", "kick", "ban", "unban", "goto", "bring", "gold", "heal", "announce", "item", "spawn", "mute", "unmute", "rename", "set_admin", "summon", "send_home", "knob", "boost", "reset", "dungeon", "quarantine", "release",
        "discard", "god", "give", "layout_edit", "layout_undo", "layout_save", "layout_revert",
    ];
    NAMES.get(op as usize).copied().unwrap_or("unknown")
}

/// A mute's time left when it never ends on its own.
pub const MUTE_FOREVER: u32 = u32::MAX;

/// The most gold one grant gives.
pub const GOLD_MAX: u32 = 1_000_000;
/// Lines of text in a request: an announcement or a reason.
pub const ADMIN_TEXT_MAX: usize = crate::chat::CHAT_MAX;
/// The most bytes of description in a bug report.
pub const REPORT_MAX: usize = 200;
/// A connection may send one report this often, in seconds (the server also limits accounts
/// and the world; see `server/src/reports.rs`).
pub const REPORT_GAP_SECS: u64 = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct AdminReq {
    pub op: u8,
    pub target: u16,
    pub arg: u32,
    pub text: String,
}

impl AdminReq {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![C_ADMIN, self.op];
        out.extend_from_slice(&self.target.to_le_bytes());
        out.extend_from_slice(&self.arg.to_le_bytes());
        out.extend_from_slice(clean(&self.text).as_bytes());
        out
    }

    pub fn decode(b: &[u8]) -> Option<AdminReq> {
        if b.len() < ADMIN_HEAD || b[0] != C_ADMIN {
            return None;
        }
        Some(AdminReq { op: b[1], target: u16::from_le_bytes([b[2], b[3]]), arg: u32::from_le_bytes([b[4], b[5], b[6], b[7]]), text: clean(&String::from_utf8_lossy(&b[ADMIN_HEAD..])) })
    }
}

/// A bug report as the client sends it.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub fps: u8,
    pub frame_ms: u8,
    pub kbps: u16,
    pub text: String,
}

impl Report {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![C_REPORT, self.fps, self.frame_ms];
        out.extend_from_slice(&self.kbps.to_le_bytes());
        out.extend_from_slice(cut(&clean(&self.text), REPORT_MAX).as_bytes());
        out
    }

    pub fn decode(b: &[u8]) -> Option<Report> {
        if b.len() < REPORT_HEAD || b[0] != C_REPORT {
            return None;
        }
        let text = cut(&clean(&String::from_utf8_lossy(&b[REPORT_HEAD..])), REPORT_MAX).to_string();
        (!text.is_empty()).then(|| Report { fps: b[1], frame_ms: b[2], kbps: u16::from_le_bytes([b[3], b[4]]), text })
    }
}

/// A player in the panel's list.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelPlayer {
    /// The character's id on this world: what requests name as their target.
    pub ch: u16,
    pub class: u8,
    pub level: u16,
    pub name: String,
    /// Where they are, in words (Pocket Dim, Realm 2, a dungeon, the hideout).
    pub place: String,
    /// Seconds left on their mute: 0 if not muted, `MUTE_FOREVER` until lifted.
    pub muted: u32,
    /// Their account is on the admin list.
    pub admin: bool,
    /// God mode is on for them (`AD_GOD`).
    pub god: bool,
}

/// What the panel shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Panel {
    /// The admin's own character.
    pub me: u16,
    pub players: Vec<PanelPlayer>,
    pub bans: Vec<String>,
    /// Muted accounts and the seconds left on each (`MUTE_FOREVER`: until lifted).
    pub mutes: Vec<(String, u32)>,
    /// The newest bug reports, newest first, each one line.
    pub reports: Vec<String>,
    /// Accounts on the admin list.
    pub admins: Vec<String>,
    /// Where the admin stands, for bot summons: its name, players in it and its cap (cap 0:
    /// bots can't be brought here, as in Pocket Dim or the hideout).
    pub here: String,
    pub here_count: u16,
    pub here_cap: u16,
    /// Bots (residents) online on this world.
    pub bots: u16,
}

/// The most of each list one panel message carries.
pub const PANEL_PLAYERS: usize = 200;
pub const PANEL_BANS: usize = 60;
pub const PANEL_MUTES: usize = 60;
pub const PANEL_REPORTS: usize = 30;
pub const PANEL_ADMINS: usize = 60;

impl Panel {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![S_ADMIN];
        out.extend_from_slice(&self.me.to_le_bytes());
        let text = |out: &mut Vec<u8>, s: &str, max: usize| {
            let s = cut(s, max);
            out.extend_from_slice(&(s.len() as u16).to_le_bytes());
            out.extend_from_slice(s.as_bytes());
        };
        out.push(self.players.len().min(PANEL_PLAYERS) as u8);
        for p in self.players.iter().take(PANEL_PLAYERS) {
            out.extend_from_slice(&p.ch.to_le_bytes());
            out.push(p.class);
            out.extend_from_slice(&p.level.to_le_bytes());
            text(&mut out, &p.name, 32);
            text(&mut out, &p.place, 32);
            out.extend_from_slice(&p.muted.to_le_bytes());
            out.push(p.admin as u8 | (p.god as u8) << 1);
        }
        out.push(self.bans.len().min(PANEL_BANS) as u8);
        for b in self.bans.iter().take(PANEL_BANS) {
            text(&mut out, b, 32);
        }
        out.push(self.mutes.len().min(PANEL_MUTES) as u8);
        for (m, left) in self.mutes.iter().take(PANEL_MUTES) {
            text(&mut out, m, 32);
            out.extend_from_slice(&left.to_le_bytes());
        }
        out.push(self.reports.len().min(PANEL_REPORTS) as u8);
        for r in self.reports.iter().take(PANEL_REPORTS) {
            text(&mut out, r, 400);
        }
        out.push(self.admins.len().min(PANEL_ADMINS) as u8);
        for a in self.admins.iter().take(PANEL_ADMINS) {
            text(&mut out, a, 32);
        }
        text(&mut out, &self.here, 32);
        for n in [self.here_count, self.here_cap, self.bots] {
            out.extend_from_slice(&n.to_le_bytes());
        }
        out
    }

    pub fn decode(b: &[u8]) -> Option<Panel> {
        if b.len() < 3 || b[0] != S_ADMIN {
            return None;
        }
        let mut at = 3;
        let byte = |at: &mut usize| -> Option<u8> {
            *at += 1;
            b.get(*at - 1).copied()
        };
        let u16_at = |at: &mut usize| -> Option<u16> {
            *at += 2;
            Some(u16::from_le_bytes(b.get(*at - 2..*at)?.try_into().ok()?))
        };
        let u32_at = |at: &mut usize| -> Option<u32> {
            *at += 4;
            Some(u32::from_le_bytes(b.get(*at - 4..*at)?.try_into().ok()?))
        };
        let text = |at: &mut usize| -> Option<String> {
            let n = u16_at(at)? as usize;
            *at += n;
            Some(String::from_utf8_lossy(b.get(*at - n..*at)?).into_owned())
        };
        let mut p = Panel { me: u16::from_le_bytes([b[1], b[2]]), ..Panel::default() };
        for _ in 0..byte(&mut at)? {
            let ch = u16_at(&mut at)?;
            let class = byte(&mut at)?;
            let level = u16_at(&mut at)?;
            let (name, place) = (text(&mut at)?, text(&mut at)?);
            let muted = u32_at(&mut at)?;
            let flags = byte(&mut at)?;
            p.players.push(PanelPlayer { ch, class, level, name, place, muted, admin: flags & 1 != 0, god: flags & 2 != 0 });
        }
        for _ in 0..byte(&mut at)? {
            p.bans.push(text(&mut at)?);
        }
        for _ in 0..byte(&mut at)? {
            let name = text(&mut at)?;
            p.mutes.push((name, u32_at(&mut at)?));
        }
        for _ in 0..byte(&mut at)? {
            p.reports.push(text(&mut at)?);
        }
        for _ in 0..byte(&mut at)? {
            p.admins.push(text(&mut at)?);
        }
        p.here = text(&mut at)?;
        (p.here_count, p.here_cap, p.bots) = (u16_at(&mut at)?, u16_at(&mut at)?, u16_at(&mut at)?);
        Some(p)
    }
}

/// The first `max` bytes of `s`, on a character boundary.
fn cut(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_reports_and_panels_round_trip() {
        let r = AdminReq { op: AD_GOLD, target: 17, arg: 5000, text: "for testing".into() };
        assert_eq!(AdminReq::decode(&r.encode()), Some(r));
        assert_eq!(AdminReq::decode(&[C_ADMIN, 1, 0]), None);

        let rep = Report { fps: 60, frame_ms: 9, kbps: 3, text: "fell  through\tthe floor".into() };
        assert_eq!(Report::decode(&rep.encode()).unwrap().text, "fell through the floor");
        // Long text is cut on the client and again on the server; empty text is not a report.
        let long = Report { text: "é".repeat(400), ..rep.clone() };
        assert!(Report::decode(&long.encode()).unwrap().text.len() <= REPORT_MAX);
        assert_eq!(Report::decode(&Report { text: "   ".into(), ..rep.clone() }.encode()), None);
        // Both fit in one message the server's network worker accepts.
        assert!(long.encode().len() <= 256 && AdminReq { text: "x".repeat(400), ..AdminReq { op: 9, target: 0, arg: 0, text: String::new() } }.encode().len() <= 256);

        let p = Panel {
            me: 3,
            players: vec![PanelPlayer { ch: 3, class: 2, level: 20, name: "Owner".into(), place: "Pocket Dim".into(), muted: 0, admin: true, god: true }, PanelPlayer { ch: 9, class: 0, level: 4, name: "Bob".into(), place: "Realm 1".into(), muted: 3600, admin: false, god: false }],
            bans: vec!["spammer".into()],
            mutes: vec![("bob".into(), 3600), ("loud".into(), MUTE_FOREVER)],
            reports: vec!["2026-12-11 10:00  bob  Realm 1 (20, 30)  stuck in a wall".into()],
            admins: vec!["owner".into()],
            here: "Realm 1".into(),
            here_count: 37,
            here_cap: 200,
            bots: 180,
        };
        assert_eq!(Panel::decode(&p.encode()), Some(p));
        assert_eq!(Panel::decode(&[S_ADMIN, 0]), None);
    }

    /// OPS-04: every admin op has a name for the admin log, and unknown numbers say so.
    #[test]
    fn every_op_has_a_log_name() {
        for op in AD_REFRESH..=AD_LAYOUT_REVERT {
            assert!(!op_name(op).is_empty() && op_name(op) != "unknown", "op {op}");
        }
        assert_eq!(op_name(AD_ANNOUNCE), "announce");
        assert_eq!(op_name(0), "unknown");
        assert_eq!(op_name(AD_LAYOUT_REVERT + 1), "unknown");
        for op in crate::dev::DV_STATE..=crate::dev::DV_SPAWN {
            assert_ne!(crate::dev::op_name(op), "unknown", "dev op {op}");
        }
    }
}
