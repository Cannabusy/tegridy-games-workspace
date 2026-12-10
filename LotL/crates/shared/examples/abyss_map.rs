//! Draw an Abyss layout as a picture: `cargo run -p lw-shared --example abyss_map -- SEED out.ppm`.
//! Floor grey, ash dark, lava orange, walls black, gates red, homes white, elites gold, path blue.
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1);
    let out = args.get(2).cloned().unwrap_or_else(|| "abyss.ppm".into());
    let (w, h) = (168, 232);
    let l = lw_shared::abyss::layout(seed, w, h);
    let mut px = vec![[0u8; 3]; (w * h) as usize];
    for (i, &t) in l.tiles.iter().enumerate() {
        px[i] = match t {
            lw_shared::terrain::FLOOR => [110, 100, 120],
            lw_shared::terrain::ASH => [70, 60, 70],
            lw_shared::terrain::LAVA => [240, 110, 30],
            _ => [15, 10, 20],
        };
    }
    for &(x0, y0, x1, y1) in &l.gates {
        for y in y0..=y1 {
            for x in x0..=x1 {
                px[(y * w + x) as usize] = [220, 30, 30];
            }
        }
    }
    for p in l.path.windows(2) {
        let n = (p[1].0 - p[0].0).abs().max((p[1].1 - p[0].1).abs()).max(1);
        for k in 0..=n {
            let (x, y) = (p[0].0 + (p[1].0 - p[0].0) * k / n, p[0].1 + (p[1].1 - p[0].1) * k / n);
            px[(y * w + x) as usize] = [60, 120, 255];
        }
    }
    for (i, &(x, y)) in l.homes.iter().enumerate() {
        px[(y * w + x) as usize] = if l.elites.contains(&i) { [255, 210, 60] } else { [255, 255, 255] };
    }
    let (bx, by) = l.boss;
    px[(by * w + bx) as usize] = [255, 0, 255];
    let mut bytes = format!("P6 {w} {h} 255\n").into_bytes();
    for p in px {
        bytes.extend_from_slice(&p);
    }
    std::fs::write(out, bytes).unwrap();
}
