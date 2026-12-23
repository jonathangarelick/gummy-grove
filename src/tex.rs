//! Everything painted: procedural PBR material layers, the graffiti/sign decal atlas, and font atlases.
use std::collections::HashMap;
use std::f32::consts::TAU;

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
        let at = |f: usize| -> Vec<(usize, usize, f32)> { (0..n).map(|x| { let p = (x as f32 + 0.5) / n as f32 * f as f32; let i = p as usize; let t = p - i as f32; (i % f, (i + 1) % f, t * t * (3.0 - 2.0 * t)) }).collect() };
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
        for (o, r) in g.chunks_exact_mut(n).zip(f.chunks_exact(n)) { for x in 1..n - 1 { o[x] = r[x] * 0.5 + (r[x - 1] + r[x + 1]) * 0.25; } o[0] = r[0] * 0.5 + (r[n - 1] + r[1]) * 0.25; o[n - 1] = r[n - 1] * 0.5 + (r[n - 2] + r[0]) * 0.25; }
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
                let c = 0.65 + (id - 0.5) * 0.075 + (blot[i] - 0.5) * 0.13 + (ring[i] - 0.5) * 0.12 + (fine[i] - 0.5) * 0.12 - hole * 0.2 - seam * 0.055;
                Px { rgb: [c, c * 0.985, c * 0.95], h: (id - 0.5) * 0.35 + ring[i] * 0.7 + fine[i] * 0.2 + seam * 0.5 - hole * 0.7, rough: 0.86 - blot[i] * 0.08, a: hole.max(seam * 0.5) }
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
                let c = mul3(mix3([0.575, 0.43, 0.285], [0.53, 0.49, 0.43], old), k * (1.0 - gap * 0.8) * (1.0 - nail * 0.55));
                Px { rgb: c, h: hair[i] * 0.35 + long[i] * 0.25 + (1.0 - gap) * 0.9 + (tone - 0.5) * 0.3 - knot * 0.15 - nail * 0.2, rough: 0.78 + hair[i] * 0.1, a: 0.0 }
            })
        }
        L_SAND => {
            let (dune, mid, fine, scuff, peb) = (field(6, 6, 5, 81), field(30, 30, 3, 82), grain(1, 83), field(18, 9, 3, 84), Cells::new(64, 64, 0.95, 85));
            each(|i, u, v| {
                let p = peb.at(u, v); let stone = sstep(0.24, 0.1, p.1 + (fine[i] - 0.5) * 0.1) * on(p.2 > 0.94); let dip = sstep(0.62, 0.72, scuff[i]) * 0.5;
                let k = 0.9 + (dune[i] - 0.5) * 0.2 + (mid[i] - 0.5) * 0.12 + (fine[i] - 0.5) * 0.2 - dip * 0.1 + stone * (p.2 - 0.97) * 3.0;
                Px { rgb: mul3(mix3([0.72, 0.63, 0.47], [0.74, 0.68, 0.56], dune[i]), k), h: dune[i] * 1.4 + mid[i] * 0.5 + fine[i] * 0.3 - dip * 0.6 + stone * 0.4, rough: 1.0, a: 0.0 }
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
            let panel = |u: f32, v: f32| { let (lo, hi) = if v < 0.36 { (0.09, 0.36) } else if v < 0.72 { (0.41, 0.7) } else { (0.75, 0.93) }; ((0.31 - ((u * 2.0).fract() - 0.5).abs()) * 0.45).min((v - lo).min(hi - v) * 2.1) };
            let gone = even(each(|i, u, v| chip[i] + sstep(0.12, 0.0, v) * 0.1 + sstep(0.03, 0.0, u.min(1.0 - u)) * 0.05 - sstep(0.05, 0.075, panel(u, v)) * 0.03));
            each(|i, u, v| {
                let e = panel(u, v); let (rim, inn) = (sstep(0.0, 0.012, e) * sstep(0.036, 0.02, e), sstep(0.05, 0.075, e)); let foot = sstep(0.12, 0.0, v); let hand = sstep(0.16, 0.0, (u - 0.86).hypot((v - 0.49) * 2.2));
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
        let (hw, y0, hh) = if kind < 0.2 { (0.0, 0.0, 0.0) } else if two { (0.32, 1.1, 1.0) } else if kind < 0.7 { (0.42 + id(2) * 0.2, 1.0, 1.15) } else if kind < 0.86 { (0.75 + id(2) * 0.25, 0.95, 1.05) } else { (0.42, 0.05, 2.1) };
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
        if what < 0.36 || door { let s = (if door { fx } else { fy } * 9.0).fract(); return own(mul3([[0.45, 0.31, 0.22], [0.33, 0.45, 0.4], [0.36, 0.42, 0.5]][(id(4) * 2.99) as usize], 0.8 + s * 0.35), 0.35, 0.7); }
        if e < 0.07 || (lx.abs() < 0.035 && hw > 0.35) { return own(grey(0.72), 0.3, 0.6); }
        // a curtain, or just the dark; a good half of them light up at night
        Px { rgb: if what > 0.72 { [0.5, 0.45, 0.38] } else { [0.1, 0.115, 0.13] }, h: 0.1, rough: 0.16, a: if id(5) < 0.55 { 1.0 } else { 0.5 } }
    })
}
/// Overlapping leaves, painted one on top of the other from the back of the bush to the front.
fn leaves() -> Vec<Px> {
    let fine = grain(1, 181); let mut out = each(|i, _, _| Px { rgb: grey(0.2 + fine[i] * 0.08), h: 0.0, rough: 0.9, a: 0.0 }); let count = 640;
    for n in 0..count {
        let r = |k: i32| hash(n, k, 182); let (cx, cy, a, l) = (r(0) * 512.0, r(1) * 512.0, r(2) * TAU, 24.0 + r(3) * 18.0); let (w, front, tone) = (l * (0.36 + r(4) * 0.14), n as f32 / count as f32, r(5)); let (s, c) = a.sin_cos();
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
fn load_font(paths: &[&str]) -> fontdue::Font {
    for p in paths {
        if let Ok(bytes) = std::fs::read(p) {
            if let Ok(f) = fontdue::Font::from_bytes(bytes, fontdue::FontSettings { scale: 64.0, ..Default::default() }) { return f; }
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

pub struct Canvas { pub w: usize, pub h: usize, pub px: Vec<u8> }
impl Canvas {
    pub fn new(w: usize, h: usize) -> Self { Canvas { w, h, px: vec![0; w * h * 4] } }
    /// Source-over blend of straight-alpha colour `c` with coverage `cov`.
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, c: [u8; 4], cov: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { return; }
        let i = (y as usize * self.w + x as usize) * 4;
        let sa = c[3] as f32 / 255.0 * cov.clamp(0.0, 1.0);
        let da = self.px[i + 3] as f32 / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 { return; }
        for k in 0..3 { self.px[i + k] = ((c[k] as f32 * sa + self.px[i + k] as f32 * da * (1.0 - sa)) / oa) as u8; }
        self.px[i + 3] = (oa * 255.0) as u8;
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [u8; 4]) {
        for yy in y.floor() as i32..(y + h).ceil() as i32 { for xx in x.floor() as i32..(x + w).ceil() as i32 { self.blend(xx, yy, c, 1.0); } }
    }
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: [u8; 4]) {
        for yy in (cy - ry - 1.0) as i32..=(cy + ry + 1.0) as i32 { for xx in (cx - rx - 1.0) as i32..=(cx + rx + 1.0) as i32 {
            let d = (((xx as f32 + 0.5 - cx) / rx).powi(2) + ((yy as f32 + 0.5 - cy) / ry).powi(2)).sqrt();
            self.blend(xx, yy, c, (1.0 - d) * rx.min(ry) + 0.5);
        } }
    }
    pub fn text_w(font: &fontdue::Font, s: &str, size: f32) -> f32 { s.chars().map(|ch| font.metrics(ch, size).advance_width).sum() }
    /// Draws text with its baseline at `y`; returns the advance.
    pub fn text(&mut self, font: &fontdue::Font, s: &str, x: f32, y: f32, size: f32, c: [u8; 4]) -> f32 {
        let mut pen = x;
        for ch in s.chars() {
            let (m, bmp) = font.rasterize(ch, size);
            let (ox, oy) = (pen.round() as i32 + m.xmin, y.round() as i32 - m.ymin - m.height as i32);
            for gy in 0..m.height { for gx in 0..m.width { let cov = bmp[gy * m.width + gx]; if cov > 0 { self.blend(ox + gx as i32, oy + gy as i32, c, cov as f32 / 255.0); } } }
            pen += m.advance_width;
        }
        pen - x
    }
    /// Spray-can lettering: dark outline, colour fill, a few drips.
    pub fn tag(&mut self, font: &fontdue::Font, s: &str, cx: f32, y: f32, size: f32, c: [u8; 4], seed: u32) {
        let w = Self::text_w(font, s, size);
        let (x, r) = (cx - w * 0.5, size * 0.09);
        for k in 0..12 { let a = k as f32 / 12.0 * TAU; self.text(font, s, x + a.cos() * r, y + a.sin() * r, size, [22, 17, 15, 255]); }
        self.text(font, s, x, y, size, c);
        for k in 0..5 { let dx = hash(k, 0, seed) * w; self.rect(x + dx, y + 1.0, 2.5, 6.0 + hash(k, 1, seed) * size * 0.6, c); }
    }
    pub fn premultiply(&mut self) { for p in self.px.chunks_exact_mut(4) { let a = p[3] as u32; for k in 0..3 { p[k] = (p[k] as u32 * a / 255) as u8; } } }
    pub fn blit(&mut self, src: &Canvas, dx: usize, dy: usize) {
        for y in 0..src.h { let (s, d) = (y * src.w * 4, ((dy + y) * self.w + dx) * 4); self.px[d..d + src.w * 4].copy_from_slice(&src.px[s..s + src.w * 4]); }
    }
}

#[derive(Copy, Clone, Debug, Default)]
pub struct Rect { pub u0: f32, pub v0: f32, pub u1: f32, pub v1: f32, pub aspect: f32 }

pub struct Atlas {
    pub size: usize, pub px: Vec<u8>,
    pub tags: Vec<Rect>, pub signs: Vec<Rect>,
    /// Faded paper posters, upright, two by three.
    pub posters: Vec<Rect>,
    /// White on nothing, to be tinted: water running down from above, dirt splashed up from below, soot, moss.
    pub stains: [Rect; 4],
    pub bear: Rect, pub king: Rect, pub mural: Rect, pub crate_label: Rect, pub shield: Rect, pub splat: Rect, pub white: Rect,
}
pub const TAGS: [&str; 9] = ["VIVA O REI GUMMY", "GUMMY LIVRE", "DOCE OU MORTE", "PAZ, AMOR E JUJUBA", "URSO NÃO DORME", "JUJUBA 4EVER", "DOCE DEMAIS!", "CUIDADO: URSO BRAVO", "O AÇÚCAR É NOSSO"];
pub const SIGNS: [&str; 8] = ["BAR DO GUMMY", "MERCADINHO JUJUBA", "DOCERIA DO REI", "AÇAÍ & BALAS", "BARBEARIA DO URSO", "LAN HOUSE GELATINA", "PADARIA DOCE VIDA", "BORRACHARIA URSÃO"];
pub const SPRAY: [u32; 7] = [0xff3b6b, 0x35d6c8, 0xffd23f, 0x9b4dff, 0xffffff, 0x3fd45c, 0xff8a1f];
fn rgba(hex: u32) -> [u8; 4] { [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255] }

fn stencil_bear(c: &mut Canvas, cx: f32, cy: f32, s: f32, fill: [u8; 4], crown: bool) {
    let parts: [[f32; 4]; 8] = [[-0.33, 0.75, 0.22, 0.3], [0.33, 0.75, 0.22, 0.3], [-0.62, 0.05, 0.2, 0.3], [0.62, 0.05, 0.2, 0.3], [0.0, 0.3, 0.55, 0.62], [-0.3, -0.82, 0.16, 0.16], [0.3, -0.82, 0.16, 0.16], [0.0, -0.5, 0.42, 0.4]];
    for p in parts { c.ellipse(cx + p[0] * s, cy + p[1] * s, (p[2] + 0.07) * s, (p[3] + 0.07) * s, [22, 17, 15, 255]); }
    for p in parts { c.ellipse(cx + p[0] * s, cy + p[1] * s, p[2] * s, p[3] * s, fill); }
    c.rect(cx - 0.24 * s, cy - 0.6 * s, 0.14 * s, 0.1 * s, [22, 17, 15, 255]);
    c.rect(cx + 0.1 * s, cy - 0.6 * s, 0.14 * s, 0.1 * s, [22, 17, 15, 255]);
    c.ellipse(cx - 0.2 * s, cy + 0.05 * s, 0.09 * s, 0.2 * s, [255, 255, 255, 110]);
    if crown { for k in 0..3 { let px = cx + (k as f32 - 1.0) * 0.2 * s; for y in 0..(0.36 * s) as i32 { let half = 0.11 * s * (y as f32 / (0.36 * s)); c.rect(px - half, cy - 1.32 * s + y as f32, half * 2.0, 1.0, [255, 210, 63, 255]); } } c.rect(cx - 0.32 * s, cy - 0.98 * s, 0.64 * s, 0.1 * s, [255, 210, 63, 255]); }
    for k in 0..3 { c.rect(cx + (hash(k, 3, s as u32) - 0.5) * s, cy + 0.95 * s, 0.05 * s, (0.2 + hash(k, 4, s as u32) * 0.5) * s, fill); }
}

/// The decal atlas: spray tags, shop signs, stencils, the mural, labels and a goo splat. Premultiplied alpha.
pub fn build_atlas(f: &Fonts) -> Atlas {
    let size = 2048;
    let mut atlas = Canvas::new(size, size);
    let (mut sx, mut sy, mut row_h) = (2usize, 2usize, 0usize);
    let mut place = |atlas: &mut Canvas, c: &Canvas| -> Rect {
        if sx + c.w + 2 > size { sx = 2; sy += row_h + 4; row_h = 0; }
        atlas.blit(c, sx, sy);
        let r = Rect { u0: (sx as f32 + 0.5) / size as f32, v0: (sy as f32 + 0.5) / size as f32, u1: (sx + c.w) as f32 / size as f32 - 0.5 / size as f32, v1: (sy + c.h) as f32 / size as f32 - 0.5 / size as f32, aspect: c.w as f32 / c.h as f32 };
        sx += c.w + 4; row_h = row_h.max(c.h);
        r
    };
    let mut tags = Vec::new();
    for (i, t) in TAGS.iter().enumerate() {
        let w = (Canvas::text_w(&f.tag, t, 64.0) + 40.0) as usize;
        let mut c = Canvas::new(w, 128);
        c.tag(&f.tag, t, w as f32 * 0.5, 76.0, 64.0, [255, 255, 255, 255], i as u32 + 1);
        tags.push(place(&mut atlas, &c));
    }
    let mut signs = Vec::new();
    for (i, t) in SIGNS.iter().enumerate() {
        let mut c = Canvas::new(448, 84);
        c.rect(0.0, 0.0, 448.0, 84.0, [30, 22, 18, 255]);
        c.rect(4.0, 4.0, 440.0, 76.0, rgba(SPRAY[i % SPRAY.len()]));
        let w = Canvas::text_w(&f.sign, t, 44.0).min(420.0);
        let sz = if Canvas::text_w(&f.sign, t, 44.0) > 420.0 { 44.0 * 420.0 / Canvas::text_w(&f.sign, t, 44.0) } else { 44.0 };
        for (dx, dy) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0), (2.0, 2.0), (-2.0, -2.0)] { c.text(&f.sign, t, 224.0 - w * 0.5 + dx, 58.0 + dy, sz, [28, 21, 18, 255]); }
        c.text(&f.sign, t, 224.0 - w * 0.5, 58.0, sz, [255, 255, 255, 255]);
        signs.push(place(&mut atlas, &c));
    }
    let mut bear_c = Canvas::new(160, 256); stencil_bear(&mut bear_c, 80.0, 138.0, 66.0, [255, 255, 255, 255], false);
    let mut king_c = Canvas::new(160, 256); stencil_bear(&mut king_c, 80.0, 150.0, 62.0, [255, 255, 255, 255], true);
    let mut mural = Canvas::new(1024, 512);
    mural.rect(0.0, 0.0, 1024.0, 512.0, rgba(0x2f9c95));
    for i in 0..60 { let (x, y) = (hash(i, 0, 5) * 1024.0, hash(i, 1, 5) * 512.0); mural.ellipse(x, y, 30.0 + hash(i, 2, 5) * 60.0, 20.0 + hash(i, 3, 5) * 40.0, [20, 30, 30, 22]); }
    stencil_bear(&mut mural, 250.0, 290.0, 175.0, rgba(0xff3b4e), true);
    mural.tag(&f.tag, "REI GUMMY", 690.0, 230.0, 112.0, rgba(0xffd23f), 9);
    mural.tag(&f.tag, "TE VIGIA", 700.0, 370.0, 84.0, [255, 255, 255, 255], 10);
    let mut label = Canvas::new(256, 128);
    let lw = Canvas::text_w(&f.sign, "DOCES", 72.0); label.text(&f.sign, "DOCES", 128.0 - lw * 0.5, 74.0, 72.0, [22, 14, 8, 215]);
    let lw2 = Canvas::text_w(&f.sign, "FRÁGIL · 20 KG", 26.0); label.text(&f.sign, "FRÁGIL · 20 KG", 128.0 - lw2 * 0.5, 110.0, 26.0, [22, 14, 8, 215]);
    let mut shield = Canvas::new(320, 80);
    let sw = Canvas::text_w(&f.sign, "S.W.E.E.T.", 56.0); shield.text(&f.sign, "S.W.E.E.T.", 160.0 - sw * 0.5, 60.0, 56.0, [255, 255, 255, 255]);
    let mut splat = Canvas::new(256, 256);
    splat.ellipse(128.0, 128.0, 68.0, 68.0, [255, 255, 255, 255]);
    for i in 0..14 { let a = hash(i, 0, 77) * TAU; let d = 52.0 + hash(i, 1, 77) * 40.0; let r = 12.0 + hash(i, 2, 77) * 20.0; splat.ellipse(128.0 + a.cos() * d, 128.0 + a.sin() * d, r, r, [255, 255, 255, 255]); }
    let mut white = Canvas::new(16, 16); white.rect(0.0, 0.0, 16.0, 16.0, [255, 255, 255, 255]);
    let (bear, king, mural_r, crate_label, shield_r, splat_r, white_r) = (place(&mut atlas, &bear_c), place(&mut atlas, &king_c), place(&mut atlas, &mural), place(&mut atlas, &label), place(&mut atlas, &shield), place(&mut atlas, &splat), place(&mut atlas, &white));
    atlas.premultiply();
    Atlas { size, px: atlas.px, tags, signs, posters: vec![white_r; 6], stains: [splat_r; 4], bear, king, mural: mural_r, crate_label, shield: shield_r, splat: splat_r, white: white_r }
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
