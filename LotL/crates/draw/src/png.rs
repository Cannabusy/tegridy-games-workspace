//! PNG reading (8-bit RGBA, not interlaced: what the art pipeline exports) and a minimal PNG
//! writer for screenshots. No dependencies: inflate is implemented here.

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u64,
    n: u32,
}

impl<'a> Bits<'a> {
    #[inline]
    fn refill(&mut self) {
        while self.n <= 56 {
            let byte = self.data.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            self.buf |= (byte as u64) << self.n;
            self.n += 8;
        }
    }
    #[inline]
    fn take(&mut self, count: u32) -> u32 {
        if self.n < count {
            self.refill();
        }
        let v = (self.buf & ((1u64 << count) - 1)) as u32;
        self.buf >>= count;
        self.n -= count;
        v
    }
}

/// A Huffman decoding table: index by the next `bits` input bits, get `symbol << 4 | length`.
struct Table {
    bits: u32,
    look: Vec<u16>,
}

impl Table {
    fn new(lengths: &[u8]) -> Result<Table, &'static str> {
        let bits = lengths.iter().copied().max().unwrap_or(0).max(1) as u32;
        let mut count = [0u16; 16];
        for &l in lengths {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut next = [0u16; 16];
        let mut code = 0u32;
        for len in 1..16 {
            code = (code + count[len - 1] as u32) << 1;
            next[len] = code as u16;
        }
        let mut look = vec![0u16; 1 << bits];
        for (sym, &len) in lengths.iter().enumerate() {
            if len == 0 {
                continue;
            }
            let c = next[len as usize];
            next[len as usize] += 1;
            // Codes are sent most significant bit first; the bit reader is least first.
            let rev = (c.reverse_bits() >> (16 - len)) as usize;
            let mut i = rev;
            while i < look.len() {
                look[i] = (sym as u16) << 4 | len as u16;
                i += 1 << len;
            }
        }
        Ok(Table { bits, look })
    }

    #[inline]
    fn read(&self, b: &mut Bits) -> Result<u16, &'static str> {
        if b.n < 15 {
            b.refill();
        }
        let e = self.look[(b.buf & ((1u64 << self.bits) - 1)) as usize];
        let len = (e & 15) as u32;
        if len == 0 {
            return Err("bad huffman code");
        }
        b.buf >>= len;
        b.n -= len;
        Ok(e >> 4)
    }
}

const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] =
    [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Inflate a zlib stream.
pub fn inflate(zlib: &[u8], expect: usize) -> Result<Vec<u8>, &'static str> {
    if zlib.len() < 6 {
        return Err("short zlib stream");
    }
    let mut b = Bits { data: &zlib[2..], pos: 0, buf: 0, n: 0 };
    let mut out: Vec<u8> = Vec::with_capacity(expect);
    loop {
        let last = b.take(1) == 1;
        match b.take(2) {
            0 => {
                b.take(b.n % 8);
                let len = b.take(16) as usize;
                b.take(16);
                for _ in 0..len {
                    out.push(b.take(8) as u8);
                }
            }
            kind @ (1 | 2) => {
                let (lit, dist) = if kind == 1 {
                    let mut l = [8u8; 288];
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    (Table::new(&l)?, Table::new(&[5u8; 30])?)
                } else {
                    let (hlit, hdist, hclen) = (b.take(5) as usize + 257, b.take(5) as usize + 1, b.take(4) as usize + 4);
                    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                    let mut cl = [0u8; 19];
                    for &o in ORDER.iter().take(hclen) {
                        cl[o] = b.take(3) as u8;
                    }
                    let cl = Table::new(&cl)?;
                    let mut lens = vec![0u8; hlit + hdist];
                    let mut i = 0;
                    while i < lens.len() {
                        let sym = cl.read(&mut b)?;
                        let (value, repeat) = match sym {
                            0..=15 => (sym as u8, 1),
                            16 => (if i > 0 { lens[i - 1] } else { return Err("bad repeat") }, 3 + b.take(2) as usize),
                            17 => (0, 3 + b.take(3) as usize),
                            _ => (0, 11 + b.take(7) as usize),
                        };
                        if i + repeat > lens.len() {
                            return Err("bad code lengths");
                        }
                        lens[i..i + repeat].fill(value);
                        i += repeat;
                    }
                    (Table::new(&lens[..hlit])?, Table::new(&lens[hlit..])?)
                };
                loop {
                    let sym = lit.read(&mut b)? as usize;
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let k = sym - 257;
                        if k >= 29 {
                            return Err("bad length");
                        }
                        let len = LEN_BASE[k] as usize + b.take(LEN_EXTRA[k] as u32) as usize;
                        let d = dist.read(&mut b)? as usize;
                        if d >= 30 {
                            return Err("bad distance");
                        }
                        let back = DIST_BASE[d] as usize + b.take(DIST_EXTRA[d] as u32) as usize;
                        if back > out.len() {
                            return Err("distance too far");
                        }
                        let from = out.len() - back;
                        if back >= len {
                            out.extend_from_within(from..from + len);
                        } else {
                            for j in 0..len {
                                out.push(out[from + j]);
                            }
                        }
                    }
                }
            }
            _ => return Err("bad block type"),
        }
        if last {
            return Ok(out);
        }
        if b.pos > b.data.len() + 8 {
            return Err("ran off the end");
        }
    }
}

pub struct Image {
    pub w: usize,
    pub h: usize,
    /// Straight (not premultiplied) RGBA, 4 bytes a pixel.
    pub rgba: Vec<u8>,
}

/// Decode an 8-bit RGBA, non-interlaced PNG.
pub fn decode(png: &[u8]) -> Result<Image, &'static str> {
    if png.len() < 33 || &png[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("not a png");
    }
    let be = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]) as usize;
    let (w, h) = (be(16), be(20));
    if png[24] != 8 || png[25] != 6 || png[28] != 0 {
        return Err("only 8-bit RGBA, non-interlaced PNG is supported");
    }
    let mut idat = Vec::new();
    let mut at = 8;
    while at + 12 <= png.len() {
        let len = be(at);
        if at + 12 + len > png.len() {
            break;
        }
        if &png[at + 4..at + 8] == b"IDAT" {
            idat.extend_from_slice(&png[at + 8..at + 8 + len]);
        }
        at += 12 + len;
    }
    let stride = w * 4;
    let raw = inflate(&idat, (stride + 1) * h)?;
    if raw.len() < (stride + 1) * h {
        return Err("png data too short");
    }
    let mut rgba = vec![0u8; stride * h];
    for y in 0..h {
        let line = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
        let (done, rest) = rgba.split_at_mut(y * stride);
        let cur = &mut rest[..stride];
        let up = if y > 0 { &done[(y - 1) * stride..] } else { &[][..] };
        let src = &line[1..];
        match line[0] {
            0 => cur.copy_from_slice(src),
            1 => {
                for x in 0..stride {
                    cur[x] = src[x].wrapping_add(if x >= 4 { cur[x - 4] } else { 0 });
                }
            }
            2 => {
                for x in 0..stride {
                    cur[x] = src[x].wrapping_add(if y > 0 { up[x] } else { 0 });
                }
            }
            3 => {
                for x in 0..stride {
                    let a = if x >= 4 { cur[x - 4] as u16 } else { 0 };
                    let b = if y > 0 { up[x] as u16 } else { 0 };
                    cur[x] = src[x].wrapping_add(((a + b) / 2) as u8);
                }
            }
            4 => {
                for x in 0..stride {
                    let a = if x >= 4 { cur[x - 4] as i32 } else { 0 };
                    let b = if y > 0 { up[x] as i32 } else { 0 };
                    let c = if x >= 4 && y > 0 { up[x - 4] as i32 } else { 0 };
                    let p = a + b - c;
                    let (pa, pb, pc) = ((p - a).abs(), (p - b).abs(), (p - c).abs());
                    let pred = if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c };
                    cur[x] = src[x].wrapping_add(pred as u8);
                }
            }
            _ => return Err("bad png filter"),
        }
    }
    Ok(Image { w, h, rgba })
}

fn crc32(data: &[u8], mut crc: u32) -> u32 {
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    crc
}

/// Write `0x00RRGGBB` pixels as an uncompressed PNG. For screenshots only.
pub fn encode_rgb(w: usize, h: usize, px: &[u32]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        for &p in &px[y * w..(y + 1) * w] {
            raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let mut z = vec![0x78, 0x01];
    let mut chunks = raw.chunks(65535).peekable();
    while let Some(c) = chunks.next() {
        z.push(chunks.peek().is_none() as u8);
        z.extend_from_slice(&(c.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        z.extend_from_slice(c);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &v in &raw {
        a = (a + v as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&(b << 16 | a).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], body: &[u8]| {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        out.extend_from_slice(&(crc32(body, crc32(kind, !0)) ^ !0).to_be_bytes());
    };
    let mut head = Vec::new();
    head.extend_from_slice(&(w as u32).to_be_bytes());
    head.extend_from_slice(&(h as u32).to_be_bytes());
    head.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The decoder against sheets of each kind the content pack holds: size, and a checksum of
    /// every decoded byte computed with an independent decoder (Pillow) when this was written.
    #[test]
    fn decodes_content_sheets_exactly() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/sprites/");
        for (file, size, sum) in [
            ("chars/class-knight/Idle.png", (2560, 1024), 19227814643u64),
            ("chars/class-wizard/Run.png", (960, 512), 781194324),
            ("chars/orc-warrior/Attack.png", (1920, 1024), 6282602231),
            ("chars/the-bruiser/Die.png", (2880, 1536), 13258268489),
            ("fx/Fireball.png", (1440, 78), 1377776246),
        ] {
            let img = decode(&std::fs::read(format!("{root}{file}")).unwrap()).unwrap();
            assert_eq!((img.w, img.h), size, "{file}");
            assert_eq!(img.rgba.iter().enumerate().fold(0u64, |s, (i, &v)| s.wrapping_add(v as u64 * (i as u64 % 251 + 1))), sum, "{file}");
        }
    }

    #[test]
    fn writes_a_png_it_can_describe() {
        let png = encode_rgb(3, 2, &[0xFF0000, 0x00FF00, 0x0000FF, 0, 0xFFFFFF, 0x123456]);
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..16], b"IHDR");
    }
}
