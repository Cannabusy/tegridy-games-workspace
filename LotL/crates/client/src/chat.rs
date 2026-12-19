//! Chat: the compact box at the bottom left of the view.
//!
//! Enter opens a line to type in, Enter again sends it (Esc drops it). While typing, keys go
//! to the line and not to the game. The box shows the last few lines and lets them fade after
//! a while; hovering it or typing brings them back, and the mouse wheel over it scrolls back.
//! Only the last `KEEP` lines are kept. Rude words are masked on this client when the
//! player's profanity filter is on (Settings); the server sends everyone the same text.

use crate::assets::{Art, CLASS_COLOR};
use crate::skin;
use crate::ui::{inside, MUTE, RESIN};
use lw_draw::gfx::{Canvas, Font};
use lw_draw::platform::{Events, KEY_BACK, KEY_ENTER, KEY_ESC};
use lw_protocol::chat::{KIND_CLAN, KIND_FROM, KIND_NOTICE, KIND_TO, KIND_TRADE};

/// Lines kept.
pub const KEEP: usize = 100;
/// Lines shown at once.
const SHOWN: usize = 8;
/// Seconds a line stays before it fades (unless the box is in use).
const STAYS: f64 = 14.0;
const FADE: f64 = 2.0;

pub struct Line {
    pub name: String,
    pub class: u8,
    pub text: String,
    pub at: f64,
    /// Said aloud, whispered to you, whispered by you, or a notice (`lw_protocol::chat::KIND_*`).
    pub kind: u8,
    /// The speaker's entity on this world (`NOBODY` if not here): their chat bubble.
    pub id: u16,
}

impl Line {
    /// From the game, not a player: tips and notices.
    pub fn system(&self) -> bool {
        self.kind == KIND_NOTICE
    }
}

/// Whispers are pink, like a private word should be.
const WHISPER: u32 = 0xF08CE0;
/// Trade requests, as RuneScape shows them: purple.
pub const TRADE_ASK: u32 = 0xC08CFF;

/// A speaker's name as drawn in the open chat: where, their character, name, and the line's kind.
#[derive(Clone, Debug)]
pub struct NameHit {
    pub rect: (i32, i32, i32, i32),
    pub id: u16,
    pub name: String,
    pub kind: u8,
}

#[derive(Default)]
pub struct Chat {
    pub typing: bool,
    draft: String,
    /// Lines scrolled back from the newest.
    back: usize,
    /// Where the box was last drawn: the mouse wheel scrolls it there.
    rect: (i32, i32, i32, i32),
    /// The last time the chat was open: lines after it are unread.
    read_at: f64,
    /// Speakers' names where they were last drawn (right-click one to trade with them).
    pub names: Vec<NameHit>,
}

impl Chat {
    /// Handle the keyboard. Returns a line to send. While typing, the keys are taken out of
    /// `ev` so the game does not also act on them. `can_open`: no window wants Enter itself.
    pub fn keys(&mut self, ev: &mut Events, can_open: bool) -> Option<String> {
        if !self.typing {
            if can_open && ev.hit(KEY_ENTER) {
                self.typing = true;
                self.back = 0;
                ev.pressed.retain(|&k| k != KEY_ENTER);
                ev.text.clear();
            }
            return None;
        }
        let mut send = None;
        for &ch in &ev.text {
            if !ch.is_control() && self.draft.len() + ch.len_utf8() <= lw_protocol::chat::CHAT_MAX {
                self.draft.push(ch);
            }
        }
        if ev.hit(KEY_BACK) {
            self.draft.pop();
        }
        if ev.hit(KEY_ENTER) {
            let text = lw_protocol::chat::clean(&self.draft);
            if !text.is_empty() {
                send = Some(text);
            }
            self.draft.clear();
            self.typing = false;
        } else if ev.hit(KEY_ESC) {
            self.draft.clear();
            self.typing = false;
        }
        // The game sees none of it: no walking, no hotkeys, no menu.
        ev.keys = [false; 256];
        ev.pressed.clear();
        ev.text.clear();
        send
    }

    /// Open the line with `text` already in it (a whisper to someone, a command to finish).
    pub fn start(&mut self, text: &str) {
        self.typing = true;
        self.back = 0;
        self.draft = text.to_string();
    }

    /// The mouse wheel over the box scrolls it. True if it took the wheel.
    pub fn wheel(&mut self, ev: &Events, lines: usize) -> bool {
        let (x, y, w, h) = self.rect;
        if ev.wheel == 0 || w == 0 || !inside(ev, x, y, w, h) {
            return false;
        }
        let max = lines.saturating_sub(SHOWN);
        self.back = (self.back as i32 + ev.wheel.signum()).clamp(0, max as i32) as usize;
        true
    }

    /// Draw the box at the bottom left of a view `view_w` wide.
    pub fn draw(&mut self, c: &mut Canvas, art: &Art, ev: &Events, lines: &[Line], view_w: i32, now: f64, filter: bool) {
        let small = &art.small;
        let w = (view_w * 2 / 5).clamp(300, 460);
        // The same gap below the box as beside it (Austin, 2026-12-13).
        let (x, bottom) = (MARGIN, c.h as i32 - MARGIN);
        let row = small.line;
        // Closed, the chat is only a box with a hint (and how many lines came in since it
        // was last open); Enter opens it with the lines (Austin, 2026-12-11).
        if !self.typing {
            let unread = lines.iter().filter(|l| l.at > self.read_at && !(l.system() && l.at == 0.0)).count();
            let hint = if unread > 0 { format!("Press Enter to chat  ({unread} new)") } else { "Press Enter to chat".to_string() };
            let bw = (small.width(&hint) + 24).max(220);
            let by = bottom - row - 6;
            c.shade(x, by - 2, bw, row + 8, 0x05080C, 140);
            c.outline(x, by - 2, bw, row + 8, 0x2C4458);
            c.text(small, x + 10, by + 2, &hint, if unread > 0 { RESIN } else { MUTE });
            BOX.set((x + bw, by - 2));
            self.rect = (0, 0, 0, 0);
            self.names.clear();
            let _ = ev;
            return;
        }
        self.read_at = now;
        let open = true;

        // The lines to show, newest last, each wrapped to the box.
        let end = lines.len().saturating_sub(self.back);
        let mut rows: Vec<(Vec<(String, u32)>, u32, Option<(u16, String, u8)>)> = Vec::new();
        for l in lines[..end].iter().rev() {
            let age = now - l.at;
            let alpha = if open { 256 } else if age < STAYS { 256 } else { (((STAYS + FADE - age) / FADE).clamp(0.0, 1.0) * 256.0) as u32 };
            if alpha == 0 {
                break;
            }
            let text = if filter && !l.system() { mask(&l.text) } else { l.text.clone() };
            let (head, head_col, body_col) = match l.kind {
                KIND_NOTICE => (String::new(), RESIN, RESIN),
                KIND_FROM => (format!("From {}: ", l.name), WHISPER, WHISPER),
                KIND_TO => (format!("To {}: ", l.name), WHISPER, WHISPER),
                KIND_TRADE => (format!("{} ", l.name), TRADE_ASK, TRADE_ASK),
                KIND_CLAN => (format!("[Clan] {}: ", l.name), crate::render::CLAN_TAG, 0xCDEBFF),
                _ => (format!("{}: ", l.name), CLASS_COLOR[l.class as usize % CLASS_COLOR.len()], 0xF2F6FA),
            };
            let mut wrapped = wrap(small, &head, &text, w - 16);
            // Colour the name part of the first row.
            let first = wrapped.remove(0);
            let who = (l.kind != KIND_NOTICE).then(|| (l.id, l.name.clone(), l.kind));
            let mut out = vec![(vec![(head.clone(), head_col), (first[head.len().min(first.len())..].to_string(), body_col)], alpha, who)];
            out.extend(wrapped.into_iter().map(|r| (vec![(r, body_col)], alpha, None)));
            for r in out.into_iter().rev() {
                rows.push(r);
            }
            if rows.len() >= SHOWN {
                break;
            }
        }
        rows.truncate(SHOWN);
        rows.reverse();

        let input_h = if self.typing { row + 10 } else { 0 };
        let h = rows.len() as i32 * row + 8 + input_h;
        let y = bottom - h;
        if open {
            c.shade(x, y - 4, w, h + 4, 0x05080C, 150);
            c.outline(x, y - 4, w, h + 4, 0x2C4458);
        }
        self.names.clear();
        for (i, (parts, alpha, who)) in rows.iter().enumerate() {
            let ry = y + i as i32 * row;
            let mut px = x + 8;
            if let (Some((id, name, kind)), Some((head, _))) = (who, parts.first()) {
                // The whole line of a trade request; otherwise the name.
                let wide = if *kind == KIND_TRADE { parts.iter().map(|(t, _)| small.width(t)).sum() } else { small.width(head.trim_end_matches([':', ' '])) };
                self.names.push(NameHit { rect: (px, ry, wide, row), id: *id, name: name.clone(), kind: *kind });
            }
            for (text, col) in parts {
                let col = if *alpha < 256 { fade_to(*col, *alpha) } else { *col };
                if *alpha > 40 {
                    c.outlined(small, px, ry, text, col);
                }
                px += small.width(text);
            }
        }
        if self.back > 0 {
            let more = format!("{} newer", self.back);
            c.text(small, x + w - small.width(&more) - 8, y - 2, &more, MUTE);
        }
        if self.typing {
            let iy = bottom - row - 6;
            skin::get().frame(c, skin::Frame::Slot, x, iy - 2, w, row + 8);
            let caret = if (now * 2.0) as i64 % 2 == 0 { "|" } else { "" };
            let shown = tail(small, &self.draft, w - 30);
            c.text(small, x + 8, iy + 2, &format!("{shown}{caret}"), 0xF2F6FA);
        }
        self.rect = (x, y - 4, w, h + 4);
        BOX.set((x + w, y - 4));
    }
}

/// The gap between the chat box and the view's left and bottom edges.
pub const MARGIN: i32 = 10;

thread_local! {
    /// The chat box's right edge and top, as last drawn: the Space prompts keep clear of it.
    static BOX: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, i32::MAX)) };
    /// Height of the buff row at the bottom middle, as last drawn (0 when none): a Space
    /// prompt in the middle sits just above it.
    static BUFFS: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
}

/// The HUD says how tall the buff row is (0 when it shows none).
pub fn set_buff_row(h: i32) {
    BUFFS.set(h);
}

/// Where a Space prompt `w` x `h` goes: at the bottom middle of a view `view_w` wide, as far
/// from the bottom as the chat box (Austin, 2026-12-13). Beside the chat box when the middle
/// would cover it, above it when there is no room beside.
pub fn prompt_at(view_w: i32, view_h: i32, w: i32, h: i32) -> (i32, i32) {
    let (right, top) = BOX.get();
    let (x, y) = ((view_w - w) / 2, view_h - MARGIN - h);
    if x >= right + MARGIN {
        (x, y - BUFFS.get())
    } else if right + MARGIN + w <= view_w - MARGIN {
        (right + MARGIN, y)
    } else {
        (x, top - MARGIN - h)
    }
}

/// A colour faded toward nothing, for lines on their way out (the text is drawn outlined,
/// so dimming reads as fading).
fn fade_to(col: u32, alpha: u32) -> u32 {
    let f = |s: u32| ((col >> s & 255) * alpha / 256) << s;
    f(16) | f(8) | f(0)
}

/// The end of `s` that fits `w` pixels: what you are typing stays in view.
fn tail(font: &Font, s: &str, w: i32) -> String {
    let mut start = 0;
    while font.width(&s[start..]) > w {
        start += s[start..].chars().next().map_or(1, |c| c.len_utf8());
    }
    s[start..].to_string()
}

/// `head` then `text`, broken into rows at spaces to fit `w` pixels. The first row starts
/// with `head`.
pub fn wrap(font: &Font, head: &str, text: &str, w: i32) -> Vec<String> {
    let mut rows = vec![head.to_string()];
    for word in text.split(' ') {
        let cur = rows.last_mut().unwrap();
        let joined = if cur.is_empty() || cur.ends_with(' ') { format!("{cur}{word}") } else { format!("{cur} {word}") };
        if font.width(&joined) <= w || cur.is_empty() || cur.as_str() == head {
            *cur = joined;
        } else {
            rows.push(word.to_string());
        }
    }
    crate::ui::hard_break(font, rows, w)
}

// ---- The profanity filter -------------------------------------------------------------------

/// Words masked wherever they start a word (so suffixes are caught too).
const STEMS: [&str; 19] = ["fuck", "fuk", "fck", "shit", "bitch", "cunt", "nigg", "faggot", "retard", "whore", "slut", "pussy", "asshole", "bastard", "motherf", "wank", "twat", "dickhead", "cocksuck"];
/// Words masked only when they are the whole word ("cockpit" and "assassin" are fine).
const WORDS: [&str; 16] = ["ass", "asses", "piss", "tits", "prick", "dyke", "spic", "chink", "kike", "fag", "fags", "dick", "dicks", "cock", "cocks", "kys"];

/// The text with rude words turned into asterisks. Looks through common disguises
/// (0 for o, 1 for i, $ for s, repeated letters, and so on).
pub fn mask(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if !word.is_empty() {
            if rude(word) {
                out.extend(word.chars().map(|_| '*'));
            } else {
                out.push_str(word);
            }
            word.clear();
        }
    };
    for ch in text.chars() {
        if ch.is_alphanumeric() || "@$!*_".contains(ch) {
            word.push(ch);
        } else {
            flush(&mut word, &mut out);
            out.push(ch);
        }
    }
    flush(&mut word, &mut out);
    out
}

fn rude(word: &str) -> bool {
    let mut plain = String::new();
    let mut exact = String::new();
    for ch in word.chars().flat_map(|c| c.to_lowercase()) {
        let ch = match ch {
            '0' => 'o',
            '1' | '!' => 'i',
            '3' => 'e',
            '4' | '@' => 'a',
            '5' | '$' => 's',
            '7' => 't',
            '_' | '*' => continue,
            c => c,
        };
        exact.push(ch);
        // Stretched letters ("fuuuck") count once.
        if !plain.ends_with(ch) {
            plain.push(ch);
        }
    }
    STEMS.iter().any(|s| plain.starts_with(&squash(s))) || WORDS.iter().any(|w| exact == *w || plain == squash(w) && w.len() > 3)
}

fn squash(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        if !out.ends_with(ch) {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::mask;

    #[test]
    fn masks_rude_words_only() {
        assert_eq!(mask("well fuuuck that"), "well ****** that");
        assert_eq!(mask("sh1t!"), "*****");
        assert_eq!(mask("you ass"), "you ***");
        assert_eq!(mask("pass the class, Scunthorpe assassin"), "pass the class, Scunthorpe assassin");
        assert_eq!(mask("good game"), "good game");
        assert_eq!(mask("as far as I know, cockpit"), "as far as I know, cockpit");
    }
}
