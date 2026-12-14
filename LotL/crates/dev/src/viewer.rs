//! The item viewer: every item in the game with its in-game icon, for reviewing names, icons,
//! stats and tiers (checkboxes, notes, PNG import, new items, the egg editor, review JSON export).
//!
//! The page itself is `viewer/item_viewer.html` (a browser page, so dragging PNGs in from the
//! desktop works). `build` fills it with the current pack: it runs the game client's
//! `lotl --item-catalogue` (icons drawn exactly as a slot draws them), turns the icons into PNG
//! data, adds Claude's staged proposals (`viewer/seeds.json`) and the egg templates, and writes
//! one self-contained `item-review.html`. The browser keeps the review between rebuilds
//! (local storage), so rebuilding never loses work.

use lw_protocol::ws::base64;
use std::path::{Path, PathBuf};
use std::process::Command;

const TEMPLATE: &str = include_str!("../viewer/item_viewer.html");
const SEEDS: &str = include_str!("../viewer/seeds.json");
const EGG_DESIGNS: &[u8] = include_bytes!("../viewer/egg-designs.png");
const EGG_LETTERS: &[u8] = include_bytes!("../viewer/egg-letters.png");

/// The game client beside this program (both are built into the same folder).
fn client_exe() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    ["lotl.exe", "LotL.exe", "lotl"].iter().map(|n| dir.join(n)).find(|p| p.is_file())
}

/// Build the viewer for the pack in `content` and write it to `out`. Returns the item count.
pub fn build(content: &Path, out: &Path) -> Result<usize, String> {
    let exe = client_exe().ok_or("The game client (lotl) is not beside lotl-dev: run dev.bat, which builds both.")?;
    let dump = std::env::temp_dir().join(format!("lotl-catalogue-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dump);
    let run = Command::new(&exe).arg("--item-catalogue").arg(&dump).arg("--content").arg(content).output().map_err(|e| format!("Could not run {}: {e}", exe.display()))?;
    let made = (|| {
        let items = std::fs::read_to_string(dump.join("items.json")).map_err(|_| format!("The client wrote no catalogue: {}", String::from_utf8_lossy(&run.stderr).trim()))?;
        let mut icons = Vec::new();
        for entry in std::fs::read_dir(dump.join("icons")).map_err(|e| e.to_string())?.flatten() {
            let p = entry.path();
            let Some(n) = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u32>().ok()) else { continue };
            let b = std::fs::read(&p).map_err(|e| e.to_string())?;
            if b.len() < 8 {
                continue;
            }
            let (w, h) = (u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize, u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize);
            if b.len() - 8 != w * h * 4 {
                continue;
            }
            icons.push(format!("\"{n}\":\"data:image/png;base64,{}\"", base64(&encode_rgba(w, h, &b[8..]))));
        }
        let count = items.matches("\"n\":").count();
        let body = items.trim_end().strip_suffix('}').ok_or("The catalogue is not a JSON object.")?;
        let uri = |b: &[u8]| format!("data:image/png;base64,{}", base64(b));
        let data = format!(
            "{body},\"icons\":{{{}}},\"seeds\":{},\"eggTpl\":{{\"designs\":\"{}\",\"designsRows\":32,\"letters\":\"{}\",\"lettersRows\":36}}}}",
            icons.join(","),
            SEEDS.trim(),
            uri(EGG_DESIGNS),
            uri(EGG_LETTERS)
        )
        .replace("</", "<\\/");
        std::fs::write(out, TEMPLATE.replacen("/*__DATA__*/null", &data, 1)).map_err(|e| format!("Could not write {}: {e}", out.display()))?;
        Ok(count)
    })();
    let _ = std::fs::remove_dir_all(&dump);
    made
}

/// Open a file in the system's browser.
pub fn open(path: &Path) {
    let p = path.to_string_lossy().to_string();
    let _ = if cfg!(windows) {
        Command::new("cmd").args(["/C", "start", "", &p]).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(&p).spawn()
    } else {
        Command::new("xdg-open").arg(&p).spawn()
    };
}

// ---- A small PNG writer for RGBA icons (fixed-Huffman deflate with LZ77, plenty for 48 px icons).

struct Bits {
    out: Vec<u8>,
    acc: u32,
    n: u32,
}

impl Bits {
    fn put(&mut self, v: u32, n: u32) {
        self.acc |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// A Huffman code: sent most significant bit first.
    fn code(&mut self, v: u32, n: u32) {
        let r = (0..n).fold(0, |r, i| r | (v >> i & 1) << (n - 1 - i));
        self.put(r, n);
    }

    fn lit(&mut self, v: u32) {
        match v {
            0..=143 => self.code(0x30 + v, 8),
            144..=255 => self.code(0x190 + v - 144, 9),
            256..=279 => self.code(v - 256, 7),
            _ => self.code(0xC0 + v - 280, 8),
        }
    }
}

const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

fn deflate(data: &[u8]) -> Vec<u8> {
    const WINDOW: usize = 32768;
    let mut b = Bits { out: vec![0x78, 0x01], acc: 0, n: 0 };
    b.put(1, 1);
    b.put(1, 2);
    let mut head = vec![usize::MAX; 1 << 15];
    let mut prev = vec![usize::MAX; data.len()];
    let hash = |i: usize| ((data[i] as usize) << 10 ^ (data[i + 1] as usize) << 5 ^ data[i + 2] as usize) & 0x7FFF;
    let mut i = 0;
    let insert = |i: usize, head: &mut Vec<usize>, prev: &mut Vec<usize>| {
        if i + 2 < data.len() {
            let h = hash(i);
            prev[i] = head[h];
            head[h] = i;
        }
    };
    while i < data.len() {
        let (mut best, mut dist) = (0usize, 0usize);
        if i + 2 < data.len() {
            let mut c = head[hash(i)];
            let mut steps = 0;
            while c != usize::MAX && i - c <= WINDOW && steps < 48 {
                let max = (data.len() - i).min(258);
                let l = (0..max).take_while(|&k| data[c + k] == data[i + k]).count();
                if l > best {
                    (best, dist) = (l, i - c);
                    if l == max {
                        break;
                    }
                }
                c = prev[c];
                steps += 1;
            }
        }
        if best >= 3 {
            let li = LEN_BASE.iter().rposition(|&x| x as usize <= best).unwrap();
            b.lit(257 + li as u32);
            b.put((best - LEN_BASE[li] as usize) as u32, LEN_EXTRA[li] as u32);
            let di = DIST_BASE.iter().rposition(|&x| x as usize <= dist).unwrap();
            b.code(di as u32, 5);
            b.put((dist - DIST_BASE[di] as usize) as u32, DIST_EXTRA[di] as u32);
            for k in i..i + best {
                insert(k, &mut head, &mut prev);
            }
            i += best;
        } else {
            b.lit(data[i] as u32);
            insert(i, &mut head, &mut prev);
            i += 1;
        }
    }
    b.lit(256);
    if b.n > 0 {
        b.out.push(b.acc as u8);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &v in data {
        s1 = (s1 + v as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    b.out.extend_from_slice(&(s2 << 16 | s1).to_be_bytes());
    b.out
}

fn crc(kind: &[u8], body: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &x in kind.iter().chain(body) {
        c ^= x as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// RGBA rows as a PNG.
pub fn encode_rgba(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for y in 0..h {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * w * 4..(y + 1) * w * 4]);
    }
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out.extend_from_slice(&crc(kind, body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &deflate(&raw));
    chunk(b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_round_trip_through_png() {
        let (w, h) = (48, 48);
        let mut px = vec![0u8; w * h * 4];
        for (i, p) in px.chunks_mut(4).enumerate() {
            if (i / w) % 7 < 3 && i % w > 10 {
                p.copy_from_slice(&[(i * 7) as u8, (i / 3) as u8, 200, if i % 5 == 0 { 128 } else { 255 }]);
            }
        }
        let png = encode_rgba(w, h, &px);
        assert!(png.len() < px.len() / 2, "compresses: {} bytes", png.len());
        let img = lw_draw::png::decode(&png).expect("decodes");
        assert_eq!((img.w, img.h), (w, h));
        assert_eq!(img.rgba, px);
    }

    #[test]
    fn the_template_has_its_slot_and_the_seeds_read() {
        assert!(TEMPLATE.contains("/*__DATA__*/null"));
        assert!(SEEDS.trim_start().starts_with('['));
    }
}
