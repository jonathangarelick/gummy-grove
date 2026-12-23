//! Everything round the town: the waterfront, the bay, and the hills with the rest of the favela on them.
use crate::house::*;
use crate::mesh::{mat, Kit, Mat, Vertex};
use crate::tex::*;
use crate::town::{inland, land, Town, HILLS, N};
use crate::world::{Lamp, Rng, Solid, Statue, ARENA_R, BAY, SEABED, WATER_Y};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const EARTH: Mat = mat(L_SAND, 0xc09a7c, 0.0, 0.0).tile(0.09);
const SHORE: Mat = mat(L_SAND, 0xfff2d8, 0.0, 0.0).tile(0.09);
const WOODS: Mat = mat(L_GRASS, 0xb4cc8a, 0.0, 0.0).tile(0.09);
const GRANITE: Mat = mat(L_PLASTER, 0xa89e92, 0.0, 0.0).tile(0.045);
const GREENS: [u32; 8] = [0x6d8c34, 0x54792d, 0x3f6a2a, 0x35602f, 0x4b7540, 0x7f9a42, 0x2f5528, 0x5c8a3a];
/// Trees in flower: sugar pink, lemon and grape.
const BLOOM: [u32; 4] = [0xe8a5c8, 0xf0c840, 0xb583cf, 0xf2d6e4];
const BRICKS: [u32; 5] = [0xc87048, 0xb5603a, 0xd0805a, 0xa8583a, 0xbd6a4c];
/// Parts of the hills that are built over although they are nowhere near the town: x, z, reach.
const CROWDS: [[f32; 3]; 7] = [[222.0, 28.0, 95.0], [-205.0, -45.0, 95.0], [165.0, -190.0, 75.0], [-125.0, -215.0, 75.0], [232.0, 178.0, 62.0], [-215.0, 88.0, 50.0], [-20.0, -190.0, 60.0]];

pub fn build(t: &Town, at: &Atlas, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>, statues: &mut Vec<Statue>) {
    let mut rng = Rng(90210); let mut taken = Taken(vec![false; 256 * 256]);
    quay(&mut rng, at, k, dk, solids, lamps);
    ground(t, k);
    summit(&mut rng, k, &mut taken, statues);
    favela(t, &mut rng, k, &mut taken);
    domes(&mut rng, k, &mut taken);
    jungle(&mut rng, k, &mut taken);
    statues.push(Statue { pos: v3(17.0, WATER_Y + 0.9, ARENA_R + 15.0), scale: 3.2, yaw: 0.6, color: 0xff5fb8, pose: 2, crown: false }); // the inflatable in the bay
}

// ───────────────────────── tools ─────────────────────────
fn sstep(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Smooth noise over the plane, 0 to 1, with a grain of one.
fn noise(x: f32, z: f32) -> f32 {
    let (i, j) = (x.floor(), z.floor()); let (fx, fz) = (sstep(0.0, 1.0, x - i), sstep(0.0, 1.0, z - j));
    let h = |a: f32, b: f32| Rng((a as i32 as u32).wrapping_mul(374761393) ^ (b as i32 as u32).wrapping_mul(668265263)).f();
    let (a, b) = (h(i, j), h(i + 1.0, j)); let (c, d) = (h(i, j + 1.0), h(i + 1.0, j + 1.0)); let (n, s) = (a + (b - a) * fx, c + (d - c) * fx); n + (s - n) * fz
}
fn vert(k: &mut Kit, m: &Mat, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
    let (p, n) = (k.base.transform_point3(p), k.base.transform_vector3(n).normalize_or_zero());
    k.m.v.push(Vertex { pos: p.to_array(), nrm: n.to_array(), uv: (uv * m.tile).to_array(), color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive] });
    k.m.v.len() as u32 - 1
}
/// A smooth skin over `w` by `h` points, each with a material of its own: hills, rocks, hulls, sails. Where the first column meets the last there is no seam.
/// Whatever lies flat on the sea bed is left out.
fn skin(k: &mut Kit, w: usize, h: usize, f: impl Fn(usize, usize) -> (Vec3, Vec2, Mat)) {
    let p: Vec<(Vec3, Vec2, Mat)> = (0..w * h).map(|c| f(c % w, c / w)).collect(); let at = |i: usize, j: usize| p[j * w + i].0;
    let (round, base) = (at(0, h / 2).distance(at(w - 1, h / 2)) < 1e-3, k.m.v.len() as u32);
    for j in 0..h { for i in 0..w {
        let (l, r) = if round && (i == 0 || i == w - 1) { (w - 2, 1) } else { (i.max(1) - 1, (i + 1).min(w - 1)) }; let c = &p[j * w + i];
        vert(k, &c.2, c.0, (at(r, j) - at(l, j)).cross(at(i, (j + 1).min(h - 1)) - at(i, j.max(1) - 1)), c.1);
    } }
    for j in 0..h - 1 { for i in 0..w - 1 {
        if [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)].iter().all(|c| at(c.0, c.1).y < SEABED + 0.05) { continue; }
        let a = base + (j * w + i) as u32; let b = a + w as u32; k.m.i.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
    } }
}
/// A lump of leaves or rock: a ragged cap over two rings of `n` corners, darker towards the ground.
fn lump(k: &mut Kit, rng: &mut Rng, m: Mat, p: Vec3, r: Vec3, n: u32) {
    let (b, turn) = (k.m.v.len() as u32, rng.r(0.0, TAU)); let uv = |d: Vec3| v2(d.x + d.y * 0.6, d.z - d.y * 0.6);
    let d = v3(rng.r(-0.25, 0.25), rng.r(0.85, 1.1), rng.r(-0.25, 0.25)) * r; vert(k, &m.shade(rng.r(1.0, 1.25)), p + d, Vec3::Y, uv(d));
    for (out, up, dark) in [(0.7, 0.62, 1.0), (1.0, -0.1, 0.55)] { for i in 0..n {
        let (a, q) = (turn + (i as f32 + if up < 0.0 { 0.5 } else { 0.0 }) / n as f32 * TAU, out * rng.r(0.78, 1.2)); let d = v3(a.cos() * q, up + rng.r(-0.16, 0.16), a.sin() * q) * r;
        vert(k, &m.shade(dark * rng.r(0.82, 1.18)), p + d, d / (r * r) + Vec3::Y * 0.3 / r.y, uv(d));
    } }
    for i in 0..n { let j = (i + 1) % n; let (u, v, l, m) = (b + 1 + i, b + 1 + j, b + 1 + n + i, b + 1 + n + j); k.m.i.extend_from_slice(&[b, v, u, u, v, l, v, m, l]); }
}
/// Which patches of the hills are spoken for, in squares of four metres.
struct Taken(Vec<bool>);
impl Taken {
    fn each(x: f32, z: f32, r: f32) -> impl Iterator<Item = usize> { let c = |v: f32| ((v / 4.0).floor() as i32 + 128).clamp(0, 255); let (x0, x1, z0, z1) = (c(x - r), c(x + r), c(z - r), c(z + r)); (z0..=z1).flat_map(move |j| (x0..=x1).map(move |i| (j * 256 + i) as usize)) }
    fn free(&self, x: f32, z: f32, r: f32) -> bool { Self::each(x, z, r).all(|c| !self.0[c]) }
    fn take(&mut self, x: f32, z: f32, r: f32) { for c in Self::each(x, z, r) { self.0[c] = true; } }
}
/// How far a point lies outside the square the town is drawn on.
fn beyond(x: f32, z: f32) -> f32 { (x.abs() - 90.0).max(0.0).hypot((z.abs() - 90.0).max(0.0)) }
/// How thickly a spot is built over, 0 to 1: solid next to the town, in patches further out, thinning up the slopes.
fn crowd(x: f32, z: f32) -> f32 {
    let n = noise(x * 0.024, z * 0.024) * 0.6 + noise(x * 0.07 + 9.0, z * 0.07) * 0.4 - 0.5;
    CROWDS.iter().map(|c| sstep(1.1, 0.5, v2(x - c[0], z - c[1]).length() / c[2] + n * 1.3)).fold(sstep(125.0, 25.0, beyond(x, z) + n * 110.0), f32::max)
}

// ───────────────────────── the hills ─────────────────────────
/// The land itself. Rays run out from every corner along the edge of the town, starting just under its outermost walls.
fn ground(t: &Town, k: &mut Kit) {
    let rim: Vec<Vec2> = (0..=4 * N).map(|c| { let n = c % N; match c / N % 4 { 0 => t.p(n, 0), 1 => t.p(N, n), 2 => t.p(N - n, N), _ => t.p(0, N - n) } }).collect();
    let rings = 42;
    skin(k, rim.len(), rings, |i, j| {
        let e = rim[i]; let r0 = e.length(); let r = match j { 0 => r0 - 3.0, 1 => r0, _ => r0 + (680.0 - r0) * ((j - 1) as f32 / (rings - 2) as f32).powf(1.45) };
        let p = e * (r / r0); let (x, z) = (p.x, p.y); let (y, s) = (land(x, z), inland(x, z)); let n = noise(x * 0.09, z * 0.09);
        let sandy = z > 96.0 && (v2(x + 170.0, z - 215.0).length() < 118.0 || v2(x - 165.0, z - 185.0).length() < 80.0);
        let steep = (land(x + 2.0, z) - y).hypot(land(x, z + 2.0) - y) * 0.5;
        let m = if y < -0.2 || sandy && s < 17.0 { SHORE.shade(if y < 0.1 { 0.7 } else { 0.92 + n * 0.1 }) }
            else if s < 9.0 || steep > 0.78 + n * 0.2 { GRANITE.shade(0.62 + n * 0.5) }
            else if crowd(x, z) > 0.42 { EARTH.shade(0.7 + n * 0.45) } else { WOODS.shade(0.55 + n * 0.55) };
        (v3(x, if j == 0 { y - 2.4 } else { y - 0.05 }, z), p, Mat { tile: 0.09, ..m })
    });
}
/// The hill behind the town: a road that winds up to a clearing, and the great bear on its pedestal.
fn summit(rng: &mut Rng, k: &mut Kit, taken: &mut Taken, statues: &mut Vec<Statue>) {
    let c = v2(HILLS[0][0], HILLS[0][1]); let top = land(c.x, c.y) + 1.6;
    let way = |t: f32| { let (r, a) = (188.0 - 172.0 * t, 0.6 * (t * TAU * 2.4 + 0.4).sin() * (1.0 - t * 0.3)); c + v2(a.sin(), a.cos()) * r };
    let mut last: Option<(Vec3, Vec3)> = None;
    for i in 0..=150 {
        let t = i as f32 / 150.0; let p = way(t); let d = (way(t + 0.002) - p).normalize_or_zero(); let n = v2(-d.y, d.x) * 1.9;
        let (l, r) = (p - n, p + n); let y = land(l.x, l.y).max(land(r.x, r.y)) + 0.25; let e = (v3(l.x, y, l.y), v3(r.x, y, r.y)); taken.take(p.x, p.y, 2.5);
        if let Some((a, b)) = last {
            k.quad(SLAB.shade(1.1), b, a, e.0, e.1); let dn = Vec3::Y * -4.0;
            k.quad(CONC.shade(0.8), a + dn, e.0 + dn, e.0, a); k.quad(CONC.shade(0.8), e.1 + dn, b + dn, b, e.1);
            if i % 5 == 0 { k.quad(LAMP, a + v3(-0.3, 2.6, 0.0), a + v3(0.3, 2.6, 0.0), a + v3(0.3, 3.2, 0.0), a + v3(-0.3, 3.2, 0.0)); }
        }
        last = Some(e);
    }
    taken.take(c.x, c.y, 21.0); let old = k.push(Mat4::from_translation(v3(c.x, top, c.y)));
    // a pedestal like a cake in three tiers, iced along the edges
    let drum = |k: &mut Kit, m: Mat, r: f32, y0: f32, y1: f32| { k.cyl(m, r, r, v3(0.0, y0, 0.0), v3(0.0, y1, 0.0), 28, true); };
    drum(k, SLAB, 19.0, -9.0, 0.0); drum(k, CONC, 12.5, 0.0, 4.0); drum(k, paint(0xf2b8cc), 12.9, 3.4, 4.3); drum(k, CONC.shade(0.94), 10.2, 4.0, 11.0); drum(k, paint(0xf2b8cc), 10.7, 10.3, 11.4);
    for i in 0..12 { let a = (i as f32 + 0.5) / 12.0 * TAU; let d = v3(a.sin(), 0.0, a.cos()); k.cyl(CONC, 0.55, 0.55, d * 10.6 + Vec3::Y * 4.0, d * 10.6 + Vec3::Y * 10.3, 6, false); k.bx(LAMP, 0.7, 0.5, 0.7, d.x * 15.5, 0.25, d.z * 15.5); }
    k.pop(old); let _ = rng;
    statues.push(Statue { pos: v3(c.x, top + 11.4 - 0.9, c.y), scale: 16.0, yaw: 0.0, color: 0xff3b4e, pose: 1, crown: false });
}

/// What a house far off is painted: bare brick more often than not, else a sweet colour or raw concrete.
fn coat(rng: &mut Rng) -> Mat { let c = if rng.chance(0.42) { rng.pick(&BRICKS) } else if rng.chance(0.82) { rng.pick(&PL) } else { 0xbdb7ab }; Mat { tile: 1.0, ..mat(L_HILL, c, 0.0, 0.0) }.shade(rng.r(0.92, 1.12)) }
/// Four walls and a roof. House walls get a window every couple of metres and count their storeys down from the roof.
fn block(k: &mut Kit, rng: &mut Rng, m: Mat, roof: Mat, x: (f32, f32), y: (f32, f32), z: (f32, f32)) {
    for (ax, az, bx, bz) in [(x.0, z.1, x.1, z.1), (x.1, z.1, x.1, z.0), (x.1, z.0, x.0, z.0), (x.0, z.0, x.0, z.1)] {
        let l = (bx - ax).abs() + (bz - az).abs(); let (u0, u1, s) = if m.layer == L_HILL { let u = rng.below(2) as f32 * 0.5; (u, u + 0.5 * (l / 2.4).round().max(1.0), 1.0 / 3.0) } else { (0.0, l, 1.0) };
        k.quad4(m, [v3(ax, y.0, az), v3(bx, y.0, bz), v3(bx, y.1, bz), v3(ax, y.1, az)], [v2(u0, (y.0 - y.1) * s), v2(u1, (y.0 - y.1) * s), v2(u1, 0.0), v2(u0, 0.0)]);
    }
    k.quad(roof, v3(x.0, y.1, z.1), v3(x.1, y.1, z.1), v3(x.1, y.1, z.0), v3(x.0, y.1, z.0));
}
/// A house on the slope. The frame has X along the row, Z downhill, and Y from the highest ground under it, which falls away by `drop`. `near` ones get a tank, a rim and lit windows.
fn stack(k: &mut Kit, rng: &mut Rng, f: Mat4, w: f32, d: f32, drop: f32, near: bool) {
    let old = k.push(f); let n = 1.0 + (rng.f() * 2.4).floor(); let (a, b) = (coat(rng), coat(rng)); let top = 3.0 * n + rng.r(-0.4, 0.4); let (hw, hd) = (w / 2.0, d / 2.0);
    let roof = match rng.below(9) { 0 => CORR.shade(0.8), 1 => mat(L_BRICK, 0xe0a080, 0.0, 0.0), _ => SLAB.shade(rng.r(0.75, 1.02)) };
    let split = if n > 1.0 && rng.chance(0.62) { top - 3.0 } else { top }; let foot = -drop - 0.7;
    block(k, rng, a, if split < top { SLAB } else { roof }, (-hw, hw), (foot, split), (-hd, hd));
    let mut on = (0.0, 0.0);
    if split < top { // the top floor stands back behind a terrace, to one side of it, or a little out over the lane
        let (x0, x1, z0, z1) = match rng.below(4) { 0 => (-hw, hw, -hd, hd - rng.r(1.3, 2.4)), 1 => (-hw, hw - rng.r(1.4, 2.4), -hd, hd), 2 => (-hw + rng.r(1.4, 2.4), hw, -hd, hd), _ => (-hw, hw, -hd, hd + rng.r(0.3, 0.7)) };
        block(k, rng, b, roof, (x0, x1), (split, top), (z0, z1)); on = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    }
    if near {
        k.bx(SLAB, w + 0.24, 0.17, d + 0.24, 0.0, split - 0.085, 0.0);
        if rng.chance(0.4) { let (x, z) = (on.0 + rng.r(-0.8, 0.8), on.1 - rng.r(0.0, 1.0)); k.cyl(BLUE, 0.62, 0.7, v3(x, top, z), v3(x, top + 1.0, z), 7, false).cyl(BLUE, 0.72, 0.2, v3(x, top + 1.0, z), v3(x, top + 1.25, z), 7, false); }
    }
    if rng.chance(0.4) { let (x, y) = (rng.r(-hw + 0.8, hw - 0.8), split - 3.0 * rng.below(2) as f32 - 1.9); k.rect_xy(GLASS.night(rng.r(0.5, 1.0)), x - 0.45, x + 0.45, y, y + 1.0, hd + 0.03); }
    k.pop(old);
}
/// The favela goes on over the hills: rows of houses run round every summit like the steps of a stadium, with stairs between them.
fn favela(t: &Town, rng: &mut Rng, k: &mut Kit, taken: &mut Taken) {
    let near = |p: Vec2| HILLS.iter().map(|h| p.distance(v2(h[0], h[1]))).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    for (h, hill) in HILLS.iter().enumerate() {
        let c = v2(hill[0], hill[1]); let mut ring = 24.0; let stairs = 13.0;
        while ring < 300.0 {
            let mut a = rng.r(0.0, 0.2);
            while a < TAU {
                let (w, d) = (rng.r(4.4, 7.6), rng.r(4.9, 6.3)); let half = (w * 0.5 + if rng.chance(0.2) { rng.r(0.5, 1.6) } else { 0.06 }) / ring; a += half; let dir = v2(a.sin(), a.cos()); let p = c + dir * ring; a += half;
                if beyond(p.x, p.y) < 0.5 || inland(p.x, p.y) < 9.0 || near(p).0 != h || crowd(p.x, p.y) < 0.5 + rng.r(-0.14, 0.14) { continue; }
                if ((a - half) * stairs / TAU + h as f32 * 0.37).fract().min(1.0 - ((a - half) * stairs / TAU + h as f32 * 0.37).fract()) * TAU / stairs * ring < w * 0.5 + 0.9 { continue; }
                let side = v2(dir.y, -dir.x); let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| p + side * (w * 0.5 * i) + dir * (d * 0.5 * j));
                if beyond(p.x, p.y) < 12.0 && q.iter().any(|q| t.find(q.x, q.y).is_some()) || !taken.free(p.x, p.y, 1.0) { continue; }
                let (hi, lo) = q.iter().map(|q| land(q.x, q.y)).fold((f32::MIN, f32::MAX), |m, y| (m.0.max(y), m.1.min(y)));
                let f = Mat4::from_cols(v3(side.x, 0.0, side.y).extend(0.0), Vec3::Y.extend(0.0), v3(dir.x, 0.0, dir.y).extend(0.0), v3(p.x, hi, p.y).extend(1.0));
                stack(k, rng, f, w, d, hi - lo, beyond(p.x, p.y) < 55.0); taken.take(p.x, p.y, 2.0);
            }
            ring += rng.r(6.6, 7.6);
        }
    }
}

/// A bare granite dome: steep sides streaked by the rain, round on top, green wherever something can hold on.
fn dome(rng: &mut Rng, k: &mut Kit, c: Vec3, r: f32, h: f32, lean: Vec2) {
    let (w, n, seed) = (45, 14, rng.r(0.0, 50.0));
    let shape = |a: f32, t: f32| { let lobes = 1.0 + 0.11 * (2.0 * a + seed).sin() + 0.07 * (3.0 * a + seed * 1.7).sin() + 0.12 * (noise(a.sin() * 2.3 + seed, a.cos() * 2.3 + t) - 0.5); let q = r * (1.0 - t.powf(2.5)).max(0.0).powf(0.6) * lobes; c + v3(a.sin() * q + lean.x * t * t, h * t, a.cos() * q + lean.y * t * t) };
    skin(k, w, n, |i, j| {
        let (a, t) = (i as f32 / (w - 1) as f32 * TAU, (j as f32 / (n - 1) as f32 * PI / 2.0).sin()); let p = shape(a, t);
        let s = noise(a.sin() * r * 0.35 + seed, a.cos() * r * 0.35 + t * 0.7); let dark = 0.55 + 0.5 * sstep(0.25, 0.6, s) + 0.1 * t;
        (p, v2(a * r, p.y), if t > 0.955 { Mat { tile: GRANITE.tile, ..WOODS }.shade(0.8) } else { GRANITE.shade(dark) })
    });
    for _ in 0..(r * 0.9) as i32 { let (a, t) = (rng.r(0.0, TAU), if rng.chance(0.55) { rng.r(0.9, 1.0) } else { rng.r(0.0, 0.16) }); let (q, c) = (rng.r(2.2, 4.6), rng.pick(&GREENS)); lump(k, rng, Mat { tile: 0.2, ..LEAF.tint(c) }, shape(a, t), v3(q, q * 0.8, q), 6); }
}
fn domes(rng: &mut Rng, k: &mut Kit, taken: &mut Taken) {
    for (x, z, r, top, lx, lz) in [(-338.0, -80.0, 84.0, 212.0, -8.0, 6.0), (-300.0, -180.0, 62.0, 158.0, 10.0, 0.0), (-150.0, 305.0, 56.0, 138.0, -14.0, 6.0), (-296.0, 195.0, 58.0, 74.0, 0.0, 0.0), (-250.0, -430.0, 96.0, 205.0, 12.0, 0.0), (330.0, -420.0, 90.0, 190.0, -10.0, 0.0), (415.0, 60.0, 80.0, 180.0, 0.0, 8.0), (215.0, 345.0, 34.0, 58.0, 4.0, 0.0)] {
        let y = land(x, z).min(land(x + r * 0.8, z)).min(land(x - r * 0.8, z)).min(land(x, z + r * 0.8)).min(land(x, z - r * 0.8)) - 3.0;
        dome(rng, k, v3(x, y, z), r, top - y, v2(lx, lz)); taken.take(x, z, r * 0.75);
    }
}
/// Rainforest wherever nobody has built yet: crowns of all sizes and greens, a few of them in flower.
fn jungle(rng: &mut Rng, k: &mut Kit, taken: &mut Taken) {
    let mut ring = 96.0;
    while ring < 520.0 {
        let step = 8.0 + ring * 0.014; let mut a = rng.r(0.0, 0.1);
        while a < TAU {
            let (b, r) = (a + rng.r(-0.4, 0.4) * step / ring, ring + rng.r(-0.45, 0.45) * step); a += step / ring; let (x, z) = (b.sin() * r, b.cos() * r);
            if beyond(x, z) < 4.0 || inland(x, z) < 15.0 || rng.f() < crowd(x, z) * 1.6 - 0.35 || !taken.free(x, z, 1.5) { continue; }
            let y = land(x, z); let down = -v2(land(x + 3.0, z) - y, land(x, z + 3.0) - y); if down.dot(v2(-x, -z)) < -0.12 * r { continue; }
            let q = rng.r(3.0, 5.6) * (0.8 + r * 0.0015); let c = if rng.chance(0.035) { rng.pick(&BLOOM) } else { rng.pick(&GREENS) };
            let size = v3(q, q * rng.r(0.65, 1.0), q * rng.r(0.85, 1.15)); lump(k, rng, Mat { tile: 0.2, ..LEAF.tint(c) }, v3(x, y + q * 0.25, z), size, 6);
        }
        ring += step * 0.92;
    }
}

// ───────────────────────── the waterfront ─────────────────────────
fn quay(rng: &mut Rng, _at: &Atlas, k: &mut Kit, _dk: &mut Kit, solids: &mut Vec<Solid>, _lamps: &mut Vec<Lamp>) {
    let r = ARENA_R;
    fan(k, GROUND, 58.0, r + 0.5, -BAY - 0.06, BAY + 0.06, 32, -0.01);
    for i in 0..32 { let p = |n: i32, r: f32| { let a = (BAY + 0.06) * (n as f32 / 16.0 - 1.0); v2(a.sin() * r, a.cos() * r) }; solids.push(Solid::quad([p(i, 58.0), p(i + 1, 58.0), p(i + 1, r + 0.5), p(i, r + 0.5)], -10.0, 0.0, 0.0, true)); }
    k.quad(SAND, v3(-420.0, SEABED, r + 600.0), v3(420.0, SEABED, r + 600.0), v3(420.0, SEABED, r - 60.0), v3(-420.0, SEABED, r - 60.0));
    for i in 0..32 { let (a0, a1) = (-BAY + 2.0 * BAY * i as f32 / 32.0, -BAY + 2.0 * BAY * (i + 1) as f32 / 32.0); let p = |a: f32, y: f32| v3(a.sin() * (r + 0.5), y, a.cos() * (r + 0.5)); k.quad(CONC, p(a1, -5.4), p(a0, -5.4), p(a0, 0.0), p(a1, 0.0)); }
    for (a0, a1) in [(-BAY, -0.05), (0.05, BAY)] { for i in 0..24 { // sea wall with a gap for the boat ramp
        let (ta, tb) = (a0 + (a1 - a0) * i as f32 / 24.0, a0 + (a1 - a0) * (i + 1) as f32 / 24.0);
        let (pa, pb) = (v3(ta.sin() * r, 0.0, ta.cos() * r), v3(tb.sin() * r, 0.0, tb.cos() * r));
        let mid = (pa + pb) * 0.5;
        k.boxm(CONC, v3((pb - pa).length() + 0.05, 0.9, 0.35), Mat4::from_translation(mid + Vec3::Y * 0.45) * Mat4::from_rotation_y(-(pb.z - pa.z).atan2(pb.x - pa.x)));
    } }
    k.bxr(CONC, 8.4, 0.4, 17.0, 0.0, -1.72, r + 8.3, 0.2, 0.0, 0.0); // boat ramp
    k.bx(WOODP, 3.0, 0.25, 24.0, -20.0, 0.15, r + 11.0);
    let mut z = r + 1.0; while z < r + 23.0 { for x in [-21.3, -18.7] { k.cyl(WOODP, 0.16, 0.16, v3(x, -5.0, z), v3(x, 0.6, z), 6, true); } z += 4.0; }
    for (bx, bz, c) in [(-26.0, r + 14.0, 0x2f6fb0u32), (22.0, r + 26.0, 0xc8553a), (-9.0, r + 34.0, 0xe6dfd0)] { // fishing boats
        let old = k.push(Mat4::from_translation(v3(bx, WATER_Y, bz)) * Mat4::from_rotation_y(rng.r(0.0, TAU)));
        k.ellipsoid(mat(L_WOOD, c, 0.0, 0.0), v3(1.3, 0.7, 3.4), v3(0.0, 0.05, 0.0), 16, false).bx(paint(0xe6dfd0), 1.4, 1.1, 1.6, 0.0, 0.9, -0.8);
        k.pop(old);
    }
}
