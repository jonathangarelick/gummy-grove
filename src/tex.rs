//! Everything painted: procedural PBR material layers, the graffiti/sign decal atlas, and font atlases.
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::OnceLock;

pub const TEX: usize = 512;
pub const LAYERS: usize = 26;
pub const L_FLAT: u8 = 0;
pub const L_PLASTER: u8 = 1;
pub const L_BRICK: u8 = 2;
pub const L_CONC: u8 = 3;
pub const L_GROUND: u8 = 4;
pub const L_CORR: u8 = 5;
pub const L_WOOD: u8 = 6;
pub const L_SAND: u8 = 7;
pub const L_METAL: u8 = 8;
pub const L_RUST: u8 = 9;
pub const L_FABRIC: u8 = 10;
pub const L_HILL: u8 = 11;
pub const L_DOOR: u8 = 12;
pub const L_SHUTTER: u8 = 13;
pub const L_GRASS: u8 = 14;
/// The same courses as L_BRICK with other bricks in them; the shader picks one or the other for every single brick.
pub const L_BRICK2: u8 = 15;
/// Grey cement render: what is left where the paint has come off.
pub const L_RENDER: u8 = 16;
pub const L_SLAB: u8 = 17;
/// Granite setts, under the asphalt where it has worn away.
pub const L_SETT: u8 = 18;
pub const L_TILES: u8 = 19;
pub const L_MOSAIC: u8 = 20;
pub const L_LEAF: u8 = 21;
pub const L_BARK: u8 = 22;
pub const L_IRON: u8 = 23;
/// For the shader only: fine grain for surfaces close to the eye, and masks that say where walls and floors are worn.
pub const L_GRAIN: u8 = 24;
pub const L_WEAR: u8 = 25;

// ───────────────────────── noise ─────────────────────────
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ seed.wrapping_mul(0x9E3779B9);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffffff) as f32 / 16777216.0
}
fn sstep(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)] }
fn mul3(a: [f32; 3], k: f32) -> [f32; 3] { [a[0] * k, a[1] * k, a[2] * k] }
fn grey(c: f32) -> [f32; 3] { [c; 3] }

/// Tiling fractal noise for a whole layer, 0..1, with `fx` by `fy` lumps in its first octave. Rows share their work, which makes it cheap.
fn field(fx: usize, fy: usize, oct: u32, seed: u32) -> Vec<f32> {
    let n = TEX; let mut out = vec![0f32; n * n]; let norm: f32 = (0..oct).map(|o| 0.5f32.powi(o as i32)).sum();
    for o in 0..oct {
        let (fx, fy, s, amp) = (fx << o, fy << o, seed + o * 17, 0.5f32.powi(o as i32) / norm);
        let at = |f: usize| -> Vec<(usize, usize, f32)> {
            (0..n).map(|x| { let p = (x as f32 + 0.5) / n as f32 * f as f32; let i = p as usize; let t = p - i as f32; (i % f, (i + 1) % f, t * t * (3.0 - 2.0 * t)) }).collect()
        };
        let (xs, ys) = (at(fx), at(fy)); let mut row = vec![0f32; fx];
        for y in 0..n {
            let (a, b, t) = ys[y]; for (i, r) in row.iter_mut().enumerate() { *r = mix(hash(i as i32, a as i32, s), hash(i as i32, b as i32, s), t); }
            for (p, &(a, b, t)) in out[y * n..(y + 1) * n].iter_mut().zip(&xs) { *p += amp * mix(row[a], row[b], t); }
        }
    }
    out
}
/// Fine grain that runs in no direction: white noise softened `soft` times, spread about as wide as a `field`.
fn grain(soft: u32, seed: u32) -> Vec<f32> {
    let n = TEX; let mut f: Vec<f32> = (0..n * n).map(|i| hash(i as i32, 1, seed) - 0.5).collect(); let mut g = f.clone();
    for _ in 0..soft {
        for (o, r) in g.chunks_exact_mut(n).zip(f.chunks_exact(n)) {
            for x in 1..n - 1 { o[x] = r[x] * 0.5 + (r[x - 1] + r[x + 1]) * 0.25; } o[0] = r[0] * 0.5 + (r[n - 1] + r[1]) * 0.25; o[n - 1] = r[n - 1] * 0.5 + (r[n - 2] + r[0]) * 0.25;
        }
        for y in 0..n { let (a, b) = (&g[(y + n - 1) % n * n..][..n], &g[(y + 1) % n * n..][..n]); for (x, o) in f[y * n..(y + 1) * n].iter_mut().enumerate() { *o = g[y * n + x] * 0.5 + (a[x] + b[x]) * 0.25; } }
    }
    let k = 0.15 / (f.iter().map(|v| v * v).sum::<f32>() / f.len() as f32).sqrt(); for v in &mut f { *v = (0.5 + *v * k).clamp(0.0, 1.0); } f
}
/// Spread a field evenly over 0..1, so that a threshold of 0.8 picks out exactly a fifth of it.
fn even(mut f: Vec<f32>) -> Vec<f32> {
    let (lo, hi) = f.iter().fold((f32::MAX, f32::MIN), |m, v| (m.0.min(*v), m.1.max(*v))); let s = 1023.9 / (hi - lo).max(1e-6);
    let mut bins = [0u32; 1025]; for v in &f { bins[((v - lo) * s) as usize + 1] += 1; } for i in 1..1025 { bins[i] += bins[i - 1]; }
    let k = 1.0 / f.len() as f32; for v in &mut f { let p = (*v - lo) * s; let i = p as usize; *v = mix(bins[i] as f32, bins[i + 1] as f32, p - i as f32) * k; } f
}
fn wrap(v: f32) -> usize { (v.floor() as i32).rem_euclid(TEX as i32) as usize }
/// Scattered points, one to a cell of an `fx` by `fy` grid.
struct Cells { fx: i32, fy: i32, p: Vec<[f32; 3]> }
impl Cells {
    fn new(fx: i32, fy: i32, jit: f32, seed: u32) -> Cells {
        let one = |c: i32| { let (i, j) = (c % fx, c / fx); [0.5 + (hash(i, j, seed) - 0.5) * jit, 0.5 + (hash(i, j, seed + 1) - 0.5) * jit, hash(i, j, seed + 2)] };
        Cells { fx, fy, p: (0..fx * fy).map(one).collect() }
    }
    /// Distance to the border between the two nearest points, distance to the nearest one, its own random number, and where it is.
    fn at(&self, u: f32, v: f32) -> (f32, f32, f32, f32, f32) {
        let (x, y) = (u * self.fx as f32, v * self.fy as f32); let (i, j) = (x.floor() as i32, y.floor() as i32);
        let near: [[f32; 3]; 9] = std::array::from_fn(|n| {
            let (a, b) = (i + n as i32 % 3 - 1, j + n as i32 / 3 - 1); let p = self.p[(b.rem_euclid(self.fy) * self.fx + a.rem_euclid(self.fx)) as usize];
            [a as f32 + p[0] - x, b as f32 + p[1] - y, p[2]]
        });
        let (at, d) = near.iter().enumerate().map(|(n, p)| (n, p[0] * p[0] + p[1] * p[1])).fold((0, 9.0f32), |m, c| if c.1 < m.1 { c } else { m }); let b = near[at];
        let border = |p: &[f32; 3]| { let (dx, dy) = (p[0] - b[0], p[1] - b[1]); ((p[0] + b[0]) * dx + (p[1] + b[1]) * dy) * 0.5 / dx.hypot(dy).max(1e-4) };
        let edge = near.iter().enumerate().filter(|(n, _)| *n != at).map(|(_, p)| border(p)).fold(9.0f32, f32::min);
        (edge, d.sqrt(), b[2], (x + b[0]) / self.fx as f32, (y + b[1]) / self.fy as f32)
    }
}
/// Hairline cracks: walks that keep their heading, jink at every step, fork now and then and thin out towards the end. How dark each texel is, 0..1.
fn cracks(count: u32, len: f32, wide: f32, seed: u32) -> Vec<f32> {
    let mut out = vec![0f32; TEX * TEX]; let mut c = 0; let mut r = |a: f32, b: f32| { c += 1; mix(a, b, hash(c, 7, seed)) };
    let mut todo: Vec<[f32; 4]> = (0..count).map(|_| [r(0.0, 512.0), r(0.0, 512.0), r(0.0, TAU), len * r(0.4, 1.0)]).collect();
    while let Some([mut x, mut y, mut a, mut left]) = todo.pop() {
        while left > 0.0 {
            let (h, l, w) = (a + r(-0.75, 0.75), r(3.0, 11.0), wide * (0.35 + 0.65 * (left / len).min(1.0))); let (dx, dy) = (h.cos() * l, h.sin() * l);
            for py in (y.min(y + dy) - 2.0) as i32..=(y.max(y + dy) + 2.0) as i32 { for px in (x.min(x + dx) - 2.0) as i32..=(x.max(x + dx) + 2.0) as i32 {
                let (qx, qy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y); let t = ((qx * dx + qy * dy) / (l * l)).clamp(0.0, 1.0); let d = (qx - dx * t).hypot(qy - dy * t);
                let o = &mut out[wrap(py as f32) * TEX + wrap(px as f32)]; *o = o.max((w - d + 0.5).clamp(0.0, 1.0) * w.min(1.0));
            } }
            (x, y, left) = (x + dx, y + dy, left - l); a += r(-0.16, 0.16);
            if left > 25.0 && r(0.0, 1.0) < 0.09 { todo.push([x, y, a + r(0.6, 1.3) * if r(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 }, left * r(0.3, 0.8)]); }
        }
    }
    out
}

// ───────────────────────── materials ─────────────────────────
/// A texel: colour, height, roughness, and a spare number, see `layer`.
struct Px { rgb: [f32; 3], h: f32, rough: f32, a: f32 }
/// Every texel of a layer from its place on the tile; `u` runs across, `v` runs up.
fn each<T>(f: impl Fn(usize, f32, f32) -> T) -> Vec<T> { (0..TEX * TEX).map(|i| f(i, ((i % TEX) as f32 + 0.5) / TEX as f32, ((i / TEX) as f32 + 0.5) / TEX as f32)).collect() }
/// 1 if so, 0 if not.
fn on(b: bool) -> f32 { b as i32 as f32 }

/// Bricks along and courses up one tile of the brick layers, and how far a course is shifted along. The shader knows these too.
const BOND: (f32, f32) = (7.0, 10.0);
fn shift(row: f32) -> f32 { 0.5 * row.rem_euclid(2.0) + 0.1 * (row.rem_euclid(10.0) * 2.4).sin() }

/// Bare hollow clay bricks, 28 by 19 cm, grooved along their length, in thick grey mortar that was never pointed.
fn bricks(odd: bool) -> Vec<Px> {
    let (sq, coarse, fine, smear, lump) = (field(26, 34, 3, 201), field(48, 64, 3, 202), grain(1, 203), even(field(5, 9, 4, 204)), field(12, 12, 4, 205));
    let sd = if odd { 60 } else { 40 };
    each(|i, u, v| {
        let ry = v * BOND.1; let row = ry.floor(); let x = u * BOND.0 + shift(row); let col = x.floor();
        let (cx, cy) = ((col as i32).rem_euclid(7), row as i32); let id = |k: u32| hash(cx, cy, sd + k);
        let (mx, my) = ((x - col - 0.5) * 0.2857, (ry - row - 0.5) * 0.2); // metres from the middle of the brick
        let (px, py) = (mx + (id(1) - 0.5) * 0.004, my + mx * (id(2) - 0.5) * 0.035 + (id(3) - 0.5) * 0.004);
        // how far the mortar has been squeezed out over each side of the brick; along the top it sags down over the face
        let (s, g, f) = (sq[i], coarse[i], fine[i]); let q = sstep(0.42, 0.72, s); let chip = sstep(0.72, 0.8, lump[i] + id(4) * if odd { 0.3 } else { 0.2 } - 0.12);
        let side = 0.1365 - px.abs() - q * 0.007 - (g - 0.5) * 0.004;
        let (top, low) = (0.092 - py - sstep(0.5, 0.75, s) * 0.016 - (g - 0.5) * 0.004, 0.093 + py - q * 0.004 - (g - 0.5) * 0.004);
        let inside = side.min(top).min(low); let brick = sstep(-0.0015, 0.0025, inside - chip * sstep(0.03, 0.0, inside) * 0.02);
        // the clay: pale orange to dusty red, one end often baked paler than the other
        let bake = 0.5 + (px / 0.14) * (id(6) - 0.5) * 1.4;
        let clay = mix3([0.755, 0.55, 0.445], [0.665, 0.445, 0.36], (id(5) * 0.6 + bake * 0.4 + (lump[i] - 0.5) * 0.5).clamp(0.0, 1.0));
        let k = 0.9 + id(7) * 0.13 + (g - 0.5) * 0.16 + (f - 0.5) * 0.16;
        let gy = (py + 0.095) / 0.19 * 10.0; let groove = sstep(0.24, 0.06, (gy - gy.floor() - 0.5).abs()) * sstep(0.004, 0.012, inside) * (0.55 + 0.45 * id(8));
        let mut rgb = mul3(clay, k * (1.0 - groove * 0.14)); let mut h = 0.5 - groove * 0.17 + (g - 0.5) * 0.12 + (f - 0.5) * 0.1 - sstep(0.008, 0.0, inside) * 0.12; let mut dark = 0.0;
        // a few were laid the wrong way round, holes to the front, or have had a corner of their face knocked off
        let kind = id(9); let (holes, broken) = (kind < if odd { 0.1 } else { 0.007 }, kind > if odd { 0.93 } else { 0.993 });
        if holes || broken {
            let (hx, hy) = if holes { (px / 0.0665, py / 0.088) } else { (px / 0.3 + 0.5, py / 0.0475) }; let (fx, fy) = (hx - hx.floor() - 0.5, hy - hy.floor() - 0.5);
            let r = if holes { ((fx / 0.36).abs().powi(4) + (fy / 0.38).abs().powi(4)).powf(0.25) } else { fy.abs() / 0.36 };
            let from = ((px - 0.09 * (id(11) - 0.5).signum()) / 0.07).hypot((py - 0.05 * (id(12) - 0.5).signum()) / 0.065);
            let gone = if holes { 1.0 } else { sstep(0.0, 0.08, 1.0 - from + (lump[i] - 0.5) * 1.6 + (g - 0.5) * 0.7) };
            let hole = sstep(1.05, 0.88, r + (g - 0.5) * 0.12) * sstep(0.008, 0.016, inside) * gone;
            rgb = mix3(mul3(clay, k * (1.0 - gone * 0.06)), [0.13, 0.075, 0.055], hole); h = mix(h, 0.34, gone * 0.8) - hole * 0.6; dark = hole;
        }
        // cement: smeared over the faces with the trowel, and in the joints
        let grey = mul3([0.655, 0.63, 0.59], 0.82 + g * 0.26 + (f - 0.5) * 0.26 + (s - 0.5) * 0.14);
        let film = sstep(0.8, 0.97, smear[i] + (g - 0.5) * 0.3 + (id(10) - 0.5) * if odd { 0.25 } else { 0.12 }) * 0.6 * (1.0 - dark);
        rgb = mix3(rgb, grey, film); h += film * (f - 0.4) * 0.12;
        let mh = 0.3 + q * 0.42 + (g - 0.5) * 0.4 + (f - 0.5) * 0.34;
        Px { rgb: mix3(grey, rgb, brick), h: mix(mh, h, brick), rough: 0.93 - brick * 0.05, a: (1.0 - brick) * sstep(0.6, 0.3, q) + dark * brick }
    })
}

/// One material layer; most tiles cover two metres. The spare number says how soon the paint comes off here (doors, shutters, corrugated and flat
/// iron), what keeps its own colour (grout and, on far-away houses, everything but the wall; above a half it also lights up at night), or where dirt settles.
fn layer(l: u8) -> Vec<Px> {
    match l {
        L_PLASTER => {
            let (wave, mid, fine, dust, cr) = (field(4, 3, 4, 1), field(18, 18, 3, 2), grain(1, 3), field(5, 5, 4, 4), cracks(7, 300.0, 0.8, 5));
            each(|i, u, v| {
                // strokes of the roller, each a little fatter or thinner than the one beside it
                let x = u * 9.0 + (mid[i] - 0.5) * 0.14; let b = x.floor(); let y = v * 2.0 + hash(b as i32 % 9, 1, 6); let up = sstep(0.44, 0.5, (y.fract() - 0.5).abs());
                let stroke = mix(hash(b as i32 % 9, y as i32 % 2, 7), 0.5, up) - 0.5; let ridge = sstep(0.06, 0.0, 0.5 - (x - b - 0.5).abs());
                let c = 0.925 + stroke * 0.035 + (dust[i] - 0.5) * 0.06 + (mid[i] - 0.5) * 0.05 + (fine[i] - 0.5) * 0.06;
                Px { rgb: [c, c * 0.998, c * 0.99], h: wave[i] * 2.2 + mid[i] * 0.55 + fine[i] * 0.16 + ridge * 0.05 - cr[i] * 0.4, rough: 0.84 + dust[i] * 0.12 - stroke * 0.06, a: cr[i] }
            })
        }
        L_BRICK | L_BRICK2 => bricks(l == L_BRICK2),
        L_RENDER => {
            let (wave, mid, fine, patch, arc, cr) = (field(5, 5, 4, 11), field(22, 22, 3, 12), grain(1, 13), field(4, 4, 5, 14), field(6, 40, 3, 15), cracks(5, 200.0, 0.9, 16));
            each(|i, _, _| {
                let c = 0.64 + (patch[i] - 0.5) * 0.12 + (mid[i] - 0.5) * 0.12 + (fine[i] - 0.5) * 0.22 + (arc[i] - 0.5) * 0.07 - cr[i] * 0.2;
                Px { rgb: [c, c * 0.968, c * 0.905], h: wave[i] * 2.0 + mid[i] * 0.7 + fine[i] * 0.4 + arc[i] * 0.35 - cr[i] * 0.4, rough: 0.94, a: cr[i] }
            })
        }
        L_CONC => {
            // cast between boards: their grain, the fins of cement between them, a few air bubbles
            let (ring, blot, fine, wob, pit) = (field(5, 90, 3, 21), field(4, 5, 5, 22), grain(1, 23), field(6, 6, 2, 24), Cells::new(30, 30, 0.95, 25));
            each(|i, u, v| {
                let y = v * 9.0 + (wob[i] - 0.5) * 0.06; let b = y.floor(); let x = u * 2.0 + hash(b as i32 % 9, 2, 26); let id = hash(b as i32 % 9, x as i32 % 2, 27);
                let seam = sstep(0.045, 0.0, 0.5 - (y - b - 0.5).abs()).max(sstep(0.012, 0.0, 0.5 - (x.fract() - 0.5).abs()) * 0.8);
                let p = pit.at(u, v); let hole = sstep(1.2, 0.7, (p.1 + (fine[i] - 0.5) * 0.12) / (0.07 + 0.7 * (p.2 - 0.84))) * on(p.2 > 0.84);
                let c = 0.65 + (id - 0.5) * 0.04 + (blot[i] - 0.5) * 0.19 + (ring[i] - 0.5) * 0.06 + (fine[i] - 0.5) * 0.17 - hole * 0.14 - seam * 0.03;
                Px { rgb: [c, c * 0.985, c * 0.95], h: (id - 0.5) * 0.3 + ring[i] * 0.4 + fine[i] * 0.3 + seam * 0.4 - hole * 0.6, rough: 0.86 - blot[i] * 0.08, a: hole.max(seam * 0.5) }
            })
        }
        L_SLAB => {
            // floated by hand, trodden smooth, with the gravel coming through here and there
            let (wave, mid, fine, stain, bare) = (field(5, 5, 4, 31), field(20, 20, 4, 32), grain(1, 33), field(5, 5, 5, 34), even(field(6, 6, 4, 35)));
            let (swirl, cr, peb) = (field(8, 30, 3, 36), cracks(6, 260.0, 0.9, 37), Cells::new(84, 84, 0.95, 38));
            each(|i, u, v| {
                let p = peb.at(u, v); let open = sstep(0.8, 0.95, bare[i] + (mid[i] - 0.5) * 0.3); let stone = sstep(0.06, 0.2, p.0) * open * on(p.2 > 0.35);
                let c = 0.66 + (stain[i] - 0.5) * 0.14 + (mid[i] - 0.5) * 0.1 + (fine[i] - 0.5) * 0.14 + (swirl[i] - 0.5) * 0.05 - open * 0.04 + stone * (p.2 - 0.6) * 0.26 - cr[i] * 0.22;
                let h = wave[i] * 1.7 + mid[i] * 0.45 + fine[i] * 0.22 + swirl[i] * 0.2 + stone * 0.3 - open * 0.1 - cr[i] * 0.5;
                Px { rgb: [c, c * (0.978 - stone * (1.0 - p.2) * 0.03), c * (0.935 - stone * (1.0 - p.2) * 0.05)], h, rough: 0.8 + open * 0.14 - stain[i] * 0.14, a: cr[i] }
            })
        }
        L_GROUND => {
            // asphalt gone grey; six metres to a tile, so a texel is a pebble
            let (wave, mid, fine, worn, speck, cr) = (field(6, 6, 4, 41), field(40, 40, 3, 42), grain(2, 43), field(6, 6, 5, 44), grain(0, 45), cracks(9, 420.0, 0.8, 46));
            let (net, gate) = (Cells::new(34, 34, 0.9, 47), even(field(4, 4, 3, 48)));
            each(|i, u, v| {
                let e = net.at(u + (mid[i] - 0.5) * 0.012, v + (fine[i] - 0.5) * 0.006); let k = cr[i].max(sstep(0.035, 0.0, e.0) * sstep(0.84, 0.94, gate[i]) * 0.7);
                let c = 0.5 + (worn[i] - 0.5) * 0.12 + (mid[i] - 0.5) * 0.1 + (fine[i] - 0.5) * 0.1 + (speck[i] - 0.5) * 0.2 - k * 0.12;
                Px { rgb: [c, c * 0.985, c * 0.955], h: wave[i] * 1.2 + mid[i] * 0.4 + fine[i] * 0.3 + speck[i] * 0.2 - k * 0.6, rough: 0.9 - worn[i] * 0.1, a: k }
            })
        }
        L_SETT => {
            let (mid, fine, wob) = (field(24, 24, 3, 51), grain(1, 52), field(9, 9, 2, 53));
            each(|i, u, v| {
                let y = v * 15.0 + (wob[i] - 0.5) * 0.35; let row = y.floor(); let r = (row as i32).rem_euclid(15);
                let x = u * 10.0 + hash(r, 0, 54) + (wob[(i + 9000) % wob.len()] - 0.5) * 0.3; let col = x.floor(); let id = |k: u32| hash((col as i32).rem_euclid(10), r, 55 + k);
                let (px, py) = ((x - col - 0.5) * 2.0 / (0.96 - id(1) * 0.1), (y - row - 0.5) * 2.0 / (0.94 - id(2) * 0.1)); let d = (px.abs().powi(5) + py.abs().powi(5)).powf(0.2) + (mid[i] - 0.5) * 0.22;
                let stone = sstep(1.03, 0.9, d); let k = 0.78 + id(3) * 0.3 + (fine[i] - 0.5) * 0.34 + (mid[i] - 0.5) * 0.14;
                let rock = mul3(mix3([0.52, 0.515, 0.505], if id(4) > 0.8 { [0.53, 0.49, 0.47] } else { [0.47, 0.475, 0.485] }, id(5)), k); let dirt = mul3([0.32, 0.295, 0.255], 0.8 + fine[i] * 0.4);
                let h = stone * (1.35 - d.clamp(0.0, 1.0).powi(4) * 0.75) + (fine[i] - 0.5) * 0.24 + (id(6) - 0.5) * 0.3;
                Px { rgb: mix3(dirt, rock, stone), h, rough: mix(0.98, 0.62 + fine[i] * 0.25, stone), a: 1.0 - stone }
            })
        }
        L_CORR => {
            // sheets with an overlap down one side and across the end, nailed through the crests; the paint goes first along the edges and under the nails
            let (rust, fine, run, fade, dent) = (field(10, 8, 5, 61), grain(1, 62), field(48, 3, 3, 63), field(4, 5, 4, 64), field(5, 5, 3, 65));
            let nail = |u: f32, v: f32| { let p = u * 22.0 + 0.25; ((p.fract() - 0.5).abs() / 22.0 + on(p as i32 % 4 != 1), ((v * 2.0 + 0.94).fract() - 0.5) * 0.5) };
            let lap = |u: f32, v: f32| (1.0 - v + 0.015 * hash((u * 2.0) as i32, 0, 66)).fract();
            let gone = even(each(|i, u, v| {
                let (nx, ny) = nail(u, v); let weep = sstep(0.009, 0.002, nx) * sstep(-0.22, -0.01, ny) * on(ny < 0.0); let edge = sstep(0.05, 0.0, lap(u, v)).max(sstep(0.03, 0.0, (u * 2.0).fract()) * 0.8);
                rust[i] + edge * 0.12 + weep * 0.1 + (run[i] - 0.5) * 0.28 + (fine[i] - 0.5) * 0.08 - 0.015 * (u * 22.0 * TAU).sin()
            }));
            each(|i, u, v| {
                let wave = 0.5 + 0.5 * (u * 22.0 * TAU).sin(); let (nx, ny) = nail(u, v); let head = sstep(0.0065, 0.0045, nx.hypot(ny));
                let c = 0.85 * (0.86 + fade[i] * 0.2 + (run[i] - 0.5) * 0.16 + (fine[i] - 0.5) * 0.06 - head * 0.3);
                Px { rgb: grey(c), h: wave + (dent[i] - 0.5) * 1.6 + sstep(0.0, 0.012, lap(u, v)) * 0.35 + head * 0.5, rough: 0.55 + fade[i] * 0.15, a: gone[i] }
            })
        }
        L_WOOD => {
            // boards of uneven width, butted here and there, nailed at the ends
            let (long, hair, mid) = (field(3, 60, 3, 71), field(9, 128, 3, 72), field(7, 26, 3, 73)); let cut = [0.0, 0.135, 0.235, 0.37, 0.485, 0.6, 0.72, 0.815, 0.93, 1.0];
            each(|i, u, v| {
                let b = (0..9).find(|&b| v < cut[b + 1]).unwrap_or(8); let id = |k: u32| hash(b as i32, 0, 74 + k); let w = cut[b + 1] - cut[b]; let y = (v - cut[b]) / w; let e = y.min(1.0 - y) * w;
                let (x, half) = ((u + id(1)).fract(), 0.35 + id(2) * 0.3); let second = x > half; let butt = if second { (x - half).min(1.0 - x) } else { x.min(half - x) };
                let gap = sstep(0.0045, 0.0012, e + (mid[i] - 0.5) * 0.004).max(sstep(0.003, 0.001, butt)); let tone = hash(b as i32, second as i32, 90);
                let away = (u - id(3)).abs(); let knot = sstep(0.05, 0.0, (away.min(1.0 - away) * 2.4).hypot((y - 0.3 - id(4) * 0.4) * w * 6.0)) * on(id(5) > 0.45);
                let ring = (((y - 0.5) * (5.0 + id(6) * 5.0) + (mid[i] - 0.5) * 4.0 + knot * 3.0) * TAU).sin() * 0.5 + 0.5; let nail = sstep(0.0042, 0.0025, (butt - 0.017).hypot((y - 0.5).abs() * w - w * 0.27));
                let k = 0.82 + tone * 0.26 + (long[i] - 0.5) * 0.24 + (hair[i] - 0.5) * 0.28 - ring * 0.07 - knot * 0.3; let old = sstep(0.45, 0.7, mid[i] + (tone - 0.5) * 0.3) * 0.4;
                let c = mul3(mix3([0.63, 0.51, 0.375], [0.58, 0.545, 0.49], old), k * (1.0 - gap * 0.8) * (1.0 - nail * 0.55));
                Px { rgb: c, h: hair[i] * 0.35 + long[i] * 0.25 + (1.0 - gap) * 0.9 + (tone - 0.5) * 0.3 - knot * 0.15 - nail * 0.2, rough: 0.78 + hair[i] * 0.1, a: 0.0 }
            })
        }
        L_SAND => {
            let (dune, mid, fine, scuff, peb) = (field(6, 6, 5, 81), field(30, 30, 3, 82), grain(1, 83), field(18, 9, 3, 84), Cells::new(64, 64, 0.95, 85));
            each(|i, u, v| {
                let p = peb.at(u, v); let stone = sstep(0.24, 0.1, p.1 + (fine[i] - 0.5) * 0.1) * on(p.2 > 0.94); let dip = sstep(0.62, 0.72, scuff[i]) * 0.5;
                let k = 0.9 + (dune[i] - 0.5) * 0.2 + (mid[i] - 0.5) * 0.12 + (fine[i] - 0.5) * 0.2 - dip * 0.1 + stone * (p.2 - 0.97) * 3.0;
                Px { rgb: mul3(mix3([0.76, 0.705, 0.61], [0.79, 0.75, 0.68], dune[i]), k), h: dune[i] * 1.4 + mid[i] * 0.5 + fine[i] * 0.3 - dip * 0.6 + stone * 0.4, rough: 1.0, a: 0.0 }
            })
        }
        L_METAL => {
            let (n, s, w) = (field(32, 32, 3, 71), grain(0, 91), field(6, 128, 3, 92));
            each(|i, _, _| Px { rgb: grey(0.965 + (n[i] - 0.5) * 0.05 + (w[i] - 0.5) * 0.05), h: n[i] * 0.15 + s[i] * 0.03 + w[i] * 0.08, rough: 0.36 + n[i] * 0.1, a: 0.0 })
        }
        L_RUST => {
            let (n, m, f) = (field(12, 12, 5, 101), field(36, 36, 3, 102), grain(1, 103));
            each(|i, _, _| {
                let t = (n[i] * 0.6 + m[i] * 0.4 - 0.5) * 1.9 + 0.5;
                Px { rgb: mul3(mix3([0.27, 0.15, 0.1], [0.56, 0.33, 0.2], t.clamp(0.0, 1.0)), 0.85 + f[i] * 0.3), h: m[i] * 0.7 + f[i] * 0.35, rough: 0.92, a: 0.0 }
            })
        }
        L_FABRIC => {
            let (fold, crease, soft) = (field(7, 2, 3, 111), field(14, 10, 4, 112), field(4, 4, 3, 113));
            each(|i, u, v| {
                let w = (u * TAU * 128.0).sin() * (v * TAU * 128.0).sin(); let c = 0.9 + w * 0.03 + (soft[i] - 0.5) * 0.1 + (fold[i] - 0.5) * 0.1; let ridge = 1.0 - (crease[i] * 2.0 - 1.0).abs() * 3.0;
                Px { rgb: grey(c), h: fold[i] * 5.0 + crease[i] * 1.6 + ridge.max(0.0) * 0.12 + w * 0.12, rough: 0.95, a: 0.0 }
            })
        }
        L_HILL => hill(),
        L_DOOR => {
            // six panels in a frame, painted more often than cleaned
            let (n, hair, chip) = (field(8, 8, 4, 121), field(60, 5, 3, 122), field(14, 20, 4, 123));
            let panel = |u: f32, v: f32| {
                let (lo, hi) = if v < 0.36 { (0.09, 0.36) } else if v < 0.72 { (0.41, 0.7) } else { (0.75, 0.93) }; ((0.31 - ((u * 2.0).fract() - 0.5).abs()) * 0.45).min((v - lo).min(hi - v) * 2.1)
            };
            let gone = even(each(|i, u, v| chip[i] + sstep(0.12, 0.0, v) * 0.1 + sstep(0.03, 0.0, u.min(1.0 - u)) * 0.05 - sstep(0.05, 0.075, panel(u, v)) * 0.03));
            each(|i, u, v| {
                let e = panel(u, v); let (rim, inn) = (sstep(0.0, 0.012, e) * sstep(0.036, 0.02, e), sstep(0.05, 0.075, e)); let foot = sstep(0.12, 0.0, v);
                let hand = sstep(0.16, 0.0, (u - 0.86).hypot((v - 0.49) * 2.2));
                let c = 0.88 + (n[i] - 0.5) * 0.16 + (hair[i] - 0.5) * 0.1 - rim * 0.12 - foot * 0.16 - hand * 0.12;
                Px { rgb: grey(c), h: 0.6 - rim * 0.55 + inn * 0.12 + hair[i] * 0.12, rough: 0.52 + n[i] * 0.2, a: gone[i] }
            })
        }
        L_SHUTTER => {
            let (dent, run, fine, rust, fade) = (field(5, 6, 3, 131), field(60, 3, 3, 132), grain(1, 133), field(16, 14, 5, 134), field(4, 4, 4, 135));
            let lip = |v: f32| sstep(0.1, 0.0, (v * 24.0).fract()); let gone = even(each(|i, _, v| rust[i] + lip(v) * 0.04 + (run[i] - 0.5) * 0.2));
            each(|i, _, v| {
                let curl = (1.0 - ((v * 24.0).fract() * 2.0 - 1.0).powi(2)).max(0.0).sqrt(); let lip = lip(v);
                let c = 0.7 + curl * 0.05 - lip * 0.2 + (fade[i] - 0.5) * 0.16 + (run[i] - 0.5) * 0.14 + (fine[i] - 0.5) * 0.05;
                Px { rgb: grey(c), h: curl * 0.9 - lip * 0.3 + (dent[i] - 0.5) * 2.6 + fine[i] * 0.05, rough: 0.5 + run[i] * 0.16, a: gone[i] }
            })
        }
        L_IRON => {
            let (n, fine, rust, run, dent) = (field(6, 6, 4, 141), grain(1, 142), field(16, 12, 5, 143), field(50, 4, 3, 144), field(4, 4, 3, 145));
            let gone = even(each(|i, _, _| rust[i] + (run[i] - 0.5) * 0.2));
            each(|i, _, _| Px { rgb: grey(0.9 + (n[i] - 0.5) * 0.14 + (run[i] - 0.5) * 0.1 + (fine[i] - 0.5) * 0.05), h: dent[i] * 1.6 + fine[i] * 0.1, rough: 0.46 + n[i] * 0.16, a: gone[i] })
        }
        L_GRASS => {
            let (n, m, f, tuft) = (field(6, 6, 5, 151), field(26, 26, 3, 152), grain(1, 153), Cells::new(26, 26, 0.95, 154));
            each(|i, u, v| {
                let t = tuft.at(u, v); let bush = sstep(0.55, 0.2, t.1) * on(t.2 > 0.45); let dry = sstep(0.4, 0.62, n[i]);
                let c = mix3(mix3([0.27, 0.36, 0.17], [0.47, 0.43, 0.25], dry), mix3([0.17, 0.28, 0.11], [0.26, 0.36, 0.14], t.2), bush * 0.85);
                Px { rgb: mul3(c, 0.72 + m[i] * 0.3 + f[i] * 0.26), h: m[i] * 0.6 + f[i] * 0.4 + bush * 1.2, rough: 1.0, a: 0.0 }
            })
        }
        L_TILES => {
            // glazed fifteen-centimetre squares, none quite flat, with the odd corner knocked off
            let (glaze, fine, grime, chip) = (field(9, 9, 4, 161), grain(1, 162), field(5, 5, 4, 163), field(40, 40, 3, 164));
            each(|i, u, v| {
                let (x, y) = (u * 13.0, v * 13.0); let (cx, cy) = (x.floor(), y.floor()); let id = |k: u32| hash(cx as i32, cy as i32, 165 + k); let (fx, fy) = (x - cx - 0.5, y - cy - 0.5);
                let corner = (fx - 0.5 * (id(2) - 0.5).signum()).hypot(fy - 0.5 * (id(6) - 0.5).signum()); let gone = on(id(1) > 0.97) * sstep(0.34, 0.28, corner + (chip[i] - 0.5) * 0.4);
                let e = (0.5 - fx.abs()).min(0.5 - fy.abs()); let tile = sstep(0.012, 0.03, e) * (1.0 - gone); let lip = sstep(0.1, 0.03, e);
                let c = 0.9 + (id(3) - 0.5) * 0.09 + (glaze[i] - 0.5) * 0.07 + lip * 0.02; let grout = mul3([0.62, 0.6, 0.56], 0.75 + grime[i] * 0.35 + (fine[i] - 0.5) * 0.2);
                let h = tile * (0.9 - lip * lip * 0.5) + (fx * (id(4) - 0.5) + fy * (id(5) - 0.5)) * 0.9 * tile + (glaze[i] - 0.5) * 0.25 + (1.0 - tile) * fine[i] * 0.2;
                Px { rgb: mix3(grout, [c, c, c * 0.985], tile), h, rough: mix(0.92, 0.13 + glaze[i] * 0.08 + grime[i] * 0.06, tile), a: 1.0 - tile }
            })
        }
        L_MOSAIC => {
            // small limestone and basalt cubes, laid by eye in waves two metres long
            let (fine, mid, stones) = (grain(1, 171), field(5, 5, 4, 172), Cells::new(38, 38, 0.62, 173));
            each(|i, u, v| {
                let (e, _, id, cx, cy) = stones.at(u, v); let black = on((cy * 2.0 + 0.27 * (cx * TAU).sin()).rem_euclid(1.0) < 0.44); let s = sstep(0.03, 0.1, e);
                let c = mul3(mix3([0.78, 0.755, 0.695], [0.225, 0.222, 0.225], black), 0.86 + id * 0.24 + (fine[i] - 0.5) * 0.14 + (mid[i] - 0.5) * 0.12);
                let h = s * (0.8 + sstep(0.0, 0.3, e) * 0.25 + (id - 0.5) * 0.3) + fine[i] * 0.1;
                Px { rgb: mix3(mul3([0.44, 0.4, 0.34], 0.8 + fine[i] * 0.4), c, s), h, rough: mix(0.95, 0.42 + fine[i] * 0.2 + id * 0.1, s), a: 1.0 - s }
            })
        }
        L_LEAF => leaves(),
        L_BARK => {
            // long plates with fissures between them, and a little moss
            let (warp, fine, moss, plate) = (field(9, 6, 3, 192), grain(1, 193), field(5, 4, 4, 194), Cells::new(20, 6, 0.9, 191));
            each(|i, u, v| {
                let p = plate.at(u + (warp[i] - 0.5) * 0.05, v + (warp[(i + 7000) % warp.len()] - 0.5) * 0.12); let deep = sstep(0.2, 0.02, p.0 + (fine[i] - 0.5) * 0.12);
                let c = 0.84 + (p.2 - 0.5) * 0.2 + (fine[i] - 0.5) * 0.24 + (warp[i] - 0.5) * 0.2 - deep * 0.4;
                let h = (1.0 - deep) * (0.8 + p.0 * 0.7) + (p.2 - 0.5) * 0.5 + fine[i] * 0.3;
                Px { rgb: mix3([c, c * 0.96, c * 0.9], [c * 0.72, c * 0.82, c * 0.55], sstep(0.58, 0.72, moss[i]) * 0.35), h, rough: 0.95, a: 0.0 }
            })
        }
        L_GRAIN => {
            let (a, b, pits) = (grain(1, 211), grain(6, 212), Cells::new(60, 60, 0.95, 213));
            each(|i, u, v| { let p = pits.at(u, v); let h = 0.5 + (a[i] - 0.5) * 0.9 + (b[i] - 0.5) * 1.2 - sstep(0.26, 0.1, p.1) * on(p.2 > 0.85) * 0.35; Px { rgb: grey(h), h, rough: 1.0, a: 1.0 } })
        }
        L_WEAR => {
            // rain running down, threads of drips, chips and, in the spare number, moss. Four plain noises go where the others keep their normals
            let (run, thin, slow, chip, big, moss) = (field(28, 1, 3, 221), field(110, 2, 2, 222), field(9, 1, 2, 223), field(20, 20, 5, 224), field(5, 5, 4, 225), field(13, 13, 5, 226));
            let (run, chip, moss) = (even(each(|i, _, _| run[i] * 0.5 + thin[i] * 0.22 + slow[i] * 0.28)), even(each(|i, _, _| chip[i] * 0.7 + big[i] * 0.3)), even(moss));
            each(|i, _, _| Px { rgb: [run[i], thin[i], chip[i]], h: 0.0, rough: 0.0, a: moss[i] })
        }
        _ => each(|_, _, _| Px { rgb: grey(1.0), h: 0.5, rough: 0.5, a: 0.0 }),
    }
}
/// Far-away houses: four bays by four storeys, three metres each, no two alike. The shader starts every face at another bay.
fn hill() -> Vec<Px> {
    let (n, fine, patch, run) = (field(12, 12, 4, 101), grain(1, 102), even(field(6, 6, 5, 103)), field(70, 5, 2, 104));
    each(|i, u, v| {
        let (x, y) = (u * 4.0, v * 4.0); let (bay, st) = (x.floor(), y.floor()); let id = |k: u32| hash(bay as i32, st as i32, 105 + k); let (fx, fy) = ((x - bay) * 3.0, (y - st) * 3.0); // metres
        // which hole is this in, and how far from its edge
        let kind = id(0); let two = kind > 0.3 && kind < 0.46; let lx = if two { (fx - 1.5).abs() - 0.62 } else { fx - 1.5 - (id(1) - 0.5) * 0.7 };
        let (hw, y0, hh) = if kind < 0.2 { (0.0, 0.0, 0.0) } else if two { (0.32, 1.1, 1.0) } else if kind < 0.7 { (0.42 + id(2) * 0.2, 1.0, 1.15) } else if kind < 0.86 { (0.75 + id(2) * 0.25, 0.95, 1.05) } else {
            (0.42, 0.05, 2.1)
        };
        let e = (hw - lx.abs()).min(fy - y0).min(y0 + hh - fy); let sill = fy < y0 && fy > y0 - 0.16 && lx.abs() < hw + 0.12 && y0 > 0.5;
        let wall = 0.9 + (n[i] - 0.5) * 0.2 + (fine[i] - 0.5) * 0.12 + (run[i] - 0.5) * 0.12 * sstep(0.6, 2.8, fy) - sstep(0.7, 0.0, fy) * 0.1; let bare = sstep(0.8, 0.86, patch[i]);
        let course = (fy * 5.0).floor(); let joint = on((fy * 5.0).fract() < 0.16 || (fx * 3.4 + course * 0.5).fract() < 0.09); // bricks look out where the plaster is gone
        let clay = mix3(mul3([0.6, 0.41, 0.33], 0.82 + fine[i] * 0.2 + hash((fx * 3.4 + course * 0.5) as i32, course as i32, 110) * 0.2), [0.55, 0.52, 0.48], joint * 0.6);
        let own = |rgb: [f32; 3], h: f32, rough: f32| Px { rgb, h, rough, a: 0.5 };
        if fy > 2.82 { return own(grey(0.6 + (n[i] - 0.5) * 0.2), 0.75, 0.9); }
        if sill { return own(grey(0.62), 0.8, 0.9); }
        if hw <= 0.0 || e <= 0.0 { return Px { rgb: mul3(mix3(grey(wall), clay, bare), 1.0 - on(hw > 0.0 && e > -0.09) * 0.1), h: 0.6, rough: 0.92, a: bare * 0.5 }; }
        let (what, door) = (id(3), kind >= 0.86);
        if what < 0.16 { return own(mul3(clay, 0.95), 0.45, 0.9); } // bricked up
        if what < 0.36 || door {
            let s = (if door { fx } else { fy } * 9.0).fract(); return own(mul3([[0.45, 0.31, 0.22], [0.33, 0.45, 0.4], [0.36, 0.42, 0.5]][(id(4) * 2.99) as usize], 0.8 + s * 0.35), 0.35, 0.7);
        }
        if e < 0.07 || (lx.abs() < 0.035 && hw > 0.35) { return own(grey(0.72), 0.3, 0.6); }
        // a curtain, or just the dark; a good half of them light up at night
        Px { rgb: if what > 0.72 { [0.5, 0.45, 0.38] } else { [0.1, 0.115, 0.13] }, h: 0.1, rough: 0.16, a: if id(5) < 0.55 { 1.0 } else { 0.5 } }
    })
}
/// Overlapping leaves, painted one on top of the other from the back of the bush to the front.
fn leaves() -> Vec<Px> {
    let fine = grain(1, 181); let mut out = each(|i, _, _| Px { rgb: grey(0.2 + fine[i] * 0.08), h: 0.0, rough: 0.9, a: 0.0 }); let count = 640;
    for n in 0..count {
        let r = |k: i32| hash(n, k, 182); let (cx, cy, a, l) = (r(0) * 512.0, r(1) * 512.0, r(2) * TAU, 24.0 + r(3) * 18.0);
        let (w, front, tone) = (l * (0.36 + r(4) * 0.14), n as f32 / count as f32, r(5)); let (s, c) = a.sin_cos();
        for y in (cy - l) as i32..=(cy + l) as i32 { for x in (cx - l) as i32..=(cx + l) as i32 {
            let (dx, dy) = (x as f32 - cx, y as f32 - cy); let (t, q) = ((dx * c + dy * s) / l, (dy * c - dx * s) / w); if t.abs() >= 1.0 { continue; }
            let half = (1.0 - t * t).powf(0.8) * (1.0 - t * 0.25); let cov = ((half - q.abs()) * w * 0.7 + 0.5).clamp(0.0, 1.0); if cov <= 0.0 { continue; }
            let o = &mut out[wrap(y as f32) * TEX + wrap(x as f32)]; let f = fine[wrap(y as f32) * TEX + wrap(x as f32)];
            let rib = sstep(0.09, 0.02, q.abs()); let vein = sstep(0.8, 1.0, ((t * 7.0 - q.abs() * 2.4) * TAU).sin()) * 0.5;
            let k = (0.42 + front * 0.5) * (0.88 + tone * 0.24) * (1.0 - sstep(0.75, 1.0, q.abs() / half) * 0.16) * (0.94 + f * 0.12) * (1.0 + rib * 0.16 + vein * 0.05);
            o.rgb = mix3(o.rgb, mul3(mix3([1.0, 1.0, 0.92], [1.0, 0.94, 0.62], tone * tone), k), cov); o.h = mix(o.h, front * 2.4 + (1.0 - q * q) * 0.5 - rib * 0.22 + t * 0.35, cov); o.rough = 0.52 + tone * 0.16;
        } }
    }
    out
}
fn bump(layer: u8) -> f32 {
    match layer {
        L_BRICK | L_BRICK2 | L_SHUTTER => 1.5, L_CORR | L_DOOR => 2.6, L_GROUND | L_SLAB => 0.8, L_WOOD => 2.2, L_PLASTER => 0.75, L_CONC | L_FABRIC => 1.0, L_RENDER => 0.9, L_SETT => 1.7, L_SAND | L_LEAF => 1.3,
        L_IRON | L_TILES | L_BARK => 1.6, L_HILL => 2.0, L_MOSAIC => 1.2, L_GRAIN => 0.7, L_FLAT => 0.0, _ => 1.5,
    }
}

pub struct Materials { pub albedo: Vec<Vec<u8>>, pub nr: Vec<Vec<u8>> }
fn byte(c: f32) -> u8 { (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8 }

/// Albedo (sRGB, and the spare number) and normal.xy / roughness / height for every layer. One thread per layer.
pub fn build_materials() -> Materials {
    let n = TEX;
    let layers: Vec<(Vec<u8>, Vec<u8>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..LAYERS as u8).map(|l| s.spawn(move || {
            let (px, k) = (layer(l), bump(l)); let (mut al, mut nr) = (vec![0u8; n * n * 4], vec![0u8; n * n * 4]);
            for (o, p) in al.chunks_exact_mut(4).zip(&px) {
                // masks are read back as plain numbers, so undo what the sampler does to colours
                let c = if l == L_WEAR { p.rgb.map(|c| if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) } else { p.rgb };
                o.copy_from_slice(&[byte(c[0]), byte(c[1]), byte(c[2]), byte(p.a)]);
            }
            if l == L_WEAR {
                for (c, (f, oct)) in [(4, 5), (5, 5), (8, 4), (15, 4)].into_iter().enumerate() { for (o, v) in nr.chunks_exact_mut(4).zip(even(field(f, f, oct, 231 + c as u32))) { o[c] = byte(v); } }
                return (al, nr);
            }
            for y in 0..n { let (above, below, row) = ((y + 1) % n * n, (y + n - 1) % n * n, y * n); for x in 0..n {
                let (dx, dy) = ((px[row + (x + 1) % n].h - px[row + (x + n - 1) % n].h) * k, (px[above + x].h - px[below + x].h) * k);
                let inv = 1.0 / (dx * dx + dy * dy + 1.0).sqrt(); let i = (row + x) * 4; let p = &px[row + x];
                nr[i..i + 4].copy_from_slice(&[byte(-dx * inv * 0.5 + 0.5), byte(-dy * inv * 0.5 + 0.5), byte(p.rough), byte(p.h)]);
            } }
            (al, nr)
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let (albedo, nr) = layers.into_iter().unzip();
    Materials { albedo, nr }
}

// ───────────────────────── fonts and a tiny canvas ─────────────────────────
pub struct Fonts { pub ui: fontdue::Font, pub sign: fontdue::Font, pub tag: fontdue::Font }
/// fontdue reads every character table in a font as if it were Unicode, so an old Mac Roman one puts √ where Ã belongs. Strikes all but the Unicode ones off the list.
fn unicode_only(b: &mut [u8]) {
    let n2 = |b: &[u8], p: usize| b.get(p..p + 2).map_or(0, |v| u16::from_be_bytes([v[0], v[1]]) as usize); let n4 = |b: &[u8], p: usize| n2(b, p) << 16 | n2(b, p + 2);
    let font = if b.starts_with(b"ttcf") { n4(b, 12) } else { 0 };
    let Some(cmap) = (0..n2(b, font + 4)).map(|n| font + 12 + n * 16).find(|&r| b.get(r..r + 4) == Some(&b"cmap"[..])).map(|r| n4(b, r + 8)) else { return };
    let all: Vec<[u8; 8]> = (0..n2(b, cmap + 2)).filter_map(|n| b.get(cmap + 4 + n * 8..cmap + 12 + n * 8)?.try_into().ok()).collect();
    let good: Vec<[u8; 8]> = all.into_iter().filter(|r| matches!((r[1], r[3]), (0, 0..=4) | (0, 6) | (3, 1) | (3, 10))).collect(); if good.is_empty() { return; }
    b[cmap + 2..cmap + 4].copy_from_slice(&(good.len() as u16).to_be_bytes()); for (n, r) in good.iter().enumerate() { b[cmap + 4 + n * 8..cmap + 12 + n * 8].copy_from_slice(r); }
}
fn load_font(paths: &[&str]) -> fontdue::Font {
    for p in paths {
        if let Ok(mut bytes) = std::fs::read(p) {
            unicode_only(&mut bytes);
            if let Ok(f) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings { scale: 100.0, ..Default::default() }) { return f; }
        }
    }
    panic!("no usable system font found (looked for {paths:?})");
}
pub fn load_fonts() -> Fonts {
    let sup = "/System/Library/Fonts/Supplemental/";
    let fallback = [&format!("{sup}Arial Bold.ttf")[..], "/System/Library/Fonts/Helvetica.ttc", "/System/Library/Fonts/SFNS.ttf"].map(String::from);
    let with = |first: &[&str]| -> fontdue::Font { let mut v: Vec<&str> = first.to_vec(); v.extend(fallback.iter().map(|s| s.as_str())); load_font(&v) };
    Fonts {
        ui: with(&[&format!("{sup}Arial Rounded Bold.ttf")]),
        sign: with(&[&format!("{sup}Impact.ttf")]),
        tag: with(&["/System/Library/Fonts/MarkerFelt.ttc", &format!("{sup}Chalkduster.ttf")]),
    }
}

type Rgba = [u8; 4];
fn rgba(hex: u32) -> Rgba { [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255] }
fn thin(c: Rgba, a: f32) -> Rgba { [c[0], c[1], c[2], (c[3] as f32 * a) as u8] }
fn tone(c: Rgba, k: f32) -> Rgba { let f = |v: u8| (v as f32 * k).min(255.0) as u8; [f(c[0]), f(c[1]), f(c[2]), c[3]] }
/// Noise at any point, one lump to a unit: smooth `lumps`, or a ragged `cloud` of them. Both are read from one tile, at another corner for every seed.
fn lumps(x: f32, y: f32, seed: u32) -> f32 { static TILE: OnceLock<Vec<f32>> = OnceLock::new(); peek(TILE.get_or_init(|| field(16, 16, 1, 900)), x, y, seed) }
fn cloud(x: f32, y: f32, seed: u32) -> f32 { static TILE: OnceLock<Vec<f32>> = OnceLock::new(); peek(TILE.get_or_init(|| field(16, 16, 3, 910)), x, y, seed) }
fn peek(tile: &[f32], x: f32, y: f32, seed: u32) -> f32 {
    let (x, y) = (x * 32.0 + (seed * 149 % 512) as f32, y * 32.0 + (seed * 331 % 512) as f32); let (i, j) = (x.floor(), y.floor()); let (u, v) = (x - i, y - j);
    let at = |a: i32, b: i32| tile[((j as i32 + b) & 511) as usize * TEX + ((i as i32 + a) & 511) as usize]; mix(mix(at(0, 0), at(1, 0), u), mix(at(0, 1), at(1, 1), u), v)
}
/// A line of text, rasterised once: how much ink there is on every pixel, and where that lies from the start of the baseline.
struct Word { w: i32, x: i32, y: i32, ink: Vec<u8>, long: f32 }
fn word(font: &fontdue::Font, s: &str, size: f32) -> Word {
    let mut pen = 0.0f32;
    let glyphs: Vec<_> = s.chars().map(|ch| {
        let (m, px) = font.rasterize(ch, size); let at = pen.round() as i32 + m.xmin; pen += m.advance_width; (at, -m.ymin - m.height as i32, m.width as i32, m.height as i32, px)
    }).collect();
    let over = |f: &dyn Fn(&(i32, i32, i32, i32, Vec<u8>)) -> i32| glyphs.iter().map(f).max().unwrap_or(0); let (x, y) = (-over(&|g| -g.0), -over(&|g| -g.1));
    let (w, h) = (over(&|g| g.0 + g.2) - x, over(&|g| g.1 + g.3) - y);
    let mut ink = vec![0u8; (w * h) as usize];
    for (gx, gy, gw, _, px) in &glyphs { for (i, c) in px.iter().enumerate() { let o = &mut ink[((gy - y + i as i32 / gw) * w + gx - x + i as i32 % gw) as usize]; *o = (*o).max(*c); } }
    Word { w, x, y, ink, long: pen }
}

pub struct Canvas { pub w: usize, pub h: usize, pub px: Vec<u8> }
impl Canvas {
    pub fn new(w: usize, h: usize) -> Self { Canvas { w, h, px: vec![0; w * h * 4] } }
    /// Source-over blend of straight-alpha colour `c` with coverage `cov`.
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: Rgba, cov: f32) {
        if cov <= 0.0 || x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        let sa = c[3] as f32 / 255.0 * cov.min(1.0); let da = self.px[i + 3] as f32 / 255.0 * (1.0 - sa); let oa = sa + da;
        if oa <= 0.0 { return; }
        for k in 0..3 { self.px[i + k] = ((c[k] as f32 * sa + self.px[i + k] as f32 * da) / oa + 0.5) as u8; }
        self.px[i + 3] = (oa * 255.0 + 0.5) as u8;
    }
    /// Every pixel in turn: `f` gets where it is and what is there.
    pub fn each(&mut self, f: impl Fn(f32, f32, Rgba) -> Rgba) {
        let w = self.w; for (i, p) in self.px.chunks_exact_mut(4).enumerate() { p.copy_from_slice(&f((i % w) as f32 + 0.5, (i / w) as f32 + 0.5, [p[0], p[1], p[2], p[3]])); }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        for yy in y.floor() as i32..(y + h).ceil() as i32 { for xx in x.floor() as i32..(x + w).ceil() as i32 { self.blend(xx, yy, c, 1.0); } }
    }
    /// Fills a box as far as `f`, the distance to the edge of the thing in pixels, is below zero.
    fn shape(&mut self, x: (f32, f32), y: (f32, f32), c: Rgba, f: impl Fn(f32, f32) -> f32) {
        for yy in y.0 as i32 - 1..=y.1 as i32 + 1 { for xx in x.0 as i32 - 1..=x.1 as i32 + 1 { self.blend(xx, yy, c, 0.5 - f(xx as f32 + 0.5, yy as f32 + 0.5)); } }
    }
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: Rgba) { self.shape((cx - rx, cx + rx), (cy - ry, cy + ry), c, |x, y| (((x - cx) / rx).hypot((y - cy) / ry) - 1.0) * rx.min(ry)); }
    /// A stroke with round ends.
    pub fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: Rgba) {
        let (dx, dy, r) = (b.0 - a.0, b.1 - a.1, w * 0.5); let l = (dx * dx + dy * dy).max(1e-6);
        self.shape((a.0.min(b.0) - r, a.0.max(b.0) + r), (a.1.min(b.1) - r, a.1.max(b.1) + r), c, |x, y| {
            let t = (((x - a.0) * dx + (y - a.1) * dy) / l).clamp(0.0, 1.0); (x - a.0 - dx * t).hypot(y - a.1 - dy * t) - r
        });
    }
    pub fn path(&mut self, p: &[(f32, f32)], w: f32, c: Rgba) { for q in p.windows(2) { self.line(q[0], q[1], w, c); } }
    pub fn poly(&mut self, p: &[(f32, f32)], c: Rgba) {
        let span = |f: fn(&(f32, f32)) -> f32| p.iter().map(f).fold((f32::MAX, f32::MIN), |m, v| (m.0.min(v), m.1.max(v)));
        self.shape(span(|q| q.0), span(|q| q.1), c, |x, y| {
            let (mut d, mut inside) = (f32::MAX, false);
            for (n, a) in p.iter().enumerate() {
                let b = p[(n + 1) % p.len()]; let (ex, ey, wx, wy) = (b.0 - a.0, b.1 - a.1, x - a.0, y - a.1); let t = ((wx * ex + wy * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0);
                d = d.min((wx - ex * t).hypot(wy - ey * t)); if (a.1 > y) != (b.1 > y) && x < a.0 + wy / ey * ex { inside = !inside; }
            }
            if inside { -d } else { d }
        });
    }
    pub fn text_w(font: &fontdue::Font, s: &str, size: f32) -> f32 { s.chars().map(|ch| font.metrics(ch, size).advance_width).sum() }
    /// Prints a line of text with its baseline starting at `x`, `y`.
    fn print(&mut self, t: &Word, x: f32, y: f32, c: Rgba) {
        let (x, y) = (x.round() as i32 + t.x, y.round() as i32 + t.y);
        for (i, ink) in t.ink.iter().enumerate() { if *ink > 0 { self.blend(x + i as i32 % t.w, y + i as i32 / t.w, c, *ink as f32 / 255.0); } }
    }
    /// Text in the middle of `cx`, no wider than `w`.
    fn fit(&mut self, font: &fontdue::Font, s: &str, cx: f32, y: f32, size: f32, w: f32, c: Rgba) { self.bold(font, s, cx, y, size, w, c, c, 0.0); }
    /// The same with a thick outline that falls to one side like a shadow.
    fn bold(&mut self, font: &fontdue::Font, s: &str, cx: f32, y: f32, size: f32, w: f32, c: Rgba, back: Rgba, r: f32) {
        let t = word(font, s, size * (w / Self::text_w(font, s, size)).min(1.0)); let x = cx - t.long * 0.5;
        if r > 0.0 { for k in 0..12 { let a = k as f32 / 12.0 * TAU; self.print(&t, x + a.cos() * r + r * 0.4, y + a.sin() * r + r * 0.5, back); } } self.print(&t, x, y, c);
    }
    /// Spray-can lettering: overspray, dark outline, colour fill, light on the shoulders, a few drips.
    fn tag(&mut self, font: &fontdue::Font, s: &str, cx: f32, y: f32, size: f32, c: Rgba, seed: u32) {
        let t = word(font, s, size); let w = t.long; let (x, r, dark) = (cx - w * 0.5, size * 0.09, [22, 17, 15, 255]); let h = |n: i32, k: i32| hash(n, k, seed);
        for n in 0..(w * 0.36) as i32 {
            let d = 0.6 + h(n, 5) * 1.3; self.ellipse(x + h(n, 2) * w, y - size * 0.36 + (h(n, 3) + h(n, 4) - 1.0) * size * 0.85, d, d, thin(if n % 2 == 0 { c } else { dark }, 0.25 + 0.4 * h(n, 6)));
        }
        for k in 0..16 { let a = k as f32 / 16.0 * TAU; self.print(&t, x + a.cos() * r, y + a.sin() * r, dark); }
        for k in 0..6 { let (dx, l) = (h(k, 0) * w, size * (0.15 + h(k, 1) * 0.6)); self.line((x + dx, y), (x + dx, y + l), 3.4, dark); self.line((x + dx, y - 3.0), (x + dx, y + l - 2.0), 2.0, c); }
        self.print(&t, x, y, tone(c, 0.8)); self.print(&t, x - size * 0.012, y - size * 0.035, c);
    }
    /// The same, just as large as fits into `w`.
    fn tag_in(&mut self, font: &fontdue::Font, s: &str, cx: f32, y: f32, w: f32, c: Rgba, seed: u32) { let size = 100.0 * w / Self::text_w(font, s, 100.0); self.tag(font, s, cx, y, size, c, seed); }
    /// Puts another picture on top, turned by `a` about its middle, `k` times its size.
    fn stamp(&mut self, src: &Canvas, cx: f32, cy: f32, a: f32, k: f32) {
        let (s, c) = a.sin_cos(); let r = (src.w as f32).hypot(src.h as f32) * 0.5 * k;
        let at = |x: i32, y: i32| if x < 0 || y < 0 || x >= src.w as i32 || y >= src.h as i32 { [0.0f32; 4] } else { let i = (y as usize * src.w + x as usize) * 4; [0, 1, 2, 3].map(|c| src.px[i + c] as f32) };
        for y in (cy - r) as i32..=(cy + r) as i32 { for x in (cx - r) as i32..=(cx + r) as i32 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy); let (u, v) = ((dx * c + dy * s) / k + src.w as f32 * 0.5 - 0.5, (dy * c - dx * s) / k + src.h as f32 * 0.5 - 0.5);
            let (i, j) = (u.floor(), v.floor());
            let mut sum = [0f32; 4];
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = at(i as i32 + a, j as i32 + b); let q = (if a > 0 { u - i } else { 1.0 - u + i }) * (if b > 0 { v - j } else { 1.0 - v + j }) * p[3]; for n in 0..3 { sum[n] += p[n] * q; }
                sum[3] += q;
            }
            if sum[3] > 0.5 { self.blend(x, y, [(sum[0] / sum[3]) as u8, (sum[1] / sum[3]) as u8, (sum[2] / sum[3]) as u8, 255], sum[3] / 255.0); }
        } }
    }
    pub fn premultiply(&mut self) { for p in self.px.chunks_exact_mut(4) { let a = p[3] as u32; if a < 255 { for k in 0..3 { p[k] = (p[k] as u32 * a / 255) as u8; } } } }
    pub fn blit(&mut self, src: &Canvas, dx: usize, dy: usize) {
        for y in 0..src.h { let (s, d) = (y * src.w * 4, ((dy + y) * self.w + dx) * 4); self.px[d..d + src.w * 4].copy_from_slice(&src.px[s..s + src.w * 4]); }
    }
}

// ───────────────────────── pictures on walls ─────────────────────────
#[derive(Copy, Clone, Debug, Default)]
pub struct Rect { pub u0: f32, pub v0: f32, pub u1: f32, pub v1: f32, pub aspect: f32 }

pub struct Atlas {
    pub size: usize, pub px: Vec<u8>,
    pub tags: Vec<Rect>, pub signs: Vec<Rect>,
    /// Faded paper posters, upright, two by three.
    pub posters: Vec<Rect>,
    /// White on nothing, to be tinted: water running down from above, dirt splashed up from below, soot, moss.
    pub stains: [Rect; 4],
    /// The mural is twice as wide as it is high, the frieze for the square more than seven times.
    pub bear: Rect, pub king: Rect, pub mural: Rect, pub frieze: Rect, pub crate_label: Rect, pub shield: Rect, pub splat: Rect, pub white: Rect,
}
pub const TAGS: [&str; 9] = ["VIVA O REI GUMMY", "GUMMY LIVRE", "DOCE OU MORTE", "PAZ, AMOR E JUJUBA", "URSO NÃO DORME", "JUJUBA 4EVER", "DOCE DEMAIS!", "CUIDADO: URSO BRAVO", "O AÇÚCAR É NOSSO"];
pub const SIGNS: [&str; 14] = ["BAR DO GUMMY", "MERCADINHO JUJUBA", "DOCERIA DO REI", "AÇAÍ & BALAS", "BARBEARIA DO URSO", "LAN HOUSE GELATINA", "PADARIA DOCE VIDA", "BORRACHARIA URSÃO",
    "SORVETES DA VOVÓ", "CHAVEIRO URSINHO", "COSTURA DONA BALA", "PIPAS & PIÕES", "QUITANDA CARAMELO", "OFICINA DO PANDA"];
pub const SPRAY: [u32; 7] = [0xff3b6b, 0x35d6c8, 0xffd23f, 0x9b4dff, 0xffffff, 0x3fd45c, 0xff8a1f];
const INK: Rgba = [22, 17, 15, 255];

/// A bear in ellipses: arms and legs, then the body and the head.
fn stencil_bear(c: &mut Canvas, cx: f32, cy: f32, s: f32, fill: Rgba, crown: bool) {
    let parts: [[f32; 4]; 8] = [[-0.33, 0.75, 0.22, 0.3], [0.33, 0.75, 0.22, 0.3], [-0.62, 0.05, 0.2, 0.3], [0.62, 0.05, 0.2, 0.3], [0.0, 0.3, 0.55, 0.62], [-0.3, -0.82, 0.16, 0.16], [0.3, -0.82, 0.16, 0.16], [0.0, -0.5, 0.42, 0.4]];
    for p in parts { c.ellipse(cx + p[0] * s, cy + p[1] * s, (p[2] + 0.07) * s, (p[3] + 0.07) * s, INK); }
    for p in parts { c.ellipse(cx + p[0] * s, cy + p[1] * s, p[2] * s, p[3] * s, fill); }
    for x in [-0.17, 0.17] { c.rect(cx + (x - 0.07) * s, cy - 0.6 * s, 0.14 * s, 0.1 * s, INK); }
    c.ellipse(cx - 0.2 * s, cy + 0.05 * s, 0.09 * s, 0.2 * s, [255, 255, 255, 110]);
    if crown { crown_on(c, cx, cy - 0.93 * s, s * 0.34); }
    for k in 0..3 { let x = cx + (hash(k, 3, s as u32) - 0.5) * s; c.line((x, cy + 0.95 * s), (x, cy + (1.12 + hash(k, 4, s as u32) * 0.4) * s), 0.05 * s, fill); }
}
fn crown_on(c: &mut Canvas, cx: f32, y: f32, r: f32) {
    let p = [(-1.0, 0.0), (-1.12, -1.0), (-0.52, -0.5), (0.0, -1.2), (0.52, -0.5), (1.12, -1.0), (1.0, 0.0)].map(|(a, b)| (cx + a * r, y + b * r)); c.path(&p, r * 0.24, INK);
    c.line(p[0], p[6], r * 0.3, INK); c.poly(&p, rgba(0xf6c63c));
    for (n, q) in [p[1], p[3], p[5]].iter().enumerate() { c.ellipse(q.0, q.1, r * 0.14, r * 0.14, rgba([0xe8483f, 0x3f8fd0, 0xe8483f][n])); }
}
/// A happy gummy bear, painted with a brush: both arms up if `up`, and with light in the jelly.
fn gummy(c: &mut Canvas, cx: f32, cy: f32, s: f32, col: Rgba, up: bool, crown: bool) {
    let arm = if up { -0.42 } else { 0.05 };
    let parts: [[f32; 4]; 8] = [[-0.33, 0.78, 0.23, 0.27], [0.33, 0.78, 0.23, 0.27], [-0.6, arm, 0.17, 0.3], [0.6, arm, 0.17, 0.3],
        [0.0, 0.3, 0.54, 0.6], [-0.31, -0.84, 0.17, 0.17], [0.31, -0.84, 0.17, 0.17], [0.0, -0.5, 0.44, 0.41]];
    let o = 0.045 * s + 1.0; for p in parts { c.ellipse(cx + p[0] * s, cy + p[1] * s, p[2] * s + o, p[3] * s + o, INK); }
    for p in parts { c.ellipse(cx + p[0] * s, cy + p[1] * s, p[2] * s, p[3] * s, tone(col, 0.78)); }
    for p in parts { c.ellipse(cx + (p[0] - 0.03) * s, cy + (p[1] - 0.04) * s, p[2] * s * 0.86, p[3] * s * 0.86, col); }
    c.ellipse(cx, cy - 0.38 * s, 0.2 * s, 0.15 * s, thin([255, 255, 255, 255], 0.45)); c.ellipse(cx, cy + 0.36 * s, 0.32 * s, 0.36 * s, thin([255, 255, 255, 255], 0.16));
    for x in [-0.17, 0.17] { c.ellipse(cx + x * s, cy - 0.58 * s, 0.075 * s, 0.09 * s, INK); c.ellipse(cx + (x - 0.02) * s, cy - 0.61 * s, 0.025 * s, 0.03 * s, [255, 255, 255, 255]); }
    c.ellipse(cx, cy - 0.44 * s, 0.07 * s, 0.05 * s, INK);
    let smile: Vec<_> = (0..7).map(|n| { let a = 0.5 + n as f32 * 0.36; (cx + a.cos() * 0.12 * s, cy - 0.38 * s + a.sin() * 0.09 * s) }).collect(); c.path(&smile, 0.035 * s, INK);
    c.line((cx - 0.27 * s, cy + 0.02 * s), (cx - 0.33 * s, cy + 0.26 * s), 0.09 * s, thin([255, 255, 255, 255], 0.55)); if crown { crown_on(c, cx, cy - 0.88 * s, s * 0.33); }
}
/// A sweet in its wrapper, lying at an angle.
fn sweet(c: &mut Canvas, cx: f32, cy: f32, r: f32, a: f32, col: Rgba) {
    let p = |x: f32, y: f32| (cx + (x * a.cos() - y * a.sin()) * r, cy + (x * a.sin() + y * a.cos()) * r);
    for s in [-1.0, 1.0] { let q = [p(s * 0.8, 0.0), p(s * 2.0, -0.75), p(s * 1.75, 0.0), p(s * 2.0, 0.75)]; c.poly(&q, tone(col, 0.85)); c.path(&[q[0], q[1], q[2], q[3], q[0]], r * 0.13, INK); }
    c.ellipse(cx, cy, r * 1.08, r * 1.08, INK); c.ellipse(cx, cy, r * 0.96, r * 0.96, col); for x in [-0.4, 0.25] { c.line(p(x, -0.7), p(x + 0.15, 0.7), r * 0.2, thin([255, 255, 255, 255], 0.6)); }
}
fn note(c: &mut Canvas, x: f32, y: f32, s: f32, col: Rgba) {
    c.ellipse(x, y, s * 0.3, s * 0.22, col); c.line((x + s * 0.26, y - s * 0.03), (x + s * 0.26, y - s), s * 0.09, col); c.line((x + s * 0.26, y - s), (x + s * 0.62, y - s * 0.7), s * 0.14, col);
}
/// Paint laid on by hand: streaks of the brush, a little thin here and there.
fn brushed(c: &mut Canvas, col: Rgba, seed: u32) { c.each(|x, y, _| { let k = 0.9 + 0.14 * lumps(x * 0.02, y * 0.35, seed) + 0.06 * lumps(x * 0.3, y * 0.4, seed + 9); tone(col, k) }); }

/// A shop sign on a board: lettering by hand, a picture of what they do, and a few summers of weather.
fn sign(f: &Fonts, n: usize, t: &str) -> Canvas {
    let (w, h) = (672.0f32, 126.0f32); let mut c = Canvas::new(w as usize, h as usize); let white = rgba(0xf7f0dd);
    let (bg, fg, back) = [
        (0x2f6fa8, 0xffd45a, 0x14304d), (0xf0c14b, 0xb23a2e, 0xfff3cf), (0xc9485b, 0xfff1d6, 0x6b1a2a), (0x5a3a86, 0xf7f0dd, 0x2a1645), (0xf2e7cd, 0x2d5c8a, 0xffffff),
        (0x2c3440, 0x6fe0c0, 0x101418), (0xf5dfa8, 0x8a4a22, 0xffffff), (0x3d8a5a, 0xffe07a, 0x173a26), (0x8fd0d8, 0xd6447a, 0xffffff), (0xe07a35, 0xfff3cf, 0x6b2a10),
        (0xe9b7c6, 0x7a2d5c, 0xffffff), (0x3f9cc4, 0xffffff, 0x14486b), (0xf3d25c, 0x2f7a3e, 0xffffff), (0xd9d5c8, 0xb23a2e, 0xffffff),
    ][n % 14];
    let (bg, fg, back) = (rgba(bg), rgba(fg), rgba(back)); brushed(&mut c, bg, n as u32 * 5 + 400);
    let r = |k: f32| (0..=24).map(|i| { let t = i as f32 / 24.0; (k + (w - 2.0 * k) * t, i) }).collect::<Vec<_>>();
    for y in [9.0, h - 9.0] { let p: Vec<_> = r(9.0).iter().map(|&(x, i)| (x, y + (hash(i, y as i32, n as u32) - 0.5) * 2.0)).collect(); c.path(&p, 4.0, fg); }
    for x in [9.0, w - 9.0] { c.line((x, 9.0), (x, h - 9.0), 4.0, fg); }
    // the picture stands left or right of the name
    let left = n % 2 == 0; let (x, y) = (if left { 70.0 } else { w - 70.0 }, 63.0); let col = |h: u32| rgba(h);
    match n {
        0 => {
            c.poly(&[(x - 22.0, y - 26.0), (x + 18.0, y - 26.0), (x + 14.0, y + 38.0), (x - 18.0, y + 38.0)], col(0xf0b63a));
            c.path(&[(x + 17.0, y - 12.0), (x + 34.0, y - 8.0), (x + 32.0, y + 16.0), (x + 15.0, y + 20.0)], 6.0, white);
            for k in 0..4 { c.ellipse(x - 18.0 + k as f32 * 11.0, y - 28.0 - (k % 2) as f32 * 5.0, 10.0, 9.0, white); }
        }
        1 => {
            c.poly(&[(x - 34.0, y - 18.0), (x + 34.0, y - 18.0), (x + 24.0, y + 22.0), (x - 26.0, y + 22.0)], col(0x2d5c8a));
            c.path(&[(x - 48.0, y - 32.0), (x - 36.0, y - 30.0), (x - 24.0, y + 24.0), (x + 26.0, y + 24.0)], 5.0, INK); for s in [-16.0, 16.0] { c.ellipse(x + s, y + 36.0, 7.0, 7.0, INK); }
            for k in 0..3 { c.ellipse(x - 18.0 + k as f32 * 18.0, y - 24.0, 11.0, 11.0, col(SPRAY[k])); }
        }
        2 => {
            for (k, (r, q)) in [(38.0, 0x8a4a22), (30.0, 0xf7d9e0), (22.0, 0xd9543a)].iter().enumerate() {
                let y = y + 34.0 - k as f32 * 22.0; c.rect(x - r, y - 20.0, r * 2.0, 20.0, col(*q)); c.line((x - r, y - 20.0), (x + r, y - 20.0), 6.0, white);
            }
            crown_on(&mut c, x, y - 32.0, 13.0);
        }
        3 => {
            c.shape((x - 40.0, x + 40.0), (y - 4.0, y + 40.0), white, |a, b| ((a - x) / 40.0).hypot((b - y + 4.0) / 42.0) * 40.0 - 40.0 + if b < y - 4.0 { 90.0 } else { 0.0 });
            c.ellipse(x, y - 5.0, 39.0, 13.0, col(0x3a1440));
            for k in 0..4 { c.ellipse(x - 21.0 + k as f32 * 14.0, y - 12.0 - (k % 2) as f32 * 5.0, 8.0, 8.0, col([0xf0b63a, 0xd9463c, 0x4aa86a, 0xf0b63a][k])); }
        }
        4 => {
            for s in [-1.0, 1.0] {
                c.line((x + s * 20.0, y - 40.0), (x - s * 13.0, y + 16.0), 7.0, col(0x8d9092)); c.ellipse(x - s * 18.0, y + 28.0, 14.0, 14.0, col(0xb23a2e));
                c.ellipse(x - s * 18.0, y + 28.0, 7.0, 7.0, bg);
            }
            c.ellipse(x, y - 6.0, 4.0, 4.0, INK);
        }
        5 => {
            c.ellipse(x - 24.0, y + 8.0, 21.0, 24.0, fg); c.ellipse(x + 24.0, y + 8.0, 21.0, 24.0, fg); c.rect(x - 26.0, y - 15.0, 52.0, 30.0, fg); c.line((x - 32.0, y), (x - 14.0, y), 6.0, INK);
            c.line((x - 23.0, y - 9.0), (x - 23.0, y + 9.0), 6.0, INK); for (a, b) in [(18.0, 5.0), (29.0, -6.0)] { c.ellipse(x + a, y + b, 5.5, 5.5, col(0xd9463c)); }
        }
        6 => {
            c.ellipse(x, y + 6.0, 44.0, 25.0, INK); c.ellipse(x, y + 5.0, 41.0, 22.0, col(0xc9822e)); c.ellipse(x - 3.0, y - 1.0, 35.0, 14.0, col(0xe0a04a));
            for k in 0..3 { let a = x - 22.0 + k as f32 * 20.0; c.line((a, y + 8.0), (a + 12.0, y - 12.0), 5.0, col(0x8a4a22)); }
        }
        7 => {
            c.ellipse(x, y, 44.0, 44.0, INK); c.ellipse(x, y, 25.0, 25.0, col(0xb8bcc0)); c.ellipse(x, y, 8.0, 8.0, INK);
            for k in 0..12 { let a = k as f32 / 12.0 * TAU; c.line((x + a.cos() * 38.0, y + a.sin() * 38.0), (x + a.cos() * 44.0, y + a.sin() * 44.0), 5.0, col(0x55585c)); }
        }
        8 => {
            c.poly(&[(x - 21.0, y - 4.0), (x + 21.0, y - 4.0), (x, y + 48.0)], col(0xd99a4e));
            for (a, b, q) in [(-12.0, -12.0, 0xf2a0b8), (12.0, -12.0, 0xfff1d6), (0.0, -30.0, 0x9a5a34)] { c.ellipse(x + a, y + b, 17.0, 16.0, col(q)); }
            c.ellipse(x, y - 46.0, 5.0, 5.0, col(0xd9463c));
        }
        9 => {
            c.ellipse(x - 24.0, y, 21.0, 21.0, col(0xf6c63c)); c.ellipse(x - 24.0, y, 10.0, 10.0, bg); c.line((x - 5.0, y), (x + 42.0, y), 9.0, col(0xf6c63c));
            for a in [26.0, 40.0] { c.line((x + a, y), (x + a, y + 16.0), 8.0, col(0xf6c63c)); }
        }
        10 => {
            c.rect(x - 22.0, y - 26.0, 44.0, 52.0, col(0xd6447a)); for k in 0..6 { let b = y - 21.0 + k as f32 * 8.5; c.line((x - 22.0, b), (x + 22.0, b + 4.0), 2.5, col(0xf7c6d8)); }
            for s in [-31.0, 31.0] { c.rect(x - 29.0, y + s - 5.0, 58.0, 10.0, col(0xb8834a)); } c.line((x + 26.0, y - 40.0), (x + 46.0, y + 36.0), 3.5, col(0x8d9092));
        }
        11 => {
            let p = [(x, y - 48.0), (x + 32.0, y - 10.0), (x, y + 30.0), (x - 32.0, y - 10.0)]; c.poly(&p, col(0xf0b63a)); c.poly(&[p[0], p[1], (x, y - 10.0)], col(0xd9463c));
            c.poly(&[p[2], p[3], (x, y - 10.0)], col(0xd9463c)); c.line(p[0], p[2], 2.5, INK); c.line(p[1], p[3], 2.5, INK);
            c.path(&[p[2], (x + 10.0, y + 38.0), (x - 4.0, y + 46.0), (x + 8.0, y + 54.0)], 3.0, white);
        }
        12 => {
            c.ellipse(x - 16.0, y + 8.0, 22.0, 22.0, col(0xd9463c)); c.ellipse(x + 17.0, y + 12.0, 20.0, 20.0, col(0xe87f35)); c.line((x - 16.0, y - 12.0), (x - 10.0, y - 26.0), 4.0, col(0x6b4a2a));
            c.ellipse(x - 1.0, y - 24.0, 12.0, 6.0, col(0x3d8a5a)); c.path(&[(x - 38.0, y + 30.0), (x - 8.0, y + 40.0), (x + 24.0, y + 36.0), (x + 42.0, y + 18.0)], 13.0, col(0xd98f2a));
        }
        _ => {
            c.ellipse(x, y + 4.0, 40.0, 36.0, INK); c.ellipse(x, y + 5.0, 37.0, 33.0, white);
            for s in [-1.0, 1.0] { c.ellipse(x + s * 30.0, y - 26.0, 14.0, 14.0, INK); c.ellipse(x + s * 15.0, y - 1.0, 10.0, 12.0, INK); c.ellipse(x + s * 14.0, y - 2.0, 3.5, 4.0, white); }
            c.ellipse(x, y + 15.0, 7.0, 5.0, INK);
        }
    }
    let (font, size) = if n % 3 == 1 { (&f.tag, 78.0) } else { (&f.sign, 70.0) }; let cx = if left { 122.0 + (w - 142.0) * 0.5 } else { 20.0 + (w - 142.0) * 0.5 };
    c.bold(font, t, cx, 88.0, size, w - 168.0, fg, back, 3.2);
    // sun, rain and rust
    c.each(|x, y, p| {
        let e = x.min(w - x).min(y.min(h - y)); let s = n as u32 * 7 + 60; let bare = cloud(x * 0.045, y * 0.06, s) + 0.17 * sstep(14.0, 0.0, e);
        let old = 0.12 + 0.2 * cloud(x * 0.008, y * 0.02, s + 3); let l = (p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11) * 0.7 + 66.0;
        let run = 1.0 - 0.18 * lumps(x * 0.07, y * 0.006, s + 5) * sstep(0.0, h, y); let faded = [0, 1, 2].map(|k| mix(p[k] as f32, l, old) * run); let g = sstep(0.8, 0.84, bare);
        let rust = [120.0, 74.0, 48.0].map(|v: f32| v * (0.7 + 0.6 * lumps(x * 0.2, y * 0.2, s + 8)));
        [mix(faded[0], rust[0], g) as u8, mix(faded[1], rust[1], g) as u8, mix(faded[2], rust[2], g) as u8, 255]
    });
    for (x, y) in [(16.0, 16.0), (w - 16.0, 16.0), (16.0, h - 16.0), (w - 16.0, h - 16.0)] { c.ellipse(x, y, 4.0, 4.0, rgba(0x6e6a62)); c.ellipse(x - 1.0, y - 1.0, 1.6, 1.6, rgba(0xcfcabd)); }
    c
}
/// Six posters: a samba night, a football final, a fair of sweets, a lost teddy, guitar lessons and a day of kites.
fn poster(f: &Fonts, n: usize) -> Canvas {
    let (w, h) = (340.0f32, 510.0f32); let mut c = Canvas::new(340, 510); let (cx, white) = (170.0, rgba(0xfff6e0)); let q = |h: u32| rgba(h);
    let fall = |c: &mut Canvas, a: u32, b: u32| c.each(|_, y, _| {
        let (a, b, t) = (rgba(a), rgba(b), y / h); [mix(a[0] as f32, b[0] as f32, t) as u8, mix(a[1] as f32, b[1] as f32, t) as u8, mix(a[2] as f32, b[2] as f32, t) as u8, 255]
    });
    match n {
        0 => {
            fall(&mut c, 0x4a2370, 0xe0603a); c.ellipse(cx, 268.0, 128.0, 128.0, q(0xf6b83c));
            for k in 0..24 { let a = k as f32 / 24.0 * TAU; c.line((cx + a.cos() * 138.0, 268.0 + a.sin() * 138.0), (cx + a.cos() * 156.0, 268.0 + a.sin() * 156.0), 7.0, q(0xf6b83c)); }
            gummy(&mut c, cx, 272.0, 92.0, q(0xd9364e), true, false); c.ellipse(cx + 80.0, 200.0, 33.0, 33.0, INK); c.ellipse(cx + 80.0, 200.0, 28.0, 28.0, q(0xf3e3c0));
            for k in 0..6 { let a = k as f32 / 6.0 * TAU; c.ellipse(cx + 80.0 + a.cos() * 30.0, 200.0 + a.sin() * 30.0, 5.5, 5.5, q(0x9a9c9e)); } c.ellipse(cx + 58.0, 226.0, 13.0, 12.0, q(0xd9364e));
            for (x, y, s) in [(42.0, 210.0, 36.0), (292.0, 330.0, 40.0), (52.0, 372.0, 30.0)] { note(&mut c, x, y, s, white); }
            c.bold(&f.sign, "NOITE DE", cx, 50.0, 40.0, 300.0, white, q(0x2a1145), 2.5); c.bold(&f.sign, "SAMBA", cx, 132.0, 86.0, 310.0, q(0xffd45a), q(0x2a1145), 4.0);
            c.rect(0.0, 418.0, w, 92.0, q(0x2a1145)); c.fit(&f.sign, "SÁBADO · 21 HORAS", cx, 458.0, 36.0, 300.0, q(0xffd45a)); c.fit(&f.sign, "NO BAR DO GUMMY", cx, 495.0, 28.0, 300.0, white);
        }
        1 => {
            c.rect(0.0, 0.0, w, h, q(0xc93b3b)); c.poly(&[(w, 0.0), (w, h), (0.0, h), (0.0, 420.0), (w, 150.0)], q(0x2f8a55)); c.line((-10.0, 425.0), (w + 10.0, 148.0), 9.0, white);
            let (x, y, r) = (cx, 286.0, 84.0); c.ellipse(x, y, r + 5.0, r + 5.0, INK); c.ellipse(x, y, r, r, white); let ring = |a: f32, d: f32| (x + a.sin() * d * r, y - a.cos() * d * r);
            c.poly(&[0, 1, 2, 3, 4].map(|k| ring(k as f32 / 5.0 * TAU, 0.34)), INK);
            for k in 0..5 {
                let a = k as f32 / 5.0 * TAU; c.line(ring(a, 0.34), ring(a, 0.72), 5.0, INK);
                c.poly(&[ring(a, 0.7), ring(a + 0.3, 0.84), ring(a + 0.22, 0.99), ring(a - 0.22, 0.99), ring(a - 0.3, 0.84)], INK);
                c.line(ring(a + 0.3, 0.84), ring(a + TAU / 5.0 - 0.3, 0.84), 4.0, INK);
            }
            c.bold(&f.sign, "GRANDE FINAL", cx, 62.0, 56.0, 310.0, q(0xffd45a), INK, 3.0); c.bold(&f.sign, "URSOS", cx - 38.0, 152.0, 84.0, 230.0, white, INK, 4.0);
            c.bold(&f.sign, "x", cx, 196.0, 44.0, 60.0, q(0xffd45a), INK, 3.0); c.bold(&f.sign, "JUJUBAS", cx, 436.0, 78.0, 300.0, white, INK, 4.0);
            c.rect(0.0, 456.0, w, 54.0, INK); c.fit(&f.sign, "DOMINGO · 16 H · CAMPO DO MORRO", cx, 492.0, 30.0, 312.0, q(0xffd45a));
        }
        2 => {
            c.each(|x, y, _| if ((y - 250.0).atan2(x - 170.0) / TAU * 18.0).rem_euclid(2.0) < 1.0 { q(0xf7c9d4) } else { q(0xfff1d6) }); sweet(&mut c, cx - 4.0, 262.0, 62.0, -0.35, q(0xd9364e));
            for (x, y, k) in [(66.0, 168.0, 0x3f9cc4), (282.0, 356.0, 0x4aa86a)] {
                c.line((x, y), (x + 14.0, y + 92.0), 7.0, white); c.ellipse(x, y, 35.0, 35.0, INK); c.ellipse(x, y, 32.0, 32.0, q(k));
                let s: Vec<_> = (0..26).map(|n| { let a = n as f32 * 0.5; (x + a.cos() * a * 2.1, y + a.sin() * a * 2.1) }).collect(); c.path(&s, 5.0, white);
            }
            c.bold(&f.tag, "FEIRA DE", cx, 54.0, 48.0, 300.0, q(0x7a2d5c), white, 3.0); c.bold(&f.tag, "DOCES", cx, 130.0, 88.0, 300.0, q(0xd9364e), white, 4.0);
            c.rect(0.0, 404.0, w, 106.0, q(0x7a2d5c)); c.fit(&f.sign, "BRIGADEIRO · COCADA · QUINDIM", cx, 438.0, 28.0, 306.0, q(0xffd45a)); c.fit(&f.sign, "TODA QUINTA NA PRAÇA", cx, 488.0, 40.0, 306.0, white);
        }
        3 => {
            c.rect(0.0, 0.0, w, h, q(0xf3eee0)); c.fit(&f.sign, "PROCURA-SE", cx, 74.0, 70.0, 306.0, q(0xb23a2e)); c.rect(52.0, 94.0, 236.0, 214.0, INK);
            c.rect(57.0, 99.0, 226.0, 204.0, q(0x9fc4d6)); c.ellipse(cx, 330.0, 150.0, 60.0, q(0xf3eee0)); c.rect(57.0, 270.0, 226.0, 33.0, q(0x7fa66a));
            gummy(&mut c, cx, 212.0, 78.0, q(0xa8713c), false, false); c.poly(&[(cx - 26.0, 206.0), (cx, 214.0), (cx - 26.0, 224.0)], q(0xd9364e));
            c.poly(&[(cx + 26.0, 206.0), (cx, 214.0), (cx + 26.0, 224.0)], q(0xd9364e)); c.rect(0.0, 308.0, w, 30.0, q(0xf3eee0)); c.rect(52.0, 303.0, 236.0, 5.0, INK);
            c.fit(&f.sign, "URSINHO TUTU", cx, 352.0, 40.0, 300.0, INK); c.fit(&f.tag, "sumiu perto da escadaria", cx, 384.0, 28.0, 300.0, q(0x3a3d40));
            c.fit(&f.sign, "RECOMPENSA: UM SACO DE BALAS", cx, 420.0, 28.0, 306.0, q(0xb23a2e));
            for k in 0..8 {
                let x = k as f32 * 42.5; let mut t = Canvas::new(74, 30); t.fit(&f.sign, "TUTU", 37.0, 25.0, 26.0, 70.0, INK); if k != 2 && k != 5 { c.stamp(&t, x + 21.0, 472.0, -TAU / 4.0, 0.95); }
                c.line((x, 436.0), (x, h), 1.5, thin(INK, 0.6));
            }
            c.each(|x, y, p| { let k = (x / 42.5) as i32; if y > 438.0 + 3.0 * lumps(x * 0.3, 0.0, 5) && (k == 2 || k == 5) { [0; 4] } else { p } });
        }
        4 => {
            fall(&mut c, 0x1f8a8a, 0x14505e); let mut g = Canvas::new(170, 400); let (wood, x) = (q(0xe09a45), 85.0); g.rect(x - 11.0, 20.0, 22.0, 190.0, q(0x4a2a18));
            g.rect(x - 17.0, 6.0, 34.0, 44.0, q(0x6b3d20)); for (y, r) in [(222.0, 50.0), (306.0, 72.0)] { g.ellipse(x, y, r + 4.0, r * 0.92 + 4.0, INK); }
            for (y, r) in [(222.0, 50.0), (306.0, 72.0)] { g.ellipse(x, y, r, r * 0.92, wood); } g.ellipse(x, 252.0, 25.0, 25.0, q(0x3a1d10)); g.rect(x - 28.0, 330.0, 56.0, 9.0, q(0x4a2a18));
            for k in 0..6 { let a = x - 8.0 + k as f32 * 3.2; g.line((a, 40.0), (a, 332.0), 1.0, white); }
            for k in 0..9 { g.line((x - 11.0, 66.0 + k as f32 * 15.0), (x + 11.0, 66.0 + k as f32 * 15.0), 1.5, q(0xd8d2c4)); }
            c.ellipse(cx, 280.0, 132.0, 132.0, q(0xf6b83c)); c.stamp(&g, cx, 270.0, 0.55, 0.86); for (x, y, s) in [(48.0, 200.0, 40.0), (286.0, 390.0, 34.0)] { note(&mut c, x, y, s, white); }
            c.bold(&f.sign, "AULAS DE", cx, 48.0, 40.0, 300.0, white, q(0x0d3640), 2.5); c.bold(&f.sign, "VIOLÃO", cx, 146.0, 84.0, 306.0, q(0xffd45a), q(0x0d3640), 4.0);
            c.rect(0.0, 428.0, w, 82.0, q(0x0d3640)); c.fit(&f.tag, "com Dona Lindalva", cx, 462.0, 36.0, 300.0, white); c.fit(&f.sign, "PRIMEIRA AULA GRÁTIS", cx, 498.0, 30.0, 300.0, q(0xffd45a));
        }
        _ => {
            fall(&mut c, 0x3f9cd4, 0xbfe6ee);
            for (x, y, r) in [(70.0, 190.0, 26.0), (104.0, 180.0, 34.0), (140.0, 192.0, 24.0), (232.0, 366.0, 24.0), (264.0, 356.0, 32.0), (300.0, 368.0, 22.0)] {
                c.ellipse(x, y, r * 1.2, r * 0.8, thin(white, 0.9));
            }
            for (x, y, s, a, b) in [(110.0, 270.0, 62.0, 0xd9364e, 0xf6c63c), (236.0, 210.0, 50.0, 0x4aa86a, 0xffffff), (250.0, 330.0, 34.0, 0x8a62b8, 0xe87f35), (60.0, 370.0, 28.0, 0xe87f35, 0x3f6fc4)] {
                let p = [(x + s * 0.2, y - s), (x + s * 0.75, y - s * 0.05), (x - s * 0.2, y + s), (x - s * 0.75, y + s * 0.05)]; c.poly(&p, q(a)); c.poly(&[p[0], p[1], (x, y)], q(b));
                c.poly(&[p[2], p[3], (x, y)], q(b)); c.line(p[0], p[2], 3.0, INK); c.line(p[1], p[3], 3.0, INK);
                let tail: Vec<_> = (0..14).map(|k| { let t = k as f32; (p[2].0 - t * s * 0.05 + (t * 0.9).sin() * s * 0.12, p[2].1 + t * s * 0.09) }).collect(); c.path(&tail, 2.5, INK);
                for k in [3, 7, 11] { let (x, y) = tail[k]; c.poly(&[(x - s * 0.16, y - s * 0.08), (x + s * 0.16, y + s * 0.08), (x + s * 0.16, y - s * 0.08), (x - s * 0.16, y + s * 0.08)], q(b)); }
            }
            c.bold(&f.tag, "FESTIVAL DE", cx, 52.0, 44.0, 306.0, white, q(0x14486b), 3.0); c.bold(&f.tag, "PIPAS", cx, 130.0, 88.0, 300.0, q(0xffd45a), q(0x14486b), 4.0);
            c.rect(0.0, 438.0, w, 72.0, q(0xd9364e)); c.fit(&f.sign, "DOMINGO NA LAJE DO BETO", cx, 484.0, 34.0, 306.0, white);
        }
    }
    // pasted up wet, folded once, bleached, and picked at from the edges
    let s = n as u32 * 13 + 700; let ((kx, ky), size) = ([(0.0, 0.0), (w, 0.0), (w, h), (0.0, h), (w, 0.0), (0.0, h)][n], 24.0 + 44.0 * hash(n as i32, 1, 701));
    c.each(|x, y, p| {
        let e = x.min(w - x).min(y).min(h - y); let corner = (x - kx).abs() + (y - ky).abs() - size;
        let edge = e.min(corner * 0.7) - 11.0 * cloud(x * 0.05, y * 0.05, s) * lumps(x * 0.013, y * 0.013, s + 4) - 2.0 * lumps(x * 0.35, y * 0.35, s + 5);
        let fold = sstep(3.0, 0.0, (y - h * 0.5 + 3.0 * lumps(x * 0.02, 1.0, s)).abs()).max(sstep(3.0, 0.0, (x - w * 0.5).abs())); let crease = (cloud(x * 0.022, y * 0.016, s + 6) - 0.5) * 0.5;
        let old = 0.24 + 0.22 * cloud(x * 0.01, y * 0.01, s + 7) + fold * 0.3;
        let k = 1.0 + crease - fold * 0.05 - 0.2 * sstep(0.62, 0.8, cloud(x * 0.03, y * 0.008, s + 8)); let core = sstep(5.0, 1.5, edge); let old = old.max(core * 0.9);
        let a = (edge + 0.5).clamp(0.0, 1.0) * p[3] as f32;
        [mix(p[0] as f32, 226.0, old) * k, mix(p[1] as f32, 214.0, old) * k, mix(p[2] as f32, 190.0, old) * k, a].map(|v| v.clamp(0.0, 255.0) as u8)
    });
    c
}
/// Dirt as people see it on walls: 0 water from above, 1 splashes from below, 2 soot, 3 moss.
fn stain(n: usize) -> Canvas {
    let (w, h) = [(256.0f32, 512.0f32), (512.0, 256.0), (256.0, 256.0), (256.0, 256.0)][n]; let mut c = Canvas::new(w as usize, h as usize);
    c.each(|x, y, _| {
        let (u, v) = (x / w, y / h); let side = sstep(0.0, 0.16, u.min(1.0 - u)); let grain = hash(x as i32 / 2, y as i32 / 2, 811) * 0.4 + 0.8;
        let a = match n {
            0 => {
                let col = lumps(u * 9.0, 0.5, 812) * 0.6 + lumps(u * 26.0, v * 1.5, 813) * 0.4; let l = 0.25 + 0.95 * col * side;
                let body = sstep(l, l * 0.25, v) * sstep(0.25, 0.7, col + 0.2 * (1.0 - v)); (body * 0.8 + 0.5 * sstep(0.1, 0.0, v)) * side * (0.7 + 0.45 * lumps(u * 40.0, v * 5.0, 814))
            }
            1 => {
                let t = 1.0 - v; let top = 0.18 + 0.4 * cloud(u * 7.0, 0.3, 815); let mud = sstep(top, top * 0.2, t);
                let spot = sstep(0.7, 0.78, cloud(u * 34.0, v * 17.0, 816)) * sstep(top * 2.4, top * 0.6, t); (mud * (0.55 + 0.45 * cloud(u * 16.0, v * 8.0, 817))).max(spot * 0.75) * side
            }
            2 => {
                let d = ((u - 0.5) * 2.3).hypot((v - 0.58) * if v < 0.58 { 1.75 } else { 2.6 });
                sstep(1.0, 0.1, d + (cloud(u * 5.0, v * 4.0, 818) - 0.5) * 0.7) * (0.75 + 0.25 * cloud(u * 14.0, v * 6.0, 819))
            }
            _ => {
                let d = ((u - 0.5) * 2.05).hypot((v - 0.55) * 2.05);
                sstep(0.42, 0.62, cloud(u * 9.0, v * 9.0, 820) + 0.5 * (cloud(u * 3.0, v * 3.0, 822) - 0.5) + 0.62 * (0.62 - d)) * sstep(1.0, 0.8, d) * (0.6 + 0.5 * hash(x as i32 / 3, y as i32 / 3, 821))
            }
        };
        [255, 255, 255, (a * grain * 255.0).clamp(0.0, 255.0) as u8]
    });
    c
}
/// The King over his hill, as painted by an admirer.
fn mural(f: &Fonts) -> Canvas {
    let (w, h) = (1024.0f32, 512.0f32); let mut c = Canvas::new(1024, 512);
    c.each(|x, y, _| {
        let t = y / h + (lumps(x * 0.01, y * 0.03, 830) - 0.5) * 0.12; let ray = ((y - 262.0).atan2(x - 212.0) / TAU * 30.0).rem_euclid(2.0) < 1.0; let k = 0.93 + 0.12 * lumps(x * 0.03, y * 0.3, 831);
        let a = mix3([58.0, 158.0, 168.0], [240.0, 205.0, 142.0], sstep(0.1, 0.85, t)); let c = mix3(a, [250.0, 226.0, 150.0], if ray { 0.3 } else { 0.0 });
        [(c[0] * k).min(255.0) as u8, (c[1] * k).min(255.0) as u8, (c[2] * k).min(255.0) as u8, 255]
    });
    // the hill, one house on top of the other
    for row in 0..4 { let mut x = -20.0 + row as f32 * 13.0; let mut n = 0; while x < w {
        let r = |k: i32| hash(n, row * 9 + k, 832); let (bw, bh) = (44.0 + r(0) * 40.0, 60.0 + r(1) * 34.0);
        let y = 372.0 + row as f32 * 40.0 - 34.0 * ((x - 150.0) / w * 3.4).sin().max(-0.4) - r(2) * 12.0;
        let col = rgba([0xc8684a, 0xe8b96a, 0x6fa8a0, 0xd98aa0, 0x7fa3bd, 0xf1e2c0, 0x9a86b4][(r(3) * 6.99) as usize]);
        c.rect(x - 3.0, y - 3.0, bw + 6.0, bh + 90.0, INK); c.rect(x, y, bw, bh + 90.0, col); c.rect(x, y, bw, 5.0, tone(col, 1.2));
        for k in 0..2 { let wx = x + 9.0 + k as f32 * (bw * 0.5); c.rect(wx, y + 15.0, 13.0, 15.0, INK); if r(5 + k) < 0.4 { c.rect(wx + 2.0, y + 17.0, 9.0, 11.0, rgba(0xffd45a)); } } x += bw + 1.0;
        n += 1;
    } }
    gummy(&mut c, 212.0, 282.0, 192.0, rgba(0xd9304a), false, true);
    for (x, y, r, a, k) in [(520.0, 52.0, 19.0, 0.4, 0x4aa86a), (952.0, 58.0, 22.0, -0.5, 0x8a62b8), (46.0, 96.0, 17.0, 0.9, 0xe87f35), (452.0, 300.0, 17.0, -0.8, 0x3f8fd0), (966.0, 296.0, 18.0, 0.5, 0xf6c63c)] {
        sweet(&mut c, x, y, r, a, rgba(k));
    }
    c.tag_in(&f.tag, "REI GUMMY", 704.0, 186.0, 570.0, rgba(0xffd23f), 9); c.tag_in(&f.tag, "TE VIGIA", 710.0, 296.0, 400.0, [255, 255, 255, 255], 10); worn(&mut c, 840); c
}
/// A long band of dancing bears for the middle of the square.
fn frieze(f: &Fonts) -> Canvas {
    let (w, h) = (1480.0f32, 200.0f32); let mut c = Canvas::new(1480, 200); brushed(&mut c, rgba(0x2f8f8a), 850);
    c.rect(0.0, h - 16.0, w, 16.0, rgba(0xf1e2c0)); for k in 0..37 { let x = k as f32 * 40.0 + 20.0; c.ellipse(x, h - 8.0, 11.0, 5.0, rgba([0xd9364e, 0xf0b63a, 0x3f86c4][k % 3])); }
    for k in 0..50 { let x = k as f32 * 30.0; c.poly(&[(x + 3.0, 4.0), (x + 27.0, 4.0), (x + 15.0, 27.0)], rgba([0xf0b63a, 0xd9364e, 0xf1ead8, 0x8a62b8, 0xe87f35][k % 5])); }
    c.line((0.0, 4.0), (w, 4.0), 3.0, INK);
    for k in 0..8 {
        let x = if k < 4 { 78.0 + k as f32 * 106.0 } else { w - 78.0 - (k - 4) as f32 * 106.0 }; let y = 112.0 - (k % 2) as f32 * 9.0;
        gummy(&mut c, x, y, 58.0, rgba([0xd9364e, 0xf0b63a, 0x4aa86a, 0xe87f35, 0x8a62b8, 0x3f9cc4, 0xe37da8, 0xf0b63a][k]), k % 2 == 0, false);
        if k % 4 < 3 { note(&mut c, x + if k < 4 { 48.0 } else { -58.0 }, 74.0 + (k % 3) as f32 * 14.0, 24.0, rgba(0xfff1d6)); }
    }
    c.tag_in(&f.tag, "VIVA O REI GUMMY", w * 0.5, 138.0, 570.0, rgba(0xffd23f), 11); crown_on(&mut c, w * 0.5, 72.0, 19.0); worn(&mut c, 860); c
}
/// Wall paint after some years: bleached, streaked, gone in spots.
fn worn(c: &mut Canvas, seed: u32) {
    c.each(|x, y, p| {
        let k = 1.0 - 0.14 * lumps(x * 0.04, y * 0.007, seed); let l = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0 * 0.8 + 50.0; let old = 0.1 + 0.16 * cloud(x * 0.006, y * 0.009, seed + 1);
        let gone = sstep(0.755, 0.785, cloud(x * 0.03, y * 0.03, seed + 2));
        [(mix(p[0] as f32, l, old) * k) as u8, (mix(p[1] as f32, l, old) * k) as u8, (mix(p[2] as f32, l, old) * k) as u8, (p[3] as f32 * (1.0 - gone)) as u8]
    });
}

/// The decal atlas: spray tags, shop signs, posters, stains, stencils, wall paintings, labels and a goo splat. Premultiplied alpha.
pub fn build_atlas(f: &Fonts) -> Atlas {
    let size = 2560; let white = [255u8; 4];
    let small = |w: usize, h: usize, f: &dyn Fn(&mut Canvas)| { let mut c = Canvas::new(w, h); f(&mut c); c };
    let tag = |i: usize| {
        let t = TAGS[i]; let k = (780.0 / Canvas::text_w(&f.tag, t, 80.0)).min(1.0); let w = Canvas::text_w(&f.tag, t, 80.0) * k + 52.0; let mut c = Canvas::new(w as usize, 160);
        c.tag(&f.tag, t, w * 0.5, 94.0, 80.0 * k, white, i as u32 + 1); c
    };
    // every picture is painted on its own, all at once
    let paint = |i: usize| match i { 0 => mural(f), 1..=6 => poster(f, i - 1), 7..=10 => stain(i - 7), 11 => frieze(f), 12..=20 => tag(i - 12), _ => sign(f, i - 21, SIGNS[i - 21]) };
    let pics: Vec<Canvas> = std::thread::scope(|s| { let hs: Vec<_> = (0..21 + SIGNS.len()).map(|i| s.spawn(move || paint(i))).collect(); hs.into_iter().map(|h| h.join().unwrap()).collect() });
    let bear = small(160, 256, &|c| stencil_bear(c, 80.0, 138.0, 66.0, white, false)); let king = small(160, 256, &|c| stencil_bear(c, 80.0, 150.0, 62.0, white, true));
    let label = small(256, 128, &|c| { c.fit(&f.sign, "DOCES", 128.0, 74.0, 72.0, 240.0, [22, 14, 8, 215]); c.fit(&f.sign, "FRÁGIL · 20 KG", 128.0, 110.0, 26.0, 240.0, [22, 14, 8, 215]); });
    let shield = small(320, 80, &|c| c.fit(&f.sign, "S.W.E.E.T.", 160.0, 60.0, 56.0, 310.0, white));
    // a splash of goo: thick in the middle, thrown out all round, the last drops on their own
    let splat = small(256, 256, &|c| {
        c.shape((40.0, 216.0), (40.0, 216.0), white, |x, y| { let (x, y) = (x - 128.0, y - 128.0); let a = y.atan2(x); x.hypot(y) - 58.0 - 7.0 * (a * 5.0 + 0.8).sin() - 5.0 * (a * 3.0 - 1.1).sin() });
        for n in 0..15 {
            let h = |k| hash(n, k, 77); let (a, l) = ((n as f32 + 0.75 * h(0)) / 15.0 * TAU, 74.0 + 34.0 * h(1) * h(1)); let p = |d: f32| (128.0 + a.cos() * d, 128.0 + a.sin() * d); let r = 4.0 + 7.0 * h(2);
            for k in 0..12 { let t = k as f32 / 11.0; let (x, y) = p(46.0 + (l - 46.0) * t); let r = mix(15.0, r * 0.45, t.sqrt()); c.ellipse(x, y, r, r, white); }
            let (x, y) = p(l); c.ellipse(x, y, r, r, white); if h(3) > 0.45 { let (x, y) = p((l + 12.0 + 12.0 * h(4)).min(120.0)); c.ellipse(x, y, r * 0.5, r * 0.5, white); }
        }
    });
    let blank = small(16, 16, &|c| c.rect(0.0, 0.0, 16.0, 16.0, white));

    let mut atlas = Canvas::new(size, size); let (mut sx, mut sy, mut row, gap) = (8usize, 8usize, 0usize, 8usize);
    let mut place = |c: &Canvas| -> Rect {
        if sx + c.w + gap > size { sx = gap; sy += row + gap; row = 0; }
        atlas.blit(c, sx, sy); let s = size as f32; let at = |p: usize, d: f32| (p as f32 + d) / s;
        let r = Rect { u0: at(sx, 0.5), v0: at(sy, 0.5), u1: at(sx + c.w, -0.5), v1: at(sy + c.h, -0.5), aspect: c.w as f32 / c.h as f32 };
        sx += c.w + gap; row = row.max(c.h); r
    };
    // rows of about the same height: 512, 512, 256, then tags and signs
    let mut r: Vec<Rect> = pics[..8].iter().map(&mut place).collect(); r.extend([&pics[8], &pics[9], &pics[10], &splat, &label].map(&mut place));
    let (splat, crate_label) = (r[11], r[12]); let (bear, king, frieze, shield, blank) = (place(&bear), place(&king), place(&pics[11]), place(&shield), place(&blank));
    let tags = pics[12..21].iter().map(&mut place).collect(); let signs = pics[21..].iter().map(&mut place).collect();
    atlas.premultiply();
    Atlas { size, px: atlas.px, tags, signs, posters: r[1..7].to_vec(), stains: [r[7], r[8], r[9], r[10]], bear, king, mural: r[0], frieze, crate_label, shield, splat, white: blank }
}

#[derive(Copy, Clone)]
pub struct Glyph { pub uv: [f32; 4], pub size: [f32; 2], pub off: [f32; 2], pub adv: f32 }
/// Single-channel glyph atlas for the HUD and menus.
pub struct FontAtlas { pub w: usize, pub h: usize, pub px: Vec<u8>, pub glyphs: HashMap<char, Glyph>, pub px_size: f32 }
pub fn build_font_atlas(font: &fontdue::Font, px_size: f32) -> FontAtlas {
    let (w, h) = (1024usize, 1024usize);
    let mut px = vec![0u8; w * h];
    let mut glyphs = HashMap::new();
    let (mut x, mut y, mut row) = (4usize, 4usize, 0usize);
    let chars: Vec<char> = (32u8..127).map(|c| c as char).chain("·…×’–áãâçéêíóõúÁÃÇÉÍÓÚ".chars()).collect();
    for ch in chars {
        let (m, bmp) = font.rasterize(ch, px_size);
        if x + m.width + 10 > w { x = 4; y += row + 10; row = 0; }
        if y + m.height + 4 > h { break; }
        for gy in 0..m.height { px[(y + gy) * w + x..(y + gy) * w + x + m.width].copy_from_slice(&bmp[gy * m.width..(gy + 1) * m.width]); }
        glyphs.insert(ch, Glyph { uv: [x as f32 / w as f32, y as f32 / h as f32, (x + m.width) as f32 / w as f32, (y + m.height) as f32 / h as f32], size: [m.width as f32, m.height as f32], off: [m.xmin as f32, -(m.ymin as f32) - m.height as f32], adv: m.advance_width });
        x += m.width + 10; row = row.max(m.height);
    }
    FontAtlas { w, h, px, glyphs, px_size }
}
