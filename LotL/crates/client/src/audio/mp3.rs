//! An MP3 (MPEG-1/2/2.5 Layer III) decoder, so music plays through the game's own mixer with
//! no codec from the system and no crates. A straight port of minimp3's portable code path
//! (https://github.com/lieff/minimp3, public domain / CC0), tables in `mp3_tables.rs`.
//!
//! `Stream` decodes a file a frame at a time, looping back to the start at the end.

use super::mp3_tables::*;
use std::sync::Arc;

const MAX_FREE_FORMAT_FRAME_SIZE: usize = 2304;
const MAX_FRAME_SYNC_MATCHES: usize = 10;
const MAX_L3_FRAME_PAYLOAD_BYTES: usize = MAX_FREE_FORMAT_FRAME_SIZE;
const MAX_BITRESERVOIR_BYTES: usize = 511;
const SHORT_BLOCK_TYPE: u8 = 2;
const STOP_BLOCK_TYPE: u8 = 3;
const HDR_SIZE: usize = 4;
/// Samples per channel in a frame, at most.
pub const MAX_SAMPLES: usize = 1152;

// ---- Header -------------------------------------------------------------------------------

fn is_mono(h: &[u8]) -> bool {
    h[3] & 0xC0 == 0xC0
}
fn is_ms_stereo(h: &[u8]) -> bool {
    h[3] & 0xE0 == 0x60
}
fn is_free_format(h: &[u8]) -> bool {
    h[2] & 0xF0 == 0
}
fn is_crc(h: &[u8]) -> bool {
    h[1] & 1 == 0
}
fn test_padding(h: &[u8]) -> bool {
    h[2] & 0x2 != 0
}
fn test_mpeg1(h: &[u8]) -> bool {
    h[1] & 0x8 != 0
}
fn test_not_mpeg25(h: &[u8]) -> bool {
    h[1] & 0x10 != 0
}
fn test_i_stereo(h: &[u8]) -> bool {
    h[3] & 0x10 != 0
}
fn test_ms_stereo(h: &[u8]) -> bool {
    h[3] & 0x20 != 0
}
fn get_layer(h: &[u8]) -> u8 {
    (h[1] >> 1) & 3
}
fn get_bitrate(h: &[u8]) -> u8 {
    h[2] >> 4
}
fn get_sample_rate(h: &[u8]) -> u8 {
    (h[2] >> 2) & 3
}
fn get_my_sample_rate(h: &[u8]) -> u8 {
    get_sample_rate(h) + (((h[1] >> 3) & 1) + ((h[1] >> 4) & 1)) * 3
}
fn is_frame_576(h: &[u8]) -> bool {
    h[1] & 14 == 2
}
fn is_layer_1(h: &[u8]) -> bool {
    h[1] & 6 == 6
}

fn hdr_valid(h: &[u8]) -> bool {
    h[0] == 0xff && (h[1] & 0xF0 == 0xf0 || h[1] & 0xFE == 0xe2) && get_layer(h) != 0 && get_bitrate(h) != 15 && get_sample_rate(h) != 3
}

fn hdr_compare(h1: &[u8], h2: &[u8]) -> bool {
    hdr_valid(h2) && (h1[1] ^ h2[1]) & 0xFE == 0 && (h1[2] ^ h2[2]) & 0x0C == 0 && is_free_format(h1) == is_free_format(h2)
}

fn hdr_bitrate_kbps(h: &[u8]) -> u32 {
    const HALFRATE: [[[u8; 15]; 3]; 2] = [
        [[0, 4, 8, 12, 16, 20, 24, 28, 32, 40, 48, 56, 64, 72, 80], [0, 4, 8, 12, 16, 20, 24, 28, 32, 40, 48, 56, 64, 72, 80], [0, 16, 24, 28, 32, 40, 48, 56, 64, 72, 80, 88, 96, 112, 128]],
        [[0, 16, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160], [0, 16, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192], [0, 16, 32, 48, 64, 80, 96, 112, 128, 144, 160, 176, 192, 208, 224]],
    ];
    2 * HALFRATE[test_mpeg1(h) as usize][get_layer(h) as usize - 1][get_bitrate(h) as usize] as u32
}

fn hdr_sample_rate_hz(h: &[u8]) -> u32 {
    const HZ: [u32; 3] = [44100, 48000, 32000];
    HZ[get_sample_rate(h) as usize] >> (!test_mpeg1(h)) as u32 >> (!test_not_mpeg25(h)) as u32
}

fn hdr_frame_samples(h: &[u8]) -> usize {
    if is_layer_1(h) {
        384
    } else {
        1152 >> is_frame_576(h) as u32
    }
}

fn hdr_frame_bytes(h: &[u8], free_format_size: usize) -> usize {
    let mut frame_bytes = hdr_frame_samples(h) * hdr_bitrate_kbps(h) as usize * 125 / hdr_sample_rate_hz(h) as usize;
    if is_layer_1(h) {
        frame_bytes &= !3;
    }
    if frame_bytes != 0 {
        frame_bytes
    } else {
        free_format_size
    }
}

fn hdr_padding(h: &[u8]) -> usize {
    if test_padding(h) {
        if is_layer_1(h) {
            4
        } else {
            1
        }
    } else {
        0
    }
}

// ---- Bits ---------------------------------------------------------------------------------

struct Bs<'a> {
    buf: &'a [u8],
    pos: usize,
    limit: usize,
}

impl<'a> Bs<'a> {
    fn new(buf: &'a [u8], bytes: usize) -> Bs<'a> {
        Bs { buf, pos: 0, limit: bytes * 8 }
    }

    fn byte(&self, i: usize) -> u32 {
        self.buf.get(i).copied().unwrap_or(0) as u32
    }

    fn get_bits(&mut self, n: u32) -> u32 {
        let s = (self.pos & 7) as i32;
        let mut shl = n as i32 + s;
        let mut p = self.pos >> 3;
        self.pos += n as usize;
        if self.pos > self.limit {
            return 0;
        }
        let mut next = self.byte(p) & (255 >> s);
        p += 1;
        let mut cache = 0u32;
        loop {
            shl -= 8;
            if shl <= 0 {
                break;
            }
            cache |= next << shl;
            next = self.byte(p);
            p += 1;
        }
        cache | (next >> (-shl))
    }
}

// ---- Layer III ----------------------------------------------------------------------------

#[derive(Clone, Copy, Default)]
struct GrInfo {
    /// Which scale-factor band table (0 long, 1 short, 2 mixed) and row.
    sfb_kind: u8,
    sfb_row: u8,
    part_23_length: u16,
    big_values: u16,
    scalefac_compress: u16,
    global_gain: u8,
    block_type: u8,
    mixed_block_flag: u8,
    n_long_sfb: u8,
    n_short_sfb: u8,
    table_select: [u8; 3],
    region_count: [u8; 3],
    subblock_gain: [u8; 3],
    preflag: u8,
    scalefac_scale: u8,
    count1_table: u8,
    scfsi: u8,
}

impl GrInfo {
    fn sfbtab(&self) -> &'static [u8] {
        let r = self.sfb_row as usize;
        match self.sfb_kind {
            0 => &SCF_LONG[r],
            1 => &SCF_SHORT[r],
            _ => &SCF_MIXED[r],
        }
    }
}

fn read_side_info(bs: &mut Bs, gr: &mut [GrInfo; 4], hdr: &[u8]) -> i32 {
    let mut scfsi: u32 = 0;
    let main_data_begin: i32;
    let mut part_23_sum: usize = 0;
    let mut gr_count = if is_mono(hdr) { 1 } else { 2 };
    let mut sr_idx = get_my_sample_rate(hdr) as usize;
    sr_idx -= (sr_idx != 0) as usize;
    if test_mpeg1(hdr) {
        gr_count *= 2;
        main_data_begin = bs.get_bits(9) as i32;
        scfsi = bs.get_bits(7 + gr_count);
    } else {
        main_data_begin = (bs.get_bits(8 + gr_count) >> gr_count) as i32;
    }
    for g in gr.iter_mut().take(gr_count as usize) {
        if is_mono(hdr) {
            scfsi <<= 4;
        }
        g.part_23_length = bs.get_bits(12) as u16;
        part_23_sum += g.part_23_length as usize;
        g.big_values = bs.get_bits(9) as u16;
        if g.big_values > 288 {
            return -1;
        }
        g.global_gain = bs.get_bits(8) as u8;
        g.scalefac_compress = bs.get_bits(if test_mpeg1(hdr) { 4 } else { 9 }) as u16;
        g.sfb_kind = 0;
        g.sfb_row = sr_idx as u8;
        g.n_long_sfb = 22;
        g.n_short_sfb = 0;
        let tables: u32;
        if bs.get_bits(1) != 0 {
            g.block_type = bs.get_bits(2) as u8;
            if g.block_type == 0 {
                return -1;
            }
            g.mixed_block_flag = bs.get_bits(1) as u8;
            g.region_count[0] = 7;
            g.region_count[1] = 255;
            if g.block_type == SHORT_BLOCK_TYPE {
                scfsi &= 0x0F0F;
                if g.mixed_block_flag == 0 {
                    g.region_count[0] = 8;
                    g.sfb_kind = 1;
                    g.n_long_sfb = 0;
                    g.n_short_sfb = 39;
                } else {
                    g.sfb_kind = 2;
                    g.n_long_sfb = if test_mpeg1(hdr) { 8 } else { 6 };
                    g.n_short_sfb = 30;
                }
            }
            tables = bs.get_bits(10) << 5;
            g.subblock_gain[0] = bs.get_bits(3) as u8;
            g.subblock_gain[1] = bs.get_bits(3) as u8;
            g.subblock_gain[2] = bs.get_bits(3) as u8;
        } else {
            g.block_type = 0;
            g.mixed_block_flag = 0;
            tables = bs.get_bits(15);
            g.region_count[0] = bs.get_bits(4) as u8;
            g.region_count[1] = bs.get_bits(3) as u8;
            g.region_count[2] = 255;
        }
        g.table_select[0] = (tables >> 10) as u8;
        g.table_select[1] = ((tables >> 5) & 31) as u8;
        g.table_select[2] = (tables & 31) as u8;
        g.preflag = if test_mpeg1(hdr) { bs.get_bits(1) as u8 } else { (g.scalefac_compress >= 500) as u8 };
        g.scalefac_scale = bs.get_bits(1) as u8;
        g.count1_table = bs.get_bits(1) as u8;
        g.scfsi = ((scfsi >> 12) & 15) as u8;
        scfsi <<= 4;
    }
    if part_23_sum + bs.pos > bs.limit + main_data_begin as usize * 8 {
        return -1;
    }
    main_data_begin
}

fn read_scalefactors(scf: &mut [u8], ist_pos: &mut [u8], scf_size: &[u8; 4], scf_count: &[u8], bs: &mut Bs, mut scfsi: i32) {
    let mut o = 0;
    for i in 0..4 {
        let cnt = scf_count[i] as usize;
        if cnt == 0 {
            break;
        }
        if scfsi & 8 != 0 {
            let (a, b) = (&mut scf[o..o + cnt], &ist_pos[o..o + cnt]);
            a.copy_from_slice(b);
        } else {
            let bits = scf_size[i] as u32;
            if bits == 0 {
                scf[o..o + cnt].fill(0);
                ist_pos[o..o + cnt].fill(0);
            } else {
                let max_scf: i32 = if scfsi < 0 { (1 << bits) - 1 } else { -1 };
                for k in 0..cnt {
                    let s = bs.get_bits(bits) as i32;
                    ist_pos[o + k] = if s == max_scf { 255 } else { s as u8 };
                    scf[o + k] = s as u8;
                }
            }
        }
        o += cnt;
        scfsi = scfsi.wrapping_mul(2);
    }
    scf[o] = 0;
    scf[o + 1] = 0;
    scf[o + 2] = 0;
}

fn ldexp_q2(mut y: f32, mut exp_q2: i32) -> f32 {
    const EXPFRAC: [f32; 4] = [9.31322575e-10, 7.83145814e-10, 6.58544508e-10, 5.53767716e-10];
    loop {
        let e = exp_q2.min(30 * 4);
        y *= EXPFRAC[(e & 3) as usize] * ((1i32 << 30) >> (e >> 2)) as f32;
        exp_q2 -= e;
        if exp_q2 <= 0 {
            break;
        }
    }
    y
}

const MAX_SCF: i32 = 255 - 4 - 210;
const MAX_SCFI: i32 = (MAX_SCF + 3) & !3;

fn decode_scalefactors(hdr: &[u8], ist_pos: &mut [u8], bs: &mut Bs, gr: &GrInfo, scf: &mut [f32], ch: usize) {
    let mut partition: &[u8] = &SCF_PARTITIONS[(gr.n_short_sfb != 0) as usize + (gr.n_long_sfb == 0) as usize];
    let mut scf_size = [0u8; 4];
    let mut iscf = [0u8; 44];
    let scf_shift = gr.scalefac_scale as i32 + 1;
    let mut scfsi = gr.scfsi as i32;
    if test_mpeg1(hdr) {
        const SCFC_DECODE: [u8; 16] = [0, 1, 2, 3, 12, 5, 6, 7, 9, 10, 11, 13, 14, 15, 18, 19];
        let part = SCFC_DECODE[gr.scalefac_compress as usize];
        scf_size[0] = part >> 2;
        scf_size[1] = part >> 2;
        scf_size[2] = part & 3;
        scf_size[3] = part & 3;
    } else {
        const MODS: [i32; 24] = [5, 5, 4, 4, 5, 5, 4, 1, 4, 3, 1, 1, 5, 6, 6, 1, 4, 4, 4, 1, 4, 3, 1, 1];
        let ist = (test_i_stereo(hdr) && ch != 0) as usize;
        let mut sfc = (gr.scalefac_compress >> ist) as i32;
        let mut k = ist * 3 * 4;
        while sfc >= 0 && k + 4 <= MODS.len() {
            let mut modprod = 1;
            for i in (0..4).rev() {
                scf_size[i] = (sfc / modprod % MODS[k + i]) as u8;
                modprod *= MODS[k + i];
            }
            sfc -= modprod;
            k += 4;
        }
        partition = &partition[k.min(partition.len())..];
        scfsi = -16;
    }
    read_scalefactors(&mut iscf, ist_pos, &scf_size, partition, bs, scfsi);
    let (nl, ns) = (gr.n_long_sfb as usize, gr.n_short_sfb as usize);
    if ns != 0 {
        let sh = 3 - scf_shift;
        for i in (0..ns).step_by(3) {
            for j in 0..3 {
                iscf[nl + i + j] = iscf[nl + i + j].wrapping_add(gr.subblock_gain[j] << sh);
            }
        }
    } else if gr.preflag != 0 {
        const PREAMP: [u8; 10] = [1, 1, 1, 1, 2, 2, 3, 3, 3, 2];
        for i in 0..10 {
            iscf[11 + i] = iscf[11 + i].wrapping_add(PREAMP[i]);
        }
    }
    let gain_exp = gr.global_gain as i32 - 4 - 210 - if is_ms_stereo(hdr) { 2 } else { 0 };
    let gain = ldexp_q2((1 << (MAX_SCFI / 4)) as f32, MAX_SCFI - gain_exp);
    for i in 0..nl + ns {
        scf[i] = ldexp_q2(gain, (iscf[i] as i32) << scf_shift);
    }
}

fn pow_43(mut x: i32) -> f32 {
    if x < 129 {
        return POW43[(16 + x) as usize];
    }
    let mut mult = 256.0;
    if x < 1024 {
        mult = 16.0;
        x <<= 3;
    }
    let sign = 2 * x & 64;
    let frac = ((x & 63) - sign) as f32 / ((x & !63) + sign) as f32;
    POW43[(16 + ((x + sign) >> 6)) as usize] * (1.0 + frac * ((4.0 / 3.0) + frac * (2.0 / 9.0))) * mult
}

/// The bit cache the Huffman decoder reads through.
struct Cache<'a> {
    buf: &'a [u8],
    next: usize,
    cache: u32,
    sh: i32,
}

impl Cache<'_> {
    fn byte(&self, i: usize) -> u32 {
        self.buf.get(i).copied().unwrap_or(0) as u32
    }
    fn peek(&self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.cache >> (32 - n)
        }
    }
    fn flush(&mut self, n: u32) {
        self.cache = if n >= 32 { 0 } else { self.cache << n };
        self.sh += n as i32;
    }
    fn check(&mut self) {
        while self.sh >= 0 {
            self.cache |= self.byte(self.next) << self.sh;
            self.next += 1;
            self.sh -= 8;
        }
    }
    fn pos(&self) -> i64 {
        self.next as i64 * 8 - 24 + self.sh as i64
    }
}

fn huffman(dst: &mut [f32], bs: &mut Bs, gr: &GrInfo, scf: &[f32], limit: usize) {
    let mut one = 0.0f32;
    let mut ireg = 0;
    let mut big_val_cnt = gr.big_values as i32;
    let sfb = gr.sfbtab();
    let (mut si, mut sci, mut d) = (0usize, 0usize, 0usize);
    let start = bs.pos / 8;
    let mut c = Cache { buf: bs.buf, next: start, cache: 0, sh: (bs.pos & 7) as i32 - 8 };
    c.cache = (((c.byte(start) * 256 + c.byte(start + 1)) * 256 + c.byte(start + 2)) * 256 + c.byte(start + 3)) << (bs.pos & 7);
    c.next += 4;

    'big: while big_val_cnt > 0 && ireg < 3 {
        let tab_num = gr.table_select[ireg] as usize;
        let mut sfb_cnt = gr.region_count[ireg] as i32;
        ireg += 1;
        let base = TABINDEX[tab_num] as i32;
        let linbits = LINBITS[tab_num] as u32;
        loop {
            let np = *sfb.get(si).unwrap_or(&0) as i32 / 2;
            si += 1;
            let mut pairs = big_val_cnt.min(np);
            one = *scf.get(sci).unwrap_or(&0.0);
            sci += 1;
            if pairs <= 0 {
                break 'big;
            }
            loop {
                let mut w = 5u32;
                let mut leaf = TABS[(base + c.peek(w) as i32) as usize] as i32;
                while leaf < 0 {
                    c.flush(w);
                    w = (leaf & 7) as u32;
                    leaf = TABS[(base + c.peek(w) as i32 - (leaf >> 3)) as usize] as i32;
                }
                c.flush((leaf >> 8) as u32);
                for _ in 0..2 {
                    let mut lsb = leaf & 0x0F;
                    if d < dst.len() {
                        if linbits != 0 && lsb == 15 {
                            lsb += c.peek(linbits) as i32;
                            c.flush(linbits);
                            c.check();
                            dst[d] = one * pow_43(lsb) * if (c.cache as i32) < 0 { -1.0 } else { 1.0 };
                        } else {
                            dst[d] = POW43[(16 + lsb - 16 * (c.cache >> 31) as i32) as usize] * one;
                        }
                    }
                    c.flush((lsb != 0) as u32);
                    d += 1;
                    leaf >>= 4;
                }
                c.check();
                pairs -= 1;
                if pairs == 0 {
                    break;
                }
            }
            big_val_cnt -= np;
            if big_val_cnt <= 0 {
                break;
            }
            sfb_cnt -= 1;
            if sfb_cnt < 0 {
                break;
            }
        }
    }

    let mut np = 1 - big_val_cnt;
    loop {
        if d + 4 > dst.len() {
            break;
        }
        let cb: &[u8] = if gr.count1_table != 0 { &TAB33 } else { &TAB32 };
        let mut leaf = cb[c.peek(4) as usize] as i32;
        if leaf & 8 == 0 {
            leaf = cb[((leaf >> 3) as u32 + ((c.cache << 4) >> (32 - (leaf & 3) as u32))) as usize] as i32;
        }
        c.flush((leaf & 7) as u32);
        if c.pos() > limit as i64 {
            break;
        }
        // Reload the scale factor at each band edge; a zero band ends the spectrum.
        np -= 1;
        if np == 0 {
            np = *sfb.get(si).unwrap_or(&0) as i32 / 2;
            si += 1;
            if np == 0 {
                break;
            }
            one = *scf.get(sci).unwrap_or(&0.0);
            sci += 1;
        }
        for s in 0..2 {
            if leaf & (128 >> s) != 0 {
                dst[d + s] = if (c.cache as i32) < 0 { -one } else { one };
                c.flush(1);
            }
        }
        np -= 1;
        if np == 0 {
            np = *sfb.get(si).unwrap_or(&0) as i32 / 2;
            si += 1;
            if np == 0 {
                break;
            }
            one = *scf.get(sci).unwrap_or(&0.0);
            sci += 1;
        }
        for s in 2..4 {
            if leaf & (128 >> s) != 0 {
                dst[d + s] = if (c.cache as i32) < 0 { -one } else { one };
                c.flush(1);
            }
        }
        c.check();
        d += 4;
    }
    bs.pos = limit;
}

fn midside_stereo(g: &mut [f32], at: usize, n: usize) {
    for i in at..at + n {
        let (a, b) = (g[i], g[i + 576]);
        g[i] = a + b;
        g[i + 576] = a - b;
    }
}

fn intensity_stereo_band(g: &mut [f32], at: usize, n: usize, kl: f32, kr: f32) {
    for i in at..at + n {
        g[i + 576] = g[i] * kr;
        g[i] *= kl;
    }
}

fn stereo_top_band(right: &[f32], sfb: &[u8], nbands: usize) -> [i32; 3] {
    let mut max_band = [-1i32; 3];
    let mut r = 0;
    for i in 0..nbands {
        let mut k = 0;
        while k < sfb[i] as usize {
            if right[r + k] != 0.0 || right[r + k + 1] != 0.0 {
                max_band[i % 3] = i as i32;
                break;
            }
            k += 2;
        }
        r += sfb[i] as usize;
    }
    max_band
}

fn stereo_process(g: &mut [f32], ist_pos: &[u8], sfb: &[u8], hdr: &[u8], max_band: [i32; 3], mpeg2_sh: i32) {
    const PAN: [f32; 14] = [0.0, 1.0, 0.21132487, 0.78867513, 0.36602540, 0.63397460, 0.5, 0.5, 0.63397460, 0.36602540, 0.78867513, 0.21132487, 1.0, 0.0];
    let mpeg1 = test_mpeg1(hdr);
    let max_pos = if mpeg1 { 7 } else { 64 };
    let mut at = 0;
    let mut i = 0;
    while i < sfb.len() && sfb[i] != 0 {
        let n = sfb[i] as usize;
        let ipos = ist_pos.get(i).copied().unwrap_or(0) as u32;
        if i as i32 > max_band[i % 3] && ipos < max_pos {
            let s = if test_ms_stereo(hdr) { 1.41421356 } else { 1.0 };
            let (kl, kr) = if mpeg1 {
                (PAN[2 * ipos as usize], PAN[2 * ipos as usize + 1])
            } else {
                let kr = ldexp_q2(1.0, (((ipos + 1) >> 1) << mpeg2_sh) as i32);
                if ipos & 1 != 0 {
                    (kr, 1.0)
                } else {
                    (1.0, kr)
                }
            };
            intensity_stereo_band(g, at, n, kl * s, kr * s);
        } else if test_ms_stereo(hdr) {
            midside_stereo(g, at, n);
        }
        at += n;
        i += 1;
    }
}

fn intensity_stereo(g: &mut [f32], ist_pos: &mut [u8], gr: &[GrInfo], hdr: &[u8]) {
    let n_sfb = gr[0].n_long_sfb as usize + gr[0].n_short_sfb as usize;
    let max_blocks = if gr[0].n_short_sfb != 0 { 3 } else { 1 };
    let mut max_band = stereo_top_band(&g[576..], gr[0].sfbtab(), n_sfb);
    if gr[0].n_long_sfb != 0 {
        let m = max_band[0].max(max_band[1]).max(max_band[2]);
        max_band = [m; 3];
    }
    for i in 0..max_blocks {
        let default_pos = if test_mpeg1(hdr) { 3 } else { 0 };
        let itop = n_sfb - max_blocks + i;
        let prev = itop as i32 - max_blocks as i32;
        ist_pos[itop] = if max_band[i] >= prev { default_pos } else { ist_pos[prev as usize] };
    }
    stereo_process(g, ist_pos, gr[0].sfbtab(), hdr, max_band, (gr[1].scalefac_compress & 1) as i32);
}

fn reorder(g: &mut [f32], scratch: &mut [f32], sfb: &[u8]) {
    let (mut src, mut dst, mut si) = (0, 0, 0);
    while si < sfb.len() && sfb[si] != 0 {
        let len = sfb[si] as usize;
        for _ in 0..len {
            scratch[dst] = g[src];
            scratch[dst + 1] = g[src + len];
            scratch[dst + 2] = g[src + 2 * len];
            dst += 3;
            src += 1;
        }
        si += 3;
        src += 2 * len;
    }
    g[..dst].copy_from_slice(&scratch[..dst]);
}

fn antialias(g: &mut [f32], nbands: i32) {
    const AA: [[f32; 8]; 2] = [
        [0.85749293, 0.88174200, 0.94962865, 0.98331459, 0.99551782, 0.99916056, 0.99989920, 0.99999316],
        [0.51449576, 0.47173197, 0.31337745, 0.18191320, 0.09457419, 0.04096558, 0.01419856, 0.00369997],
    ];
    for b in 0..nbands.max(0) as usize {
        let o = b * 18;
        for i in 0..8 {
            let u = g[o + 18 + i];
            let d = g[o + 17 - i];
            g[o + 18 + i] = u * AA[0][i] - d * AA[1][i];
            g[o + 17 - i] = u * AA[1][i] + d * AA[0][i];
        }
    }
}

fn dct3_9(y: &mut [f32; 9]) {
    let (mut s0, mut s2, mut s4, mut s6, mut s8) = (y[0], y[2], y[4], y[6], y[8]);
    let mut t0 = s0 + s6 * 0.5;
    s0 -= s6;
    let mut t4 = (s4 + s2) * 0.93969262;
    let mut t2 = (s8 + s2) * 0.76604444;
    s6 = (s4 - s8) * 0.17364818;
    s4 += s8 - s2;
    s2 = s0 - s4 * 0.5;
    y[4] = s4 + s0;
    s8 = t0 - t2 + s6;
    s0 = t0 - t4 + t2;
    s4 = t0 + t4 - s6;
    let (mut s1, mut s3, mut s5, mut s7) = (y[1], y[3], y[5], y[7]);
    s3 *= 0.86602540;
    t0 = (s5 + s1) * 0.98480775;
    t4 = (s5 - s7) * 0.34202014;
    t2 = (s1 + s7) * 0.64278761;
    s1 = (s1 - s5 - s7) * 0.86602540;
    s5 = t0 - s3 - t2;
    s7 = t4 - s3 - t0;
    s3 = t4 + s3 - t2;
    y[0] = s4 - s7;
    y[1] = s2 + s1;
    y[2] = s0 - s3;
    y[3] = s8 + s5;
    y[5] = s8 - s5;
    y[6] = s0 + s3;
    y[7] = s2 - s1;
    y[8] = s4 + s7;
}

const TWID9: [f32; 18] = [
    0.73727734, 0.79335334, 0.84339145, 0.88701083, 0.92387953, 0.95371695, 0.97629601, 0.99144486, 0.99904822, 0.67559021, 0.60876143, 0.53729961, 0.46174861, 0.38268343, 0.30070580, 0.21643961, 0.13052619,
    0.04361938,
];

fn imdct36(g: &mut [f32], overlap: &mut [f32], window: &[f32; 18], nbands: usize) {
    for j in 0..nbands {
        let (gb, ob) = (j * 18, j * 9);
        let mut co = [0.0f32; 9];
        let mut si = [0.0f32; 9];
        co[0] = -g[gb];
        si[0] = g[gb + 17];
        for i in 0..4 {
            si[8 - 2 * i] = g[gb + 4 * i + 1] - g[gb + 4 * i + 2];
            co[1 + 2 * i] = g[gb + 4 * i + 1] + g[gb + 4 * i + 2];
            si[7 - 2 * i] = g[gb + 4 * i + 4] - g[gb + 4 * i + 3];
            co[2 + 2 * i] = -(g[gb + 4 * i + 3] + g[gb + 4 * i + 4]);
        }
        dct3_9(&mut co);
        dct3_9(&mut si);
        si[1] = -si[1];
        si[3] = -si[3];
        si[5] = -si[5];
        si[7] = -si[7];
        for i in 0..9 {
            let ovl = overlap[ob + i];
            let sum = co[i] * TWID9[9 + i] + si[i] * TWID9[i];
            overlap[ob + i] = co[i] * TWID9[i] - si[i] * TWID9[9 + i];
            g[gb + i] = ovl * window[i] - sum * window[9 + i];
            g[gb + 17 - i] = ovl * window[9 + i] + sum * window[i];
        }
    }
}

fn idct3(x0: f32, x1: f32, x2: f32) -> [f32; 3] {
    let m1 = x1 * 0.86602540;
    let a1 = x0 - x2 * 0.5;
    [a1 + m1, x0 + x2, a1 - m1]
}

fn imdct12(x: &[f32], dst: &mut [f32], overlap: &mut [f32]) {
    const TWID3: [f32; 6] = [0.79335334, 0.92387953, 0.99144486, 0.60876143, 0.38268343, 0.13052619];
    let co = idct3(-x[0], x[6] + x[3], x[12] + x[9]);
    let mut si = idct3(x[15], x[12] - x[9], x[6] - x[3]);
    si[1] = -si[1];
    for i in 0..3 {
        let ovl = overlap[i];
        let sum = co[i] * TWID3[3 + i] + si[i] * TWID3[i];
        overlap[i] = co[i] * TWID3[i] - si[i] * TWID3[3 + i];
        dst[i] = ovl * TWID3[2 - i] - sum * TWID3[5 - i];
        dst[5 - i] = ovl * TWID3[5 - i] + sum * TWID3[2 - i];
    }
}

fn imdct_short(g: &mut [f32], overlap: &mut [f32], nbands: usize) {
    for b in 0..nbands {
        let (gb, ob) = (b * 18, b * 9);
        let mut tmp = [0.0f32; 18];
        tmp.copy_from_slice(&g[gb..gb + 18]);
        g[gb..gb + 6].copy_from_slice(&overlap[ob..ob + 6]);
        imdct12(&tmp, &mut g[gb + 6..gb + 12], &mut overlap[ob + 6..ob + 9]);
        imdct12(&tmp[1..], &mut g[gb + 12..gb + 18], &mut overlap[ob + 6..ob + 9]);
        let (lo, hi) = overlap[ob..ob + 9].split_at_mut(6);
        imdct12(&tmp[2..], lo, hi);
    }
}

fn change_sign(g: &mut [f32]) {
    for b in 0..16 {
        let o = 18 + 36 * b;
        for i in (1..18).step_by(2) {
            g[o + i] = -g[o + i];
        }
    }
}

fn imdct_gr(g: &mut [f32], overlap: &mut [f32], block_type: u8, n_long_bands: usize) {
    const MDCT_WINDOW: [[f32; 18]; 2] = [
        [0.99904822, 0.99144486, 0.97629601, 0.95371695, 0.92387953, 0.88701083, 0.84339145, 0.79335334, 0.73727734, 0.04361938, 0.13052619, 0.21643961, 0.30070580, 0.38268343, 0.46174861, 0.53729961, 0.60876143, 0.67559021],
        [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.99144486, 0.92387953, 0.79335334, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.13052619, 0.38268343, 0.60876143],
    ];
    if n_long_bands != 0 {
        imdct36(g, overlap, &MDCT_WINDOW[0], n_long_bands);
    }
    let (g, overlap) = (&mut g[18 * n_long_bands..], &mut overlap[9 * n_long_bands..]);
    if block_type == SHORT_BLOCK_TYPE {
        imdct_short(g, overlap, 32 - n_long_bands);
    } else {
        imdct36(g, overlap, &MDCT_WINDOW[(block_type == STOP_BLOCK_TYPE) as usize], 32 - n_long_bands);
    }
}

// ---- Synthesis ----------------------------------------------------------------------------

fn dct_ii(g: &mut [f32], n: usize) {
    const SEC: [f32; 24] = [
        10.19000816, 0.50060302, 0.50241929, 3.40760851, 0.50547093, 0.52249861, 2.05778098, 0.51544732, 0.56694406, 1.48416460, 0.53104258, 0.64682180, 1.16943991, 0.55310392, 0.78815460, 0.97256821, 0.58293498,
        1.06067765, 0.83934963, 0.62250412, 1.72244716, 0.74453628, 0.67480832, 5.10114861,
    ];
    for k in 0..n {
        let mut t = [[0.0f32; 8]; 4];
        for i in 0..8 {
            let x0 = g[k + i * 18];
            let x1 = g[k + (15 - i) * 18];
            let x2 = g[k + (16 + i) * 18];
            let x3 = g[k + (31 - i) * 18];
            let t0 = x0 + x3;
            let t1 = x1 + x2;
            let t2 = (x1 - x2) * SEC[3 * i];
            let t3 = (x0 - x3) * SEC[3 * i + 1];
            t[0][i] = t0 + t1;
            t[1][i] = (t0 - t1) * SEC[3 * i + 2];
            t[2][i] = t3 + t2;
            t[3][i] = (t3 - t2) * SEC[3 * i + 2];
        }
        for x in t.iter_mut() {
            let (mut x0, mut x1, mut x2, mut x3, mut x4, mut x5, mut x6, mut x7) = (x[0], x[1], x[2], x[3], x[4], x[5], x[6], x[7]);
            let mut xt = x0 - x7;
            x0 += x7;
            x7 = x1 - x6;
            x1 += x6;
            x6 = x2 - x5;
            x2 += x5;
            x5 = x3 - x4;
            x3 += x4;
            x4 = x0 - x3;
            x0 += x3;
            x3 = x1 - x2;
            x1 += x2;
            x[0] = x0 + x1;
            x[4] = (x0 - x1) * 0.70710677;
            x5 += x6;
            x6 = (x6 + x7) * 0.70710677;
            x7 += xt;
            x3 = (x3 + x4) * 0.70710677;
            x5 -= x7 * 0.198912367;
            x7 += x5 * 0.382683432;
            x5 -= x7 * 0.198912367;
            x0 = xt - x6;
            xt += x6;
            x[1] = (xt + x7) * 0.50979561;
            x[2] = (x4 + x3) * 0.54119611;
            x[3] = (x0 - x5) * 0.60134488;
            x[5] = (x0 + x5) * 0.89997619;
            x[6] = (x4 - x3) * 1.30656302;
            x[7] = (xt - x7) * 2.56291556;
        }
        let mut y = k;
        for i in 0..7 {
            g[y] = t[0][i];
            g[y + 18] = t[2][i] + t[3][i] + t[3][i + 1];
            g[y + 2 * 18] = t[1][i] + t[1][i + 1];
            g[y + 3 * 18] = t[2][i + 1] + t[3][i] + t[3][i + 1];
            y += 4 * 18;
        }
        g[y] = t[0][7];
        g[y + 18] = t[2][7] + t[3][7];
        g[y + 2 * 18] = t[1][7];
        g[y + 3 * 18] = t[3][7];
    }
}

const SCALE: f32 = 1.0 / 32768.0;

fn synth_pair(pcm: &mut [f32], p: usize, nch: usize, lins: &[f32], z: usize) {
    let zz = |k: usize| lins[z + k * 64];
    let mut a = (zz(14) - zz(0)) * 29.0;
    a += (zz(1) + zz(13)) * 213.0;
    a += (zz(12) - zz(2)) * 459.0;
    a += (zz(3) + zz(11)) * 2037.0;
    a += (zz(10) - zz(4)) * 5153.0;
    a += (zz(5) + zz(9)) * 6574.0;
    a += (zz(8) - zz(6)) * 37489.0;
    a += zz(7) * 75038.0;
    pcm[p] = a * SCALE;
    let z2 = |k: usize| lins[z + 2 + k * 64];
    let mut a = z2(14) * 104.0;
    a += z2(12) * 1567.0;
    a += z2(10) * 9727.0;
    a += z2(8) * 64019.0;
    a += z2(6) * -9975.0;
    a += z2(4) * -45.0;
    a += z2(2) * 146.0;
    a += z2(0) * -5.0;
    pcm[p + 16 * nch] = a * SCALE;
}

/// One pair of subband samples through the filterbank. `xl` indexes `g` (the right channel is
/// 576 after it), `dl` indexes `pcm`, `l` indexes `lins`.
fn synth(g: &[f32], xl: usize, pcm: &mut [f32], dl: usize, nch: usize, lins: &mut [f32], l: usize) {
    let xr = xl + 576 * (nch - 1);
    let dr = dl + (nch - 1);
    let zlin = l + 15 * 64;
    lins[zlin + 4 * 15] = g[xl + 18 * 16];
    lins[zlin + 4 * 15 + 1] = g[xr + 18 * 16];
    lins[zlin + 4 * 15 + 2] = g[xl];
    lins[zlin + 4 * 15 + 3] = g[xr];
    lins[zlin + 4 * 31] = g[xl + 1 + 18 * 16];
    lins[zlin + 4 * 31 + 1] = g[xr + 1 + 18 * 16];
    lins[zlin + 4 * 31 + 2] = g[xl + 1];
    lins[zlin + 4 * 31 + 3] = g[xr + 1];
    synth_pair(pcm, dr, nch, lins, l + 4 * 15 + 1);
    synth_pair(pcm, dr + 32 * nch, nch, lins, l + 4 * 15 + 64 + 1);
    synth_pair(pcm, dl, nch, lins, l + 4 * 15);
    synth_pair(pcm, dl + 32 * nch, nch, lins, l + 4 * 15 + 64);
    let mut w = 0;
    for i in (0..15usize).rev() {
        let mut a = [0.0f32; 4];
        let mut b = [0.0f32; 4];
        lins[zlin + 4 * i] = g[xl + 18 * (31 - i)];
        lins[zlin + 4 * i + 1] = g[xr + 18 * (31 - i)];
        lins[zlin + 4 * i + 2] = g[xl + 1 + 18 * (31 - i)];
        lins[zlin + 4 * i + 3] = g[xr + 1 + 18 * (31 - i)];
        lins[zlin + 4 * (i + 16)] = g[xl + 1 + 18 * (1 + i)];
        lins[zlin + 4 * (i + 16) + 1] = g[xr + 1 + 18 * (1 + i)];
        lins[zlin + 4 * i - 64 + 2] = g[xl + 18 * (1 + i)];
        lins[zlin + 4 * i - 64 + 3] = g[xr + 18 * (1 + i)];
        // S0(0) S2(1) S1(2) S2(3) S1(4) S2(5) S1(6) S2(7)
        for k in 0..8usize {
            let (w0, w1) = (WIN[w], WIN[w + 1]);
            w += 2;
            let vz = zlin + 4 * i - k * 64;
            let vy = zlin + 4 * i - (15 - k) * 64;
            for j in 0..4 {
                let (z, y) = (lins[vz + j], lins[vy + j]);
                if k == 0 {
                    b[j] = z * w1 + y * w0;
                    a[j] = z * w0 - y * w1;
                } else if k % 2 == 1 {
                    b[j] += z * w1 + y * w0;
                    a[j] += y * w1 - z * w0;
                } else {
                    b[j] += z * w1 + y * w0;
                    a[j] += z * w0 - y * w1;
                }
            }
        }
        pcm[dr + (15 - i) * nch] = a[1] * SCALE;
        pcm[dr + (17 + i) * nch] = b[1] * SCALE;
        pcm[dl + (15 - i) * nch] = a[0] * SCALE;
        pcm[dl + (17 + i) * nch] = b[0] * SCALE;
        pcm[dr + (47 - i) * nch] = a[3] * SCALE;
        pcm[dr + (49 + i) * nch] = b[3] * SCALE;
        pcm[dl + (47 - i) * nch] = a[2] * SCALE;
        pcm[dl + (49 + i) * nch] = b[2] * SCALE;
    }
}

fn synth_granule(qmf_state: &mut [f32; 960], g: &mut [f32], nbands: usize, nch: usize, pcm: &mut [f32], lins: &mut [f32]) {
    for i in 0..nch {
        dct_ii(&mut g[576 * i..], nbands);
    }
    lins[..960].copy_from_slice(qmf_state);
    lins[960..960 + 64 * nbands].fill(0.0);
    for i in (0..nbands).step_by(2) {
        synth(g, i, pcm, 32 * nch * i, nch, lins, i * 64);
    }
    if nch == 1 {
        for i in (0..960).step_by(2) {
            qmf_state[i] = lins[nbands * 64 + i];
        }
    } else {
        qmf_state.copy_from_slice(&lins[nbands * 64..nbands * 64 + 960]);
    }
}

// ---- Frames -------------------------------------------------------------------------------

fn is_null_or_tag(h: &[u8], bytes_left: usize) -> bool {
    h[..4] == [0, 0, 0, 0] || (bytes_left == 128 && &h[..3] == b"TAG")
}

fn match_frame(h: &[u8], mp3_bytes: usize, frame_bytes: usize) -> bool {
    let mut i = 0;
    for nmatch in 0..MAX_FRAME_SYNC_MATCHES {
        i += hdr_frame_bytes(&h[i..], frame_bytes) + hdr_padding(&h[i..]);
        if i + HDR_SIZE > mp3_bytes {
            return nmatch > 0;
        }
        if is_null_or_tag(&h[i..], mp3_bytes - i) {
            return nmatch > 0;
        }
        if !hdr_compare(h, &h[i..]) {
            return false;
        }
    }
    true
}

/// The first real frame in `mp3`: (its offset, its bytes with padding), or (len, 0).
fn find_frame(mp3: &[u8], free_format_bytes: &mut usize) -> (usize, usize) {
    let n = mp3.len();
    let mut i = 0;
    while i + HDR_SIZE < n {
        let h = &mp3[i..];
        if hdr_valid(h) {
            let mut frame_bytes = hdr_frame_bytes(h, *free_format_bytes);
            let mut frame_and_padding = frame_bytes + hdr_padding(h);
            let mut k = HDR_SIZE;
            while frame_bytes == 0 && k < MAX_FREE_FORMAT_FRAME_SIZE && i + 2 * k < n - HDR_SIZE {
                if hdr_compare(h, &h[k..]) {
                    let fb = k - hdr_padding(h);
                    let nextfb = fb + hdr_padding(&h[k..]);
                    if !(i + k + nextfb + HDR_SIZE > n || !hdr_compare(h, &h[k + nextfb..])) {
                        frame_and_padding = k;
                        frame_bytes = fb;
                        *free_format_bytes = fb;
                    }
                }
                k += 1;
            }
            if (frame_bytes != 0 && i + frame_and_padding <= n && match_frame(h, n - i, frame_bytes)) || (i == 0 && frame_and_padding == n) {
                return (i, frame_and_padding);
            }
            *free_format_bytes = 0;
        }
        i += 1;
    }
    (n, 0)
}

/// What one decoded frame was.
#[derive(Clone, Copy, Default, Debug)]
pub struct FrameInfo {
    /// Bytes used (skipped garbage included).
    pub frame_bytes: usize,
    pub channels: usize,
    pub hz: u32,
}

pub struct Decoder {
    mdct_overlap: [[f32; 9 * 32]; 2],
    qmf_state: [f32; 960],
    reserv: usize,
    free_format_bytes: usize,
    header: [u8; 4],
    reserv_buf: [u8; MAX_BITRESERVOIR_BYTES],
    // Scratch.
    maindata: Vec<u8>,
    gr_info: [GrInfo; 4],
    grbuf: Vec<f32>,
    scf: [f32; 40],
    syn: Vec<f32>,
    ist_pos: [[u8; 40]; 2],
}

impl Default for Decoder {
    fn default() -> Decoder {
        Decoder {
            mdct_overlap: [[0.0; 288]; 2],
            qmf_state: [0.0; 960],
            reserv: 0,
            free_format_bytes: 0,
            header: [0; 4],
            reserv_buf: [0; MAX_BITRESERVOIR_BYTES],
            maindata: vec![0; MAX_BITRESERVOIR_BYTES + MAX_L3_FRAME_PAYLOAD_BYTES],
            gr_info: [GrInfo::default(); 4],
            grbuf: vec![0.0; 1152],
            scf: [0.0; 40],
            syn: vec![0.0; 33 * 64],
            ist_pos: [[0; 40]; 2],
        }
    }
}

impl Decoder {
    fn reset(&mut self) {
        self.mdct_overlap = [[0.0; 288]; 2];
        self.qmf_state = [0.0; 960];
        self.reserv = 0;
        self.free_format_bytes = 0;
        self.header = [0; 4];
    }

    /// Decode the next frame of `mp3` into `pcm` (interleaved, room for `MAX_SAMPLES` per
    /// channel). Returns samples per channel (0: none this time; check `frame_bytes`).
    pub fn decode_frame(&mut self, mp3: &[u8], pcm: &mut [f32]) -> (usize, FrameInfo) {
        let mut info = FrameInfo::default();
        let mut i = 0;
        let mut frame_size = 0;
        self.ist_pos = [[0; 40]; 2];
        if mp3.len() > 4 && self.header[0] == 0xff && hdr_compare(&self.header, mp3) {
            frame_size = hdr_frame_bytes(mp3, self.free_format_bytes) + hdr_padding(mp3);
            if frame_size != mp3.len() && (frame_size + HDR_SIZE > mp3.len() || !hdr_compare(mp3, &mp3[frame_size..])) {
                frame_size = 0;
            }
        }
        if frame_size == 0 {
            self.reset();
            let (at, size) = find_frame(mp3, &mut self.free_format_bytes);
            i = at;
            frame_size = size;
            if frame_size == 0 || i + frame_size > mp3.len() {
                info.frame_bytes = i;
                return (0, info);
            }
        }
        let hdr = &mp3[i..i + HDR_SIZE];
        self.header.copy_from_slice(hdr);
        info.frame_bytes = i + frame_size;
        info.channels = if is_mono(hdr) { 1 } else { 2 };
        info.hz = hdr_sample_rate_hz(hdr);
        let layer = 4 - get_layer(hdr);
        if layer != 3 {
            // Layers I and II: skipped (music is Layer III).
            return (0, info);
        }
        let body = &mp3[i + HDR_SIZE..i + frame_size];
        let mut bs = Bs::new(body, frame_size - HDR_SIZE);
        if is_crc(hdr) {
            bs.get_bits(16);
        }
        let hdr = self.header;
        let main_data_begin = read_side_info(&mut bs, &mut self.gr_info, &hdr);
        if main_data_begin < 0 || bs.pos > bs.limit {
            self.reset();
            return (0, info);
        }
        // Restore the bit reservoir.
        let main_data_begin = main_data_begin as usize;
        let frame_bytes = (bs.limit - bs.pos) / 8;
        let bytes_have = self.reserv.min(main_data_begin);
        let from = self.reserv.saturating_sub(main_data_begin);
        self.maindata[..bytes_have].copy_from_slice(&self.reserv_buf[from..from + bytes_have]);
        let src = bs.pos / 8;
        let take = frame_bytes.min(body.len().saturating_sub(src)).min(self.maindata.len() - bytes_have);
        self.maindata[bytes_have..bytes_have + take].copy_from_slice(&body[src..src + take]);
        let success = self.reserv >= main_data_begin;
        let maindata = std::mem::take(&mut self.maindata);
        let mut mbs = Bs::new(&maindata, bytes_have + take);
        let nch = info.channels;
        if success {
            let granules = if test_mpeg1(&hdr) { 2 } else { 1 };
            for igr in 0..granules {
                self.grbuf.fill(0.0);
                self.l3_decode(&mut mbs, igr * nch, nch, &hdr);
                let mut grbuf = std::mem::take(&mut self.grbuf);
                let mut syn = std::mem::take(&mut self.syn);
                synth_granule(&mut self.qmf_state, &mut grbuf, 18, nch, &mut pcm[igr * 576 * nch..], &mut syn);
                self.grbuf = grbuf;
                self.syn = syn;
            }
        }
        // Save the reservoir.
        let mut pos = mbs.pos.div_ceil(8);
        let mut remains = (mbs.limit / 8).saturating_sub(pos);
        if remains > MAX_BITRESERVOIR_BYTES {
            pos += remains - MAX_BITRESERVOIR_BYTES;
            remains = MAX_BITRESERVOIR_BYTES;
        }
        if remains > 0 {
            self.reserv_buf[..remains].copy_from_slice(&maindata[pos..pos + remains]);
        }
        self.reserv = remains;
        self.maindata = maindata;
        (if success { hdr_frame_samples(&hdr) } else { 0 }, info)
    }

    fn l3_decode(&mut self, bs: &mut Bs, first: usize, nch: usize, hdr: &[u8; 4]) {
        for ch in 0..nch {
            let gr = self.gr_info[first + ch];
            let limit = bs.pos + gr.part_23_length as usize;
            decode_scalefactors(hdr, &mut self.ist_pos[ch], bs, &gr, &mut self.scf, ch);
            huffman(&mut self.grbuf[576 * ch..576 * ch + 576], bs, &gr, &self.scf, limit);
        }
        if test_i_stereo(hdr) {
            let gr = [self.gr_info[first], self.gr_info[(first + 1).min(3)]];
            intensity_stereo(&mut self.grbuf, &mut self.ist_pos[1], &gr, hdr);
        } else if is_ms_stereo(hdr) {
            midside_stereo(&mut self.grbuf, 0, 576);
        }
        for ch in 0..nch {
            let gr = self.gr_info[first + ch];
            let mut aa_bands = 31;
            let n_long_bands = (if gr.mixed_block_flag != 0 { 2 } else { 0 }) << (get_my_sample_rate(hdr) == 2) as u32;
            let g = &mut self.grbuf[576 * ch..576 * ch + 576];
            if gr.n_short_sfb != 0 {
                aa_bands = n_long_bands as i32 - 1;
                reorder(&mut g[n_long_bands * 18..], &mut self.syn, &gr.sfbtab()[gr.n_long_sfb as usize..]);
            }
            antialias(g, aa_bands);
            imdct_gr(g, &mut self.mdct_overlap[ch], gr.block_type, n_long_bands);
            change_sign(g);
        }
    }
}

/// A whole (short) mp3 decoded once, mixed to mono: for voice lines and effects.
pub fn decode_mono(data: &[u8]) -> Result<(Vec<f32>, u32), String> {
    let mut start = 0;
    if data.len() >= 10 && &data[..3] == b"ID3" {
        let size = data[6..10].iter().fold(0usize, |a, &b| (a << 7) | (b & 0x7F) as usize);
        start = (10 + size + if data[5] & 0x10 != 0 { 10 } else { 0 }).min(data.len());
    }
    let (mut dec, mut pcm, mut out, mut rate, mut pos) = (Decoder::default(), vec![0.0f32; MAX_SAMPLES * 2], Vec::new(), 0, start);
    while pos < data.len() {
        let (n, info) = dec.decode_frame(&data[pos..], &mut pcm);
        if info.frame_bytes == 0 {
            break;
        }
        pos += info.frame_bytes;
        if n > 0 {
            rate = info.hz;
            if info.channels == 2 {
                out.extend((0..n).map(|k| (pcm[2 * k] + pcm[2 * k + 1]) * 0.5));
            } else {
                out.extend_from_slice(&pcm[..n]);
            }
        }
    }
    if rate == 0 {
        return Err("no MPEG audio frames".into());
    }
    Ok((out, rate))
}

// ---- A looping stream ---------------------------------------------------------------------

/// A whole mp3 file in memory, decoded a frame at a time and looping forever.
pub struct Stream {
    data: Arc<[u8]>,
    /// Where the audio starts (after any ID3v2 tag), and where the next frame is read.
    start: usize,
    pos: usize,
    dec: Decoder,
    pcm: Vec<f32>,
    pub rate: u32,
    pub channels: usize,
    /// How many times it has run to its end and carried on from the start.
    pub wraps: u32,
}

impl Stream {
    /// Ready to play, or an error if no frame decodes.
    pub fn new(data: Arc<[u8]>) -> Result<Stream, String> {
        let mut start = 0;
        if data.len() >= 10 && &data[..3] == b"ID3" {
            let size = data[6..10].iter().fold(0usize, |a, &b| (a << 7) | (b & 0x7F) as usize);
            start = (10 + size + if data[5] & 0x10 != 0 { 10 } else { 0 }).min(data.len());
        }
        let mut s = Stream { data, start, pos: start, dec: Decoder::default(), pcm: vec![0.0; MAX_SAMPLES * 2], rate: 0, channels: 0, wraps: 0 };
        // Find the first frame for its rate and channels, then start over.
        let mut out = Vec::new();
        for _ in 0..64 {
            if s.next_into(&mut out) && !out.is_empty() {
                break;
            }
        }
        if s.rate == 0 {
            return Err("no MPEG audio frames".into());
        }
        s.pos = s.start;
        s.wraps = 0;
        s.dec = Decoder::default();
        Ok(s)
    }

    /// Decode the next frame onto `out` as stereo pairs; at the end, carry on from the start.
    /// False if nothing could be decoded at all.
    pub fn next_into(&mut self, out: &mut Vec<[f32; 2]>) -> bool {
        let mut wrapped = false;
        loop {
            let (n, info) = self.dec.decode_frame(&self.data[self.pos..], &mut self.pcm);
            if info.frame_bytes == 0 {
                // The end: back to the start (once per call, so a bad file cannot spin).
                if wrapped {
                    return false;
                }
                wrapped = true;
                self.wraps += 1;
                self.pos = self.start;
                continue;
            }
            self.pos += info.frame_bytes;
            if n > 0 {
                self.rate = info.hz;
                self.channels = info.channels;
                if info.channels == 2 {
                    out.extend((0..n).map(|k| [self.pcm[2 * k], self.pcm[2 * k + 1]]));
                } else {
                    out.extend((0..n).map(|k| [self.pcm[k], self.pcm[k]]));
                }
                return true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(name: &str) -> Arc<[u8]> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/music").join(name);
        Arc::from(std::fs::read(p).unwrap())
    }

    #[test]
    fn the_shipped_tracks_decode_to_real_music() {
        for name in ["Dungeon.mp3", "Dungeon2.mp3", "Dungeon3.mp3", "Dungeon4.mp3", "Dungeon5.mp3", "EventBoss.mp3", "EventBoss2.mp3", "Loop1.mp3", "Loop2.mp3", "Loop3.mp3", "Loop4.mp3", "Loop5.mp3", "Loop6.mp3", "Loop7.mp3", "Loop8.mp3"] {
            let mut s = Stream::new(track(name)).unwrap();
            assert_eq!((s.rate, s.channels), (48000, 2), "{name}");
            let mut out = Vec::new();
            while out.len() < 48000 * 4 {
                assert!(s.next_into(&mut out));
            }
            let peak = out.iter().flatten().fold(0.0f32, |a, &v| a.max(v.abs()));
            let rms = (out.iter().flatten().map(|v| v * v).sum::<f32>() / (out.len() * 2) as f32).sqrt();
            assert!(out.iter().flatten().all(|v| v.is_finite()), "{name}");
            assert!(peak > 0.1 && peak < 1.5, "{name}: peak {peak}");
            assert!(rms > 0.01, "{name}: rms {rms}");
        }
    }

    #[test]
    fn junk_is_not_music() {
        assert!(Stream::new(Arc::from(vec![7u8; 5000])).is_err());
    }

    /// `LOTL_MP3_DUMP=file cargo test --release -p lw-client dump_mp3 -- --ignored`: the
    /// decoded Lobby1 as raw stereo f32, to compare with another decoder.
    #[test]
    #[ignore]
    fn dump_mp3() {
        let mut s = Stream::new(track(&std::env::var("LOTL_MP3_TRACK").unwrap_or("Lobby1.mp3".into()))).unwrap();
        let mut out = Vec::new();
        let mut frames = 0;
        while frames < 20000 && s.pos < s.data.len() && s.next_into(&mut out) {
            frames += 1;
            if s.pos >= s.data.len() {
                break;
            }
        }
        let bytes: Vec<u8> = out.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(std::env::var("LOTL_MP3_DUMP").unwrap_or("mp3.f32".into()), bytes).unwrap();
    }
}
