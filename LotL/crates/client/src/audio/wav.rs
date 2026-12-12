//! Reading `.wav` files: PCM (8, 16, 24 or 32 bit) or float, any rate and channel count,
//! into mono samples at the mixer's rate.

/// The samples of a `.wav`, mixed to mono and resampled to `rate`.
pub fn decode(bytes: &[u8], rate: u32) -> Result<Vec<f32>, String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a .wav file".into());
    }
    let (mut fmt, mut data) = (None, None);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]) as usize;
        let body = &bytes[at + 8..(at + 8 + size).min(bytes.len())];
        match id {
            b"fmt " if body.len() >= 16 => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        at += 8 + size + (size & 1);
    }
    let (fmt, data) = (fmt.ok_or("no fmt chunk")?, data.ok_or("no data chunk")?);
    let u16_at = |i: usize| u16::from_le_bytes([fmt[i], fmt[i + 1]]);
    let mut tag = u16_at(0);
    let channels = u16_at(2).max(1) as usize;
    let src_rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
    let bits = u16_at(14);
    if tag == 0xFFFE && fmt.len() >= 26 {
        // WAVE_FORMAT_EXTENSIBLE: the real format is the first two bytes of the sub-format.
        tag = u16_at(24);
    }
    let width = (bits as usize).div_ceil(8);
    if src_rate == 0 || width == 0 {
        return Err("bad fmt chunk".into());
    }
    let sample = |b: &[u8]| -> Option<f32> {
        Some(match (tag, bits) {
            (1, 8) => (b[0] as f32 - 128.0) / 128.0,
            (1, 16) => i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0,
            (1, 24) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
            (1, 32) => i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
            (3, 32) => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            _ => return None,
        })
    };
    let frame = width * channels;
    let mut mono = Vec::with_capacity(data.len() / frame);
    for f in data.chunks_exact(frame) {
        let mut sum = 0.0;
        for c in f.chunks_exact(width) {
            sum += sample(c).ok_or_else(|| format!("unsupported format (tag {tag}, {bits} bit)"))?;
        }
        mono.push(sum / channels as f32);
    }
    Ok(resample(&mono, src_rate, rate))
}

/// Linear resampling: plenty for short effects and voice.
pub fn resample(pcm: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || pcm.is_empty() {
        return pcm.to_vec();
    }
    let n = (pcm.len() as u64 * to as u64 / from as u64) as usize;
    let step = from as f64 / to as f64;
    (0..n)
        .map(|i| {
            let p = i as f64 * step;
            let k = p as usize;
            let t = (p - k as f64) as f32;
            let a = pcm[k.min(pcm.len() - 1)];
            let b = pcm[(k + 1).min(pcm.len() - 1)];
            a + (b - a) * t
        })
        .collect()
}

#[cfg(test)]
mod tests {
    fn wav(channels: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut v = b"RIFF".to_vec();
        v.extend((36 + data.len() as u32).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(1u16.to_le_bytes());
        v.extend(channels.to_le_bytes());
        v.extend(rate.to_le_bytes());
        v.extend((rate * channels as u32 * 2).to_le_bytes());
        v.extend((channels * 2).to_le_bytes());
        v.extend(16u16.to_le_bytes());
        v.extend(b"LIST");
        v.extend(3u32.to_le_bytes());
        v.extend([1, 2, 3, 0]);
        v.extend(b"data");
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        v
    }

    #[test]
    fn stereo_16_bit_mixes_to_mono() {
        let pcm = super::decode(&wav(2, 44_100, &[16384, -16384, 16384, 16384]), 44_100).unwrap();
        assert_eq!(pcm.len(), 2);
        assert!(pcm[0].abs() < 1e-6 && (pcm[1] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn other_rates_are_resampled() {
        let pcm = super::decode(&wav(1, 22_050, &[0; 1000]), 44_100).unwrap();
        assert_eq!(pcm.len(), 2000);
    }

    #[test]
    fn junk_is_refused() {
        assert!(super::decode(b"not a wav at all", 44_100).is_err());
    }
}
