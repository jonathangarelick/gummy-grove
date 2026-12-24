//! Everything round the town: the waterfront, the bay, and the hills with the rest of the favela on them.
use crate::house::*;
use crate::mesh::{mat, Kit, Mat, Vertex};
use crate::tex::*;
use crate::town::{inland, land, Town, HILLS, N};
use crate::world::{Lamp, Rng, Solid, Statue, ARENA_R, BAY, SEABED, WATER_Y};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// What the land is made of. All in one texture, so that one can fade into the next.
const EARTH: Mat = mat(L_SAND, 0xc09a7c, 0.0, 0.0).tile(0.09);
const SHORE: Mat = EARTH.tint(0xfff2d8);
const WOODS: Mat = EARTH.tint(0x86a866);
const ROCK: Mat = EARTH.tint(0xc6c8e8);
const GREENS: [u32; 8] = [0x7f9e3e, 0x5f8a34, 0x4a7a30, 0x3f7038, 0x558048, 0x93ac4c, 0x3a6430, 0x6b9a44];
/// Trees in flower: sugar pink, lemon and grape.
const BLOOM: [u32; 4] = [0xeea2c8, 0xf4cc48, 0xb98ad4, 0xf4d8e6];
const BRICKS: [u32; 5] = [0xb9785c, 0xa86a50, 0xc48a6c, 0x9c5f49, 0xb27460];
const SWEETS: [u32; 7] = [0xf58fb4, 0x7fd0be, 0xf7cf5e, 0x86b4ea, 0xf59a62, 0xb895dc, 0xfbf0dc];
/// Parts of the hills that are built over although they are nowhere near the town: x, z, reach.
const CROWDS: [[f32; 3]; 6] = [[222.0, 28.0, 90.0], [-205.0, -45.0, 90.0], [165.0, -190.0, 72.0], [-125.0, -215.0, 70.0], [236.0, 128.0, 50.0], [-215.0, 88.0, 46.0]];
/// Bare faces of rock, where nothing is built and little grows: x, z, reach.
const SCARS: [[f32; 3]; 5] = [[-66.0, -222.0, 30.0], [92.0, -238.0, 27.0], [-236.0, 12.0, 26.0], [258.0, -18.0, 32.0], [246.0, 226.0, 24.0]];

pub fn build(t: &Town, at: &Atlas, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>, statues: &mut Vec<Statue>) {
    let mut rng = Rng(90210); let mut taken = Taken(vec![false; 256 * 256]);
    quay(&mut rng, at, k, dk, solids, lamps);
    ground(t, k);
    summit(k, &mut taken, statues);
    landmarks(k, &mut taken);
    let peaks = morros(&mut rng, k, &mut taken);
    cable_car(k, [v3(-224.0, land(-224.0, 128.0), 128.0), peaks[3], peaks[2]]);
    beaches(&mut rng, k, &mut taken);
    favela(t, &mut rng, k, &mut taken);
    jungle(&mut rng, k, &mut taken);
    bay(&mut rng, k);
    horizon(&mut rng, k);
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
/// A smooth skin over `w` by `h` points, each with a material of its own: hills, rocks, hulls, sails.
/// Where the first column meets the last there is no seam. Whatever lies flat on the sea bed is left out.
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
/// One triangle, counter-clockwise seen from the front.
fn tri(k: &mut Kit, m: Mat, p: [Vec3; 3]) { let n = (p[1] - p[0]).cross(p[2] - p[0]); let i = p.map(|p| vert(k, &m, p, n, v2(p.x + p.z, p.y))); k.m.i.extend_from_slice(&i); }
/// A lump of leaves or rock: a ragged cap over rings of `n` corners, darker towards the ground.
/// `whole` ones hang free and are closed below, the others sit on something.
fn lump(k: &mut Kit, rng: &mut Rng, m: Mat, p: Vec3, r: Vec3, n: u32, whole: bool) {
    let (b, turn, at) = (k.m.v.len() as u32, rng.r(0.0, TAU), v2(rng.r(0.0, 9.0), rng.r(0.0, 9.0))); // the texture is spread out from the top
    let top = v3(rng.r(-0.25, 0.25), rng.r(0.85, 1.1), rng.r(-0.25, 0.25)) * r; vert(k, &m.shade(rng.r(1.0, 1.25)), p + top, Vec3::Y, at);
    let rings = if whole { 3 } else { 2 };
    for (j, (out, up, dark)) in [(0.7, 0.62, 1.0), (1.0, if whole { -0.1 } else { -0.5 }, 0.58), (0.55, -0.62, 0.45)].into_iter().take(rings).enumerate() { for i in 0..n {
        let (a, q) = (turn + (i as f32 + j as f32 * 0.5) / n as f32 * TAU, out * rng.r(0.78, 1.2)); let d = v3(a.cos() * q, up + rng.r(-0.16, 0.16), a.sin() * q) * r;
        vert(k, &m.shade(dark * rng.r(0.82, 1.18)), p + d, d / (r * r) + Vec3::Y * 0.3 / r.y, at + v2(a.cos(), a.sin()) * d.distance(top));
    } }
    for i in 0..n {
        let j = (i + 1) % n; k.m.i.extend_from_slice(&[b, b + 1 + j, b + 1 + i]);
        for g in 0..rings as u32 - 1 { let (u, v, l, m) = (b + 1 + g * n + i, b + 1 + g * n + j, b + 1 + g * n + n + i, b + 1 + g * n + n + j); k.m.i.extend_from_slice(&[u, v, l, v, m, l]); }
    }
}
/// Fishing net: any fine grid will do.
fn netting(hex: u32) -> Mat { Mat { rough: 235, tile: 1.7, ..TILES.tint(hex) } }
/// Which patches of the hills are spoken for, in squares of four metres.
struct Taken(Vec<bool>);
impl Taken {
    fn each(x: f32, z: f32, r: f32) -> impl Iterator<Item = usize> {
        let c = |v: f32| ((v / 4.0).floor() as i32 + 128).clamp(0, 255); let (x0, x1, z0, z1) = (c(x - r), c(x + r), c(z - r), c(z + r));
        (z0..=z1).flat_map(move |j| (x0..=x1).map(move |i| (j * 256 + i) as usize))
    }
    fn free(&self, x: f32, z: f32, r: f32) -> bool { Self::each(x, z, r).all(|c| !self.0[c]) }
    fn take(&mut self, x: f32, z: f32, r: f32) { for c in Self::each(x, z, r) { self.0[c] = true; } }
}
/// How far a point lies outside the square the town is drawn on.
fn beyond(x: f32, z: f32) -> f32 { (x.abs() - 90.0).max(0.0).hypot((z.abs() - 90.0).max(0.0)) }
/// The shores of the two coves have sand on them.
fn sandy(x: f32, z: f32) -> bool { z > 96.0 && (v2(x + 170.0, z - 215.0).length() < 118.0 || v2(x - 165.0, z - 185.0).length() < 80.0) }
/// How much of a spot is bare rock, 0 to 1.
fn scar(x: f32, z: f32) -> f32 { SCARS.iter().map(|c| sstep(1.15, 0.75, v2(x - c[0], z - c[1]).length() / c[2] + (noise(x * 0.07, z * 0.07 + 30.0) - 0.5) * 1.1)).fold(0.0, f32::max) }
/// How thickly a spot is built over, 0 to 1: solid next to the town, in patches further out, in fingers up the slopes and never on the tops.
fn crowd(x: f32, z: f32) -> f32 {
    let n = noise(x * 0.024, z * 0.024) * 0.6 + noise(x * 0.07 + 9.0, z * 0.07) * 0.4 - 0.5;
    let built = CROWDS.iter().map(|c| sstep(1.1, 0.5, v2(x - c[0], z - c[1]).length() / c[2] + n * 1.3)).fold(sstep(125.0, 30.0, beyond(x, z) + n * 150.0), f32::max);
    let high = HILLS.iter().map(|h| (1.0 - ((x - h[0]).powi(2) + (z - h[1]).powi(2)) / (h[2] * h[2])).max(0.0).powi(2)).fold(0.0, f32::max); // 1 on a summit
    built * sstep(0.66, 0.42, high + n * 0.75) * (1.0 - scar(x, z))
}

// ───────────────────────── the hills ─────────────────────────
/// The land itself. Rays run out from every corner along the edge of the town, starting just under its outermost walls.
fn ground(t: &Town, k: &mut Kit) {
    let rim: Vec<Vec2> = (0..=4 * N).map(|c| { let n = c % N; match c / N % 4 { 0 => t.p(n, 0), 1 => t.p(N, n), 2 => t.p(N - n, N), _ => t.p(0, N - n) } }).collect();
    let rings = 42;
    skin(k, rim.len(), rings, |i, j| {
        let e = rim[i]; let r0 = e.length(); let r = match j { 0 => r0 - 0.4, 1 => r0, _ => r0 + (680.0 - r0) * ((j - 1) as f32 / (rings - 2) as f32).powf(1.45) };
        let p = e * (r / r0); let (x, z) = (p.x, p.y); let (y, s) = (land(x, z), inland(x, z)); let n = noise(x * 0.09, z * 0.09);
        let steep = (land(x + 2.0, z) - y).hypot(land(x, z + 2.0) - y) * 0.5;
        let m = if y < -0.2 || sandy(x, z) && s < 17.0 { SHORE.shade(if y < 0.1 { 0.7 } else { 0.92 + n * 0.1 }) }
            else if s < 9.0 || steep > 1.3 + n * 0.5 || scar(x, z) > 0.4 { ROCK.shade(0.7 + n * 0.45) }
            else if crowd(x, z) > 0.42 { EARTH.shade(0.7 + n * 0.45) } else { WOODS.shade(0.6 + n * 0.5) };
        (v3(x, if j == 0 { y - 5.0 } else { y - 0.05 }, z), p, m)
    });
}
/// The hill behind the town: a road that winds up to a clearing, and the great bear on its pedestal.
fn summit(k: &mut Kit, taken: &mut Taken, statues: &mut Vec<Statue>) {
    let c = v2(HILLS[0][0], HILLS[0][1]); let top = land(c.x, c.y) + 1.6;
    let way = |t: f32| { let (r, a) = (142.0 - 126.0 * t, 0.62 * (t * TAU * 2.1 + 0.4).sin() * (1.0 - t * 0.2)); c + v2(a.sin(), a.cos()) * r };
    let mut last: Option<(Vec3, Vec3)> = None;
    for i in 0..=150 {
        let t = i as f32 / 150.0; let p = way(t); let d = (way(t + 0.002) - p).normalize_or_zero(); let n = v2(-d.y, d.x) * 1.9;
        let (l, r) = (p - n, p + n); let y = land(l.x, l.y).max(land(r.x, r.y)) + 0.25; let e = (v3(l.x, y, l.y), v3(r.x, y, r.y)); taken.take(p.x, p.y, 2.5);
        if let Some((a, b)) = last {
            k.quad(SLAB.shade(1.1), b, a, e.0, e.1); let dn = Vec3::Y * -4.0;
            k.quad(CONC.shade(0.8), a + dn, e.0 + dn, e.0, a); k.quad(CONC.shade(0.8), e.1 + dn, b + dn, b, e.1);
            if i % 6 == 0 { k.cyl(POLE, 0.09, 0.07, a, a + Vec3::Y * 3.4, 4, false).bx(LAMP, 0.45, 0.3, 0.45, a.x, a.y + 3.5, a.z); }
        }
        last = Some(e);
    }
    taken.take(c.x, c.y, 21.0); let old = k.push(Mat4::from_translation(v3(c.x, top, c.y)));
    // a pedestal like a cake in three tiers, iced along the edges
    let drum = |k: &mut Kit, m: Mat, r: f32, y0: f32, y1: f32| { k.cyl(m, r, r, v3(0.0, y0, 0.0), v3(0.0, y1, 0.0), 28, true); };
    drum(k, SLAB, 19.0, -9.0, 0.0); drum(k, gloss(0xfff2dc), 12.5, 0.0, 4.0); drum(k, gloss(0xf58fb4), 12.9, 3.4, 4.3); drum(k, gloss(0xf6e2c4), 10.2, 4.0, 11.0);
    drum(k, gloss(0xf58fb4), 10.7, 10.3, 11.4);
    for i in 0..12 {
        let a = (i as f32 + 0.5) / 12.0 * TAU; let d = v3(a.sin(), 0.0, a.cos()); k.cyl(gloss(0xfffaf0), 0.6, 0.6, d * 10.6 + Vec3::Y * 4.0, d * 10.6 + Vec3::Y * 10.3, 8, false);
        k.bx(LAMP, 0.7, 0.5, 0.7, d.x * 15.5, 0.25, d.z * 15.5);
    }
    k.pop(old);
    statues.push(Statue { pos: v3(c.x, top + 11.4 - 0.9, c.y), scale: 16.0, yaw: 0.0, color: 0xff3b4e, pose: 1, crown: false });
}

/// A mast like a stick of candy on one hill and a water tower like a lollipop on the next, to find one's way by.
fn landmarks(k: &mut Kit, taken: &mut Taken) {
    let (red, white, pink) = (gloss(0xe8504a), gloss(0xfff6e4), gloss(0xf58fb4));
    let (a, b) = (v3(HILLS[4][0], land(HILLS[4][0], HILLS[4][1]), HILLS[4][1]), v3(HILLS[5][0], land(HILLS[5][0], HILLS[5][1]), HILLS[5][1]));
    for i in 0..9 {
        let r = |i: i32| 1.3 - i as f32 * 0.11; k.cyl(if i % 2 == 0 { red } else { white }, r(i), r(i + 1), a + Vec3::Y * (i as f32 * 4.4 - 2.0), a + Vec3::Y * (i as f32 * 4.4 + 2.4), 6, false);
        if i % 3 == 2 { for q in [-1.0, 1.0] { k.ellipsoid(white, v3(0.6, 1.5, 1.5), a + v3(q * 1.6, i as f32 * 4.4, 0.6), 8, false); } }
    }
    k.bx(gloss(0xe8504a).night(1.0), 0.9, 0.9, 0.9, a.x, a.y + 38.2, a.z).bx(CONC, 9.0, 5.0, 7.0, a.x + 6.0, a.y + 1.0, a.z);
    for q in [-1.0, 1.0] {
        k.cyl(white, 0.55, 0.45, b + v3(q * 3.4, -3.0, 0.0), b + v3(q * 1.6, 17.0, 0.0), 6, false).cyl(white, 0.55, 0.45, b + v3(0.0, -3.0, q * 3.4), b + v3(0.0, 17.0, q * 1.6), 6, false);
    }
    for i in 0..6 {
        let y = |i: i32| 16.0 + 9.6 * (i as f32 / 6.0); let r = |i: i32| 5.2 * (1.0 - (i as f32 / 3.0 - 1.0).powi(2)).max(0.03).sqrt();
        k.cyl(if i % 2 == 0 { pink } else { white }, r(i), r(i + 1), b + Vec3::Y * y(i), b + Vec3::Y * y(i + 1), 14, false);
    }
    for p in [a, b] { taken.take(p.x, p.z, 11.0); }
}

/// What a house far off is painted: bare brick more often than not, else a sweet colour or raw concrete, but never the same as next door.
fn coat(rng: &mut Rng, last: &mut u32) -> Mat {
    let c = loop { let c = if rng.chance(0.42) { rng.pick(&BRICKS) } else if rng.chance(0.86) { rng.pick(&PL) } else { 0xbdb7ab }; if c != *last { break c; } };
    *last = c; Mat { tile: 1.0, ..mat(L_HILL, c, 0.0, 0.0) }.shade(rng.r(0.92, 1.1))
}
/// Which of sixteen fronts a wall on the hills wears and how light its paint is, in the one byte such a wall has to spare. It goes by the way the wall faces, so the storeys of a house match.
fn front(n: Vec3) -> u8 {
    let n = (n.normalize() * 913.0).floor(); let (x, z) = ((n.x * 123.34).rem_euclid(1.0), (n.z * 456.21).rem_euclid(1.0)); let d = x * (x + 45.32) + z * (z + 45.32); let h = ((x + d) * (z + d)).fract();
    ((h * 4.0) as u8) << 6 | (((h * 37.0).fract() * 4.0) as u8) << 4 | ((h * 101.0).fract() * 16.0) as u8
}
/// Four walls and a roof. House walls have their windows three metres apart and count their storeys down from the roof.
fn block(k: &mut Kit, rng: &mut Rng, m: Mat, roof: Mat, x: (f32, f32), y: (f32, f32), z: (f32, f32)) {
    for (ax, az, bx, bz) in [(x.0, z.1, x.1, z.1), (x.1, z.1, x.1, z.0), (x.1, z.0, x.0, z.0), (x.0, z.0, x.0, z.1)] {
        let l = (bx - ax).abs() + (bz - az).abs(); let (u0, u1, s) = if m.layer == L_HILL { let u = rng.below(4) as f32; (u, u + (l / 2.9).round().max(1.0), 1.0 / 3.0) } else { (0.0, l, 1.0) };
        let m = if m.layer == L_HILL { Mat { metal: front(k.base.transform_vector3(v3(az - bz, 0.0, bx - ax))), ..m } } else { m };
        k.quad4(m, [v3(ax, y.0, az), v3(bx, y.0, bz), v3(bx, y.1, bz), v3(ax, y.1, az)], [v2(u0, (y.0 - y.1) * s), v2(u1, (y.0 - y.1) * s), v2(u1, 0.0), v2(u0, 0.0)]);
    }
    k.quad(roof, v3(x.0, y.1, z.1), v3(x.1, y.1, z.1), v3(x.1, y.1, z.0), v3(x.0, y.1, z.0));
}
/// A house on the slope. The frame has X along the row, Z downhill, and Y from the highest ground under it, which falls away by `drop`.
/// `near` ones get a rim, a round tank and a washing line.
fn stack(k: &mut Kit, rng: &mut Rng, last: &mut u32, f: Mat4, w: f32, d: f32, drop: f32, near: bool) {
    let old = k.push(f); let n = 1.0 + (rng.f() * 2.4).floor(); let (a, b) = (coat(rng, last), coat(rng, last)); let top = 3.0 * n + rng.r(-0.4, 0.4); let (hw, hd) = (w / 2.0, d / 2.0);
    let roof = match rng.below(9) { 0 => CORR.shade(0.8), 1 => mat(L_BRICK, 0xe0a080, 0.0, 0.0), _ => SLAB.shade(rng.r(0.75, 1.02)) };
    let split = if n > 1.0 && rng.chance(0.62) { top - 3.0 } else { top }; let foot = -drop - 0.7;
    block(k, rng, a, if split < top { SLAB } else { roof }, (-hw, hw), (foot, split), (-hd, hd));
    let mut on = (0.0, 0.0);
    if split < top { // the top floor stands back behind a terrace, to one side of it, or a little out over the lane
        let (x0, x1, z0, z1) = match rng.below(4) {
            0 => (-hw, hw, -hd, hd - rng.r(1.3, 2.4)), 1 => (-hw, hw - rng.r(1.4, 2.4), -hd, hd), 2 => (-hw + rng.r(1.4, 2.4), hw, -hd, hd), _ => (-hw, hw, -hd, hd + rng.r(0.3, 0.7))
        };
        block(k, rng, b, roof, (x0, x1), (split, top), (z0, z1)); on = ((x0 + x1) / 2.0, (z0 + z1) / 2.0);
    }
    if near { k.bx(SLAB, w + 0.24, 0.17, d + 0.24, 0.0, split - 0.085, 0.0); if rng.chance(0.18) { laundry(k, rng, v3(-hw + 0.4, split + 1.7, hd - 0.3), v3(hw - 0.4, split + 1.7, hd - 0.3), true); } }
    if rng.chance(if near { 0.4 } else { 0.24 }) {
        let (x, z) = (on.0 + rng.r(-0.8, 0.8), on.1 - rng.r(0.0, 1.0));
        if near { k.cyl(BLUE, 0.62, 0.7, v3(x, top, z), v3(x, top + 1.0, z), 7, false).cyl(BLUE, 0.72, 0.2, v3(x, top + 1.0, z), v3(x, top + 1.25, z), 7, false); }
        else { k.bx(BLUE, 1.2, 1.2, 1.2, x, top + 0.6, z); }
    }
    if rng.chance(0.4) { let (x, y) = (rng.r(-hw + 0.8, hw - 0.8), split - 3.0 * rng.below(2) as f32 - 1.9); k.rect_xy(GLASS.night(rng.r(0.5, 1.0)), x - 0.45, x + 0.45, y, y + 1.0, hd + 0.03); }
    k.pop(old);
}
/// The favela goes on over the hills: rows of houses run round every summit like the steps of a stadium, with stairs between them.
fn favela(t: &Town, rng: &mut Rng, k: &mut Kit, taken: &mut Taken) {
    let near = |p: Vec2| HILLS.iter().map(|h| p.distance(v2(h[0], h[1]))).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
    let (stairs, steps, mut last) = (13.0, mat(L_SHUTTER, 0xe4ded2, 0.95, 0.0).tile(0.13), 0); // seen from here, slats do for steps
    for (h, hill) in HILLS.iter().enumerate() {
        let c = v2(hill[0], hill[1]); let mut ring = 24.0;
        for s in 0..stairs as i32 {
            let a = (s as f32 - h as f32 * 0.37) / stairs * TAU; let dir = v2(a.sin(), a.cos()); let n = v2(dir.y, -dir.x) * 0.85; let mut above: Option<[Vec3; 2]> = None;
            for i in 5..75 {
                let p = c + dir * (i as f32 * 4.0); if beyond(p.x, p.y) < 1.0 || inland(p.x, p.y) < 9.0 || near(p) != h || crowd(p.x, p.y) < 0.4 { above = None; continue; }
                let y = land(p.x, p.y) + 0.3; let e = [p - n, p + n].map(|q| v3(q.x, y, q.y));
                if let Some(b) = above {
                    k.quad(steps, e[0], e[1], b[1], b[0]);
                    if i % 6 == 0 { let q = e[1] + v3(0.0, 3.0, 0.0); k.cyl(POLE, 0.07, 0.07, e[1], q, 3, false).bx(LAMP, 0.4, 0.25, 0.4, q.x, q.y, q.z); }
                }
                above = Some(e);
            }
        }
        while ring < 300.0 {
            let mut a = PI + rng.r(0.0, 0.2); // begin a row at the back of the hill, where nobody sees the ends meet
            while a < PI + TAU {
                let room = (((a * stairs / TAU + h as f32 * 0.37).floor() + 1.0 - h as f32 * 0.37) * TAU / stairs - a) * ring - 0.95; // as far as the next stairs
                if room < 3.4 { a += (room + 1.95) / ring; continue; }
                let (w, d) = (rng.r(4.4, 7.6), rng.r(4.9, 6.3)); let w = if room - w < 3.4 { room.min(8.0) } else { w };
                let half = (w * 0.5 + if rng.chance(0.2) { rng.r(0.5, 1.6) } else { 0.06 }) / ring; a += half; let dir = v2(a.sin(), a.cos()); let p = c + dir * ring; a += half;
                if beyond(p.x, p.y) < 0.5 || inland(p.x, p.y) < if sandy(p.x, p.y) { 27.0 } else { 9.0 } || near(p) != h || crowd(p.x, p.y) < 0.5 + rng.r(-0.14, 0.14) { continue; }
                let side = v2(dir.y, -dir.x); let q = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(i, j)| p + side * (w * 0.5 * i) + dir * (d * 0.5 * j));
                if beyond(p.x, p.y) < 12.0 && q.iter().any(|q| { let q = p + (*q - p) * 1.25; t.find(q.x, q.y).is_some() }) || !taken.free(p.x, p.y, 1.0) { continue; }
                let (hi, lo) = q.iter().map(|q| land(q.x, q.y)).fold((f32::MIN, f32::MAX), |m, y| (m.0.max(y), m.1.min(y)));
                let f = Mat4::from_cols(v3(side.x, 0.0, side.y).extend(0.0), Vec3::Y.extend(0.0), v3(dir.x, 0.0, dir.y).extend(0.0), v3(p.x, hi, p.y).extend(1.0));
                stack(k, rng, &mut last, f, w, d, hi - lo, beyond(p.x, p.y) < 55.0); taken.take(p.x, p.y, 2.0);
            }
            ring += rng.r(6.6, 7.6);
        }
    }
}

/// A morro of bare granite: one face too steep to climb, a longer back, ribs, ledges with a little green on them, and dark streaks where the rain runs down.
/// What nobody in the town can see of it is left out.
fn morro(rng: &mut Rng, k: &mut Kit, c: Vec3, r: f32, h: f32, face: f32) {
    let (w, n, s, seen) = ((r * 0.23) as usize + 17, 19, rng.r(0.0, 90.0), (-c.x).atan2(-c.z) - face);
    let shape = |a: f32, t: f32| {
        let (f, u, v) = (0.5 + 0.5 * a.cos(), a.sin() * 1.9 + s, a.cos() * 1.9 + s);
        let ribs = 0.78 + 0.3 * noise(u, v + t) + 0.2 * noise(u * 2.3 + 5.0, v * 2.3 + t * 1.4) + 0.12 * (noise(u * 6.1, v * 6.1 + t * 2.0) - 0.5);
        let q = r * (1.24 - 0.34 * f) * ribs * (1.0 - t.powf(1.5 + 2.0 * f)).max(0.0).powf(0.8 - 0.34 * f); c + v3((a + face).sin() * q, h * t, (a + face).cos() * q)
    };
    let flat = |a: f32, t: f32| { let p = shape(a, t); (shape(a + 0.06, t) - p).cross(shape(a, t + 0.02) - p).normalize_or_zero().y };
    skin(k, w, n, |i, j| {
        let (a, t) = (seen + (i as f32 / (w - 1) as f32 * 2.0 - 1.0) * 2.1, (j as f32 / (n - 1) as f32 * PI / 2.0).sin()); let (p, d) = (shape(a, t), a * r);
        let wet = sstep(0.5, 0.72, noise(d * 0.09 + noise(d * 0.03, t + s) * 3.0, t * 1.3)) * 0.5 + sstep(0.55, 0.8, noise(d * 0.27 + 40.0, t * 2.7)) * 0.3;
        let rust = noise(d * 0.05 + 9.0, t * 4.0 + s);
        let m = if flat(a, t.min(0.97)) + (noise(d * 0.2, t * 9.0) - 0.5) * 0.3 > 0.72 { WOODS.shade(0.6 + 0.35 * rust) }
            else { ROCK.tint(if rust > 0.6 { 0xd8c0c0 } else { 0xc6c8e8 }).shade(1.08 - wet - 0.18 * (1.0 - t)) };
        (p, v2(d, p.y), m)
    });
    for n in 0..(r * 0.7) as i32 {
        let (a, t) = (seen + rng.r(-2.0, 2.0), if n % 3 == 0 { rng.r(0.0, 0.06) } else { rng.r(0.1, 1.0).sqrt() }); if n % 3 > 0 && flat(a, t.min(0.97)) < 0.5 { continue; }
        let (q, c) = (rng.r(2.0, 4.8), rng.pick(&GREENS)); lump(k, rng, Mat { tile: 0.2, ..LEAF.tint(c) }, shape(a, t), v3(q, q * 0.8, q), 6, false);
    }
}
/// All of them, near and far, as x, z, radius, height and which way the steep face looks. Returns where their tops are.
fn morros(rng: &mut Rng, k: &mut Kit, taken: &mut Taken) -> [Vec3; 8] {
    [
        (-338.0, -80.0, 88.0, 205.0, 0.5), (-306.0, -182.0, 64.0, 150.0, 2.2), // over the western hill
        (-150.0, 305.0, 56.0, 138.0, 1.9), (-296.0, 195.0, 56.0, 72.0, 0.6), // the two with the cable car
        (-250.0, -430.0, 96.0, 205.0, 1.2), (330.0, -420.0, 90.0, 190.0, -1.0), (415.0, 60.0, 80.0, 180.0, -0.4), (215.0, 345.0, 34.0, 58.0, -1.4),
    ].map(|(x, z, r, top, face)| {
        let y = [(0.0, 0.0), (1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].map(|d| land(x + d.0 * r * 0.8, z + d.1 * r * 0.8)).into_iter().fold(f32::MAX, f32::min) - 3.0;
        morro(rng, k, v3(x, y, z), r, top - y, face); taken.take(x, z, r * 0.7); v3(x, top, z)
    })
}
/// A coconut palm: a trunk bent by the wind and a head of drooping fronds. `fine` ones have every leaflet, for those one walks past.
fn palm(k: &mut Kit, rng: &mut Rng, p: Vec3, h: f32, fine: bool) {
    let (a, lean) = (rng.r(0.0, TAU), h * rng.r(0.04, 0.2)); let at = |t: f32| p + v3(a.sin() * lean * t * t, h * t, a.cos() * lean * t * t);
    let (n, sides, count) = if fine { (8, 7, 15) } else { (2, 4, 8) }; let thick = |t: f32| 0.13 + 0.07 * (1.0 - t) + 0.12 * (1.0 - t).powi(6);
    for i in 0..n { let (s, e) = (i as f32 / n as f32, (i + 1) as f32 / n as f32); k.cyl(BARK, thick(s), thick(e) * 0.94, at(s), at(e), sides, false); }
    let top = at(1.0); if fine { for i in 0..3 { let a = a + i as f32 * 2.1; k.ellipsoid(gloss(0x7a5a34), v3(0.13, 0.16, 0.13), top + v3(a.sin() * 0.2, -0.22, a.cos() * 0.2), 6, false); } }
    for i in 0..count {
        let (b, up, l) = (i as f32 * 2.4 + rng.r(-0.2, 0.2), 1.05 - 1.35 * i as f32 / count as f32 + rng.r(-0.1, 0.1), rng.r(2.7, 3.5)); let c = rng.pick(&[0x6f9a3c, 0x86ac48, 0x5a8a38]);
        let m = mat(L_FLAT, c, 0.55, 0.0).shade(rng.r(0.85, 1.1));
        let d = v3(b.sin(), 0.0, b.cos()); let side = v3(d.z, 0.0, -d.x); let rib = |t: f32| top + d * (l * t * (1.0 - 0.22 * t)) + Vec3::Y * (l * t * (up - t * (0.75 + 0.35 * up)));
        let wide = |t: f32| l * 0.2 * (t * 2.6 + 0.3).min(1.0) * (1.0 - t * t * 0.8);
        let mut flap = |q: f32, a: Vec3, b: Vec3, c: Vec3, d: Vec3| if q > 0.0 { k.quad(m, a, b, c, d) } else { k.quad(m, b, a, d, c) };
        if !fine {
            for s in 0..3 {
                let (t, u) = (s as f32 / 3.0, (s + 1) as f32 / 3.0);
                for q in [-1.0, 1.0] { let e = |t: f32| rib(t) + side * (q * wide(t)) - Vec3::Y * (wide(t) * 0.6); flap(q, rib(u), e(u), e(t), rib(t)); }
            }
            continue;
        }
        for s in 0..4 { let (t, u) = (s as f32 / 4.0, (s + 1) as f32 / 4.0); flap(1.0, rib(u) - side * 0.02, rib(u) + side * 0.02, rib(t) + side * 0.03, rib(t) - side * 0.03); }
        for s in 0..13 { let t = 0.14 + s as f32 * 0.066; for q in [-1.0, 1.0] {
            let w = wide(t) * rng.r(1.2, 1.5); let (a, b, tip) = (rib(t), rib(t + 0.034), rib(t) + side * (q * w * 0.85) + d * (w * 0.55) - Vec3::Y * (w * rng.r(0.4, 0.7)));
            tri(k, m, if q > 0.0 { [a, b, tip] } else { [b, a, tip] });
        } }
    }
}
/// A tree one can tell from its neighbours: a trunk and a crown of several lumps.
fn tree(k: &mut Kit, rng: &mut Rng, p: Vec3, h: f32, m: Mat) {
    let top = p + v3(rng.r(-0.1, 0.1), 0.62, rng.r(-0.1, 0.1)) * h; k.cyl(BARK, h * 0.045, h * 0.025, p - Vec3::Y, top, 5, false);
    for _ in 0..3 {
        let (d, s) = (v3(rng.r(-0.27, 0.27), rng.r(-0.06, 0.18), rng.r(-0.27, 0.27)) * h, h * rng.r(0.25, 0.4)); let tall = rng.r(0.6, 0.85); lump(k, rng, m, top + d, v3(s, s * tall, s), 6, true);
    }
}
/// Rainforest wherever nobody has built yet: crowns of all sizes and greens closing up into one roof, a few of them in flower,
/// a palm looking out here and there.
fn jungle(rng: &mut Rng, k: &mut Kit, taken: &mut Taken) {
    let mut ring = 96.0;
    while ring < 520.0 {
        let step = 7.0 + ring * 0.014; let mut a = rng.r(0.0, 0.1);
        while a < TAU {
            let (b, r) = (a + rng.r(-0.45, 0.45) * step / ring, ring + rng.r(-0.45, 0.45) * step); a += step / ring; let (x, z) = (b.sin() * r, b.cos() * r);
            if beyond(x, z) < 3.0 || inland(x, z) < 15.0 || rng.f() < (crowd(x, z) * 1.6 - 0.35).min(0.74) || scar(x, z) > 0.3 && rng.chance(0.9) || !taken.free(x, z, 1.0) { continue; }
            let y = land(x, z); let up = v2(land(x + 3.0, z) - y, land(x, z + 3.0) - y) / 3.0; if up.dot(v2(x, z)) < -0.04 * r { continue; } // nobody ever sees the far side of a hill
            let crown = |k: &mut Kit, rng: &mut Rng, m: Mat, at: Vec2, r: Vec3| { // it leans a little with the slope, so that its lower edge does not stick out
                let old = k.push(Mat4::from_cols(v3(1.0, up.x * 0.5, 0.0).extend(0.0), Vec3::Y.extend(0.0), v3(0.0, up.y * 0.5, 1.0).extend(0.0), v3(at.x, land(at.x, at.y) + r.x * 0.2, at.y).extend(1.0)));
                lump(k, rng, m, Vec3::ZERO, r, 6, false); k.pop(old);
            };
            let q = step * rng.r(0.42, 0.72); let c = if rng.chance(0.035) { rng.pick(&BLOOM) } else { rng.pick(&GREENS) }; let m = Mat { tile: 0.2, ..LEAF.tint(c) };
            if crowd(x, z) > 0.5 && rng.chance(0.6) { let q = rng.r(1.0, 2.2); crown(k, rng, m, v2(x, z), v3(q, q * 0.8, q)); }
            else if r < 330.0 && rng.chance(0.08) { let h = rng.r(9.0, 15.0); palm(k, rng, v3(x, y - 0.3, z), h, false); }
            else if beyond(x, z) < 60.0 { let h = rng.r(5.5, 9.0); tree(k, rng, v3(x, y, z), h, m); }
            else { // twice as many where it is steep, or the rock would show between them
                let n = if up.length() > 0.62 { 2 } else { 1 };
                for i in 0..n {
                    let size = v3(q, q * rng.r(0.7, 1.05), q * rng.r(0.85, 1.15)); let (shift, tone) = (up.normalize_or_zero() * step * (i as f32 - (n - 1) as f32 * 0.5) * 0.5, rng.r(0.9, 1.1));
                    crown(k, rng, m.shade(tone), v2(x, z) + shift, size);
                }
            }
        }
        ring += step * 0.9;
    }
}

// ───────────────────────── across the water ─────────────────────────
/// Glossy paint, for whatever has to stand up to the sea.
fn gloss(hex: u32) -> Mat { mat(L_FLAT, hex, 0.42, 0.0) }
/// A cone striped in two colours, for sunshades and round roofs. `p` is its tip.
fn cone(k: &mut Kit, m: [Mat; 2], p: Vec3, r: f32, h: f32, n: u32) {
    let at = |i: u32| { let a = i as f32 / n as f32 * TAU; p + v3(a.sin() * r, -h, a.cos() * r) };
    for i in 0..n { tri(k, m[i as usize % 2], [p, at(i), at(i + 1)]); }
}
/// A sunshade stuck in the sand, with somebody's towel beside it.
fn sunshade(k: &mut Kit, rng: &mut Rng, p: Vec3) {
    let (c, tip, a) = (rng.pick(&SWEETS[..6]), p + v3(rng.r(-0.3, 0.3), 2.4, rng.r(-0.3, 0.3)), rng.r(0.0, TAU));
    cone(k, [cloth(c), cloth(0xfff6e4)], tip, 1.5, 0.6, 8); k.cyl(FRAME, 0.04, 0.04, p - Vec3::Y * 0.2, tip, 3, false);
    let (u, v, q) = (v3(a.sin(), 0.0, a.cos()), v3(a.cos(), 0.0, -a.sin()) * 0.5, p + Vec3::Y * 0.09);
    k.quad(cloth(rng.pick(&SWEETS)), q + u * 2.3 - v, q + u * 2.3 + v, q + u * 0.4 + v, q + u * 0.4 - v);
}
/// Two beaches: the long one round the cove in the south-west, with a promenade and flats behind it, and a small one in the south-east.
fn beaches(rng: &mut Rng, k: &mut Kit, taken: &mut Taken) {
    for (n, (cx, cz, r, from, to)) in [(-170.0, 215.0, 95.0, -0.35, 1.8), (165.0, 185.0, 60.0, -1.9, 0.35)].into_iter().enumerate() {
        let on = |b: f32, out: f32| { let (x, z) = (cx - b.sin() * (r + out), cz - b.cos() * (r + out)); v3(x, land(x, z), z) }; let long = (to - from) * r;
        for _ in 0..(long * 0.27) as i32 { let p = on(rng.r(from, to), rng.r(3.5, 13.5)); if p.y > 0.05 { sunshade(k, rng, p); } }
        for i in 0..(long / 7.5) as i32 { let p = on(from + (i as f32 + rng.r(0.2, 0.8)) * 7.5 / r, rng.r(17.5, 19.5)); if p.y > 0.3 { let h = rng.r(7.0, 11.0); palm(k, rng, p, h, false); } }
        for i in 0..24 {
            let (a, b) = (from + (to - from) * i as f32 / 24.0, from + (to - from) * (i + 1) as f32 / 24.0);
            let p = [(a, 21.0), (b, 21.0), (b, 24.0), (a, 24.0)].map(|(b, o)| on(b, o) + Vec3::Y * 0.25); if p[0].y > 0.4 { k.quad(CONC.shade(1.1), p[0], p[1], p[2], p[3]); }
            taken.take(p[0].x, p[0].z, 4.0);
        }
        if n == 1 { continue; }
        for i in 0..15 {
            let b = from + 0.1 + i as f32 * 0.135; let p = on(b, 34.0 + rng.r(-2.0, 2.0)); let (w, floors) = (rng.r(5.5, 8.4), 4 + rng.below(7)); let h = floors as f32 * 3.0 + 1.0;
            let old = k.push(Mat4::from_translation(p) * Mat4::from_rotation_y(b));
            let c = rng.pick(&[0xfbf0dc, 0xf6d3da, 0xd2e8ee, 0xf7e7bc, 0xe2d8ee, 0xffffff]);
            k.bx(gloss(c), w * 2.0, h + 5.0, 12.0, 0.0, h * 0.5 - 2.5, 0.0).bx(CONC, 4.0, 2.2, 4.0, w * 0.4, h + 1.1, -1.0);
            for f in 0..floors { // a row of windows and a long balcony on every floor
                let y = f as f32 * 3.0 + 1.4;
                for q in -1..=1 { let x = q as f32 * w * 0.56; k.rect_xy(gloss(0x6a8498).night((rng.f() * 1.8 - 0.8).max(0.0)), x - w * 0.22, x + w * 0.22, y, y + 1.6, 6.02); }
                if f > 0 { k.bx(gloss(0xfff6e4), w * 1.72, 0.9, 1.2, 0.0, y - 0.55, 6.5); }
            }
            let mut dice = Rng(i as u32 * 7 + 3); // the town looks at the backs: a line at every floor, kitchens and bathrooms, the stairs up the middle
            for (turn, half, out) in [(PI, w, 6.0), (PI / 2.0, 6.0, w), (-PI / 2.0, 6.0, w)] {
                let old = k.push(Mat4::from_rotation_y(turn)); let n = (half / 1.6) as i32;
                for f in 0..floors {
                    let y = f as f32 * 3.0; k.rect_xy(gloss(0xfff6e4), -half, half, y + 0.05, y + 0.4, out + 0.04);
                    for q in 0..n {
                        let x = half * ((q as f32 + 0.5) / n as f32 * 2.0 - 1.0); let stairs = turn == PI && q == n / 2; let (hw, lo, hi) = if stairs { (0.7, 0.4, 3.05) } else if q % 2 == 0 { (0.75, 1.2, 2.6) } else { (0.45, 1.7, 2.6) };
                        k.rect_xy(gloss(if stairs { 0x86a0ac } else { 0x5c7488 }).night((dice.f() * 1.8 - 0.8).max(0.0)), x - hw, x + hw, y + lo, y + hi, out + 0.05);
                    }
                }
                k.pop(old);
            }
            k.pop(old); taken.take(p.x, p.z, 8.0);
        }
    }
}
/// The cable car: up from the beach to the low rock and on to the tall one, two cables all the way and cabins hanging on them.
fn cable_car(k: &mut Kit, stops: [Vec3; 3]) {
    for (i, s) in stops.iter().enumerate() {
        let d = if i < 2 { stops[i + 1] - *s } else { *s - stops[1] }; let old = k.push(Mat4::from_translation(*s) * Mat4::from_rotation_y(d.x.atan2(d.z)));
        k.bx(CONC, 15.0, 10.0, 13.0, 0.0, -4.2, 0.0).bx(gloss(0xfff6e4), 11.0, 5.4, 9.0, 0.0, 3.5, 0.0).bx(GLASS.night(0.8), 9.0, 3.4, 9.3, 0.0, 3.0, 0.0)
            .bx(GLASS.night(0.9), 11.3, 1.4, 7.0, 0.0, 3.6, 0.0);
        k.bx(gloss(0xf58fb4), 13.0, 0.8, 11.5, 0.0, 6.5, 0.0).cyl(FRAME, 0.16, 0.1, v3(4.5, 6.5, 0.0), v3(4.5, 14.0, 0.0), 4, false).bx(gloss(0xf7cf5e), 0.1, 1.8, 3.0, 4.5, 13.0, 1.6); k.pop(old);
    }
    for (n, (a, b)) in [(stops[0], stops[1]), (stops[1], stops[2])].into_iter().enumerate() {
        let (a, d) = (a + Vec3::Y * 5.0, b - a); let side = v3(d.z, 0.0, -d.x).normalize() * 2.7;
        for (q, t, c) in [[(-1.0, 0.52, 0xf58fb4), (1.0, 0.0, 0)], [(-1.0, 0.3, 0xf7cf5e), (1.0, 0.66, 0xf58fb4)]][n] {
            let rope = |t: f32| a + d * t + side * q - Vec3::Y * (d.length() * 0.2 * t * (1.0 - t));
            for i in 0..18 { k.cyl(WIRE, 0.22, 0.22, rope(i as f32 / 18.0), rope((i + 1) as f32 / 18.0), 3, false); }
            if t == 0.0 { continue; }
            let old = k.push(Mat4::from_translation(rope(t)) * Mat4::from_rotation_y(d.x.atan2(d.z)));
            k.bx(GREY, 0.5, 0.5, 2.6, 0.0, 0.1, 0.0).cyl(GREY, 0.12, 0.12, Vec3::ZERO, v3(0.0, -2.6, 0.0), 5, false).ellipsoid(gloss(c), v3(1.8, 1.7, 3.0), v3(0.0, -4.1, 0.0), 12, false)
                .ellipsoid(GLASS.night(0.9), v3(1.88, 0.72, 3.08), v3(0.0, -3.8, 0.0), 12, false);
            k.pop(old);
        }
    }
}
/// A wooden hull with its bow towards +Z, floating at height 0: a bright strake along the top, painted planks below it, and a deck inside.
fn hull(k: &mut Kit, l: f32, w: f32, h: f32, top: Mat, side: Mat, deck: Mat) {
    let n = 8; // from stern to bow: half the beam, the height of the rail, the depth of the keel
    let at = |j: usize| {
        let t = j as f32 / (n - 1) as f32;
        (w * 0.5 * (1.0 - 0.26 * (1.0 - t).powi(3)) * (1.0 - t.powf(3.2)).max(0.0).powf(0.7), h * (0.72 + 0.16 * (1.0 - t).powi(2) + 0.75 * t.powi(3)), h * (0.6 * t.powi(4) - 0.55), l * (t - 0.5))
    };
    for q in [-1.0, 1.0] { for (m, s0, s1, w) in [(top, 0.0, 0.26, 2), (side, 0.26, 1.0, 4)] {
        skin(k, w, n, |i, j| {
            let (b, rail, keel, z) = at(j); let c = i as f32 / (w - 1) as f32; let s = s0 + (s1 - s0) * if q > 0.0 { 1.0 - c } else { c };
            let p = v3(q * b * (1.0 - 0.9 * s.powf(2.6)), rail + (keel - rail) * s, z); (p, v2(z, p.y), m)
        });
    } }
    for j in 0..n - 1 { let ((b, r, _, z), (c, s, _, y)) = (at(j), at(j + 1)); let (r, s) = (r - h * 0.3, s - h * 0.3); k.quad(deck, v3(-c, s, y), v3(c, s, y), v3(b, r, z), v3(-b, r, z)); }
    let (b, rail, keel, z) = at(0); k.quad(side, v3(b * 0.6, keel, z), v3(-b * 0.6, keel, z), v3(-b, rail, z), v3(b, rail, z));
}
fn afloat(x: f32, z: f32, yaw: f32, roll: f32) -> Mat4 { Mat4::from_translation(v3(x, WATER_Y, z)) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(roll) }
/// A fishing boat the way they lie in the bay: two sweet colours, a wheelhouse, a mast with its boom, nets and boxes on deck.
fn fisher(k: &mut Kit, rng: &mut Rng, x: f32, z: f32, yaw: f32) {
    let (l, c) = (rng.r(6.4, 9.0), rng.pick(&SWEETS[..6])); let d = loop { let d = rng.pick(&SWEETS); if d != c { break d; } }; let (w, h) = (l * 0.36, l * 0.15); let (deck, back) = (h * 0.5, -l * 0.2);
    let old = k.push(afloat(x, z, yaw, rng.r(-0.05, 0.05))); hull(k, l, w, h, gloss(c), gloss(d), WOODP);
    k.bx(gloss(0xfff6e4), w * 0.5, 1.6, l * 0.2, 0.0, deck + 0.8, back).bx(gloss(c), w * 0.64, 0.12, l * 0.28, 0.0, deck + 1.65, back)
        .bx(GLASS.night(0.7), w * 0.52, 0.45, l * 0.14, 0.0, deck + 1.15, back).bx(GLASS.night(0.7), w * 0.38, 0.45, l * 0.206, 0.0, deck + 1.15, back);
    let (foot, top) = (v3(0.0, deck, l * 0.03), v3(0.0, l * 0.58, l * 0.01));
    k.cyl(CRATE, 0.07, 0.05, foot, top, 5, false).cyl(CRATE, 0.05, 0.035, foot + Vec3::Y * 0.9, v3(0.0, l * 0.36, l * 0.42), 5, false);
    for e in [v3(0.0, h * 1.4, l * 0.48), v3(0.0, h * 0.9, -l * 0.49)] { k.cyl(WIRE, 0.012, 0.012, top, e, 3, false); }
    let (net, tub) = (rng.pick(&[0x3f9088, 0x4a78b0, 0xc86a4a]), rng.pick(&SWEETS)); lump(k, rng, netting(net), v3(-w * 0.12, deck + 0.1, l * 0.2), v3(0.7, 0.4, 0.8), 7, false);
    k.bx(gloss(tub), 0.75, 0.34, 0.5, w * 0.2, deck + 0.17, l * 0.1).quad(gloss(d), v3(0.0, l * 0.5, l * 0.0), v3(0.0, l * 0.48, -l * 0.12), v3(0.0, l * 0.55, -l * 0.12), v3(0.0, l * 0.57, 0.0));
    for q in [-1.0, 1.0] { k.cyl(TIRE, 0.25, 0.25, v3(q * w * 0.46, h * 0.42, -l * 0.08), v3(q * w * 0.505, h * 0.42, -l * 0.08), 8, true); }
    k.pop(old);
}
/// A sailing boat with everything set.
fn sailer(k: &mut Kit, rng: &mut Rng, x: f32, z: f32, yaw: f32) {
    let (l, c, d) = (rng.r(6.0, 9.5), rng.pick(&SWEETS), rng.pick(&SWEETS)); let old = k.push(afloat(x, z, yaw, rng.r(0.06, 0.17))); hull(k, l, l * 0.3, l * 0.11, gloss(c), gloss(0xfff6e4), CRATE);
    let y = l * 1.35; k.cyl(FRAME, 0.08, 0.05, v3(0.0, 0.2, l * 0.08), v3(0.0, y, l * 0.08), 5, false);
    let main = (v3(0.0, 0.9, l * 0.06), v3(l * 0.08, 1.0, -l * 0.44), v3(0.0, y * 0.98, l * 0.07), cloth(0xfffaf0));
    let jib = (v3(0.0, 0.6, l * 0.5), v3(l * 0.07, 0.8, l * 0.12), v3(0.0, y * 0.86, l * 0.1), cloth(d));
    for (tack, clew, head, m) in [main, jib] {
        skin(k, 4, 5, |i, j| { let (u, v) = (i as f32 / 3.0, j as f32 / 4.0); let p = tack.lerp(clew, u).lerp(head, v) + Vec3::X * ((u * PI).sin() * (1.0 - v) * l * 0.07); (p, v2(p.z, p.y), m) });
    }
    k.pop(old);
}
/// What floats: the fishing fleet, the skiffs between the houses, sails further out, buoys, the ferry and a freighter loaded with sweets. And two islands.
fn bay(rng: &mut Rng, k: &mut Kit) {
    let fleet = [
        (-25.6, 97.0, 0.1), (-14.6, 103.0, 3.2), (-25.8, 107.5, 3.0), (-33.0, 101.0, 0.7), (-43.0, 116.0, 1.2), (-56.0, 108.0, 2.4), (-38.0, 133.0, 0.4),
        (37.0, 104.0, -0.9), (49.0, 124.0, 2.0), (61.0, 106.0, 0.3), (31.0, 141.0, -1.4), (73.0, 129.0, 1.1), (-78.0, 131.0, 2.0), (88.0, 118.0, -2.2),
    ];
    for (x, z, yaw) in fleet { fisher(k, rng, x, z, yaw); }
    for (x, z, yaw) in [(-50.0, 81.0, 0.4), (-54.5, 77.0, 0.9), (-60.0, 86.0, 2.8), (-46.0, 92.0, 1.6), (47.5, 83.0, 0.5), (55.0, 77.5, -0.7), (59.0, 84.0, 1.9), (67.0, 88.0, 0.2), (-70.0, 96.0, 1.0)] {
        let (l, c, d) = (rng.r(3.2, 4.2), rng.pick(&SWEETS), rng.pick(&SWEETS)); let old = k.push(afloat(x, z, yaw, rng.r(-0.06, 0.06))); hull(k, l, l * 0.4, l * 0.15, gloss(c), gloss(d), WOODP);
        for t in [-0.22, 0.08] { k.bx(CRATE, l * 0.36, 0.05, 0.26, 0.0, l * 0.09, l * t); } k.pop(old);
    }
    let sails = [(-34.0, 178.0, 1.2), (38.0, 196.0, 1.5), (92.0, 162.0, 0.9), (54.0, 262.0, 1.9), (118.0, 288.0, 1.1), (-84.0, 224.0, 1.4), (6.0, 318.0, 1.7), (-20.0, 262.0, 0.7)];
    for (x, z, yaw) in sails { sailer(k, rng, x, z, yaw); }
    for z in [108.0, 130.0] { for (x, c) in [(-8.5, 0xe8504a), (8.5, 0x46a86c)] { // buoys either side of the way in
        let old = k.push(afloat(x, z, 0.0, rng.r(-0.1, 0.1)));
        k.cyl(gloss(c), 0.62, 0.7, v3(0.0, -0.4, 0.0), v3(0.0, 0.3, 0.0), 10, true).cyl(gloss(c), 0.2, 0.1, v3(0.0, 0.3, 0.0), v3(0.0, 1.35, 0.0), 6, false)
            .cyl(gloss(0xfff6e4), 0.24, 0.24, v3(0.0, 0.85, 0.0), v3(0.0, 1.1, 0.0), 8, true).ellipsoid(LAMP, v3(0.13, 0.16, 0.13), v3(0.0, 1.48, 0.0), 6, false);
        k.pop(old);
    } }
    let (white, pink, red) = (gloss(0xfff6e4), gloss(0xf58fb4), gloss(0xe8504a));
    let old = k.push(afloat(-78.0, 332.0, 1.25, 0.0)); hull(k, 46.0, 11.5, 3.6, gloss(0xf59a62), white, SLAB); // the ferry, two decks and a funnel
    for (y, l, w) in [(1.6, 37.0, 10.0), (4.6, 31.0, 9.0)] {
        k.bx(white, w, 2.9, l, 0.0, y + 1.45, -1.5).bx(GLASS.night(1.0), w + 0.16, 1.1, l - 2.0, 0.0, y + 1.75, -1.5).bx(pink, w + 0.9, 0.3, l + 1.4, 0.0, y + 2.95, -1.5);
    }
    k.bx(white, 7.0, 2.4, 5.0, 0.0, 8.9, 9.0).bx(GLASS.night(0.8), 7.2, 0.9, 5.2, 0.0, 9.2, 9.0).cyl(pink, 1.7, 1.4, v3(0.0, 7.6, -7.0), v3(0.0, 12.0, -7.6), 10, true)
        .cyl(white, 1.66, 1.52, v3(0.0, 9.3, -7.23), v3(0.0, 10.4, -7.38), 10, false);
    k.pop(old);
    let old = k.push(afloat(168.0, 492.0, 1.95, 0.0)); hull(k, 132.0, 20.0, 12.0, gloss(0x8a3a44), gloss(0x6a3a5a), SLAB); // and the freighter
    for i in 0..11 { for x in [-4.6, 4.6] { for y in 0..2 + rng.below(3) { let c = rng.pick(&SWEETS); k.bx(gloss(c).shade(0.94), 9.0, 2.5, 6.6, x, 6.4 + y as f32 * 2.6, 42.0 - i as f32 * 7.2); } } }
    k.bx(white, 17.0, 17.0, 10.0, 0.0, 13.0, -50.0).cyl(pink, 2.4, 2.2, v3(0.0, 21.0, -52.0), v3(0.0, 27.0, -52.0), 8, true);
    for y in [9.0, 13.0, 17.0, 20.0] { k.bx(GLASS.night(0.9), 17.2, 1.1, 10.2, 0.0, y, -50.0); } k.pop(old);
    let green = |rng: &mut Rng| Mat { tile: 0.2, ..LEAF.tint(rng.pick(&GREENS)) };
    for (x, z, r, trees) in [(66.0, 352.0, 20.0, 9), (20.0, 425.0, 13.0, 6)] { // the islands
        for i in 0..14 {
            let (a, q) = (i as f32 * 2.4, r * if i < 4 { 0.2 } else { rng.r(0.75, 1.0) }); let s = r * if i < 4 { 0.4 } else { rng.r(0.08, 0.2) };
            let p = v3(x + a.sin() * q, -0.6, z + a.cos() * q); lump(k, rng, ROCK, p, v3(s, s * 0.9, s), 7, false);
        }
        for _ in 0..trees {
            let (a, q) = (rng.r(0.0, TAU), r * rng.r(0.2, 0.75)); let p = v3(x + a.sin() * q, 1.5, z + a.cos() * q); let h = rng.r(7.0, 11.0); palm(k, rng, p, h, false); let m = green(rng);
            lump(k, rng, m, p + v3(1.5, 0.8, 1.0), v3(2.8, 2.6, 2.8), 6, false);
        }
    }
    for i in 0..9 { // a lighthouse striped like a stick of candy
        let y = |i: i32| 5.0 + i as f32 * 2.3; let w = |i: i32| 2.7 - i as f32 * 0.13;
        k.cyl(if i % 2 == 0 { red } else { white }, w(i), w(i + 1), v3(66.0, y(i), 352.0), v3(66.0, y(i + 1), 352.0), 12, false);
    }
    k.cyl(white, 2.5, 2.5, v3(66.0, 25.7, 352.0), v3(66.0, 26.2, 352.0), 12, true).cyl(LAMP, 1.2, 1.2, v3(66.0, 26.2, 352.0), v3(66.0, 28.6, 352.0), 8, false);
    cone(k, [red, red], v3(66.0, 30.6, 352.0), 1.9, 2.0, 10);
    for i in 0..300 { // boulders where the hills come down to the water
        let a = i as f32 / 300.0 * TAU; let mut r = 40.0; while r < 330.0 && inland(a.sin() * r, 150.0 + a.cos() * r) < 0.5 { r += 3.0; }
        let (x, z) = (a.sin() * r, 150.0 + a.cos() * r); if r >= 330.0 || beyond(x, z) < 3.0 || sandy(x, z) || rng.chance(0.25) { continue; }
        for _ in 0..1 + rng.below(2) {
            let (s, dx, dz) = (rng.r(0.9, 3.0), rng.r(-3.5, 3.5), rng.r(-3.5, 3.5)); let (tone, wide) = (rng.r(0.7, 1.05), s * rng.r(0.7, 1.2));
            lump(k, rng, ROCK.shade(tone), v3(x + dx, land(x + dx, z + dz).max(-0.8), z + dz), v3(s, s * 0.8, wide), 6, false);
        }
    }
}
/// The far shore: a pale city with a big wheel, blue mountains behind it, and mountains all the way round but for the open sea.
fn horizon(rng: &mut Rng, k: &mut Kit) {
    skin(k, 36, 5, |i, j| {
        let x = 190.0 - i as f32 * 14.0; let n = noise(x * 0.02, j as f32); let (z, y) = [(604.0, -2.0), (612.0, 1.0), (640.0, 3.0), (690.0, 9.0), (760.0, 30.0)][j];
        (v3(x, y * (0.6 + 0.8 * n), z + n * 16.0 + x * 0.05), v2(x, z), if j < 2 { SHORE } else { WOODS.shade(0.8) })
    });
    for _ in 0..100 {
        let u = rng.r(-1.0, 1.0); let (x, z, w, d) = (-80.0 + u * 210.0, 626.0 + rng.r(0.0, 60.0), rng.r(4.5, 9.5), rng.r(4.5, 8.0));
        let h = 3.0 * (3.0 + 20.0 * rng.f().powi(2) * (1.2 - u * u)).floor();
        let m = gloss(rng.pick(&[0xfbf0dc, 0xf4c8d2, 0xcfe6ee, 0xf7e2b0, 0xdcd0ec, 0xffffff, 0xc8e4d4])); block(k, rng, m, m.shade(0.9), (x - w, x + w), (0.0, h), (z - d, z + d));
        let front = z - d - 0.2; let mut glass = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let lit = (rng.f() * 1.6 - 0.7).max(0.0); k.quad(gloss(0x86a0b4).night(lit), v3(x1, y0, front), v3(x0, y0, front), v3(x0, y1, front), v3(x1, y1, front));
        };
        if h > 26.0 { for q in [-0.56, 0.0, 0.56] { glass(x + w * (q - 0.17), x + w * (q + 0.17), 3.0, h - 2.4); } }
        else { for f in 0..(h / 6.0) as i32 { glass(x - w * 0.86, x + w * 0.86, f as f32 * 6.0 + 2.2, f as f32 * 6.0 + 4.6); } }
    }
    let hub = v3(66.0, 34.0, 622.0); let on = |i: u32, r: f32| { let a = i as f32 / 20.0 * TAU; hub + v3(a.cos() * r, a.sin() * r, 0.0) };
    for i in 0..20 {
        k.cyl(gloss(0xf58fb4), 0.9, 0.9, on(i, 27.0), on(i + 1, 27.0), 4, false);
        if i % 2 == 0 { k.cyl(gloss(0xfff6e4), 0.4, 0.4, hub, on(i, 27.0), 3, false); let p = on(i, 29.0); k.bx(gloss(SWEETS[i as usize / 2 % 7]).night(0.6), 3.6, 3.6, 3.0, p.x, p.y, p.z); }
    }
    for q in [-1.0, 1.0] { k.cyl(gloss(0xfff6e4), 0.9, 0.9, hub, v3(hub.x + q * 14.0, 1.0, hub.z), 4, false); }
    let (from, to) = (0.62, TAU + 0.25);
    skin(k, 240, 3, |i, j| {
        let a = to - (to - from) * i as f32 / 239.0; let edge = sstep(from, from + 0.13, a) * sstep(to, to - 0.13, a);
        let h = (26.0 + 150.0 * noise(a * 5.0 + 3.0, 1.0).powi(2) + 60.0 * noise(a * 13.0, 5.0) + 26.0 * noise(a * 34.0, 9.0)) * edge;
        let r = [900.0, 965.0, 1040.0][j]; (v3(a.sin() * r, [-2.0, h * 0.55, h][j], a.cos() * r), v2(a * r, h), WOODS.tint(0x9cb8a8).shade([0.8, 0.6, 0.75][j]))
    });
}

// ───────────────────────── the waterfront ─────────────────────────
/// A strip of the quay between two radii, whose pattern runs along the shore.
fn arc(k: &mut Kit, m: Mat, r0: f32, r1: f32, a0: f32, a1: f32, y: f32) {
    let n = ((a1 - a0) * 24.0).ceil() as i32;
    for i in 0..n {
        let (s, e) = (a0 + (a1 - a0) * i as f32 / n as f32, a0 + (a1 - a0) * (i + 1) as f32 / n as f32); let c = [(s, r1), (e, r1), (e, r0), (s, r0)];
        k.quad4(m, c.map(|(a, r)| v3(a.sin() * r, y, a.cos() * r)), c.map(|(a, r)| v2(a * ARENA_R, r)));
    }
}
/// A lamp post with three globes, as on every good promenade.
fn lantern(k: &mut Kit, lamps: &mut Vec<Lamp>, p: Vec3, yaw: f32) {
    let iron = mat(L_METAL, 0x3d6a5c, 0.45, 0.2); let old = k.push(Mat4::from_translation(p) * Mat4::from_rotation_y(yaw));
    k.cyl(iron, 0.17, 0.11, Vec3::ZERO, v3(0.0, 0.6, 0.0), 8, false).cyl(iron, 0.07, 0.05, v3(0.0, 0.6, 0.0), v3(0.0, 4.4, 0.0), 7, false)
        .ellipsoid(LAMP, v3(0.24, 0.24, 0.24), v3(0.0, 4.6, 0.0), 8, false);
    for q in [-1.0, 1.0] { k.cyl(iron, 0.035, 0.03, v3(0.0, 3.5, 0.0), v3(q * 0.62, 3.85, 0.0), 5, false).ellipsoid(LAMP, v3(0.2, 0.2, 0.2), v3(q * 0.62, 4.02, 0.0), 8, false); }
    k.pop(old); lamps.push(Lamp::new(p + Vec3::Y * 3.7));
}
/// The kiosk for juice and ice cream, shut for the season of bears.
fn kiosk(k: &mut Kit, dk: &mut Kit, at: &Atlas) {
    let (cream, pink, mint) = (gloss(0xfff2dc), gloss(0xf58fb4), gloss(0x7fd0be));
    k.cyl(CONC, 2.05, 2.05, v3(0.0, -0.1, 0.0), v3(0.0, 0.14, 0.0), 20, true).cyl(cream, 1.7, 1.7, v3(0.0, 0.14, 0.0), v3(0.0, 2.6, 0.0), 20, false)
        .cyl(mint, 1.73, 1.73, v3(0.0, 0.14, 0.0), v3(0.0, 0.95, 0.0), 20, false).cyl(CRATE, 1.98, 1.98, v3(0.0, 0.98, 0.0), v3(0.0, 1.06, 0.0), 20, true);
    for i in 0..5 {
        let old = k.push(Mat4::from_rotation_y((i as f32 - 2.0) * 0.72)); k.bx(mat(L_SHUTTER, 0xf2dce4, 0.0, 0.2), 1.02, 1.12, 0.08, 0.0, 1.68, 1.68).bx(FRAME, 1.12, 0.06, 0.12, 0.0, 2.26, 1.68);
        k.pop(old);
    }
    cone(k, [pink, cream], v3(0.0, 3.75, 0.0), 2.65, 1.1, 20);
    for i in 0..20 {
        let p = |i: i32, y: f32| { let a = i as f32 / 20.0 * TAU; v3(a.sin() * 2.65, y, a.cos() * 2.65) };
        tri(k, [pink, cream][i as usize % 2], [p(i, 2.65), (p(i, 2.38) + p(i + 1, 2.38)) * 0.5, p(i + 1, 2.65)]);
    }
    k.cyl(CRATE, 0.07, 0.44, v3(0.0, 3.5, 0.0), v3(0.0, 4.75, 0.0), 12, false).ellipsoid(pink, v3(0.52, 0.46, 0.52), v3(0.0, 4.95, 0.0), 12, false)
        .ellipsoid(cream, v3(0.44, 0.4, 0.44), v3(0.05, 5.45, 0.0), 12, false).ellipsoid(mint, v3(0.34, 0.32, 0.34), v3(-0.02, 5.88, 0.03), 10, false)
        .ellipsoid(gloss(0xd8283c), v3(0.12, 0.12, 0.12), v3(0.0, 6.26, 0.02), 8, false);
    k.bx(gloss(0x3a2a4a), 2.5, 0.62, 0.07, 0.0, 3.0, 2.42); decal(dk, at.signs[3], 0.0, 3.0, 2.46, 2.36, 0.54, 0xffffff, 1.0, 0.0, 0.6);
}
/// A lobster pot: slats bent over a board, and dark net at the ends.
fn pot(k: &mut Kit, rng: &mut Rng, p: Vec3, yaw: f32) {
    let old = k.push(Mat4::from_translation(p) * Mat4::from_rotation_y(yaw)); let at = |i: i32| { let a = (i as f32 / 6.0 - 0.5) * PI; (a, v3(0.0, a.cos() * 0.4, a.sin() * 0.3)) };
    k.bx(WOODP, 0.9, 0.05, 0.62, 0.0, 0.025, 0.0);
    for i in 0..7 { let (a, q) = at(i); k.bxr(CRATE.shade(rng.r(0.7, 1.1)), 0.9, 0.022, 0.07, 0.0, q.y + 0.03, q.z, a, 0.0, 0.0); }
    for x in [-0.4, 0.4] { for i in 0..6 { tri(k, cloth(0x2f4a48), [v3(x, 0.04, 0.0), v3(x, 0.04, 0.0) + at(i).1, v3(x, 0.04, 0.0) + at(i + 1).1]); } } k.pop(old);
}
/// The quay the player lands on: asphalt in front of the houses, then the promenade with its waves of black and white stones,
/// and palms and lamps along the sea wall.
/// Nothing stands in the way from the water to the town: the strip five metres either side of the middle stays empty.
fn quay(rng: &mut Rng, at: &Atlas, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>) {
    let (r, end, pier) = (ARENA_R, BAY + 0.06, -0.2243); let polar = |a: f32, r: f32| v2(a.sin() * r, a.cos() * r); let on = |a: f32, r: f32, y: f32| v3(a.sin() * r, y, a.cos() * r);
    for i in 0..32 { let p = |n: i32, r: f32| polar(end * (n as f32 / 16.0 - 1.0), r); solids.push(Solid::quad([p(i, 58.0), p(i + 1, 58.0), p(i + 1, r + 0.5), p(i, r + 0.5)], -10.0, 0.0, 0.0, true)); }
    let (dark, stone) = (mat(L_CONC, 0x55534f, 0.0, 0.0), CONC.shade(1.08));
    fan(k, GROUND, 58.0, 79.5, -end, end, 32, -0.01); arc(k, stone, 79.2, 79.6, -end, end, -0.004); arc(k, dark, 79.6, 79.85, -end, end, -0.008);
    arc(k, MOSAIC.tile(0.25), 79.85, 89.5, -end, end, -0.01); arc(k, dark, 89.5, 89.75, -end, end, -0.008); arc(k, stone, 89.75, r + 0.6, -end, end, -0.004);
    let bed = [v3(-420.0, SEABED, r + 600.0), v3(420.0, SEABED, r + 600.0), v3(420.0, SEABED, r - 60.0), v3(-420.0, SEABED, r - 60.0)]; k.quad4(SHORE.shade(0.7), bed, bed.map(|p| v2(p.x, p.z)));
    for i in 0..36 { // the quay wall, green where the tide reaches, with old tyres for the boats
        let (a, b) = (-BAY + 2.0 * BAY * i as f32 / 36.0, -BAY + 2.0 * BAY * (i + 1) as f32 / 36.0); let m = (a + b) * 0.5;
        for (m, r, y0, y1) in [(CONC, r + 0.5, -5.4, 0.0), (dark.tint(0x5c6a4c), r + 0.515, -1.5, -0.1), (stone, r + 0.6, -0.26, -0.004)] {
            k.quad(m, on(b, r, y0), on(a, r, y0), on(a, r, y1), on(b, r, y1));
        }
        if i % 3 == 1 && m.abs() > 0.09 && (m - pier).abs() > 0.04 {
            k.cyl(TIRE, 0.46, 0.46, on(m, r + 0.5, -0.45), on(m, r + 0.76, -0.45), 10, true).cyl(dark, 0.22, 0.22, on(m, r + 0.7, -0.45), on(m, r + 0.77, -0.45), 8, true);
        }
    }
    let mut n = 0;
    // the sea wall, low enough to sit on, every stretch topped in another colour, open at the ramp and at the pier
    for (a0, a1) in [(-end, pier - 0.0185), (pier + 0.0185, -0.0625), (0.0625, end)] {
        let count = ((a1 - a0) * r / 2.4).round() as i32;
        for i in 0..count {
            let (a, b) = (a0 + (a1 - a0) * i as f32 / count as f32, a0 + (a1 - a0) * (i + 1) as f32 / count as f32); let q = [polar(a, 89.92), polar(b, 89.92), polar(b, 90.46), polar(a, 90.46)]; n += 1;
            prism(k, CONC, &q, -0.02, 0.35, false); prism(k, gloss(SWEETS[n % 7]), &inset(&q, [-0.07, -0.004, -0.07, -0.004]), 0.35, 0.44, true); solids.push(Solid::quad(q, -0.1, 0.44, 0.0, true));
        }
    }
    let old = k.push(Mat4::from_translation(v3(0.0, -1.885, r + 8.3)) * Mat4::from_rotation_x(0.2)); // the boat ramp
    k.bx(CONC, 11.2, 0.4, 27.0, 0.0, 0.0, 5.0).quad(dark.tint(0x5c6a4c), v3(-5.05, 0.206, 18.4), v3(5.05, 0.206, 18.4), v3(5.05, 0.206, -6.9), v3(-5.05, 0.206, -6.9));
    for q in [-5.33, 5.33] { k.bx(stone, 0.5, 0.56, 27.0, q, 0.12, 5.0); } k.pop(old);
    for s in [-5.55, 5.55] { k.quad(CONC, v3(s, SEABED - 0.2, r), v3(s, SEABED - 0.2, r + 26.0), v3(s, SEABED + 0.1, r + 24.6), v3(s, -0.2, r)); } // it stands on the sea bed
    for n in 0..7 { for side in [-1.0, 1.0] { // lamps on the wall, and between them palms in pairs with a bench to look out to sea from
        let a = side * (0.092 + n as f32 * 0.108); if n % 2 == 0 { lantern(k, lamps, on(a, 90.19, 0.44), a); continue; }
        for d in [-0.021, 0.021] { if (a + d - pier).abs() < 0.03 { continue; }
            let p = on(a + d, 89.0, 0.0); let old = k.push(Mat4::from_translation(p) * Mat4::from_rotation_y(a + d));
            k.bx(stone, 1.5, 0.16, 1.5, 0.0, 0.0, 0.0).bx(EARTH.shade(0.6), 1.2, 0.17, 1.2, 0.0, 0.0, 0.0); k.pop(old);
            let h = rng.r(7.4, 9.6); palm(k, rng, p, h, true); solids.push(Solid::disc(p.x, p.z, 0.26, 0.0, 6.0, false));
        }
        if (a - pier).abs() < 0.04 { continue; }
        let p = on(a, 88.85, 0.0); let old = k.push(Mat4::from_translation(p) * Mat4::from_rotation_y(a)); let c = gloss(SWEETS[(n + 2 * (side > 0.0) as usize) % 6]);
        for x in [-0.8, 0.8] { k.bx(CONC, 0.14, 0.39, 0.46, x, 0.195, 0.0).bxr(CONC, 0.12, 0.5, 0.08, x, 0.64, -0.26, -0.18, 0.0, 0.0); }
        for z in [-0.15, 0.0, 0.15] { k.bx(c, 2.1, 0.05, 0.12, 0.0, 0.415, z); } for y in [0.62, 0.8] { k.bxr(c, 2.1, 0.12, 0.04, 0.0, y, -0.2 - (y - 0.5) * 0.18, -0.18, 0.0, 0.0); }
        k.pop(old); solids.push(Solid::boxy(p.x, p.z, 1.05, 0.26, a, 0.0, 0.44, true));
    } }
    let (c, yaw) = (on(0.355, 84.4, 0.0), -1.75); let xf = Mat4::from_translation(c) * Mat4::from_rotation_y(yaw); let (old, od) = (k.push(xf), dk.push(xf)); kiosk(k, dk, at);
    let mut block = |x: f32, z: f32, hx: f32, hz: f32, h: f32| { let q = xf.transform_point3(v3(x, 0.0, z)); solids.push(Solid::boxy(q.x, q.z, hx, hz, yaw, 0.0, h, h < 1.0)); };
    k.bx(CRATE, 1.1, 0.5, 0.75, 2.75, 0.25, 0.2); block(2.75, 0.2, 0.55, 0.38, 0.66); // a crate of coconuts
    for i in 0..11 {
        let (x, y, z) = (2.42 + (i % 4) as f32 * 0.22, 0.56 + (i / 8) as f32 * 0.17, (i / 4 % 2) as f32 * 0.26 + (i / 8) as f32 * 0.12);
        k.ellipsoid(gloss(0x7aa83c), v3(0.13, 0.15, 0.13), v3(x, y, z), 7, false);
    }
    for (z, turn) in [(-0.3, 0.3), (0.34, 0.1)] { // chairs, stacked by the wall
        let old = k.push(Mat4::from_translation(v3(-2.36, 0.0, z)) * Mat4::from_rotation_y(turn)); let white = gloss(0xfff6e4);
        for i in 0..4 { let y = 0.45 + i as f32 * 0.09; k.bx(white, 0.44, 0.03, 0.44, 0.0, y, 0.0).bx(white, 0.42, 0.4, 0.03, 0.0, y + 0.24, -0.21); }
        for (x, z) in [(-0.2, -0.2), (0.2, -0.2), (0.2, 0.2), (-0.2, 0.2)] { k.bx(white, 0.04, 0.46, 0.04, x, 0.23, z); } k.pop(old);
    }
    block(-2.36, 0.02, 0.28, 0.56, 1.1); k.pop(old); dk.pop(od); solids.push(Solid::disc(c.x, c.z, 1.98, 0.0, 3.6, false));
    for (a, d, col) in [(0.408, 86.0, SWEETS[1]), (0.44, 82.6, SWEETS[2])] { // tables, their sunshades folded
        let p = on(a, d, 0.0);
        k.cyl(gloss(0xfff2dc), 0.5, 0.5, p + Vec3::Y * 0.65, p + Vec3::Y * 0.7, 12, true).cyl(FRAME, 0.045, 0.045, p, p + Vec3::Y * 2.7, 6, false)
            .cyl(FRAME, 0.3, 0.26, p, p + Vec3::Y * 0.06, 10, true).cyl(cloth(col), 0.19, 0.05, p + Vec3::Y * 1.25, p + Vec3::Y * 2.65, 7, true);
        solids.push(Solid::disc(p.x, p.z, 0.5, 0.0, 0.7, true));
    }
    // the pier, plank by plank, and all the gear that lies about at its foot
    let mut z = 88.0; while z < r + 24.0 { k.bxr(WOODP.shade(rng.r(0.8, 1.25)), 3.0 + rng.r(-0.1, 0.1), 0.07, 0.27, -20.0 + rng.r(-0.04, 0.04), 0.24, z, 0.0, rng.r(-0.012, 0.012), 0.0); z += 0.3; }
    for x in [-21.1, -18.9] { k.bx(WOODP.shade(0.7), 0.16, 0.22, 25.0, x, 0.1, r + 11.6); }
    for i in 0..7 {
        let z = r + 0.6 + i as f32 * 3.85;
        for x in [-21.55, -18.45] {
            k.cyl(WOODP.shade(0.85), 0.15, 0.13, v3(x, -5.0, z), v3(x, 1.15, z), 7, true);
            if i == 6 { continue; }
            let (a, b) = (v3(x, 1.02, z), v3(x, 1.02, z + 3.85)); let m = (a + b) * 0.5 - Vec3::Y * 0.28; // a rope from post to post
            k.cyl(CRATE, 0.03, 0.03, a, m, 4, false).cyl(CRATE, 0.03, 0.03, m, b, 4, false);
        }
    }
    for z in [r + 8.3, r + 23.7] { lantern(k, lamps, v3(-18.45, 1.1, z), 0.0); }
    for (x, z) in [(-24.4, 85.3), (-25.4, 85.0), (-26.4, 84.6), (-25.0, 84.4), (-15.4, 87.2), (-16.4, 87.0)] { let yaw = rng.r(0.0, 0.5); pot(k, rng, v3(x, 0.0, z), yaw); }
    solids.push(Solid::boxy(-25.4, 84.95, 1.45, 0.36, 0.3, 0.0, 0.42, true)); solids.push(Solid::boxy(-25.0, 84.4, 0.45, 0.32, 0.2, 0.0, 0.42, true));
    solids.push(Solid::boxy(-15.9, 87.1, 0.95, 0.36, 0.1, 0.0, 0.42, true));
    for (x, z, c) in [(-23.4, 83.3, 0x2f6a66), (-13.4, 87.5, 0x3a5a80)] { // nets in a heap, the floats strung out in front
        for (dx, dz, s, h) in [(0.0, 0.0, 0.7, 0.36), (0.55, 0.2, 0.45, 0.24), (-0.5, -0.15, 0.5, 0.2)] { lump(k, rng, netting(c), v3(x + dx, h * 0.4, z + dz), v3(s, h, s * 0.8), 9, false); }
        for i in 0..9 {
            let a = i as f32 * 0.42 - 0.6;
            k.ellipsoid(gloss(if i % 3 == 0 { 0xfff6e4 } else { 0xf59a62 }), v3(0.1, 0.07, 0.07), v3(x + a * 0.6 - 0.5, 0.07, z - 0.75 + (a * 1.9).sin() * 0.16), 6, false);
        }
        solids.push(Solid::disc(x, z, 0.75, 0.0, 0.3, true));
    }
    // a skiff upside down on trestles, freshly painted
    let (p, yaw) = (on(-0.345, 88.7, 0.0), PI / 2.0 - 0.345); let old = k.push(Mat4::from_translation(p + Vec3::Y * 0.98) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(PI));
    hull(k, 4.3, 1.6, 0.66, gloss(0xf7cf5e), gloss(0x86b4ea), CRATE); k.pop(old);
    let old = k.push(Mat4::from_translation(p) * Mat4::from_rotation_y(yaw));
    for z in [-1.2, 1.0] { k.bx(CRATE, 1.5, 0.08, 0.1, 0.0, 0.5, z); for x in [-0.6, 0.6] { k.bx(CRATE, 0.08, 0.5, 0.3, x, 0.25, z); } } k.pop(old);
    solids.push(Solid::boxy(p.x, p.z, 0.74, 2.05, yaw, 0.0, 1.3, true));
}
