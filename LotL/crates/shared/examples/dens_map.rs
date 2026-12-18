//! Draw every dungeon style side by side: `cargo run -p lw-shared --example dens_map -- SEED out.ppm`.
//! Walls black, lava orange, other ground by kind, homes white, boss magenta, path blue,
//! the hall's gate red. The cave is first.
use lw_shared::terrain::*;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let out = args.get(2).cloned().unwrap_or_else(|| "dens.ppm".into());
    let n = lw_shared::dungeon::DEN_SIDE;
    let styles = lw_shared::dens::STYLES as i32;
    let (w, h) = ((n + 2) * styles, n);
    let mut px = vec![[0u8; 3]; (w * h) as usize];
    for s in 0..styles {
        let l = lw_shared::dens::layout(s as u8, seed).unwrap();
        let ox = s * (n + 2);
        let mut put = |x: i32, y: i32, c: [u8; 3]| px[(y * w + ox + x) as usize] = c;
        for y in 0..n {
            for x in 0..n {
                put(x, y, match l.tiles[(y * n + x) as usize] {
                    WALL => [15, 10, 20],
                    LAVA => [240, 110, 30],
                    DIRT => [120, 95, 70],
                    ROCK => [105, 105, 110],
                    SWAMP => [80, 105, 70],
                    CONCRETE => [150, 150, 150],
                    RUBBLE => [120, 115, 105],
                    ASH => [75, 65, 75],
                    _ => [100, 100, 120],
                });
            }
        }
        for p in l.path.windows(2) {
            let k = (p[1].0 - p[0].0).abs().max((p[1].1 - p[0].1).abs()).max(1);
            for i in 0..=k {
                put(p[0].0 + (p[1].0 - p[0].0) * i / k, p[0].1 + (p[1].1 - p[0].1) * i / k, [60, 120, 255]);
            }
        }
        for &(x, y) in &l.homes {
            put(x, y, [255, 255, 255]);
        }
        for x in l.gate.0..=l.gate.2 {
            put(x, l.gate.1, [255, 40, 40]);
        }
        put(l.boss.0, l.boss.1, [255, 0, 255]);
    }
    let mut bytes = format!("P6 {w} {h} 255\n").into_bytes();
    for p in px {
        bytes.extend_from_slice(&p);
    }
    std::fs::write(out, bytes).unwrap();
}
