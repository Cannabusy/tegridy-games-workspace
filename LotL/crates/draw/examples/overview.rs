//! Writes a picture of a whole generated realm, one pixel a tile: `cargo run --example overview -- 7 408 out.png`.
use lw_shared::content::Content;
use lw_shared::terrain::*;

const C: [u32; TILE_KINDS] = [
    0x22445A, 0x4A7C84, 0xC6B080, 0x5E7940, 0x3A5732, 0x4A553A, 0xD8DFE3, 0x7D7A74, 0xA7A49C, 0x6D8A4F, 0x202024, 0x544E5C, 0x2A2B2D, 0xE0261C, 0x93918A, 0x76603F, 0x4A4542, 0xE0561A, 0x553852, 0x6E6A62,
];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(7);
    let side = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(408);
    let out = a.get(3).cloned().unwrap_or("overview.png".into());
    let content = Content::shipped();
    let t = Terrain::generate(seed, side, &content.pois);
    let px: Vec<u32> = (0..side * side).map(|i| C[t.tile(i % side, i / side) as usize]).collect();
    std::fs::write(&out, lw_draw::png::encode_rgb(side as usize, side as usize, &px)).unwrap();
    println!("{} points of interest", t.pois.len());
    // One open spot deep inside each region, for `LOTL_LANDING=x,y` screenshots.
    for theme in 0..lw_shared::zones::THEMES as u8 {
        let deep = |x: i32, y: i32| (-6..=6).all(|d: i32| t.zone_tile(x, y + d) == theme && t.zone_tile(x + d, y) == theme);
        let spot = (0..t.island * t.island).map(|i| (i * 7919) % (t.island * t.island)).map(|i| (i % t.island, i / t.island)).find(|&(x, y)| x > 8 && y > 8 && x < t.island - 8 && y < t.island - 8 && !blocked(t.tile(x, y)) && deep(x, y));
        println!("  {}: {:?}", lw_shared::zones::THEME_NAMES[theme as usize], spot);
    }
    // Close-ups of the ground as the game draws it: `views` are (x, y) in tiles.
    let (texels, warp) = lw_draw::ground::textures();
    let views: Vec<(f32, f32)> = a.get(4).map(|v| v.split(';').filter_map(|p| p.split_once(',')).map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).collect()).unwrap_or_default();
    if std::env::var_os("BENCH").is_some() {
        let mut c = lw_draw::gfx::Canvas::new(1920, 1080);
        let g = lw_draw::gfx::Ground { tiles: &t.realm_grids[0].tiles, side: t.island, origin: (0, 0), texels: &texels, warp: &warp, drift: 0, bounds: (0, 0, t.island, t.island), outside: OCEAN };
        for tile in [20.0f32, 40.0, 64.0] {
            let start = std::time::Instant::now();
            for f in 0..30 {
                c.ground(&g, 1920, 200.0 + f as f32 * 0.3, 241.0, 1.0, 0.0, tile, 960.0, 540.0);
            }
            println!("tile {tile}: {:.2} ms a frame", start.elapsed().as_secs_f64() * 1000.0 / 30.0);
        }
    }
    for (i, &(x, y)) in views.iter().enumerate() {
        let mut c = lw_draw::gfx::Canvas::new(960, 600);
        let g = lw_draw::gfx::Ground { tiles: &t.realm_grids[0].tiles, side: t.island, origin: (0, 0), texels: &texels, warp: &warp, drift: 0, bounds: (0, 0, t.island, t.island), outside: OCEAN };
        c.ground(&g, 960, x, y, 1.0, 0.0, 40.0, 480.0, 300.0);
        std::fs::write(format!("{out}.view{i}.png"), lw_draw::png::encode_rgb(960, 600, &c.px)).unwrap();
    }
    for s in &t.pois {
        println!("  {} ring {} at {:?}", content.pois[s.def as usize].name, s.ring, s.corner);
    }
}
