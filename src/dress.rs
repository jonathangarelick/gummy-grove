//! What people hang on their walls, stand at their doors and string across the alleys.
use crate::house::*;
use crate::mesh::{mat, Kit, Mat, Vertex};
use crate::tex::*;
use crate::town::{Kind, Town, D4, N, PITCH, QUAY, SQUARE};
use crate::world::{Lamp, Rng, Solid, SQUARE_Y};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

// ───────────────────────── what it is made of ─────────────────────────
const CLAY: Mat = mat(L_FLAT, 0xb8623c, 0.85, 0.0);
const SOIL: Mat = mat(L_SAND, 0x5a4030, 1.0, 0.0);
const TIN: Mat = mat(L_METAL, 0xb4b8bc, 0.45, 0.7);
const GLAZE: Mat = mat(L_FLAT, 0xffffff, 0.16, 0.0);
const BLADE: Mat = mat(L_FLAT, 0x3f6a2a, 0.55, 0.0);
const CRUST: Mat = mat(L_FLAT, 0xd89848, 0.7, 0.0);
/// Floors of red cement, polished by feet.
const CEMENT: Mat = mat(L_CONC, 0xc4583e, 0.5, 0.0);
const SWEETS: [u32; 8] = [0xff3b6b, 0xff8a1f, 0xffd23f, 0x3fd45c, 0x35d6c8, 0x3f8cff, 0x9b4dff, 0xff7ac0];
const GREENS: [u32; 5] = [0x3f6a2a, 0x4f8a34, 0x2f5a30, 0x6f9a3a, 0x3a7a4a];
const BLOOMS: [u32; 6] = [0xff3b6b, 0xff8a1f, 0xffd23f, 0xfff4ec, 0xff7ac0, 0x9b4dff];
/// Plastic, as sold in every shop on the hill.
const PLASTIC: [u32; 6] = [0xf4f0e6, 0xffd23f, 0xe8304a, 0x2f6fc8, 0x35b8a8, 0xff7ac0];
/// Height of one step.
const RISE: f32 = 0.1875;
fn gloss(hex: u32) -> Mat { mat(L_FLAT, hex, 0.28, 0.0) }
fn dice(n: usize, salt: u32) -> Rng { Rng((n as u32).wrapping_mul(0x9e3779b9) ^ salt.wrapping_mul(0x85ebca6b)) }

// ───────────────────────── small shapes ─────────────────────────
// There are thousands of these things in town, so each has to make do with a handful of triangles.
fn point(k: &mut Kit, m: Mat, p: Vec3, n: Vec3) {
    let (q, n) = (k.base.transform_point3(p), k.base.transform_vector3(n).normalize_or_zero());
    k.m.v.push(Vertex { pos: q.to_array(), nrm: n.to_array(), uv: [(p.x + p.z) * m.tile, p.y * m.tile], color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive] });
}
fn tri(k: &mut Kit, m: Mat, a: Vec3, b: Vec3, c: Vec3) { let (at, n) = (k.m.v.len() as u32, (b - a).cross(c - a)); for p in [a, b, c] { point(k, m, p, n); } k.m.i.extend([at, at + 1, at + 2]); }
/// A skin over rows of points, each with the way it faces.
fn skin(k: &mut Kit, m: Mat, rows: u32, cols: u32, p: impl Fn(f32, u32) -> (Vec3, Vec3)) {
    let at = k.m.v.len() as u32; for i in 0..=rows { for j in 0..=cols { let (p, n) = p(i as f32 / rows as f32, j); point(k, m, p, n); } }
    for i in 0..rows { for j in 0..cols { let a = at + i * (cols + 1) + j; let b = a + cols + 1; k.m.i.extend([a, b, b + 1, a, b + 1, a + 1]); } }
}
/// A flat round thing facing +Z.
fn disc(k: &mut Kit, m: Mat, c: Vec3, r: f32, n: u32) {
    let at = k.m.v.len() as u32; for i in 0..n { let a = i as f32 / n as f32 * TAU; point(k, m, c + v3(a.cos(), a.sin(), 0.0) * r, Vec3::Z); }
    for i in 1..n - 1 { k.m.i.extend([at, at + i, at + i + 1]); }
}
/// A small ball of twenty triangles, or fifteen if nobody gets to see it from below.
fn bead(k: &mut Kit, m: Mat, r: Vec3, c: Vec3, whole: bool) {
    let at = k.m.v.len() as u32; let on = |n: i32, y: f32| { let a = n as f32 * PI * 0.2; v3(a.cos() * 0.893, y, a.sin() * 0.893) };
    for i in 0..if whole { 12 } else { 11 } { let d = match i { 0 => Vec3::Y, 11 => -Vec3::Y, 1..=5 => on(i * 2, 0.45), _ => on(i * 2 - 9, -0.45) }; point(k, m, c + d * r, d / r); }
    for j in 0..5 { let (a, b) = (at + 1 + j, at + 1 + (j + 1) % 5); let (c, d) = (a + 5, b + 5); k.m.i.extend([at, b, a, a, b, c, b, d, c]); if whole { k.m.i.extend([at + 11, c, d]); } }
}
/// The smallest thing that still shines: eight triangles.
fn spark(k: &mut Kit, m: Mat, r: f32, c: Vec3) {
    let at = k.m.v.len() as u32; for d in [Vec3::Y, Vec3::X, Vec3::NEG_Z, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Y] { point(k, m, c + d * r, d); }
    for j in 0..4 { let (a, b) = (at + 1 + j, at + 1 + (j + 1) % 4); k.m.i.extend([at, a, b, at + 5, b, a]); }
}
/// A tyre, a doughnut: a fat ring round `c`.
fn hoop(k: &mut Kit, m: Mat, big: f32, small: f32, c: Vec3, axis: Vec3) {
    let u = axis.any_orthonormal_vector(); let w = axis.cross(u);
    skin(k, m, 10, 5, |t, j| { let (a, b) = (t * TAU, j as f32 / 5.0 * TAU); let e = u * a.cos() + w * a.sin(); let n = e * b.cos() + axis * b.sin(); (c + e * big + n * small, n) });
}
/// A point on a line from a to b that sags by `s` in the middle.
fn sag(a: Vec3, b: Vec3, s: f32, t: f32) -> Vec3 { a.lerp(b, t) - Vec3::Y * (s * 4.0 * t * (1.0 - t)) }
/// A cable in `n` straight pieces, three-sided but open at the top, where only birds would notice.
fn wire(k: &mut Kit, m: Mat, r: f32, a: Vec3, b: Vec3, s: f32, n: u32) {
    let d = (b - a).normalize_or(Vec3::X); let w = d.cross(Vec3::Y).normalize_or(Vec3::X); let u = w.cross(d); let o = [w * -0.87 + u * 0.5, -u, w * 0.87 + u * 0.5];
    skin(k, m, n, 2, |t, j| (sag(a, b, s, t) + o[j as usize] * r, o[j as usize]));
}
/// A ring of the same cable round `c`, reaching out by `u` and `w`.
fn ring(k: &mut Kit, m: Mat, r: f32, c: Vec3, u: Vec3, w: Vec3, n: u32) {
    let ax = u.cross(w).normalize_or(Vec3::Z);
    skin(k, m, n, 2, |t, j| {
        let e = u * (t * TAU).cos() + w * (t * TAU).sin(); let o = match j { 0 => ax * -0.87, 1 => e.normalize_or_zero() * 1.5, _ => ax * 0.87 } - e.normalize_or_zero() * 0.5; (c + e + o * r, o)
    });
}
/// An untidy bundle: one fat cable and `n` thin ones that hang as they please.
fn bundle(k: &mut Kit, rng: &mut Rng, a: Vec3, b: Vec3, n: u32, s: f32) {
    let seg = ((a.distance(b) / 2.1) as u32).clamp(3, 6); wire(k, WIRE, rng.r(0.022, 0.034), a, b, s, seg);
    for _ in 0..n {
        let (p, q) = (v3(rng.r(-0.07, 0.07), rng.r(-0.16, 0.08), rng.r(-0.07, 0.07)), v3(rng.r(-0.07, 0.07), rng.r(-0.16, 0.08), rng.r(-0.07, 0.07))); let r = rng.r(0.009, 0.015);
        let s = s * rng.r(0.7, 1.7) + rng.r(0.0, 0.12); wire(k, WIRE, r, a + p, b + q, s, seg);
    }
}
/// Left-over cable in loose turns, hanging from a point.
fn coil(k: &mut Kit, rng: &mut Rng, p: Vec3, r: f32, turns: u32) {
    for _ in 0..turns {
        let (a, h) = (r * rng.r(0.7, 1.0), r * rng.r(1.0, 1.5));
        ring(k, WIRE, 0.012, p + v3(rng.r(-0.05, 0.05), -h, rng.r(-0.03, 0.05)), v3(a, 0.0, rng.r(-0.08, 0.08)), v3(0.0, h, rng.r(-0.06, 0.06)), 8);
    }
}
/// A pipe through a row of points; fat ones have a socket at every bend.
fn pipe(k: &mut Kit, m: Mat, r: f32, p: &[Vec3]) {
    for i in 1..p.len() {
        k.cyl(m, r, r, p[i - 1], p[i], if r > 0.03 { 5 } else { 3 }, false);
        if r > 0.03 && i + 1 < p.len() { let d = (p[i] - p[i - 1]).normalize_or_zero(); k.cyl(m, r * 1.4, r * 1.4, p[i] - d * 0.07, p[i] + d * r, 4, false); }
    }
}

/// A leaf from `a` along `d`, `w` wide, its tip hanging down by `droop`.
fn leaf(k: &mut Kit, m: Mat, a: Vec3, d: Vec3, w: f32, droop: f32) {
    let s = d.cross(Vec3::Y).normalize_or(Vec3::X) * (w * 0.5); let h = a + d * 0.55; k.quad(m, a, h + s, a + d - Vec3::Y * droop, h - s);
}
/// Something green in something round: `r` is the pot, `h` how far it grows.
fn plant(k: &mut Kit, rng: &mut Rng, r: f32, h: f32) {
    let pot = rng.pick(&[CLAY, CLAY, CLAY, gloss(0x2f6fb0), TIN, gloss(0xf4f0e6), gloss(0xd94f7a), gloss(0xffd23f)]); let ph = r * rng.r(1.4, 1.9);
    let p = |n: i32| { let a = n as f32 * TAU / 5.0; v3(a.cos() * r * 1.1, ph - r * 0.1, -a.sin() * r * 1.1) };
    k.cyl(pot, r * 0.72, r, Vec3::ZERO, v3(0.0, ph, 0.0), 6, false).cyl(pot, r * 1.14, r * 1.14, v3(0.0, ph - r * 0.3, 0.0), v3(0.0, ph, 0.0), 6, false).quad(SOIL, p(0), p(1), p(2), p(3));
    tri(k, SOIL, p(0), p(3), p(4));
    green(k, rng, v3(0.0, ph - r * 0.1, 0.0), r * 0.5, h);
}
fn green(k: &mut Kit, rng: &mut Rng, p: Vec3, r: f32, h: f32) {
    let m = BLADE.tint(rng.pick(&GREENS)); let spin = rng.r(0.0, TAU); let dir = |a: f32, up: f32| v3(a.cos(), up, a.sin()).normalize();
    match rng.below(4) {
        0 => for i in 0..9 { let a = spin + i as f32 * 2.4; let l = h * rng.r(0.7, 1.15); leaf(k, m.shade(rng.r(0.8, 1.25)), p + dir(a, 0.0) * r * 0.5, dir(a, 4.5) * l, 0.075, 0.0); } // swords
        1 => for i in 0..14 {
            let a = spin + i as f32 * 2.4; let up = 0.2 + (i % 3) as f32 * 0.8;
            leaf(k, m.shade(rng.r(0.75, 1.3)), p + v3(0.0, h * 0.2 * (i % 3) as f32, 0.0), dir(a, up) * h * rng.r(0.5, 0.75), h * 0.3, h * 0.12);
        }
        2 => {
            let c = gloss(rng.pick(&BLOOMS));
            for i in 0..9 {
                let a = spin + i as f32 * 2.4; let d = dir(a, 1.6) * h * rng.r(0.6, 0.95); leaf(k, m.shade(rng.r(0.8, 1.2)), p, dir(a, 0.7) * h * 0.6, h * 0.24, 0.05); if i > 5 { continue; }
                let q = p + d; k.cyl(m, 0.011, 0.008, p, q, 3, false); let e = dir(a, 2.0) * 0.035;
                let (s, t) = (e.any_orthonormal_vector() * 0.055, e.normalize().cross(e.any_orthonormal_vector()) * 0.055);
                k.quad(c, q - s - t + e, q + s - t + e * 0.4, q + s + t + e, q - s + t + e * 0.4);
                k.quad(c.shade(0.85), q - s * 1.35 + e, q - t * 1.35 + e * 0.3, q + s * 1.35 + e, q + t * 1.35 + e * 0.3);
            }
        }
        _ => for i in 0..7 {
            let a = spin + i as f32 * TAU / 7.0; let d = dir(a, 1.3) * h * rng.r(0.6, 0.8); let q = p + d; let s = v3(-a.sin(), 0.0, a.cos()) * 0.055; let m = m.shade(rng.r(0.85, 1.2));
            k.quad(m, p - s * 0.4, p + s * 0.4, q + s, q - s); k.quad(m, q - s, q + s, q + v3(a.cos(), -0.5, a.sin()) * h * 0.5, q + v3(a.cos(), -0.5, a.sin()) * h * 0.5);
        }
    }
}
/// A gummy bear made of sweet stuff, `h` tall, looking along +Z.
fn gummy(k: &mut Kit, hex: u32, h: f32) {
    let m = mat(L_FLAT, hex, 0.12, 0.0).glow(0.05); k.ellipsoid(m, v3(0.2, 0.25, 0.17) * h, v3(0.0, 0.36, 0.0) * h, 7, false).ellipsoid(m, v3(0.18, 0.16, 0.15) * h, v3(0.0, 0.72, 0.01) * h, 7, false);
    let mut e = |x: f32, y: f32, z: f32, a: f32, b: f32, c: f32| bead(k, m, v3(a, b, c) * h, v3(x, y, z) * h, true);
    e(0.0, 0.69, 0.15, 0.075, 0.055, 0.06); for s in [-1.0, 1.0] { e(s * 0.13, 0.88, 0.0, 0.065, 0.065, 0.04); e(s * 0.2, 0.46, 0.07, 0.07, 0.07, 0.12); e(s * 0.11, 0.12, 0.06, 0.085, 0.12, 0.1); }
}
/// A sweet in its wrapper, lying along X.
fn sweet(k: &mut Kit, m: Mat, r: f32) {
    k.ellipsoid(m, v3(r * 1.25, r, r), Vec3::ZERO, 8, false); for s in [-1.0, 1.0] { k.cyl(m, r * 0.2, r * 0.75, v3(s * r * 1.15, 0.0, 0.0), v3(s * r * 1.95, 0.0, 0.0), 7, false); }
}
/// A lollipop on its stick, `h` tall.
fn lolly(k: &mut Kit, hex: u32, p: Vec3, h: f32, r: f32) {
    let q = p + Vec3::Y * h; k.cyl(gloss(0xf4f0e6), r * 0.1, r * 0.1, p, q, 3, false); disc(k, gloss(hex), q + v3(0.0, 0.0, r * 0.3), r, 8);
    disc(k, gloss(0xfff6ea), q + v3(0.0, 0.0, r * 0.32), r * 0.5, 6); k.cyl(gloss(hex), r, r, q - Vec3::Z * r * 0.3, q + Vec3::Z * r * 0.3, 8, false);
}
/// A round stick with stripes winding up it, like a candy cane.
fn twist(k: &mut Kit, c: [Mat; 2], r: f32, y0: f32, y1: f32, band: f32) {
    for s in -2..((y1 - y0) / band) as i32 + 1 {
        skin(k, c[s.rem_euclid(2) as usize], 1, 7, |t, j| {
            let a = j as f32 / 7.0; let e = v3((a * TAU).sin(), 0.0, (a * TAU).cos()); (e * r + Vec3::Y * (y0 + (s as f32 + t + a * 2.0) * band).clamp(y0, y1), e)
        });
    }
}
/// A lamp post made of candy cane, leaning out over +Z. Returns the bulb.
fn cane(k: &mut Kit, h: f32) -> Vec3 {
    let c = [gloss(0xf8f4ee), gloss(0xe8203c)]; let (r, b) = (0.075, 0.36);
    k.cyl(CONC, 0.2, 0.16, Vec3::ZERO, v3(0.0, 0.14, 0.0), 8, true); twist(k, c, r, 0.1, h - b, 0.21);
    let p = |i: i32| { let a = PI - i as f32 / 8.0 * PI * 1.08; v3(0.0, h - b + a.sin() * b, b + a.cos() * b) }; for i in 0..8 { k.cyl(c[(i % 2) as usize], r, r, p(i), p(i + 1), 7, i == 7); }
    let q = p(8); k.cyl(BARS, 0.01, 0.01, q, q - Vec3::Y * 0.16, 3, false).cyl(gloss(0xe8203c), 0.17, 0.04, q - Vec3::Y * 0.24, q - Vec3::Y * 0.14, 8, false);
    bead(k, LAMP, v3(0.1, 0.12, 0.1), q - Vec3::Y * 0.28, true); q - Vec3::Y * 0.42
}
/// Three kinds of lamp on a wall: a plain bracket, a bulb on a bent pipe, or one under an enamel hat. Returns the bulb.
fn lantern(k: &mut Kit, rng: &mut Rng, x: f32, y: f32) -> Vec3 {
    match rng.below(5) {
        0 => wall_lamp(k, x, y),
        1 => {
            pipe(k, BARS, 0.014, &[v3(x, y - 0.12, 0.0), v3(x, y - 0.12, 0.2), v3(x, y + 0.02, 0.2)]); k.cyl(TIN, 0.03, 0.03, v3(x, y, 0.2), v3(x, y + 0.05, 0.2), 5, false);
            bead(k, LAMP, v3(0.055, 0.07, 0.055), v3(x, y + 0.1, 0.2), true); k.base.transform_point3(v3(x, y + 0.05, 0.42))
        }
        _ => {
            let hat = gloss(rng.pick(&[0x2f7a5a, 0x2f7a5a, 0xf0ead8, 0xc83c3c, 0x2f5fa0])); let q = v3(x, y, 0.46);
            pipe(k, BARS, 0.015, &[v3(x, y - 0.06, 0.0), v3(x, y + 0.2, 0.1), v3(x, y + 0.26, 0.3), v3(x, y + 0.15, 0.46)]);
            k.cyl(hat, 0.2, 0.05, q, q + v3(0.0, 0.13, 0.0), 8, false).cyl(hat, 0.05, 0.04, q + v3(0.0, 0.13, 0.0), q + v3(0.0, 0.2, 0.0), 5, false);
            bead(k, LAMP, v3(0.06, 0.07, 0.06), q + v3(0.0, 0.01, 0.0), true); k.base.transform_point3(q - v3(0.0, 0.15, 0.0))
        }
    }
}

// ───────────────────────── what stands about ─────────────────────────
fn bottle(k: &mut Kit, hex: u32) {
    let m = mat(L_METAL, hex, 0.45, 0.3);
    k.cyl(m, 0.17, 0.18, Vec3::ZERO, v3(0.0, 0.38, 0.0), 8, false).ellipsoid(m, v3(0.18, 0.1, 0.18), v3(0.0, 0.38, 0.0), 8, true)
        .cyl(m, 0.1, 0.1, v3(0.0, 0.45, 0.0), v3(0.0, 0.56, 0.0), 6, false).cyl(TIN, 0.03, 0.03, v3(0.0, 0.46, 0.0), v3(0.0, 0.55, 0.0), 4, true);
}
fn bucket(k: &mut Kit, hex: u32) {
    let m = gloss(hex);
    k.cyl(m, 0.1, 0.14, Vec3::ZERO, v3(0.0, 0.26, 0.0), 8, false).cyl(m, 0.155, 0.15, v3(0.0, 0.235, 0.0), v3(0.0, 0.26, 0.0), 8, false)
        .cyl(GLASS, 0.13, 0.0, v3(0.0, 0.19, 0.0), v3(0.0, 0.191, 0.0), 8, false);
    ring(k, TIN, 0.006, v3(0.0, 0.25, 0.0), v3(0.14, 0.0, 0.0), v3(0.0, 0.06, 0.13), 7);
}
/// A broom leaning against the wall behind it.
fn broom(k: &mut Kit, hex: u32) {
    k.cyl(WOODP, 0.013, 0.013, v3(0.0, 0.2, 0.26), v3(0.04, 1.35, 0.03), 4, true).bxr(gloss(hex), 0.3, 0.05, 0.06, 0.0, 0.19, 0.265, -0.2, 0.0, 0.0)
        .bxr(mat(L_SAND, 0xd8b860, 0.9, 0.0), 0.31, 0.16, 0.05, 0.0, 0.09, 0.28, -0.2, 0.0, 0.0);
}
/// The plastic chair that is found outside every bar in the world.
fn chair(k: &mut Kit, hex: u32) {
    let m = gloss(hex); for (x, z) in [(-0.19, -0.18), (0.19, -0.18), (-0.2, 0.2), (0.2, 0.2)] { k.cyl(m, 0.018, 0.03, v3(x * 1.12, 0.0, z * 1.12), v3(x, 0.42, z), 3, false); }
    k.bx(m, 0.44, 0.03, 0.43, 0.0, 0.43, 0.0);
    for i in 0..4 { let old = k.push(Mat4::from_translation(v3((i as f32 - 1.5) * 0.105, 0.64, -0.235)) * Mat4::from_rotation_x(-0.16)); k.rect_xy(m, -0.038, 0.038, -0.19, 0.19, 0.0); k.pop(old); }
    k.bxr(m, 0.45, 0.08, 0.02, 0.0, 0.84, -0.27, -0.16, 0.0, 0.0);
    for s in [-0.225, 0.225] { k.bx(m, 0.045, 0.025, 0.42, s, 0.64, -0.02).cyl(m, 0.026, 0.026, v3(s, 0.44, 0.17), v3(s, 0.63, 0.17), 3, false); }
}
/// A plastic table, laid for two: glasses, and something sweet to pass the time.
fn table(k: &mut Kit, rng: &mut Rng, hex: u32) {
    let m = gloss(hex); k.bx(m, 0.72, 0.05, 0.72, 0.0, 0.71, 0.0);
    for (x, z) in [(-0.27, -0.27), (0.27, -0.27), (-0.27, 0.27), (0.27, 0.27)] { k.cyl(m, 0.02, 0.026, v3(x * 1.15, 0.0, z * 1.15), v3(x, 0.69, z), 4, false); }
    let y = 0.736; for _ in 0..3 { let p = v3(rng.r(-0.26, 0.26), y, rng.r(-0.26, 0.26)); k.cyl(gloss(rng.pick(&SWEETS)), 0.028, 0.034, p, p + Vec3::Y * 0.1, 6, false); }
    let b = v3(rng.r(-0.1, 0.1), y, rng.r(-0.1, 0.1)); k.cyl(gloss(0xf4f0e6), 0.05, 0.1, b, b + Vec3::Y * 0.05, 8, false);
    for i in 0..5 { let a = i as f32 * 2.4; spark(k, gloss(SWEETS[i * 3 % 8]), 0.035, b + v3(a.cos() * 0.045, 0.055, a.sin() * 0.045)); }
}
fn bicycle(k: &mut Kit, hex: u32) {
    let (m, r) = (gloss(hex), 0.32); let old = k.push(Mat4::from_rotation_x(-0.17));
    for x in [-0.52, 0.52] {
        let c = v3(x, r + 0.02, 0.0); ring(k, TIRE, 0.022, c, Vec3::X * r, Vec3::Y * r, 16); ring(k, TIN, 0.009, c, Vec3::X * r * 0.91, Vec3::Y * r * 0.91, 12);
        for i in 0..5 { let a = i as f32 / 5.0 * PI; let d = v3(a.cos(), a.sin(), 0.0) * r * 0.9; k.cyl(TIN, 0.004, 0.004, c - d, c + d, 3, false); }
    }
    let (bb, seat, head, rear, front) = (v3(-0.06, 0.3, 0.0), v3(-0.2, 0.78, 0.0), v3(0.36, 0.76, 0.0), v3(-0.52, 0.34, 0.0), v3(0.52, 0.34, 0.0));
    for (a, b) in [(bb, seat), (bb, head - Vec3::Y * 0.08), (seat - Vec3::Y * 0.06, head), (rear, bb), (rear, seat - Vec3::Y * 0.05),
        (front, head + v3(-0.03, 0.1, 0.0))] { k.cyl(m, 0.018, 0.018, a, b, 5, false); }
    k.bx(TIRE, 0.24, 0.05, 0.13, -0.22, 0.84, 0.0).cyl(TIN, 0.012, 0.012, v3(0.3, 0.92, -0.27), v3(0.3, 0.92, 0.27), 4, true).cyl(TIN, 0.012, 0.012, v3(0.33, 0.86, 0.0), v3(0.3, 0.92, 0.0), 4, false);
    for s in [-0.24, 0.24] { k.cyl(TIRE, 0.018, 0.018, v3(0.3, 0.92, s), v3(0.29, 0.92, s * 1.35), 5, true); }
    ring(k, GREY, 0.009, bb, Vec3::X * 0.09, Vec3::Y * 0.09, 8); k.bx(TIRE, 0.1, 0.02, 0.09, -0.06, 0.2, 0.1); // and a crate to carry things in
    for (z, x, w, d) in [(-0.13, 0.52, 0.3, 0.012), (0.13, 0.52, 0.3, 0.012), (0.0, 0.37, 0.012, 0.26), (0.0, 0.67, 0.012, 0.26)] { k.bx(CRATE, w, 0.18, d, x, 0.84, z); } k.pop(old);
}
/// A slatted crate of fruit, or of the next best thing.
fn fruit(k: &mut Kit, rng: &mut Rng, w: f32, d: f32, h: f32) {
    let m = CRATE.shade(rng.r(0.75, 1.05)); let (x, z) = (w * 0.5, d * 0.5); for y in [0.28, 0.76] { k.bx(m, w, h * 0.36, 0.016, 0.0, h * y, z); } let p = |a: f32, y: f32, b: f32| v3(a * x, y, b * z);
    for (a, b, c, e) in [(1.0, 1.0, 1.0, -1.0), (1.0, -1.0, -1.0, -1.0), (-1.0, -1.0, -1.0, 1.0)] { k.quad(m.shade(0.9), p(a, 0.0, b), p(c, 0.0, e), p(c, h * 0.94, e), p(a, h * 0.94, b)); }
    let kind = rng.below(7); let m = gloss([0xff8a1f, 0x7ac23a, 0xe8283c, 0xffd23f, 0xff5fa8, 0x8a3fc8, 0x35d6c8][kind]);
    k.quad(m.shade(0.55), p(-1.0, h * 0.72, 1.0), p(1.0, h * 0.72, 1.0), p(1.0, h * 0.72, -1.0), p(-1.0, h * 0.72, -1.0)); let (nx, nz) = ((w / 0.14) as i32, (d / 0.14) as i32);
    for a in 0..nx {
        for b in 0..nz {
            let c = v3(((a as f32 + 0.5) / nx as f32 - 0.5) * w * 0.94, h * 0.86 + rng.r(-0.02, 0.03), ((b as f32 + 0.5) / nz as f32 - 0.5) * d * 0.92);
            let r = if kind == 3 { v3(0.045, 0.045, 0.09) } else { Vec3::splat(rng.r(0.066, 0.078)) }; bead(k, m.shade(rng.r(0.85, 1.12)), r, c, false);
        }
    }
}
/// An open sack of sugar.
fn sack(k: &mut Kit, rng: &mut Rng) {
    let m = cloth(rng.pick(&[0xe8dcc0, 0xd8c49a, 0xf0e8d8])); let h = rng.r(0.36, 0.5);
    k.ellipsoid(m, v3(0.23, h * 0.62, 0.2), v3(0.0, h * 0.48, 0.0), 9, false).cyl(m.shade(0.93), 0.21, 0.225, v3(0.0, h - 0.08, 0.0), v3(0.0, h, 0.0), 9, false)
        .ellipsoid(mat(L_SAND, rng.pick(&[0xffffff, 0xffffff, 0xffc4dc, 0xd89a5a]), 0.9, 0.0), v3(0.2, 0.1, 0.2), v3(0.0, h - 0.03, 0.0), 9, true);
}
fn jar(k: &mut Kit, rng: &mut Rng, p: Vec3, r: f32, h: f32) {
    let c = gloss(rng.pick(&SWEETS)).shade(rng.r(0.85, 1.1)); let (a, b) = (p + Vec3::Y * h * rng.r(0.6, 0.85), p + Vec3::Y * h);
    k.cyl(c, r, r, p, a, 7, false).cyl(mat(L_FLAT, 0xc8d8d8, 0.06, 0.0), r, r * 0.85, a, b, 7, false)
        .cyl(gloss(rng.pick(&[0xf4f0e6, 0xe8203c, 0x2f5fa0])), r * 0.98, r * 0.9, b, b + Vec3::Y * 0.04, 7, true);
}
/// A tall glass of gumballs.
fn gumballs(k: &mut Kit, rng: &mut Rng, p: Vec3, r: f32, rows: i32) {
    let b = r * 0.42; k.cyl(gloss(0xe8203c), r * 1.15, r * 1.0, p - Vec3::Y * 0.1, p + Vec3::Y * 0.02, 8, false);
    for y in 0..rows {
        for i in 0..5 {
            let a = i as f32 / 5.0 * TAU + y as f32 * 0.63; bead(k, gloss(rng.pick(&SWEETS)), Vec3::splat(b), p + v3(a.cos() * r * 0.62, 0.02 + b * (1.0 + 1.7 * y as f32), a.sin() * r * 0.62), false);
        }
    }
    let q = p + Vec3::Y * (0.03 + b * 1.75 * rows as f32); k.cyl(gloss(0xe8203c), r * 1.08, r * 0.7, q, q + Vec3::Y * r * 0.4, 8, true);
    bead(k, gloss(0xffd23f), Vec3::splat(r * 0.24), q + Vec3::Y * r * 0.55, true);
}
/// A plastic crate with the necks of its bottles sticking out.
fn pops(k: &mut Kit, rng: &mut Rng, y: f32, full: bool) {
    let c = rng.pick(&[0xe8304a, 0xffd23f, 0x2f8f6a, 0x2f6fc8]); k.bx(gloss(c), 0.4, 0.27, 0.3, 0.0, y + 0.135, 0.0).bx(gloss(c).shade(0.5), 0.41, 0.05, 0.16, 0.0, y + 0.2, 0.0); if !full { return; }
    let m = gloss(rng.pick(&[0x4a7a3a, 0xc86a2a, 0xe85a9a, 0x35b8a8]));
    for i in 0..6 { let p = v3((i % 3) as f32 * 0.115 - 0.115, y + 0.27, (i / 3) as f32 * 0.12 - 0.06); k.cyl(m, 0.034, 0.014, p, p + Vec3::Y * 0.1, 5, false); }
}
fn stool(k: &mut Kit, hex: u32, x: f32, z: f32) {
    let q = v3(x, 0.72, z);
    k.cyl(gloss(hex), 0.17, 0.17, q - Vec3::Y * 0.07, q, 9, true).cyl(TIN, 0.022, 0.022, v3(x, 0.0, z), q, 5, false).cyl(TIN, 0.17, 0.03, v3(x, 0.0, z), v3(x, 0.05, z), 8, false);
    ring(k, TIN, 0.012, v3(x, 0.26, z), Vec3::X * 0.13, Vec3::Z * 0.13, 8);
}
/// A games machine: the bears always win.
fn arcade(k: &mut Kit, hex: u32) {
    let m = gloss(hex); let side = [(0.0, 0.0), (0.5, 0.0), (0.5, 0.86), (0.36, 1.02), (0.3, 1.46), (0.44, 1.56), (0.42, 1.74), (0.0, 1.74)]; // profile, from the wall outwards
    for i in 1..7 {
        let (a, b) = (side[i], side[i + 1]);
        k.quad(if i == 5 { gloss(0xffd23f).glow(0.2) } else if i == 3 { gloss(0x241a38) } else { m }, v3(-0.3, a.1, a.0), v3(0.3, a.1, a.0), v3(0.3, b.1, b.0), v3(-0.3, b.1, b.0));
    }
    for s in [-1.0, 1.0] {
        let p = |i: usize| v3(s * 0.3, side[i].1, side[i].0); let m = gloss(0x241a38); k.quad(m, p(0), p(1), p(2), p(7)); k.quad(m, p(2), p(3), p(4), p(7)); k.quad(m, p(4), p(5), p(6), p(7));
    }
    let old = k.push(Mat4::from_translation(v3(0.0, 1.06, 0.362)) * Mat4::from_rotation_x(-0.135)); k.rect_xy(gloss(0x3fa0ff).glow(0.16), -0.24, 0.24, 0.0, 0.36, 0.0);
    for (c, x, y, r) in [(0xe8203c, 0.0, 0.14, 0.09), (0xe8203c, 0.0, 0.25, 0.07), (0xe8203c, -0.055, 0.31, 0.03), (0xe8203c, 0.055, 0.31, 0.03), (0xffd23f, -0.17, 0.06, 0.025),
        (0xffd23f, 0.17, 0.06, 0.025), (0xffd23f, 0.17, 0.16, 0.025)] {
        disc(k, gloss(c).glow(0.16), v3(x, y, 0.004 + r * 0.02), r, 8);
    }
    k.pop(old);
    k.cyl(TIN, 0.01, 0.01, v3(-0.12, 0.92, 0.43), v3(-0.12, 1.04, 0.46), 3, false); bead(k, gloss(0xe8203c), Vec3::splat(0.03), v3(-0.12, 1.05, 0.462), true);
    for x in [0.06, 0.16] { bead(k, gloss(0xffd23f), v3(0.03, 0.02, 0.03), v3(x, 0.955, 0.43), false); }
}
/// A roof over a doorway, `w` wide and `d` deep, falling by `f`: striped cloth, or whatever sheets of iron there were.
fn awning(k: &mut Kit, rng: &mut Rng, w: f32, d: f32, f: f32, iron: bool) {
    if iron {
        let n = (w / 0.85).ceil() as i32; let a = f.atan2(d); let l = d.hypot(f); let hue = rng.pick(&[0xffffff, 0xffffff, 0x9fc4d8, 0xd89a8a, 0xb8d0a0]);
        for i in 0..n {
            let sw = w / n as f32;
            k.bxr(CORR.tint(hue).shade(rng.r(0.75, 1.05)), sw + 0.06, 0.014, l * rng.r(0.92, 1.06), (i as f32 + 0.5) * sw - w * 0.5, -f * 0.5 + 0.012 * (i % 2) as f32, d * 0.5,
                a + rng.r(-0.02, 0.03), rng.r(-0.03, 0.03), 0.0);
        }
        for s in [-1.0, 1.0] {
            let x = s * (w * 0.5 - 0.08);
            k.cyl(BARS, 0.014, 0.014, v3(x, -f - 0.02, d * 0.94), v3(x, -f - d * 0.5, 0.0), 3, false).cyl(BARS, 0.014, 0.014, v3(x, -0.03, 0.0), v3(x, -f - 0.02, d * 0.96), 3, false);
        }
        return;
    }
    let c = [cloth(rng.pick(&[0xf4efe2, 0xf4efe2, 0xffd23f])), cloth(rng.pick(&[0xe8304a, 0x2f8f6a, 0x2f6fc0, 0xf07a2a, 0xe85a9a, 0x7a4fb8]))]; let n = (w / 0.22).round() as i32 | 1;
    for i in 0..n {
        let (a, b) = ((i as f32 / n as f32 - 0.5) * w, ((i + 1) as f32 / n as f32 - 0.5) * w); let m = c[(i % 2) as usize]; let z = d + 0.01;
        k.quad(m, v3(a, -f, d), v3(b, -f, d), v3(b, 0.0, 0.0), v3(a, 0.0, 0.0)); k.quad(m, v3((a + b) * 0.5, -f - 0.2, z), v3(b, -f - 0.12, z), v3(b, -f, d), v3(a, -f, d));
        tri(k, m, v3(a, -f, d), v3(a, -f - 0.12, z), v3((a + b) * 0.5, -f - 0.2, z));
    }
    for s in [-1.0, 1.0] {
        let x = s * w * 0.5; k.cyl(BARS, 0.013, 0.013, v3(x * 0.98, -f - 0.02, d), v3(x * 0.98, -f - 0.04, 0.0), 3, false); tri(k, c[0], v3(x, -f, 0.02), v3(x, -f, d), v3(x, 0.0, 0.0));
    }
}
/// A bunch of bananas hanging from a point.
fn bananas(k: &mut Kit, p: Vec3) {
    k.cyl(BLADE, 0.022, 0.014, p - Vec3::Y * 0.16, p, 4, false);
    for i in 0..9 {
        let a = i as f32 * 2.4; let e = v3(a.cos(), 0.0, a.sin()); let q = p - Vec3::Y * (0.04 + (i % 3) as f32 * 0.05); let m = q + e * 0.08 - Vec3::Y * 0.05;
        k.cyl(gloss(0xffd23f), 0.015, 0.027, q, m, 3, false).cyl(gloss(0xffd23f), 0.027, 0.008, m, m + e * 0.015 - Vec3::Y * 0.11, 3, false);
    }
}
/// What a shop puts outside, along the wall from -w/2 to w/2 and no further out than 0.6 m, and the boxes one bumps into: x0, x1, z0, z1 and height.
fn show(k: &mut Kit, rng: &mut Rng, kind: usize, w: f32, h: f32) -> Vec<[f32; 5]> {
    let e = w * 0.5; let hue = rng.pick(&PLASTIC); let at = |k: &mut Kit, x: f32, y: f32, z: f32, a: f32| k.push(Mat4::from_translation(v3(x, y, z)) * Mat4::from_rotation_y(a));
    match kind {
        0 | 3 => { // stools at the counter, and pop by the crate or coconuts by the heap
            let s = rng.sign(); for i in 0..2 { stool(k, hue, s * (e - 0.22 - i as f32 * 0.52), 0.36); } let x = -s * (e - 0.3);
            let mut out = vec![[s * (e - 0.22), 0.36], [s * (e - 0.74), 0.36]].into_iter().map(|p| [p[0] - 0.15, p[0] + 0.15, p[1] - 0.15, p[1] + 0.15, 0.72]).collect::<Vec<_>>();
            if kind == 0 { let old = at(k, x, 0.0, 0.26, rng.r(-0.1, 0.1)); for n in 0..3 { pops(k, rng, n as f32 * 0.28, n == 2); } k.pop(old); out.push([x - 0.21, x + 0.21, 0.1, 0.42, 0.84]); }
            else {
                for i in 0..9 {
                    let (r, a) = (i / 5, i as f32 * TAU / if i < 5 { 5.0 } else { 4.0 }); let d = if r == 0 { 0.17 } else { 0.1 };
                    bead(k, gloss(0x7aa83a).shade(rng.r(0.75, 1.1)), Vec3::splat(0.12), v3(x + a.cos() * d, 0.11 + r as f32 * 0.17, 0.3 + a.sin() * d), true);
                }
                let q = v3(x, 0.46, 0.3); bead(k, gloss(0xf4efe2), v3(0.12, 0.1, 0.12), q, true); k.cyl(gloss(0xe8304a), 0.01, 0.01, q, q + v3(0.08, 0.28, 0.03), 4, false);
                out.push([x - 0.23, x + 0.23, 0.07, 0.53, 0.46]);
            }
            out
        }
        1 => {
            let n = (w / 0.52) as i32;
            for (y, z) in [(0.14, 0.42), (0.42, 0.2)] {
                for i in 0..n {
                    let old = k.push(Mat4::from_translation(v3(((i as f32 + 0.5) / n as f32 - 0.5) * w, y, z)) * Mat4::from_rotation_x(0.3)); fruit(k, rng, w / n as f32 - 0.05, 0.3, 0.2); k.pop(old);
                }
                k.bx(WOODP, w - 0.1, y, 0.2, 0.0, y * 0.5, z - 0.04);
            }
            for x in [-0.7, 0.55] { bananas(k, v3(x * e, h - 0.02, 0.12)); } vec![[-e, e, 0.27, 0.6, 0.36], [-e, e, 0.03, 0.38, 0.64]]
        }
        2 => {
            let t = 0.62; k.bx(paint(rng.pick(&PL)), w - 0.1, t, 0.36, 0.0, t * 0.5, 0.24).bx(gloss(0xfff6ea), w, 0.04, 0.44, 0.0, t + 0.02, 0.24); let y = t + 0.04; let s = rng.sign();
            gumballs(k, rng, v3(s * (e - 0.2), y + 0.1, 0.26), 0.15, 4);
            for i in 0..5 { let (x, r) = (-s * (e - 0.16 - i as f32 * 0.24), rng.r(0.085, 0.105)); let hh = rng.r(0.2, 0.3); jar(k, rng, v3(x, y, 0.16 + (i % 2) as f32 * 0.18), r, hh); }
            let c = v3(-s * (e - 1.3).min(e - 0.2) * 0.25, y, 0.34); k.cyl(gloss(hue), 0.05, 0.07, c, c + Vec3::Y * 0.12, 7, false);
            for i in 0..5 { let a = i as f32 * 1.25; lolly(k, SWEETS[(i * 3) % 8], c + v3(a.cos() * 0.03, 0.08, a.sin() * 0.02), rng.r(0.16, 0.34), 0.055); } vec![[-e, e, 0.0, 0.46, t + 0.04]] }
        4 => {
            let r = gloss(0xc8283c); let old = at(k, 0.0, 0.0, 0.3, rng.r(-0.25, 0.25));
            k.cyl(TIN, 0.2, 0.19, Vec3::ZERO, v3(0.0, 0.04, 0.0), 10, true).cyl(TIN, 0.04, 0.04, v3(0.0, 0.04, 0.0), v3(0.0, 0.42, 0.0), 6, false).bx(r, 0.48, 0.12, 0.46, 0.0, 0.48, 0.02)
                .bxr(r, 0.44, 0.56, 0.1, 0.0, 0.84, -0.22, -0.12, 0.0, 0.0).bx(r, 0.28, 0.16, 0.08, 0.0, 1.22, -0.27).bx(TIN, 0.34, 0.03, 0.14, 0.0, 0.14, 0.3);
            for s in [-0.27, 0.27] { k.bx(r, 0.07, 0.06, 0.38, s, 0.68, 0.0).bx(TIN, 0.03, 0.18, 0.04, s, 0.57, 0.12); } k.pop(old);
            vec![[-0.27, 0.27, 0.12, 0.58, 0.66], [-0.24, 0.24, 0.01, 0.13, 1.26]]
        }
        5 => {
            let s = rng.sign(); let mut out = Vec::new(); for i in 0..if w > 2.1 { 2 } else { 1 }
            {
                let x = s * (e - 0.32 - i as f32 * 0.68); let old = at(k, x, 0.0, 0.02, 0.0); arcade(k, SWEETS[(i * 5 + 1 + rng.below(3)) % 8]); k.pop(old);
                out.push([x - 0.3, x + 0.3, 0.0, 0.5, 1.74]);
            } out
        }
        8 => { // a bench hung with keys
            let c = rng.sign() * (e - 0.5); k.bx(WOODP, 0.96, 0.05, 0.4, c, 0.8, 0.27).bx(WOODP.shade(0.7), 0.9, 0.5, 0.03, c, 0.54, 0.43).bx(gloss(0x2f8f6a), 0.26, 0.16, 0.2, c - 0.2, 0.9, 0.24);
            for x in [-0.44, 0.44] { k.bx(WOODP, 0.05, 0.78, 0.36, c + x, 0.39, 0.27); }
            for s in [-0.05, 0.05] { k.cyl(TIN, 0.07, 0.07, v3(c - 0.2 + s, 1.0, 0.24), v3(c - 0.18 + s, 1.0, 0.24), 8, true); }
            for i in 0..24 {
                let (x, y) = (c + (i % 8) as f32 * 0.105 - 0.37 + rng.r(-0.01, 0.01), 0.74 - (i / 8) as f32 * 0.16); let m = mat(L_METAL, rng.pick(&[0xf0c040, 0xf0c040, 0xd8dce0]), 0.3, 0.6);
                disc(k, m, v3(x, y, 0.45), 0.026, 6); k.rect_xy(m, x - 0.007, x + 0.007, y - 0.095, y, 0.45); k.rect_xy(m, x, x + 0.022, y - 0.09, y - 0.07, 0.45);
            }
            vec![[c - 0.48, c + 0.48, 0.05, 0.47, 0.82]]
        }
        9 => { // two frocks for somebody round, and rolls of cloth
            let mut out = Vec::new();
            for s in [-1.0, 1.0] {
                let (x, c) = (s * (e - 0.3), cloth(rng.pick(&SWEETS))); let p = |y: f32| v3(x, y, 0.32);
                k.cyl(BARS, 0.17, 0.05, p(0.0), p(0.04), 8, false).cyl(BARS, 0.016, 0.016, p(0.0), p(0.7), 4, false).cyl(c, 0.29, 0.13, p(0.5), p(1.02), 9, false)
                    .cyl(c.shade(0.8), 0.3, 0.285, p(0.46), p(0.53), 9, false).ellipsoid(c, v3(0.19, 0.24, 0.16), p(1.16), 8, false);
                let m = cloth(0xe8d8bc); bead(k, m, v3(0.13, 0.12, 0.11), p(1.47), true); for t in [-0.09, 0.09] { bead(k, m, v3(0.045, 0.045, 0.03), p(1.57) + Vec3::X * t, true); }
                out.push([x - 0.18, x + 0.18, 0.14, 0.5, 1.5]);
            }
            k.bx(CRATE, 0.4, 0.3, 0.3, 0.0, 0.15, 0.26);
            for i in 0..6 {
                let p = v3((i % 3) as f32 * 0.11 - 0.11, 0.2, 0.2 + (i / 3) as f32 * 0.12);
                k.cyl(cloth(SWEETS[(i * 3 + 1) % 8]), 0.045, 0.045, p, p + v3(rng.r(-0.08, 0.08), rng.r(0.5, 0.7), rng.r(-0.06, 0.04)), 6, true);
            }
            out.push([-0.2, 0.2, 0.11, 0.41, 0.6]); out
        }
        10 => { // kites under the awning and a crate of tops
            for i in 0..4 {
                let (x, t) = ((i as f32 / 1.5 - 1.0) * (e - 0.28), rng.r(-0.25, 0.25));
                kite(k, rng, Mat4::from_translation(v3(x, h - 0.4 + (i % 2) as f32 * 0.12, 0.3 + i as f32 * 0.04)) * Mat4::from_rotation_z(t) * Mat4::from_scale(Vec3::splat(0.72)));
            }
            let x = rng.sign() * (e - 0.3);
            k.bx(CRATE, 0.5, 0.42, 0.36, x, 0.21, 0.26);
            for i in 0..8 {
                let p = v3(x + (i % 4) as f32 * 0.12 - 0.18, 0.44, 0.17 + (i / 4) as f32 * 0.17); let c = gloss(rng.pick(&SWEETS)); k.cyl(c, 0.008, 0.05, p, p + Vec3::Y * 0.07, 6, false);
                bead(k, c.shade(0.8), v3(0.05, 0.03, 0.05), p + Vec3::Y * 0.07, false);
            }
            vec![[x - 0.25, x + 0.25, 0.08, 0.44, 0.45]]
        }
        6 => { // baskets of bread, and a cake that took all morning
            let s = rng.sign(); let t = 0.6; let c = s * (e - 0.62); k.bx(WOODP, 1.2, 0.04, 0.46, c, t, 0.26);
            for (x, z) in [(-0.55, 0.07), (0.55, 0.07), (-0.55, 0.45), (0.55, 0.45)] { k.bx(WOODP, 0.04, t, 0.04, c + x, t * 0.5, z); } let y = t + 0.02;
            for (i, m) in [0xfff0e0, 0xff9ac0, 0xfff0e0].into_iter().enumerate() {
                let h = i as f32 * 0.09; k.cyl(gloss(m), 0.18 - h * 0.6, 0.18 - h * 0.6, v3(c - 0.36, y + h, 0.26), v3(c - 0.36, y + h + 0.09, 0.26), 10, true);
            }
            bead(k, gloss(0xe8203c), Vec3::splat(0.04), v3(c - 0.36, y + 0.3, 0.26), true);
            for i in 0..8 {
                let a = v3(c + 0.02 + (i % 4) as f32 * 0.15, y + 0.05 + (i / 4) as f32 * 0.06, 0.14 + (i / 4) as f32 * 0.05 + (i % 4 % 2) as f32 * 0.16);
                bead(k, CRUST.shade(rng.r(0.8, 1.15)), v3(0.075, 0.055, 0.115), a, true);
            }
            let b = v3(-s * (e - 0.25), 0.0, 0.3); k.cyl(CRATE, 0.17, 0.23, b, b + Vec3::Y * 0.4, 9, false);
            for i in 0..7 {
                let a = i as f32 * 2.4; let p = b + v3(a.cos() * 0.1, 0.25, a.sin() * 0.1); k.cyl(CRUST.shade(rng.r(0.85, 1.1)), 0.035, 0.02, p, p + v3(a.cos() * 0.09, 0.42, a.sin() * 0.07), 5, true);
            }
            vec![[c - 0.6, c + 0.6, 0.02, 0.5, t + 0.02], [b.x - 0.21, b.x + 0.21, 0.09, 0.51, 0.45]]
        }
        _ => { // tyres, and one that came from the bakery
            let s = rng.sign(); let (a, b) = (s * (e - 0.3), -s * (e - 0.3));
            for (x, n) in [(a, 3), (b, 2)] { for i in 0..n { let r = rng.r(-0.03, 0.03); hoop(k, TIRE.shade(rng.r(0.9, 1.3)), 0.22, 0.085, v3(x + r, 0.085 + i as f32 * 0.165, 0.31), Vec3::Y); } }
            let q = v3(b, 0.085 + 2.0 * 0.165, 0.31); hoop(k, CRUST, 0.22, 0.085, q, Vec3::Y); hoop(k, gloss(0xff7ac0), 0.22, 0.075, q + Vec3::Y * 0.028, Vec3::Y);
            for i in 0..12 {
                let t = i as f32 * 2.4; let r = 0.18 + (i % 3) as f32 * 0.04; let p = q + v3(t.cos() * r, 0.1, t.sin() * r); let d = v3((t * 3.0).cos(), 0.0, (t * 3.0).sin()) * 0.018;
                k.quad(gloss(SWEETS[i % 8]), p - d, p - d + Vec3::Y * 0.012, p + d + Vec3::Y * 0.012, p + d);
            }
            vec![[a - 0.27, a + 0.27, 0.04, 0.58, 0.5], [b - 0.27, b + 0.27, 0.04, 0.58, 0.5]]
        }
    }
}
/// An air conditioner on its brackets.
fn cooler(k: &mut Kit, rng: &mut Rng) {
    let m = PVC.shade(rng.r(0.8, 1.05)); k.bx(m, 0.78, 0.52, 0.28, 0.0, 0.0, 0.22); disc(k, BARS, v3(-0.13, 0.0, 0.363), 0.2, 12);
    for i in 0..3 {
        let old = k.push(Mat4::from_translation(v3(-0.13, 0.0, 0.367)) * Mat4::from_rotation_z(i as f32 * PI / 3.0 + 0.3)); k.rect_xy(m, -0.2, 0.2, -0.01, 0.01, i as f32 * 0.001); k.pop(old);
    }
    disc(k, m, v3(-0.13, 0.0, 0.372), 0.055, 6);
    for i in 0..4 { k.rect_xy(BARS, 0.14, 0.34, -0.17 + i as f32 * 0.1, -0.13 + i as f32 * 0.1, 0.362); }
    for x in [-0.28, 0.28] { k.cyl(BARS, 0.022, 0.022, v3(x, -0.28, 0.0), v3(x, -0.28, 0.42), 3, false).cyl(BARS, 0.015, 0.015, v3(x, -0.5, 0.01), v3(x, -0.29, 0.38), 3, false); }
    pipe(k, PVC, 0.013, &[v3(0.33, -0.2, 0.1), v3(0.33, -0.42, 0.06), v3(0.3, -0.62, 0.04)]); wire(k, WIRE, 0.011, v3(0.36, 0.1, 0.1), v3(0.5, 0.42, 0.0), 0.1, 3);
}
/// The strokes a sign painter needs for a letter or a digit, over the nine points of a square (0 bottom left, 8 top right).
fn strokes(c: u8) -> &'static [u8] {
    match c {
        b'A' => b"0682 35", b'B' => b"0674510 34", b'C' => b"8602", b'D' => b"067510", b'E' => b"8602 34", b'F' => b"860 34", b'G' => b"860254", b'H' => b"06 28 35",
        b'I' => b"71", b'J' => b"8203", b'L' => b"602", b'M' => b"06482", b'N' => b"0628", b'P' => b"06853", b'Q' => b"06820 42", b'R' => b"06853 42", b'S' | b'5' => b"863520",
        b'T' => b"68 71", b'U' => b"6028", b'V' => b"618", b'1' => b"371 02", b'2' => b"685302", b'3' => b"6853 520", b'4' => b"635 82", b'6' => b"860253", b'7' => b"681",
        b'8' => b"02860 35", b'9' => b"53682 20", b' ' => b"", _ => b"02860",
    }
}
/// Capitals or numbers painted with a flat brush, `h` high and centred on x.
fn write(k: &mut Kit, m: Mat, s: &str, x: f32, y: f32, z: f32, h: f32) {
    let w = h * 0.5; let x = x - s.len() as f32 * w * 0.75 + w * 0.25;
    for (i, c) in s.bytes().enumerate() { for st in strokes(c).split(|&b| b == b' ') { for e in st.windows(2) {
        let p = |b: u8| { let b = (b - b'0') as f32; v3(x + i as f32 * w * 1.5 + (b % 3.0) * 0.5 * w, y + (b / 3.0).floor() * 0.5 * h, z) }; let (a, b) = (p(e[0]), p(e[1]));
        let d = (b - a).normalize_or_zero() * h * 0.07; let s = v3(-d.y, d.x, 0.0);
        k.quad(m, a - d - s, b + d - s, b + d + s, a - d + s);
    } } }
}
/// A washing line from a to b with whatever was in the basket.
fn washing(k: &mut Kit, rng: &mut Rng, a: Vec3, b: Vec3, s: f32) {
    let l = a.distance(b); wire(k, mat(L_FLAT, 0xd8d4c8, 0.8, 0.0), 0.007, a, b, s, 5); let d = (b - a).normalize_or_zero(); let n = v3(d.z, 0.0, -d.x).normalize_or_zero();
    let mut t = rng.r(0.15, 0.4);
    loop {
        let kind = rng.below(8); let w = [0.5, 0.52, 0.42, 1.05, 0.6, 0.5, 0.28, 0.46][kind]; if t + w > l - 0.15 { break; }
        let p = sag(a, b, s, (t + w * 0.5) / l); let f = rng.r(-0.1, 0.1); let (c, e) = (cloth(rng.pick(&PL)), cloth(rng.pick(&SWEETS)));
        let q = |x: f32, y: f32| p + d * x + Vec3::Y * y + n * (f * (y / 0.6).powi(2)); let mut piece = |m: Mat, v: [(f32, f32); 4]| k.quad4(m, v.map(|v| q(v.0, v.1)), v.map(|v| v2(v.0, v.1)));
        match kind {
            0 | 1 | 5 => { // a shirt; the football team plays in stripes
                let h = 0.58; let x = w * 0.36;
                if kind == 5 {
                    for i in 0..5 {
                        let (u, v) = ((i as f32 / 2.5 - 1.0) * x, ((i + 1) as f32 / 2.5 - 1.0) * x); piece(if i % 2 == 0 { e } else { cloth(0xf4efe2) }, [(u, -h), (v, -h), (v, 0.0), (u, 0.0)]);
                    }
                } else { piece(c, [(-x, -h), (x, -h), (x, 0.0), (-x, 0.0)]); }
                let m = if kind == 0 { c } else { e }; for s in [-1.0, 1.0] { piece(m, [(s * x, -0.21), (s * (x + 0.17), -0.27), (s * (x + 0.22), -0.12), (s * x, 0.0)]); }
            }
            // trousers
            2 => {
                piece(c, [(-0.2, -0.24), (0.2, -0.24), (0.18, 0.0), (-0.18, 0.0)]); let h = -rng.r(0.5, 0.85);
                for s in [-1.0, 1.0] { piece(c, [(s * 0.02, -0.24), (s * 0.045, h), (s * 0.21, h), (s * 0.2, -0.24)]); }
            }
            // a sheet
            3 => {
                let h = rng.r(0.75, 0.95);
                for i in 0..6 { let (u, v) = ((i as f32 / 6.0 - 0.5) * w, ((i + 1) as f32 / 6.0 - 0.5) * w); piece(if i % 2 == 0 { c } else { c.shade(0.9) }, [(u, -h), (v, -h), (v, 0.0), (u, 0.0)]); }
            }
            4 => for (y, z, m) in [(-0.5, -0.42, e), (-0.42, -0.34, cloth(0xf4efe2)), (-0.34, 0.0, e)] { piece(m, [(-0.28, y), (0.28, y), (0.28, z), (-0.28, z)]); }, // a towel
            6 => for s in [-0.07, 0.07] { piece(e, [(s - 0.045, -0.3), (s + 0.075, -0.3), (s + 0.045, 0.0), (s - 0.045, 0.0)]); }, // socks
            _ => { // a sleep suit, with ears
                piece(e, [(-0.17, -0.42), (0.17, -0.42), (0.17, 0.0), (-0.17, 0.0)]); piece(e, [(-0.12, 0.0), (0.12, 0.0), (0.1, 0.2), (-0.1, 0.2)]);
                for s in [-1.0, 1.0] {
                    piece(e, [(s * 0.05, 0.18), (s * 0.13, 0.17), (s * 0.13, 0.26), (s * 0.06, 0.27)]); piece(e, [(s * 0.17, -0.14), (s * 0.31, -0.24), (s * 0.31, -0.12), (s * 0.17, 0.0)]);
                    piece(e, [(s * 0.02, -0.42), (s * 0.03, -0.6), (s * 0.15, -0.6), (s * 0.17, -0.42)]);
                }
            }
        }
        for s in [-0.4, 0.4] {
            let g = q(w * s * 0.8, 0.0) + n * 0.012;
            k.quad(gloss(0xf4d060), g - d * 0.009 - Vec3::Y * 0.03, g + d * 0.009 - Vec3::Y * 0.03, g + d * 0.009 + Vec3::Y * 0.025, g - d * 0.009 + Vec3::Y * 0.025);
        }
        t += w + rng.r(0.04, 0.28);
    }
}
/// What hangs on a string over a street.
#[derive(Clone, Copy, PartialEq)]
enum Trim { Flags, Bulbs, Ribbons }
fn garland(k: &mut Kit, rng: &mut Rng, a: Vec3, b: Vec3, s: f32, what: Trim) {
    let l = a.distance(b); wire(k, if what == Trim::Bulbs { WIRE } else { mat(L_FLAT, 0xe8e4da, 0.8, 0.0) }, 0.007, a, b, s, 6);
    let n = (l / match what { Trim::Flags => 0.27, Trim::Bulbs => 0.42, Trim::Ribbons => 0.115 }) as i32; let d = (b - a).normalize_or_zero(); let off = rng.below(8);
    for i in 1..n {
        let p = sag(a, b, s, i as f32 / n as f32); let c = SWEETS[(i as usize + off) % 8]; let mut blow = |y: f32| v3(rng.r(-0.04, 0.04), y, rng.r(-0.04, 0.04));
        match what {
            Trim::Flags => tri(k, cloth(c), p - d * 0.105, p + blow(-0.27), p + d * 0.105),
            Trim::Bulbs => spark(k, gloss(c).glow(0.3), 0.045, p - Vec3::Y * 0.05),
            Trim::Ribbons => tri(k, cloth(SWEETS[(i as usize / 4 + off) % 8]), p - d * 0.03, p + blow(-0.42), p + d * 0.03)
        }
    }
}
/// An open umbrella hung up by its tip.
fn umbrella(k: &mut Kit, rng: &mut Rng, c: Vec3, r: f32) {
    let old = k.push(Mat4::from_translation(c) * Mat4::from_rotation_y(rng.r(0.0, TAU)) * Mat4::from_rotation_x(rng.r(-0.22, 0.22))); let a = rng.pick(&SWEETS);
    let m = [cloth(a), cloth(if rng.chance(0.35) { 0xf8f0e4 } else { a }).shade(0.93)];
    let p = |a: f32, r: f32, y: f32| v3(a.cos() * r, y, a.sin() * r);
    for i in 0..8 {
        let (a, b) = (i as f32 / 8.0 * TAU, (i + 1) as f32 / 8.0 * TAU); let m = m[i % 2]; tri(k, m, Vec3::ZERO, p(b, r * 0.6, -0.1), p(a, r * 0.6, -0.1));
        k.quad(m, p(a, r * 0.6, -0.1), p(b, r * 0.6, -0.1), p(b, r, -0.29), p(a, r, -0.29));
    }
    k.cyl(BARS, 0.009, 0.009, v3(0.0, 0.08, 0.0), v3(0.0, -0.62, 0.0), 3, false); ring(k, WOODP, 0.014, v3(0.05, -0.62, 0.0), Vec3::X * 0.05, Vec3::Y * 0.05, 6); k.pop(old);
}
/// A paper kite with a tail of bows, in a frame of its own.
fn kite(k: &mut Kit, rng: &mut Rng, xf: Mat4) {
    let old = k.push(xf); let (a, b) = (gloss(rng.pick(&SWEETS)), gloss(rng.pick(&SWEETS)));
    let v = [v3(0.0, 0.42, 0.0), v3(-0.34, 0.1, 0.04), v3(0.0, -0.45, 0.0), v3(0.34, 0.1, 0.04)]; for i in 0..4 { tri(k, if i % 2 == 0 { a } else { b }, v3(0.0, 0.1, 0.0), v[i], v[(i + 1) % 4]); }
    k.cyl(CRATE, 0.006, 0.006, v[0], v[2], 3, false).cyl(CRATE, 0.006, 0.006, v[1], v[3], 3, false); let mut q = v[2];
    for i in 0..7 {
        let n = q + v3(rng.r(-0.1, 0.12), -0.13, rng.r(-0.05, 0.05)); wire(k, WIRE, 0.005, q, n, 0.0, 1); let c = cloth(SWEETS[i % 8]); let (x, y) = (Vec3::X * 0.07, Vec3::Y * 0.03);
        tri(k, c, n, n - x + y, n - x - y); tri(k, c, n, n + x - y, n + x + y); q = n;
    }
    k.pop(old);
}

// ───────────────────────── where there is room for it ─────────────────────────
/// The town while it is being dressed.
struct Dress<'a> {
    t: &'a mut Town, at: &'a Atlas, k: &'a mut Kit, dk: &'a mut Kit, solids: &'a mut Vec<Solid>, lamps: &'a mut Vec<Lamp>,
    /// Walls by the cell they look out on, side by side and from the ground up; solids by three-metre square.
    look: Vec<Vec<usize>>, near: Vec<Vec<usize>>,
    /// Where cables hang, for whatever gets caught in them.
    spans: Vec<(Vec3, Vec3, f32)>,
}
fn sq(v: f32) -> usize { ((v / 3.0).floor() as i32 + 32).clamp(0, 63) as usize }
/// Distance from a point to a footprint, negative inside.
fn gap(s: &Solid, q: Vec2) -> f32 {
    if s.round { return q.distance(v2(s.x, s.z)) - s.r; }
    let m = (0..4).map(|k| s.n[k].dot(q - s.p[k])).fold(f32::MIN, f32::max); if m <= 0.0 { return m; }
    (0..4).map(|k| { let (a, e) = (s.p[k], s.p[(k + 1) % 4] - s.p[k]); q.distance(a + e * ((q - a).dot(e) / e.length_squared().max(1e-9)).clamp(0.0, 1.0)) }).fold(f32::MAX, f32::min)
}
/// The way up from the landing place stays clear.
fn landing(p: Vec3) -> bool { p.y < 6.4 && p.z > 57.6 && (p.x.abs() < 5.4 || v2(p.x, p.z - 81.0).length() < 6.4) }

impl Dress<'_> {
    fn solid(&mut self, s: Solid) { for z in sq(s.z - s.r)..=sq(s.z + s.r) { for x in sq(s.x - s.r)..=sq(s.x + s.r) { self.near[z * 64 + x].push(self.solids.len()); } } self.solids.push(s); }
    /// Is there nothing solid within `r` of a point, between two heights?
    fn free(&self, q: Vec2, r: f32, y0: f32, y1: f32) -> bool {
        !landing(v3(q.x, y0, q.y)) && (sq(q.y - r)..=sq(q.y + r)).all(|z| (sq(q.x - r)..=sq(q.x + r)).all(|x| self.near[z * 64 + x].iter().all(|&i| {
            let s = &self.solids[i]; s.y0 >= y1 || s.high() <= y0 || s.top_at(q) <= y0 || gap(s, q) >= r
        })))
    }
    /// The highest thing right below a point, or nothing if the point is inside something.
    fn below(&self, p: Vec3) -> Option<f32> {
        let (q, mut f) = (v2(p.x, p.z), -9.0f32);
        for &i in &self.near[sq(p.z) * 64 + sq(p.x)] { let s = &self.solids[i]; if s.y0 >= p.y || !s.holds(q) { continue; } let t = s.top_at(q); if t > p.y { return None; } f = f.max(t); }
        Some(f)
    }
    /// Does a line from a to b that sags by `s` hang free, at least `up` above whatever is under it?
    fn hangs(&self, a: Vec3, b: Vec3, s: f32, up: f32) -> bool {
        let n = (a.distance(b) / 0.6) as i32 + 1; (1..n).all(|i| { let p = sag(a, b, s, i as f32 / n as f32); !landing(p) && self.below(p).is_some_and(|y| p.y - y > up) })
    }
    /// Straight on from a point to the wall opposite, if there is one between 1.6 m and `reach` away.
    fn across(&self, a: Vec3, d: Vec3, reach: f32) -> Option<Vec3> {
        let mut t = 0.3;
        while t < reach {
            if self.below(a + d * t).is_none() {
                let mut lo = t - 0.25; for _ in 0..4 { let m = (lo + t) * 0.5; if self.below(a + d * m).is_none() { t = m; } else { lo = m; } } return (t > 1.6).then(|| a + d * t);
            }
            t += 0.25;
        }
        None
    }
    /// Is this part of a wall bare?
    fn bare(&self, f: usize, x0: f32, x1: f32, y0: f32, y1: f32) -> bool {
        let f = &self.t.fronts[f]; x0 >= f.x0 && x1 <= f.x1 && y1 <= f.y1 && !f.busy.iter().any(|b| x1 > b[0] && x0 < b[1] && y1 > b[2] && y0 < b[3])
    }
    /// The height somebody's feet are at in front of a wall, step by step where there are steps.
    fn foot(&self, f: usize, x: f32) -> f32 {
        let f = &self.t.fronts[f]; if f.g0 == f.g1 || !matches!(self.t.cell(f.cell.0, f.cell.1).kind, Kind::Stairs(_)) { return f.ground(x); }
        let t = ((x - f.x0) / (f.x1 - f.x0)).clamp(0.0, 1.0); let t = if f.g0 < f.g1 { t } else { 1.0 - t }; f.g0.min(f.g1) + (t * 8.0 + 0.5).floor() * RISE
    }
    /// The nearest place to `x` where one thing can stand in the middle of a step.
    fn tread(&self, f: usize, x: f32) -> f32 { let f = &self.t.fronts[f]; if f.g0 == f.g1 { return x; } let l = f.x1 - f.x0; f.x0 + (((x - f.x0) / l * 8.0).round().clamp(1.0, 7.0)) / 8.0 * l }
    /// Somewhere on a wall with nothing on it yet, `w` wide, between two heights.
    fn spot(&self, f: usize, rng: &mut Rng, w: f32, y0: f32, y1: f32) -> Option<f32> {
        let fr = &self.t.fronts[f]; if y1 > fr.y1 - 0.03 { return None; } let mut v = vec![(fr.x0 + 0.06, fr.x1 - 0.06)];
        for b in &fr.busy { if b[3] > y0 && b[2] < y1 { v = v.into_iter().flat_map(|(a, c)| [(a, c.min(b[0])), (a.max(b[1]), c)]).collect(); } } v.retain(|r| r.1 - r.0 >= w);
        if v.is_empty() { return None; } let (a, b) = v[rng.below(v.len())]; Some(rng.r(a + w * 0.5, b - w * 0.5))
    }
    /// Room to stand something `w` wide and `d` deep against a wall, with everybody still able to get past?
    fn room(&self, f: usize, x: f32, w: f32, d: f32, h: f32) -> bool {
        let fr = &self.t.fronts[f]; let g = fr.ground(x); if x - w * 0.5 < fr.x0 || x + w * 0.5 > fr.x1 { return false; }
        [-0.5, 0.0, 0.5].iter().all(|s| { let p = fr.at(x + s * w, g, d + 0.78); self.free(v2(p.x, p.z), 0.76, g + 0.35, g + 1.9) }) && {
            let p = fr.at(x, g, d * 0.5 + 0.06); self.free(v2(p.x, p.z), d.min(w) * 0.5 - 0.02, g + 0.3, g + h)
        }
    }
    /// Something solid at a wall: from `x0` to `x1` along it and from `z0` to `z1` out, up to `h` above the ground there.
    fn block(&mut self, f: usize, x0: f32, x1: f32, z0: f32, z1: f32, h: f32) {
        let fr = &self.t.fronts[f]; let g = fr.ground((x0 + x1) * 0.5); let p = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| { let p = fr.at(x, 0.0, z); v2(p.x, p.z) });
        self.solid(Solid::quad(p, g - 0.6, g + h, 0.0, true));
    }
    /// The same for a thing that is mostly gaps: it stops people, but not a look or a jellybean.
    fn frail(&mut self, f: usize, x0: f32, x1: f32, z0: f32, z1: f32, h: f32) { self.block(f, x0, x1, z0, z1, h); if let Some(s) = self.solids.last_mut() { s.open = true; } }
    /// Draw in the frame of a wall, from the point (x, y, z) of it.
    fn on(&mut self, f: usize, x: f32, y: f32, z: f32, turn: f32, draw: impl FnOnce(&mut Kit)) {
        let old = self.k.push(self.t.fronts[f].xf * Mat4::from_translation(v3(x, y, z)) * Mat4::from_rotation_y(turn)); draw(self.k); self.k.pop(old);
    }
    fn paint(&mut self, f: usize, r: Rect, x: f32, y: f32, w: f32, h: f32, tint: u32, alpha: f32, rot: f32) {
        let old = self.dk.push(self.t.fronts[f].xf); decal(self.dk, r, x, y, 0.012, w, h, tint, alpha, rot, 0.9); self.dk.pop(old);
    }
    /// The next storey up on the same wall.
    fn up(&self, f: usize) -> Option<usize> {
        let c = self.t.fronts[f].cell; let l = &self.look[c.1 as usize * N + c.0 as usize]; let n = l.iter().position(|&g| g == f)?;
        l.get(n + 1).copied().filter(|&g| self.t.fronts[g].side == self.t.fronts[f].side && self.t.fronts[g].lot == self.t.fronts[f].lot)
    }
}

// ───────────────────────── the Escadaria Doce ─────────────────────────
/// Its flights from the square up: first column, top row, bottom row, and how far from its foot the picture on it falls into place. All are three columns wide.
const FLIGHTS: [(usize, usize, usize, f32); 4] = [(28, 20, 23, 9.0), (28, 16, 18, 2.2), (32, 11, 13, 6.0), (32, 6, 9, 6.0)];
const DOCE: [[u8; 5]; 4] = [[14, 9, 9, 9, 14], [6, 9, 9, 9, 6], [15, 8, 8, 8, 15], [15, 8, 14, 8, 15]];
/// A heart, a bear, a sweet and a flower, eight tiles by eight.
const QUILT: [u64; 4] = [0x0066ffffff7e3c18, 0x00c3ffdbffe7ff7e, 0x81db7effff7edb81, 0x185a3cffff3c5a18];
/// The colour of one tile: which flight, its column and row, and where it is seen from the foot of the flight.
fn picture(n: usize, c: i32, r: i32, u: f32, v: f32) -> u32 {
    match n {
        0 => { // His Majesty
            let (x, y) = (u / 0.145, (v + 0.035) / 0.145); let blob = |a: f32, b: f32, rx: f32, ry: f32| ((x.abs() - a) / rx).hypot((y - b) / ry) < 1.0;
            let point = 1.0 - (x * 2.0 - (x * 2.0).round()).abs() * 2.0;
            if x.abs() < 0.72 && y > 0.9 && y < 1.12 + 0.5 * point { return if y < 1.04 { 0xf07a1a } else { 0xffe04a }; }
            if (x.abs() - 0.42).abs() < 0.15 && (-0.03..0.32).contains(&y) { return if x.abs() > 0.42 && y > 0.16 { 0xfff6ea } else { 0x2a0c1c }; }
            if blob(0.0, -0.26, 0.2, 0.12) || x.abs() < 0.24 && (-0.66..-0.56).contains(&y) || (x.abs() - 0.29).abs() < 0.07 && (-0.57..-0.45).contains(&y) { return 0x2a0c1c; }
            if blob(0.0, -0.42, 0.48, 0.36) { return 0xffc2cc; }
            if blob(0.76, -0.16, 0.17, 0.13) || blob(0.8, 0.74, 0.2, 0.2) { return 0xff86a0; }
            if blob(0.0, 0.0, 1.1, 1.0) { return 0xf02848; }
            if blob(0.8, 0.74, 0.38, 0.38) { return 0xd01a3a; }
            if ((y.atan2(x) / PI * 9.0 + 0.5).floor() as i32).rem_euclid(2) == 0 { 0x3a9ad8 } else { 0x8fd8e4 }
        }
        1 => { // the name of the stairs, for whoever has just made it up the first flight
            let (x, y) = (((u + 0.57) / 0.06).floor() as i32, [-0.34, -0.15, -0.045, 0.035, 0.115, 0.2].iter().position(|&e| v < e).unwrap_or(0));
            if y > 0 && (0..19).contains(&x) && x % 5 < 4 && DOCE[(x / 5) as usize][5 - y] >> (3 - x % 5) & 1 == 1 { return 0xfff6ea; }
            if u.abs() < 0.64 && (-0.44..0.27).contains(&v) { return 0xe8286a; }
            if (((v + 0.14).atan2(u) / PI * 10.0 + 0.5).floor() as i32).rem_euclid(2) == 0 { 0xff96be } else { 0xffd0e0 }
        }
        2 => {
            let (a, b) = (c / 8, r / 8); let on = QUILT[((a + b * 3) % 4) as usize] >> (r % 8 * 8 + c % 8) & 1 == 1;
            let (f, g) = [(0xfff6ea, 0x2f6fc8), (0xe8304a, 0xfff0d8), (0xffd23f, 0x7a3fb8), (0xfff6ea, 0x22a090), (0x2f6fc8, 0xffd9e4), (0xff7ac0, 0xfff6ea)][((a * 2 + b * 3) % 6) as usize];
            if on { f } else { g }
        }
        _ => { // a lollipop
            let (x, y) = (u / 0.17, (v - 0.055) / 0.17); let l = x.hypot(y);
            if l < 1.0 { return if (y.atan2(x) / TAU * 3.0 + l * 1.7).rem_euclid(1.0) < 0.5 { 0xf0305a } else { 0xfff4ec }; }
            if l < 1.14 { return 0xffd23f; } if x.abs() < 0.1 && y < 0.0 { return 0xfff4ec; }
            match (c * 5 + r * 3).rem_euclid(17) { 0 => 0xfff4ec, 6 => 0xffd23f, 11 => 0xff7ac0, _ => if (c + r) % 2 == 0 { 0x2fb4c4 } else { 0x3ac4cc } }
        }
    }
}
impl Dress<'_> {
    /// Glazed tiles on every riser, red cement to walk on, tiled walls down the sides with gumdrops on the posts, and candy canes to see by.
    fn stairway(&mut self) {
        let mut rng = Rng(777);
        for (n, &(i0, r0, r1, back)) in FLIGHTS.iter().enumerate() {
            let q = self.t.quad(i0 + 1, r1); let eye = v3((q[2].x + q[3].x) * 0.5, self.t.cell(i0 as i32, r1 as i32).y + 1.7, (q[2].y + q[3].y) * 0.5 + back);
            for j in r0..=r1 { for i in i0..i0 + 3 {
                let (q, y) = (self.t.quad(i, j), self.t.cell(i as i32, j as i32).y); let line = |t: f32| (q[3].lerp(q[0], t), q[2].lerp(q[1], t)); let up = |p: Vec2, y: f32| v3(p.x, y, p.y);
                for s in 0..=8 {
                    // the tread
                    let ((a, b), (c, d)) = (line(((s as f32 - 0.5) / 8.0).max(0.0)), line(((s as f32 + 0.5) / 8.0).min(1.0))); let h = y + s as f32 * RISE + 0.006;
                    self.k.quad(CEMENT, up(a, h), up(b, h), up(d, h), up(c, h));
                    if s == 8 { break; }
                    let (a, b) = (c, d); let along = (b - a).normalize(); let out = v2(-along.y, along.x); let y0 = y + s as f32 * RISE; let r = ((r1 - j) * 8 + s) as i32;
                    for c in 0..16 {
                        let e = |f: f32, z: f32| a.lerp(b, (c as f32 + f) / 16.0) + out * z; let (p, q) = (e(0.035, 0.012), e(0.965, 0.012)); let m = (p + q) * 0.5; let far = eye.z - m.y;
                        let x = (i - i0) as i32 * 16 + c;
                        let hex = if rng.chance(0.035) && n != 1 { rng.pick(&[0xfff6ea, 0x2f6fc8, 0xffd23f, 0x35b8a8]) } else { picture(n, x, r, (m.x - eye.x) / far, (y0 + 0.094 - eye.y) / far) };
                        self.k.quad(GLAZE.tint(hex).shade(rng.r(0.84, 1.04)), up(p, y0 + 0.007), up(q, y0 + 0.007), up(q, y0 + 0.181), up(p, y0 + 0.181));
                    }
                    for c in 0..5 {
                        let e = |f: f32, z: f32| up(a.lerp(b, (c as f32 + f) / 5.0) + out * z, y0 + RISE + 0.012);
                        let hue = if (c + s as i32) % 2 == 0 { 0xfff2dc } else { [0xffd23f, 0xff7ac0, 0x6fb4f0, 0x7fd8c8][n] };
                        self.k.quad(GLAZE.tint(hue), e(0.02, 0.014), e(0.98, 0.014), e(0.98, -0.075), e(0.02, -0.075));
                    }
                }
            } }
            for j in r0..=r1 {
                for (i, side) in [(i0, 1), (i0 + 2, 3)] {
                    if let Some(&f) = self.look[j * N + i].iter().find(|&&f| self.t.fronts[f].street && self.t.fronts[f].side == side) { self.balustrade(n, f, j == r1, &mut rng); }
                }
            }
        }
        for (n, &(i, r0, r1, _)) in FLIGHTS.iter().enumerate() {
            for top in if n == 0 { &[false, true][..] } else { &[false][..] } { for left in [true, false] { self.post_cane(i + if left { 0 } else { 2 }, if *top { r0 } else { r1 }, *top, left); } }
        }
    }
    /// The low tiled wall along one cell of a flight, open where there are doors.
    fn balustrade(&mut self, n: usize, f: usize, foot: bool, rng: &mut Rng) {
        let fr = &self.t.fronts[f]; let (x0, x1, g0, g1) = (fr.x0, fr.x1, fr.g0, fr.g1); let ground = move |x: f32| g0 + (g1 - g0) * (x - x0) / (x1 - x0); let mut runs = vec![(x0, x1)];
        for o in &fr.doors { runs = runs.into_iter().flat_map(|(a, b)| [(a, b.min(o.x0 - 0.2)), (a.max(o.x1 + 0.2), b)]).filter(|r| r.1 - r.0 > 0.3).collect(); }
        let (h, z, pal) = (0.6, 0.36, [[0xfff6ea, 0x2f6fc8, 0xffd23f], [0xff7ac0, 0xfff6ea, 0x8a3fc8], [0x2f6fc8, 0xfff0d8, 0xe8304a], [0x35b8a8, 0xfff6ea, 0xff5f98]][n]); let xf = fr.xf;
        for (a, b) in runs {
            let cols = ((b - a) / RISE).round().max(1.0) as i32; let w = (b - a) / cols as f32; let old = self.k.push(xf);
            for c in 0..cols {
                let (p, q) = (a + w * c as f32, a + w * (c + 1) as f32); let (yp, yq) = (ground(p), ground(q)); let g = 0.006;
                for r in 0..4 {
                    let hue = pal[if (c.rem_euclid(6) - 3).abs() == r { 1 } else if (c + r) % 2 == 0 { 0 } else { 2 }]; let y = r as f32 * 0.165 - 0.06;
                    self.k.quad(GLAZE.tint(hue).shade(rng.r(0.86, 1.04)), v3(p + g, yp + y + g, z), v3(q - g, yq + y + g, z), v3(q - g, yq + y + 0.165 - g, z), v3(p + g, yp + y + 0.165 - g, z));
                }
                for (za, zb) in [(z, z * 0.5), (z * 0.5, 0.0)] {
                    self.k.quad(GLAZE.tint(pal[(c % 2) as usize]).shade(rng.r(0.86, 1.04)), v3(p + g, yp + h, za - g), v3(q - g, yq + h, za - g), v3(q - g, yq + h, zb), v3(p + g, yp + h, zb));
                }
            }
            self.k.quad(CONC, v3(a, ground(a) - 0.1, z - 0.004), v3(b, ground(b) - 0.1, z - 0.004), v3(b, ground(b) + h - 0.004, z - 0.004), v3(a, ground(a) + h - 0.004, z - 0.004));
            self.k.quad(CONC, v3(a, ground(a) + h - 0.004, z), v3(b, ground(b) + h - 0.004, z), v3(b, ground(b) + h - 0.004, 0.0), v3(a, ground(a) + h - 0.004, 0.0));
            self.k.quad(CONC, v3(a, ground(a) - 0.2, 0.0), v3(a, ground(a) - 0.2, z), v3(a, ground(a) + h, z), v3(a, ground(a) + h, 0.0));
            self.k.quad(CONC, v3(b, ground(b) - 0.2, z), v3(b, ground(b) - 0.2, 0.0), v3(b, ground(b) + h, 0.0), v3(b, ground(b) + h, z));
            self.k.pop(old);
            let at = |x: f32, z: f32| { let p = xf.transform_point3(v3(x, 0.0, z)); v2(p.x, p.z) };
            let p = if g0 < g1 { [at(a, z), at(a, 0.0), at(b, 0.0), at(b, z)] } else { [at(b, 0.0), at(b, z), at(a, z), at(a, 0.0)] };
            let (lo, hi) = (ground(a).min(ground(b)), ground(a).max(ground(b))); self.solid(Solid::quad(p, lo - 1.0, lo + h, hi - lo, true));
        }
        if !foot { return; }
        let x = if g0 < g1 { x0 + 0.27 } else { x1 - 0.27 }; let g = g0.min(g1); let c = rng.pick(&SWEETS);
        self.on(f, x, g, 0.27, 0.0, |k| {
            k.bx(GLAZE.tint(pal[1]), 0.54, 1.02, 0.54, 0.0, 0.5, 0.0).bx(GLAZE.tint(pal[0]), 0.62, 0.07, 0.62, 0.0, 1.03, 0.0)
                .ellipsoid(mat(L_FLAT, c, 0.35, 0.0).glow(0.03), v3(0.24, 0.36, 0.24), v3(0.0, 1.06, 0.0), 16, true);
        });
        self.block(f, x - 0.27, x + 0.27, 0.0, 0.54, 1.06);
    }
    /// A candy cane at a corner of a flight, leaning in over the steps.
    fn post_cane(&mut self, i: usize, j: usize, top: bool, left: bool) {
        let q = self.t.quad(i, j); let y = self.t.cells[j * N + i].y + if top { 1.5 } else { 0.0 };
        let (a, b) = match (top, left) { (true, true) => (q[0], q[1]), (true, false) => (q[1], q[0]), (false, true) => (q[3], q[2]), _ => (q[2], q[3]) }; let d = (b - a).normalize();
        let out = if top == left { v2(d.y, -d.x) } else { v2(-d.y, d.x) };
        for s in [0.4, 0.6, 0.85, 1.15, 1.5] { let p = a + d * s + out * 0.34; if !self.free(p, 0.24, y + 0.2, y + 3.4) { continue; }
            let old = self.k.push(Mat4::from_translation(v3(p.x, y, p.y)) * Mat4::from_rotation_y(d.x.atan2(d.y))); let bulb = cane(self.k, 3.1); let bulb = self.k.base.transform_point3(bulb);
            self.k.pop(old); self.lamps.push(Lamp::new(bulb)); self.solid(Solid::disc(p.x, p.y, 0.12, y - 0.5, y + 3.1, false)); return; }
    }
    /// Everywhere else, some flights got a lick of paint: every riser a colour.
    fn steps(&mut self) {
        for j in 0..N { for i in 0..N {
            let cell = self.t.cells[j * N + i]; let Kind::Stairs(d) = cell.kind else { continue }; if FLIGHTS.iter().any(|f| i >= f.0 && i < f.0 + 3 && j >= f.1 && j <= f.2) { continue; }
            // the top of this flight decides, on its left
            let (mut a, mut b, mut n) = (i as i32, j as i32, 0); while self.t.cell(a + D4[d].0, b + D4[d].1).kind == cell.kind { a += D4[d].0; b += D4[d].1; n += 8; }
            let l = D4[(d + 1) % 4]; while self.t.cell(a + l.0, b + l.1).kind == cell.kind { a += l.0; b += l.1; }
            let mut r = dice(b as usize * N + a as usize, 11); let scheme = r.below(9); let (c, e) = (r.below(8), r.below(8)); let q = self.t.quad(i, j); let s = (d + 2) % 4;
            let mut rng = dice(j * N + i, 12);
            for k in 0..8 {
                let m = n + 7 - k;
                let hex = match scheme {
                    0 | 1 => SWEETS[m % 8],
                    2 => if m % 2 == 0 { SWEETS[c] } else { 0xfff4e4 },
                    3 => if m / 2 % 2 == 0 { SWEETS[c] } else { SWEETS[(c + 1 + e % 7) % 8] },
                    4 => PL[(m / 3 + c) % 12],
                    _ => break
                };
                let t = (k as f32 + 0.5) / 8.0; let (p, q) = (q[(s + 1) % 4].lerp(q[d], t), q[s].lerp(q[(d + 1) % 4], t)); let w = (q - p).normalize_or_zero(); let o = v2(-w.y, w.x) * 0.006;
                let (p, q) = (p + o, q + o); let y = cell.y + k as f32 * RISE;
                let m = paint(hex).shade(rng.r(0.8, 1.0)); self.k.quad(m, v3(p.x, y, p.y), v3(q.x, y, q.y), v3(q.x, y + RISE, q.y), v3(p.x, y + RISE, p.y));
                let up = |p: Vec2, z: f32| v3(p.x - o.x * z, y + RISE + 0.005, p.y - o.y * z); if rng.chance(0.75) { self.k.quad(m.shade(0.92), up(p, 0.0), up(q, 0.0), up(q, 7.0), up(p, 7.0)); }
            }
        } }
    }
}

// ───────────────────────── poles and cables ─────────────────────────
/// Street corners that get a pole.
const POSTS: [(usize, usize); 20] = [
    (41, 51), (18, 51), (43, 46), (47, 45), (49, 40), (43, 39), (38, 38), (35, 36), (27, 33), (25, 26),
    (34, 26), (30, 19), (31, 14), (17, 43), (25, 43), (8, 44), (16, 27), (41, 20), (45, 10), (16, 17),
];
/// A concrete pole: the frame it stands in, and its height.
struct Post { xf: Mat4, h: f32 }
impl Post { fn at(&self, x: f32, y: f32, z: f32) -> Vec3 { self.xf.transform_point3(v3(x, y, z)) } }
/// The pole itself, in the frame of the wall it stands at: cross-arms with insulators, a rack of them lower down, spare cable, and sometimes a transformer.
fn post(k: &mut Kit, rng: &mut Rng, h: f32, trafo: bool) {
    k.cyl(POLE, 0.155, 0.105, Vec3::ZERO, v3(0.0, h, 0.0), 9, true); let (c, knob) = (rng.pick(&SWEETS), gloss(0xe8dcc8));
    if rng.chance(0.6) {
        for i in 0..3 {
            let y = i as f32 * 0.4;
            k.cyl(paint(c), 0.16 - y * 0.006, 0.159 - y * 0.006, v3(0.0, y, 0.0), v3(0.0, y + 0.2, 0.0), 9, false)
                .cyl(paint(0xf4efe2), 0.16 - y * 0.006, 0.159 - y * 0.006, v3(0.0, y + 0.2, 0.0), v3(0.0, y + 0.4, 0.0), 9, false);
        }
    }
    for (y, l) in [(h - 0.3, 0.85), (h - 0.95, 0.62)] {
        k.bx(WOODP, l * 2.0, 0.1, 0.1, 0.0, y, 0.14);
        for s in [-1.0, 1.0] {
            k.cyl(BARS, 0.013, 0.013, v3(0.0, y - 0.4, 0.12), v3(s * l * 0.7, y - 0.04, 0.14), 3, false);
            for x in [0.94, 0.42] { k.cyl(knob, 0.055, 0.02, v3(s * x * l, y + 0.05, 0.14), v3(s * x * l, y + 0.18, 0.14), 5, false); }
        }
    }
    k.bx(BARS, 0.05, 1.15, 0.03, 0.0, h - 2.2, 0.15); for i in 0..5 { k.cyl(knob, 0.037, 0.037, v3(-0.06, h - 2.7 + i as f32 * 0.25, 0.2), v3(0.06, h - 2.7 + i as f32 * 0.25, 0.2), 5, false); }
    if trafo {
        let m = mat(L_METAL, 0x9aa2a6, 0.5, 0.3);
        k.cyl(m, 0.27, 0.27, v3(0.0, h - 2.35, 0.46), v3(0.0, h - 1.6, 0.46), 12, true).cyl(m, 0.29, 0.28, v3(0.0, h - 1.62, 0.46), v3(0.0, h - 1.56, 0.46), 12, true)
            .bx(BARS, 0.12, 0.06, 0.4, 0.0, h - 1.75, 0.24).bx(BARS, 0.12, 0.06, 0.4, 0.0, h - 2.2, 0.24);
        for i in 0..5 { let a = (i as f32 - 2.0) * 0.5; let r = 0.31; k.boxm(m, v3(0.03, 0.52, 0.1), Mat4::from_translation(v3(a.sin() * r, h - 2.0, 0.46 + a.cos() * r)) * Mat4::from_rotation_y(a)); }
        for x in [-0.13, 0.0, 0.13] {
            let p = v3(x, h - 1.56, 0.42); k.cyl(gloss(0xa85a3a), 0.04, 0.025, p, p + Vec3::Y * 0.14, 6, false); wire(k, WIRE, 0.01, p + Vec3::Y * 0.14, v3(x * 5.0, h - 0.82, 0.14), -0.08, 3);
        }
    }
    for x in [-0.2, 0.16] { coil(k, rng, v3(x, h - 1.25, 0.16), 0.2, 3); } k.bx(PVC, 0.26, 0.36, 0.16, 0.02, h - 3.5, 0.2).bx(TIN, 0.34, 0.5, 0.18, 0.0, h - 4.3, 0.2);
    for x in [-0.1, -0.03, 0.05, 0.11] { wire(k, WIRE, 0.012, v3(x, h - 2.7, 0.16), v3(x * 0.8, h - 3.35, 0.2), -0.02, 2); wire(k, WIRE, 0.012, v3(x, h - 3.65, 0.2), v3(x, h - 4.1, 0.2), 0.03, 2); }
}
impl Dress<'_> {
    /// Put up the poles, each at the wall nearest to its corner that leaves room for it all the way up.
    fn poles(&mut self) -> Vec<Post> {
        let mut out: Vec<Post> = Vec::new();
        for (n, &(i, j)) in POSTS.iter().enumerate() {
            let c = self.t.centre(i, j); let mut best: Option<(f32, usize, f32)> = None;
            for b in j.saturating_sub(1)..=j + 1 { for a in i - 1..=i + 1 { for &f in &self.look[b * N + a] {
                let fr = &self.t.fronts[f]; if !fr.street || (fr.g0 - fr.g1).abs() > 0.8 { continue; }
                for s in 0..7 {
                    let x = fr.x0 + 0.2 + (fr.x1 - fr.x0 - 0.4) * s as f32 / 6.0; let g = fr.ground(x); let p = fr.at(x, g, 0.2); let d = v2(p.x, p.z).distance(c);
                    if best.is_some_and(|b| b.0 <= d) || !self.bare(f, x - 0.18, x + 0.18, g, (g + 2.4).min(fr.y1)) || !self.free(v2(p.x, p.z), 0.17, g + 0.3, g + 7.9)
                        || !self.room(f, x, 0.3, 0.36, 2.0) { continue; }
                    best = Some((d, f, x));
                }
            } } }
            let Some((_, f, x)) = best else { continue }; let mut rng = dice(n, 21); let fr = &mut self.t.fronts[f]; let (g, y1) = (fr.ground(x), fr.y1); fr.claim(x - 0.2, x + 0.2, g, y1);
            if let Some(u) = self.up(f) {
                let x = x + self.t.fronts[u].x0 - self.t.fronts[f].x0; let (a, b) = (self.t.fronts[u].y0, self.t.fronts[u].y1); self.t.fronts[u].claim(x - 0.2, x + 0.2, a, b);
            }
            let h = rng.r(7.3, 8.3); let p = self.t.fronts[f].at(x, g, 0.2); self.on(f, x, g, 0.2, 0.0, |k| post(k, &mut rng, h, n % 4 == 1));
            self.solid(Solid::disc(p.x, p.z, 0.15, g - 0.5, g + h, false));
            let post = Post { xf: self.t.fronts[f].xf * Mat4::from_translation(v3(x, g, 0.2)), h };
            let head = post.at(0.0, h - 1.0, 1.6); if self.free(v2(head.x, head.z), 0.35, head.y - 0.6, head.y + 0.4) { // a street light
                self.on(f, x, g, 0.2, 0.0, |k| {
                    pipe(k, GREY, 0.029, &[v3(0.0, h - 1.5, 0.08), v3(0.0, h - 1.1, 0.7), v3(0.0, h - 1.0, 1.4)]);
                    k.bx(GREY, 0.24, 0.09, 0.5, 0.0, h - 0.98, 1.6).bx(LAMP, 0.18, 0.03, 0.36, 0.0, h - 1.035, 1.62);
                });
                self.lamps.push(Lamp { pos: post.at(0.0, h - 1.2, 1.62), color: Lamp::WARM * 1.25, day: false });
            }
            out.push(post);
        }
        out
    }
    /// Is this where cables hang thickest: over the market street, the stairs and the junctions?
    fn thick(&self, p: Vec3) -> bool {
        let Some((i, j)) = self.t.find(p.x, p.z) else { return false };
        ((35..=50).contains(&i) && (36..=50).contains(&j)) || ((27..=35).contains(&i) && (5..=24).contains(&j)) || POSTS.iter().any(|q| q.0.abs_diff(i).max(q.1.abs_diff(j)) <= 2)
    }
    /// Cables: from pole to pole, from the poles into the houses, and from house to house along every alley.
    fn cables(&mut self, posts: &[Post]) {
        let mut rng = Rng(31337); let mut pairs = Vec::new();
        for a in 0..posts.len() {
            for b in a + 1..posts.len() {
                let (p, q) = (posts[a].at(0.0, posts[a].h - 0.2, 0.14), posts[b].at(0.0, posts[b].h - 0.2, 0.14)); let l = p.distance(q);
                if l < 44.0 && self.hangs(p, q, l * 0.03, 0.5) { pairs.push((l, a, b)); }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut ties = vec![0; posts.len()];
        for (l, a, b) in pairs {
            if ties[a] > 2 || ties[b] > 2 { continue; } ties[a] += 1; ties[b] += 1; let (p, q) = (&posts[a], &posts[b]); let arm = p.at(0.8, 0.0, 0.0);
            let flip = if arm.distance(q.at(0.8, 0.0, 0.0)) < arm.distance(q.at(-0.8, 0.0, 0.0)) { 1.0 } else { -1.0 };
            for x in [-0.8, -0.36, 0.36, 0.8] { wire(self.k, WIRE, 0.011, p.at(x, p.h - 0.12, 0.14), q.at(x * flip, q.h - 0.12, 0.14), l * rng.r(0.026, 0.034), 8); }
            let (p, q) = (p.at(0.0, p.h - 2.2, 0.22), q.at(0.0, q.h - 2.2, 0.22));
            if self.hangs(p, q, l * 0.035, 0.5) { bundle(self.k, &mut rng, p, q, 4, l * 0.035); self.spans.push((p, q, l * 0.035)); }
        }
        // where a cable can be tied to a wall, and which way is out
        let mut pins: Vec<(Vec3, Vec3, usize, usize)> = Vec::new(); let mut net: Vec<Vec<usize>> = vec![Vec::new(); 64 * 64];
        for f in 0..self.t.fronts.len() {
            let fr = &self.t.fronts[f]; let g = fr.g0.max(fr.g1); if !fr.open || fr.y1 < g + 3.4 || fr.x1 - fr.x0 < 1.0 || !rng.chance(0.8) { continue; }
            let x = if rng.chance(0.5) { fr.x0 + rng.r(0.2, 0.5) } else { fr.x1 - rng.r(0.2, 0.5) }; let y = (fr.y1 - rng.r(0.3, 0.55)).min(g + rng.r(3.4, 7.0));
            if y < fr.y0 + 0.1 || !self.bare(f, x - 0.1, x + 0.1, y - 0.15, y + 0.15) { continue; }
            let p = fr.at(x, y, 0.1); let apart = if self.thick(p) { 1.8 } else { 3.6 }; let (a, b) = (sq(p.x), sq(p.z));
            if (b - 1..=b + 1).any(|b| (a - 1..=a + 1).any(|a| net[b * 64 + a].iter().any(|&n| pins[n].0.distance(p) < apart))) { continue; }
            net[b * 64 + a].push(pins.len()); pins.push((p, self.t.fronts[f].xf.z_axis.truncate(), 0, f));
        }
        for post in posts { // into the houses
            let p = post.at(0.0, post.h - 2.2, 0.24);
            let mut l: Vec<(f32, usize)> = (0..pins.len()).map(|n| (pins[n].0.distance(p), n)).filter(|e| e.0 > 1.5 && e.0 < 13.0 && (p - pins[e.1].0).dot(pins[e.1].1) > 0.0).collect();
            l.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut left = 9;
            for (d, n) in l {
                if left == 0 { break; } let q = pins[n].0; if (d as i32) % 2 == 0 && rng.chance(0.3) || !self.hangs(p, q, d * 0.05, 2.4) { continue; } left -= 1; pins[n].2 += 1;
                let y = Vec3::Y * rng.r(-0.45, 0.5); bundle(self.k, &mut rng, p + y, q, 2 + left % 3, d * 0.05); if d > 5.0 { self.spans.push((p + y, q, d * 0.05)); }
            }
        }
        for a in 0..pins.len() { // and on from there
            let (p, out, _, _) = pins[a]; let thick = self.thick(p); let most = if thick { 5 } else { 3 }; let (i, j) = (sq(p.x), sq(p.z)); let mut l = Vec::new();
            for y in j.saturating_sub(4)..=(j + 4).min(63) {
                for x in i.saturating_sub(4)..=(i + 4).min(63) {
                    for &b in &net[y * 64 + x] {
                        if b <= a { continue; } let q = pins[b].0; let d = p.distance(q);
                        if (2.4..13.0).contains(&d) && (q.y - p.y).abs() < d * 0.45 && (q - p).dot(out) > d * -0.02 && (p - q).dot(pins[b].1) > d * -0.02 { l.push((d * rng.r(0.6, 1.4), b)); }
                    }
                }
            }
            l.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, b) in l {
                if pins[a].2 >= most { break; } let q = pins[b].0; let d = p.distance(q); let s = d * rng.r(0.035, 0.075); if pins[b].2 >= most || !self.hangs(p, q, s, 2.6) { continue; }
                pins[a].2 += 1; pins[b].2 += 1; let n = if thick { 2 + rng.below(3) } else { rng.below(3) }; bundle(self.k, &mut rng, p, q, n as u32, s); if d > 4.0 { self.spans.push((p, q, s)); }
            }
        }
        // and along the walls over the doors, from staple to staple
        for f in 0..self.t.fronts.len() {
            let fr = &self.t.fronts[f]; let mut rng = dice(f, 22);
            if !fr.street || fr.x1 - fr.x0 < 1.5 || landing(fr.at(fr.x0, fr.g0, 0.1)) || !rng.chance(if self.thick(fr.at(fr.x0, fr.g0, 0.1)) { 0.3 } else { 0.2 }) { continue; }
            let (l, h, z) = (fr.x1 - fr.x0, rng.r(2.5, 3.1), 0.05); let y = |x: f32| fr.ground(x) + h; if y(fr.x0).max(y(fr.x1)) > fr.y1 - 0.1 { continue; }
            let (lo, hi) = (fr.g0.min(fr.g1) + h - 0.15, fr.g0.max(fr.g1) + h + 0.12); if !self.bare(f, fr.x0, fr.x1, lo, hi) { continue; }
            let at: Vec<Vec3> = (0..4).map(|i| {
                let x = fr.x0 + l * (i as f32 / 3.0 + if i % 3 == 0 { 0.0 } else { rng.r(-0.08, 0.08) }); v3(x, y(x) + rng.r(-0.05, 0.05), if i % 3 == 0 { -0.01 } else { z })
            }).collect();
            let (n, boxed) = (2 + rng.below(3), rng.chance(0.3)); let all = [fr.x0, fr.x1, lo, hi]; self.t.fronts[f].busy.push(all);
            self.on(f, 0.0, 0.0, 0.0, 0.0, |k| {
                for i in 0..n {
                    let r = rng.r(0.01, 0.02); for w in at.windows(2) { let o = |p: Vec3| p + v3(0.0, i as f32 * 0.035 - 0.05, 0.0); wire(k, WIRE, r, o(w[0]), o(w[1]), rng.r(0.0, 0.05), 1); }
                }
                if boxed { k.bx(PVC, 0.2, 0.28, 0.11, at[1].x, at[1].y, 0.055); } else { for p in &at[1..3] { k.rect_xy(TIN, p.x - 0.014, p.x + 0.014, p.y - 0.09, p.y + 0.1, 0.075); } }
            });
        }
        for (p, _, n, f) in pins { if n == 0 { continue; } // brackets, and what was too long
            let q = self.t.fronts[f].xf.inverse().transform_point3(p); let spare = rng.chance(0.13); self.t.fronts[f].claim(q.x - 0.15, q.x + 0.15, q.y - 0.2, q.y + 0.15);
            self.on(f, q.x, q.y, 0.0, 0.0, |k| {
                k.rect_xy(BARS, -0.025, 0.025, -0.15, 0.15, 0.012); k.quad(BARS, v3(0.0, -0.03, 0.0), v3(0.0, -0.03, 0.1), v3(0.0, 0.03, 0.1), v3(0.0, 0.03, 0.0));
                k.cyl(gloss(0xf0ead8), 0.036, 0.036, v3(0.0, -0.09, 0.1), v3(0.0, 0.09, 0.1), 4, false); if spare { coil(k, &mut rng, v3(0.0, -0.05, 0.08), 0.15, 2); }
            });
        }
    }
}

// ───────────────────────── shops, doors and lamps ─────────────────────────
/// What is sold under each of the signs.
const TRADES: [usize; 14] = [0, 1, 2, 3, 4, 5, 6, 7, 3, 8, 9, 10, 1, 7];
/// The thing hanging over the pavement that tells you what is sold here, about half a metre across.
fn emblem(k: &mut Kit, kind: usize) {
    match kind {
        0 => {
            k.cyl(gloss(0xff7ac0), 0.12, 0.18, v3(0.0, -0.25, 0.0), v3(0.0, 0.12, 0.0), 9, true).ellipsoid(gloss(0xfff6ea), v3(0.2, 0.12, 0.2), v3(0.0, 0.12, 0.0), 9, true)
                .cyl(gloss(0xe8203c), 0.022, 0.022, v3(0.04, 0.1, 0.0), v3(0.14, 0.42, 0.0), 4, false);
        }
        1 => {
            k.ellipsoid(gloss(0xff8a1f), v3(0.24, 0.23, 0.24), Vec3::ZERO, 7, false).cyl(BARK, 0.018, 0.014, v3(0.0, 0.2, 0.0), v3(0.02, 0.32, 0.0), 4, false);
            leaf(k, BLADE.tint(0x3fa04a), v3(0.02, 0.28, 0.0), v3(0.24, 0.06, 0.0), 0.12, 0.04);
        }
        2 => {
            let old = k.push(Mat4::from_rotation_y(PI * 0.5) * Mat4::from_rotation_z(0.35)); sweet(k, gloss(0xff3b6b), 0.18);
            k.cyl(gloss(0xfff6ea), 0.187, 0.187, v3(-0.05, 0.0, 0.0), v3(0.05, 0.0, 0.0), 8, false); k.pop(old);
        }
        3 => {
            k.cyl(CRATE.tint(0xf0b060), 0.02, 0.17, v3(0.0, -0.4, 0.0), Vec3::ZERO, 8, false);
            for (x, y, c) in [(-0.09, 0.05, 0x6a2a9a), (0.09, 0.05, 0xffb0d0), (0.0, 0.2, 0xfff6ea)] { k.ellipsoid(gloss(c), Vec3::splat(0.13), v3(0.0, y, x), 6, false); }
        }
        4 => { twist(k, [gloss(0xf8f4ee), gloss(0xe8203c)], 0.09, -0.35, 0.25, 0.13); for y in [-0.38, 0.28] { bead(k, TIN, v3(0.12, 0.07, 0.12), v3(0.0, y, 0.0), true); } }
        5 => {
            k.bx(gloss(0x2a2440), 0.34, 0.16, 0.34, 0.0, -0.2, 0.0).cyl(TIN, 0.03, 0.03, v3(0.0, -0.12, 0.0), v3(0.0, 0.12, 0.0), 5, false)
                .ellipsoid(gloss(0xe8203c), Vec3::splat(0.12), v3(0.0, 0.18, 0.0), 8, false);
            for x in [-0.09, 0.09] { k.cyl(gloss(0xffd23f), 0.035, 0.035, v3(x, -0.12, 0.12), v3(x, -0.1, 0.12), 6, true); }
        }
        6 => {
            k.ellipsoid(CRUST, v3(0.13, 0.14, 0.32), Vec3::ZERO, 7, false);
            for z in [-0.16f32, 0.0, 0.16] { k.bxr(mat(L_FLAT, 0xf0cc88, 0.7, 0.0), 0.16, 0.02, 0.035, 0.0, 0.135 - z.abs() * 0.12, z, 0.0, 0.5, 0.0); }
        }
        8 => {
            let m = mat(L_METAL, 0xf0c040, 0.3, 0.6); k.ellipsoid(m, v3(0.045, 0.15, 0.15), v3(0.0, 0.14, 0.0), 8, false).cyl(m, 0.032, 0.032, v3(0.0, 0.0, 0.0), v3(0.0, -0.42, 0.0), 6, true);
            for (y, z) in [(-0.38, 0.1), (-0.28, 0.07)] { k.bx(m, 0.03, 0.05, z, 0.0, y, z * 0.5); } for z in [-0.11, 0.11] { bead(k, m, v3(0.04, 0.06, 0.06), v3(0.0, 0.26, z), true); }
        }
        9 => {
            for y in [-0.24, 0.18] { k.cyl(CRATE, 0.17, 0.17, v3(0.0, y, 0.0), v3(0.0, y + 0.06, 0.0), 9, true); } let mut y = -0.18;
            while y < 0.17 { k.cyl(gloss(0xff3b6b).shade(if (y * 100.0) as i32 % 2 == 0 { 0.85 } else { 1.0 }), 0.13, 0.12, v3(0.0, y, 0.0), v3(0.0, y + 0.06, 0.0), 9, false); y += 0.06; }
            k.cyl(TIN, 0.004, 0.014, v3(0.16, -0.36, -0.1), v3(0.12, 0.34, 0.16), 4, false);
        }
        10 => kite(k, &mut Rng(5), Mat4::from_translation(v3(0.0, 0.1, 0.0)) * Mat4::from_rotation_y(PI * 0.5) * Mat4::from_scale(Vec3::splat(0.75))),
        _ => {
            hoop(k, gloss(0xff7ac0), 0.18, 0.09, Vec3::ZERO, Vec3::X);
            for s in [-1.0, 1.0] {
                for i in 0..9 {
                    let a = i as f32 * 2.4; let p = v3(s * 0.096, a.cos() * 0.18, a.sin() * 0.18);
                    k.quad(gloss(SWEETS[i % 8]), p, p + v3(0.0, 0.03, 0.01), p + v3(0.0, 0.022, 0.026), p + v3(0.0, -0.008, 0.016));
                }
            }
        }
    }
}
impl Dress<'_> {
    /// Is there no lamp yet within `d` of a point?
    fn dark(&self, p: Vec3, d: f32) -> bool { !self.lamps.iter().any(|l| (l.pos.x - p.x).hypot(l.pos.z - p.z) + (l.pos.y - p.y).abs() * 1.2 < d) }
    /// Every shop gets its sign, an awning, its trade hanging over the pavement, a bulb, and goods outside if there is room.
    fn shops(&mut self) {
        let ids: Vec<usize> = (0..self.t.fronts.len()).filter(|&f| self.t.fronts[f].doors.iter().any(|o| o.kind == Op::Shop)).collect();
        for (n, f) in ids.into_iter().enumerate() {
            let mut rng = dice(f, 31); let fr = &self.t.fronts[f]; let o = *fr.doors.iter().find(|o| o.kind == Op::Shop).unwrap(); let (x, w, g, top) = ((o.x0 + o.x1) * 0.5, o.x1 - o.x0, o.y0, fr.y1);
            let name = (n * 3 + rng.below(2)) % self.at.signs.len().min(14); let kind = TRADES[name];
            let quiet = landing(fr.at(o.x0, g, 1.0)) || landing(fr.at(o.x1, g, 1.0)); let (l, xm) = (fr.x1 - fr.x0, (fr.x0 + fr.x1) * 0.5);
            // the sign: on the storey above if there is one, or else up on the edge of the roof
            let r = self.at.signs[name]; let sw = (l - 0.25).min(2.75); let sh = sw / r.aspect;
            let u = self.up(f).filter(|&u| { let y = self.t.fronts[u].y0 + 0.08; let m = (self.t.fronts[u].x0 + self.t.fronts[u].x1) * 0.5; self.bare(u, m - sw * 0.5, m + sw * 0.5, y, y + sh) });
            let (h, hx, hy) = if let Some(u) = u {
                let fu = &mut self.t.fronts[u]; let m = (fu.x0 + fu.x1) * 0.5; let y = fu.y0 + 0.08; fu.claim(m - sw * 0.5, m + sw * 0.5, y, y + sh); (u, m, y + sh * 0.5)
            } else { (f, xm, top + 0.06 + sh * 0.5) };
            // where a neighbour covers an end of it, a smaller one, still standing on the same edge
            let hid = |x: f32| self.below(self.t.fronts[h].at(x, hy, 0.3)).is_none(); let (mut a, mut b) = (hx - sw * 0.5, hx + sw * 0.5);
            while b - a > 1.8 && hid(a) { a += 0.05; } while b - a > 1.8 && hid(b) { b -= 0.05; }
            let (hx, hy, sw) = if hid(a) || hid(b) { (hx, hy, sw) } else { ((a + b) * 0.5, hy - (sw - b + a) * 0.5 / r.aspect, b - a) }; let sh = sw / r.aspect;
            let tilt = rng.r(-0.012, 0.012); let bulbs = rng.chance(0.5);
            self.on(h, hx, hy, 0.0, 0.0, |k| {
                k.bxr(WOODP.shade(0.6), sw + 0.07, sh + 0.07, 0.05, 0.0, 0.0, 0.04, 0.0, 0.0, tilt);
                if bulbs { for i in 0..7 { spark(k, LAMP, 0.03, v3((i as f32 / 6.0 - 0.5) * sw, sh * 0.5 + 0.06, 0.07)); } }
            });
            let old = self.dk.push(self.t.fronts[h].xf * Mat4::from_translation(v3(hx, hy, 0.066))); decal(self.dk, r, 0.0, 0.0, 0.004, sw, sh, 0xffffff, 1.0, tilt, 0.5); self.dk.pop(old);
            if quiet { continue; }
            let y = (o.y1 + 0.42).min(top - 0.04); let fall = (y - g - 2.34).max(0.05); let (d, iron) = (rng.r(0.95, 1.35), rng.chance(0.35)); let aw = (l - 0.1).min(w + 0.7);
            let p = self.t.fronts[f].at(x, y, d * 0.5); if self.free(v2(p.x, p.z), 0.45, g + 2.35, y + 0.1) { self.on(f, x, y, 0.0, 0.0, |k| awning(k, &mut rng, aw, d, fall, iron)); }
            let p = self.t.fronts[h].at(hx, hy, 0.75);
            if self.free(v2(p.x, p.z), 0.32, p.y - 0.5, p.y + 0.6) && rng.chance(0.75) {
                let x = if n % 2 == 0 { hx - sw * 0.5 + 0.1 } else { hx + sw * 0.5 - 0.1 }; let t = rng.r(-0.3, 0.3);
                self.on(h, x, hy + sh * 0.5 + 0.28, 0.0, 0.0, |k| {
                    k.cyl(BARS, 0.016, 0.016, Vec3::ZERO, v3(0.0, 0.0, 0.95), 4, true).cyl(BARS, 0.01, 0.01, v3(0.0, -0.35, 0.0), v3(0.0, 0.0, 0.6), 3, false);
                    wire(k, BARS, 0.008, v3(0.0, 0.0, 0.72), v3(0.0, -0.3, 0.72), 0.0, 1); let old = k.push(Mat4::from_translation(v3(0.0, -0.5, 0.72)) * Mat4::from_rotation_y(t)); emblem(k, kind);
                    k.pop(old);
                });
            }
            let bulb = self.t.fronts[f].at(x, g + 2.0, 0.8);
            if self.dark(bulb, 9.0) {
                let h = o.y1 - g;
                self.on(f, x, g, 0.0, 0.0, |k| { wire(k, WIRE, 0.008, v3(0.0, h + 0.3, 0.5), v3(0.0, h - 0.12, 0.5), 0.0, 1); bead(k, LAMP, v3(0.05, 0.065, 0.05), v3(0.0, h - 0.17, 0.5), true); });
                self.lamps.push(Lamp { pos: bulb, color: Lamp::WARM * 0.85, day: false });
            }
            // and the goods, out on the pavement
            if rng.chance(0.62) && self.room(f, x, w - 0.1, 0.6, 0.9) {
                let mut out = Vec::new(); self.on(f, x, g, 0.0, 0.0, |k| out = show(k, &mut rng, kind, w - 0.08, o.y1 - g)); for b in out { self.block(f, x + b[0], x + b[1], b[2], b[3], b[4]); }
            }
            if matches!(kind, 0 | 3 | 6) { self.seats(f, &mut rng); } if matches!(kind, 1 | 2 | 6) { self.sacks(f, &mut rng); }
        }
    }
    /// A table against a wall near `f`, with a chair at either end.
    fn seats(&mut self, f: usize, rng: &mut Rng) {
        let c = self.t.fronts[f].cell; let hue = rng.pick(&[0xffd23f, 0xe8304a, 0xf4f0e6, 0x2f6fc8]); let mut left = 2;
        for f in self.round(c) {
            let fr = &self.t.fronts[f]; if left == 0 || !fr.street || fr.g0 != fr.g1 || fr.x1 - fr.x0 < 2.1 { continue; } let (x, g) = ((fr.x0 + fr.x1) * 0.5 + rng.r(-0.2, 0.2), fr.g0);
            if !self.bare(f, x - 0.98, x + 0.98, g, g + 0.9) || !self.room(f, x, 1.9, 0.82, 0.9) { continue; } self.t.fronts[f].claim(x - 0.98, x + 0.98, g, g + 0.9); left -= 1;
            self.on(f, x, g, 0.44, rng.r(-0.06, 0.06), |k| table(k, rng, hue)); self.block(f, x - 0.37, x + 0.37, 0.07, 0.81, 0.75);
            for s in [-1.0, 1.0] {
                let (z, t) = (0.42 + rng.r(-0.06, 0.08), s * -PI * 0.5 + rng.r(-0.25, 0.25)); self.on(f, x + s * 0.7, g, z, t, |k| chair(k, hue));
                for (a, b, h) in [(0.48, 0.92, 0.46), (0.9, 1.0, 0.86)] { self.frail(f, (x + s * a).min(x + s * b), (x + s * a).max(x + s * b), z - 0.22, z + 0.22, h); }
            }
        }
    }
    /// Sacks, crates and more crates beside a shop.
    fn sacks(&mut self, f: usize, rng: &mut Rng) {
        let c = self.t.fronts[f].cell; let mut left = 3;
        for f in self.round(c) {
            let fr = &self.t.fronts[f]; if left == 0 || !fr.street || fr.g0 != fr.g1 { continue; } let g = fr.g0; let (x0, x1) = (fr.x0 + 0.3, fr.x1 - 0.3); let x = rng.r(x0, x1.max(x0));
            if !self.bare(f, x - 0.3, x + 0.3, g, g + 0.7) || !self.room(f, x, 0.56, 0.46, 0.7) { continue; } self.t.fronts[f].claim(x - 0.3, x + 0.3, g, g + 0.7); left -= 1;
            let t = rng.r(-0.2, 0.2);
            if rng.chance(0.5) { self.on(f, x, g, 0.25, t, |k| sack(k, rng)); self.block(f, x - 0.2, x + 0.2, 0.05, 0.43, 0.42); } else {
                let n = 1 + rng.below(3);
                self.on(f, x, g, 0.24, t, |k| for i in 0..n {
                    let old = k.push(Mat4::from_translation(v3(rng.r(-0.02, 0.02), i as f32 * 0.22, 0.0)));
                    if i + 1 == n { fruit(k, rng, 0.5, 0.34, 0.21); } else { k.bx(CRATE.shade(0.8), 0.5, 0.2, 0.34, 0.0, 0.11, 0.0); } k.pop(old);
                });
                self.block(f, x - 0.25, x + 0.25, 0.06, 0.42, n as f32 * 0.22);
            }
        }
    }
    /// The walls around a cell and those a step or two further on.
    fn round(&self, c: (i32, i32)) -> Vec<usize> {
        [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1), (2, 0), (-2, 0), (0, 2), (0, -2)].iter().flat_map(|d| self.walls(c.0 + d.0, c.1 + d.1)).collect()
    }
    fn walls(&self, i: i32, j: i32) -> Vec<usize> { if i < 0 || j < 0 || i >= N as i32 || j >= N as i32 { return Vec::new(); } self.look[j as usize * N + i as usize].clone() }
    /// Front doors: a bit of roof, a number, a mat, plants, and whatever was put outside for a moment years ago.
    fn doors(&mut self) {
        for f in 0..self.t.fronts.len() {
            if !self.t.fronts[f].street { continue; } let ds: Vec<Opening> = self.t.fronts[f].doors.iter().filter(|o| o.kind == Op::Door).copied().collect(); let mut rng = dice(f, 41);
            let fr = &self.t.fronts[f]; let (x0, x1, top, flat, mid) = (fr.x0, fr.x1, fr.y1, fr.g0 == fr.g1, fr.at((fr.x0 + fr.x1) * 0.5, fr.g0, 0.6)); let quiet = landing(mid);
            let much = if self.thick(mid) { 1.0 } else { 0.6 };
            for o in ds {
                let (x, g) = ((o.x0 + o.x1) * 0.5, o.y0); let y = (o.y1 + rng.r(0.4, 0.55)).min(top - 0.05); let hi = self.t.fronts[f].g0.max(self.t.fronts[f].g1).max(g);
                if rng.chance(0.32) && !quiet && y - 0.18 > hi + 2.15 {
                    let (w, d) = (rng.r(1.1, 1.45), rng.r(0.5, 0.75)); let iron = rng.chance(0.6); let (a, b) = ((x - w * 0.5).max(x0 + 0.03), (x + w * 0.5).min(x1 - 0.03));
                    if self.t.fronts[f].claim(a, b, o.y1 + 0.13, y) { self.on(f, x, y, 0.0, 0.0, |k| awning(k, &mut rng, w, d, 0.16, iron)); }
                }
                if rng.chance(0.4) {
                    let s = rng.sign(); let (nx, ny) = (x + s * 0.68, g + 1.62);
                    if self.t.fronts[f].claim(nx - 0.17, nx + 0.17, ny - 0.1, ny + 0.1) {
                        let (c, n) = (rng.pick(&[0x1f4f9c, 0x1f4f9c, 0xf4efe2, 0xc8304a, 0x2f7a5a]), 1 + (rng.f() * 399.0) as u32); let ink = gloss(if c == 0xf4efe2 { 0x1a2a4a } else { 0xfff8ec });
                        self.on(f, nx, ny, 0.0, 0.0, |k| { k.bx(gloss(c), 0.3, 0.18, 0.016, 0.0, 0.0, 0.008); write(k, ink, &n.to_string(), 0.0, -0.055, 0.019, 0.11); });
                    }
                }
                if rng.chance(0.45) {
                    let (dark, pale) = (cloth(rng.pick(&PL)).shade(0.8), cloth(0xf0e8d8));
                    self.on(f, x, g, 0.15, rng.r(-0.1, 0.1), |k| for (w, a, b, y, m) in [(0.28, 0.12, -0.12, 0.022, dark), (0.2, 0.065, 0.035, 0.026, pale), (0.2, -0.035, -0.065, 0.026, pale)] {
                        k.quad(m, v3(-w, y, a), v3(w, y, a), v3(w, y, b), v3(-w, y, b));
                    });
                }
            }
            if quiet { continue; } // and things at the foot of the wall
            if rng.chance(0.08 * much) {
                let x = rng.r(x0 + 0.3, x1 - 0.3);
                for i in 0..3 + rng.below(3) {
                    let r = rng.r(0.1, 0.17); let (x, h) = (self.tread(f, x + (i as f32 * 0.5).ceil() * if i % 2 == 0 { -0.36 } else { 0.36 }), rng.r(0.3, 0.75)); self.pot(f, x, r, h, &mut rng);
                }
            }
            else if rng.chance(0.2 * much) { self.shelf(f, &mut rng); }
            for _ in 0..rng.below(3) {
                if !rng.chance(much) { continue; } let x = self.tread(f, rng.r(x0 + 0.2, (x1 - 0.2).max(x0 + 0.2))); let y = self.foot(f, x); let what = rng.f();
                if what < 0.17 { let (r, h) = (rng.r(0.1, 0.18), rng.r(0.4, 0.9)); self.pot(f, x, r, h, &mut rng); }
                else if what < 0.26 { if self.put(f, x, y, 0.34, 0.5) { let c = rng.pick(&SWEETS); self.on(f, x, y, 0.2, rng.r(-2.0, 2.0), |k| bucket(k, c)); } }
                else if what < 0.36 { if self.put(f, x, y, 0.3, 1.4) { let c = rng.pick(&SWEETS); self.on(f, x, y, 0.0, 0.0, |k| broom(k, c)); } }
                else if !flat { continue; }
                else if what < 0.52 {
                    if self.room(f, x, 0.38, 0.42, 0.6) && self.put(f, x, y, 0.42, 0.6) {
                        let c = rng.pick(&[0x2f6fb0, 0x2f6fb0, 0x9aa2a6, 0x3f8a5a, 0xc8553a]); self.on(f, x, y, 0.23, rng.r(-1.0, 1.0), |k| bottle(k, c));
                        self.block(f, x - 0.16, x + 0.16, 0.06, 0.4, 0.56);
                    }
                }
                else if what < 0.7 && self.room(f, x, 0.5, 0.56, 0.9) && self.put(f, x, y, 0.54, 0.9) {
                    let c = rng.pick(&PLASTIC); let t = rng.r(-0.3, 0.3); self.on(f, x, y, 0.32, t, |k| chair(k, c));
                    for (a, b, h) in [(0.1, 0.54, 0.46), (0.02, 0.12, 0.86)] { self.frail(f, x - 0.22, x + 0.22, a, b, h); }
                }
                else if what > 0.85 && self.room(f, x, 0.44, 0.44, 0.6) && self.put(f, x, y, 0.44, 0.6) {
                    let n = 1 + rng.below(3); self.on(f, x, y, 0.22, rng.r(-0.15, 0.15), |k| for i in 0..n { pops(k, &mut rng, i as f32 * 0.28, false); });
                    self.block(f, x - 0.2, x + 0.2, 0.06, 0.38, n as f32 * 0.28);
                }
            }
        }
        for &(i, j) in &[(19, 43), (43, 38), (33, 34), (24, 17), (43, 14), (13, 27)] { // bicycles
            let mut rng = dice(j * N + i, 43); let l: Vec<usize> = (-1..=1).flat_map(|b| (-1..=1).map(move |a| (a, b))).flat_map(|(a, b)| self.walls(i as i32 + a, j as i32 + b)).collect();
            for f in l {
                let fr = &self.t.fronts[f]; let (x, g) = ((fr.x0 + fr.x1) * 0.5, fr.g0);
                if !fr.street || fr.g0 != fr.g1 || !self.room(f, x, 1.7, 0.42, 1.0) || !self.put(f, x, g, 1.74, 0.9) { continue; } let c = rng.pick(&SWEETS);
                self.on(f, x, g, 0.24, 0.0, |k| bicycle(k, c)); self.frail(f, x - 0.85, x + 0.85, 0.04, 0.4, 0.95); break;
            }
        }
    }
    /// Claim the foot of a wall, `w` wide and `h` high.
    fn put(&mut self, f: usize, x: f32, y: f32, w: f32, h: f32) -> bool { self.bare(f, x - w * 0.5, x + w * 0.5, y + 0.02, y + h) && self.t.fronts[f].claim(x - w * 0.5, x + w * 0.5, y, y + h) }
    fn pot(&mut self, f: usize, x: f32, r: f32, h: f32, rng: &mut Rng) {
        let y = self.foot(f, x); let p = self.t.fronts[f].at(x, y, r + 0.06);
        if self.free(v2(p.x, p.z), r, y + 0.1, y + 0.6) && self.put(f, x, y, r * 2.2, 0.6) { self.on(f, x, y, r + 0.06, 0.0, |k| plant(k, rng, r, h)); }
    }
    /// A garden on a wall: a board with a row or two of cut-off pop bottles.
    fn shelf(&mut self, f: usize, rng: &mut Rng) {
        let fr = &self.t.fronts[f]; let g = fr.g0.max(fr.g1); let (n, m) = (3 + rng.below(3), 1 + rng.below(2)); let (w, h) = (n as f32 * 0.24 + 0.1, m as f32 * 0.42);
        if fr.x1 - fr.x0 < w + 0.3 { return; } let (x, y) = (rng.r(fr.x0 + w * 0.5 + 0.1, fr.x1 - w * 0.5 - 0.1), g + 1.15);
        if !self.bare(f, x - w * 0.5, x + w * 0.5, y, y + h + 0.25) || landing(fr.at(x, g, 0.1)) { return; } self.t.fronts[f].claim(x - w * 0.5, x + w * 0.5, y, y + h + 0.25);
        self.on(f, x, y, 0.0, 0.0, |k| for b in 0..m {
            let y = b as f32 * 0.42; k.bx(CRATE.shade(0.8), w, 0.07, 0.02, 0.0, y + 0.12, 0.01);
            for a in 0..n {
                let p = v3((a as f32 + 0.5 - n as f32 * 0.5) * 0.24, y, 0.1); k.cyl(gloss(rng.pick(&SWEETS)), 0.05, 0.075, p, p + Vec3::Y * 0.17, 6, false);
                for i in 0..5 {
                    let t = i as f32 * 1.25 + a as f32; leaf(k, BLADE.tint(rng.pick(&GREENS)), p + Vec3::Y * 0.15, v3(t.cos() * 0.13, rng.r(-0.05, 0.2), t.sin().abs() * 0.15), 0.07, 0.05);
                }
                if rng.chance(0.5) { let c = gloss(rng.pick(&BLOOMS)); let q = p + v3(rng.r(-0.05, 0.05), 0.3, 0.04); k.cyl(BLADE.tint(GREENS[0]), 0.009, 0.007, p + Vec3::Y * 0.15, q, 3, false); bead(k, c, Vec3::splat(0.035), q, false); }
            }
        });
    }
    /// Hang lamps until nobody has to walk in the dark.
    fn lights(&mut self) {
        let mut order: Vec<usize> = (0..N * QUAY + N).filter(|&c| { let k = self.t.cells[c].kind; k.walkable() && !matches!(k, Kind::Room(_)) }).collect();
        order.sort_by_key(|&c| (self.t.cells[c].kind != Kind::Under, dice(c, 51).0.wrapping_mul(0x2545f491)));
        for c in order {
            let (i, j) = (c % N, c / N); let cell = self.t.cells[c]; let m = self.t.centre(i, j); let y = cell.y + match cell.kind { Kind::Stairs(_) => 0.75, Kind::Street(_) => 0.375, _ => 0.0 };
            let mut rng = dice(c, 52); let under = cell.kind == Kind::Under;
            if !self.dark(v3(m.x, y + 2.6, m.y), if under { 8.0 } else { 13.4 }) { continue; }
            if under {
                let p = v3(m.x, y + 2.75, m.y); wire(self.k, WIRE, 0.008, p, p - Vec3::Y * 0.2, 0.0, 1); bead(self.k, LAMP.glow(0.4), v3(0.05, 0.065, 0.05), p - Vec3::Y * 0.26, true); // nobody has ever switched it off
                self.lamps.push(Lamp { pos: p - Vec3::Y * 0.36, color: Lamp::WARM * 0.3, day: true }); continue;
            }
            for f in self.look[c].clone() {
                let fr = &self.t.fronts[f]; if !fr.street { continue; } let at = |f: &crate::town::Front, t: f32| f.x0 + (f.x1 - f.x0) * t; let mut done = false;
                for t in [0.5, 0.25, 0.75, 0.12, 0.88] {
                    let x = at(&self.t.fronts[f], t); let h = self.t.fronts[f].ground(x) + rng.r(2.65, 2.95);
                    let (g, x) = if h + 0.32 < self.t.fronts[f].y1 { (f, x) } else if let Some(u) = self.up(f) { (u, at(&self.t.fronts[u], t)) } else { continue };
                    let h = h.max(self.t.fronts[g].y0 + 0.2);
                    let q = self.t.fronts[g].at(x, h, 0.4); if landing(q) || !self.free(v2(q.x, q.z), 0.2, h - 0.1, h + 0.2) || !self.bare(g, x - 0.16, x + 0.16, h - 0.2, h + 0.3) { continue; }
                    self.t.fronts[g].claim(x - 0.16, x + 0.16, h - 0.2, h + 0.3); let mut bulb = q; self.on(g, 0.0, 0.0, 0.0, 0.0, |k| bulb = lantern(k, &mut rng, x, h));
                    self.lamps.push(Lamp { pos: bulb, color: Lamp::WARM * rng.r(0.9, 1.2), day: false }); done = true; break;
                }
                if done { break; }
            }
        }
    }
}

// ───────────────────────── pipes, boxes and paint ─────────────────────────
/// Electricity meters, `n` by `m`, with everybody's cables pouring into them from `up` above the middle.
fn meters(k: &mut Kit, rng: &mut Rng, n: i32, m: i32, up: f32) {
    let (w, h) = (0.27, 0.37); k.bx(WOODP.shade(0.75), n as f32 * w + 0.1, m as f32 * h + 0.1, 0.03, 0.0, 0.0, 0.015); let to = rng.r(-0.3, 0.3);
    for a in 0..n { for b in 0..m {
        if rng.chance(0.06) { continue; } let (x, y) = ((a as f32 + 0.5 - n as f32 * 0.5) * w, (b as f32 + 0.5 - m as f32 * 0.5) * h); let c = rng.pick(&[0xb8bab4, 0xd0ccc0, 0x9aa0a0, 0x8a9a8a]);
        k.bx(mat(L_METAL, c, 0.5, 0.2), 0.215, 0.3, 0.12, x, y, 0.09); disc(k, GLASS, v3(x, y + 0.05, 0.154), 0.072, 9); disc(k, gloss(0xf0eee4), v3(x, y + 0.05, 0.158), 0.05, 7);
        k.rect_xy(gloss(rng.pick(&[0xffd23f, 0xf4f0e6, 0xe8304a])), x - 0.06, x + 0.06, y - 0.1, y - 0.06, 0.154);
        let (p, q) = (v3(x + rng.r(-0.05, 0.05), y + 0.15, 0.09), v3(x * 0.5 + rng.r(-0.1, 0.1), m as f32 * h * 0.5 + 0.22, rng.r(0.04, 0.12))); wire(k, WIRE, 0.012, p, q, rng.r(-0.06, 0.03), 1);
        wire(k, WIRE, 0.012, q, v3(to + rng.r(-0.1, 0.1), up, 0.05), rng.r(-0.1, 0.1), 2);
    } }
}
/// Street names, and the cells they are put up in.
const NAMES: [(usize, usize, &str, &str); 20] = [
    (29, 24, "ESCADARIA", "DOCE"), (27, 33, "LARGO DO", "REI"), (13, 49, "BECO DO", "SUSPIRO"), (22, 49, "BECO DA", "JUJUBA"), (30, 49, "RUA DO", "SONHO"),
    (39, 49, "BECO DO", "PUDIM"), (42, 49, "RUA DO", "MERCADO"), (47, 48, "LADEIRA DO", "MELADO"), (24, 43, "TRAVESSA DAS", "SOMBRINHAS"), (26, 39, "TRAVESSA DO", "QUINDIM"),
    (16, 27, "VIELA DO", "CHURRO"), (45, 27, "VIELA DA", "PIPOCA"), (13, 21, "CAMPO DO", "URSINHO"), (28, 4, "MIRANTE DA", "GOIABA"), (44, 14, "BECO DO", "BRIGADEIRO"),
    (10, 10, "BECO DO", "ALFAJOR"), (53, 32, "VIELA DO", "CARAMELO"), (5, 38, "LADEIRA DO", "BEIJINHO"), (31, 14, "PASSEIO DO", "PIRULITO"), (38, 31, "BECO DO", "SORVETE"),
];
impl Dress<'_> {
    /// Enamel plates with the names of the streets, so that one can at least say where one is lost.
    fn names(&mut self) {
        for (n, &(i, j, a, b)) in NAMES.iter().enumerate() {
            let mut rng = dice(n, 73); let w = a.len().max(b.len()) as f32 * 0.09 + 0.16; let ink = gloss(0xfff8ec);
            for f in self.round((i as i32, j as i32)) {
                let fr = &self.t.fronts[f]; if !fr.street { continue; } let y = fr.g0.max(fr.g1) + 2.0; let Some(x) = self.spot(f, &mut rng, w, y, y + 0.42) else { continue };
                self.t.fronts[f].claim(x - w * 0.5, x + w * 0.5, y, y + 0.42);
                self.on(f, x, y, 0.0, 0.0, |k| {
                    k.bx(ink, w, 0.4, 0.014, 0.0, 0.2, 0.01).bx(gloss(0x1f4f9c), w - 0.035, 0.365, 0.016, 0.0, 0.2, 0.012); write(k, ink, a, 0.0, 0.26, 0.022, 0.075);
                    write(k, ink, b, 0.0, 0.07, 0.022, 0.125);
                });
                break;
            }
        }
    }
    /// Everything in a box that hums: meters and air conditioners, and the washing that dries in their warm air.
    fn boxes(&mut self) {
        let mut left = 18; let n = self.t.fronts.len();
        for f in (0..n).map(|f| f * 1987 % n) {
            let fr = &self.t.fronts[f]; if left == 0 || !fr.street || (fr.g0 - fr.g1).abs() > 0.8 { continue; } let mut rng = dice(f, 71);
            let (g, x) = (fr.g0.max(fr.g1), (fr.x0 + fr.x1) * 0.5 + rng.r(-0.5, 0.5)); let (n, m) = (3 + rng.below(3) as i32, 2 + rng.below(2) as i32);
            let (w, h) = (n as f32 * 0.27 + 0.14, m as f32 * 0.37 + 0.14); let y = g + 1.05 + h * 0.5; let up = (fr.y1 - 0.15 - y).min(h * 0.5 + 1.1); let p = fr.at(x, g, 0.0);
            if up < h * 0.5 + 0.3 || landing(p) || !(self.thick(p) || rng.chance(0.3)) || !self.bare(f, x - w * 0.5, x + w * 0.5, y - h * 0.5, y + up) { continue; } left -= 1;
            self.t.fronts[f].claim(x - w * 0.5, x + w * 0.5, y - h * 0.5, y + up); self.on(f, x, y, 0.0, 0.0, |k| meters(k, &mut rng, n, m, up));
            self.paint(f, self.at.stains[0], x, y - h * 0.5 - 0.3, w * 0.8, 0.7, 0x3a2a1c, 0.5, 0.0);
        }
        // air conditioners, and washing under the windows
        for f in 0..n {
            let fr = &self.t.fronts[f]; let g = fr.g0.max(fr.g1); if !fr.open || fr.street || fr.y0 < g + 1.4 || fr.x1 - fr.x0 < 2.2 { continue; } let mut rng = dice(f, 72);
            let (l, y0) = (fr.x1 - fr.x0, fr.y0);
            if rng.chance(0.07) {
                let x = if rng.chance(0.5) { fr.x0 + 0.5 } else { fr.x1 - 0.5 }; let y = y0 + rng.r(1.1, 1.9);
                if y - 0.55 < g + 2.4 || !self.bare(f, x - 0.42, x + 0.42, y - 0.55, y + 0.3) { continue; } self.t.fronts[f].claim(x - 0.42, x + 0.42, y - 0.55, y + 0.3);
                self.on(f, x, y, 0.0, 0.0, |k| cooler(k, &mut rng)); let h = (y - 0.5 - y0).min(1.2);
                if h > 0.4 { self.paint(f, self.at.stains[0], x + 0.25, y - 0.45 - h * 0.5, 0.3, h, 0x2a2a20, 0.55, 0.0); }
            }
            else if rng.chance(0.08) {
                let Some(&b) = fr.busy.first() else { continue }; let y = b[2] - 0.02; let (a, c) = ((fr.x0 + 0.15).max(b[0] - 0.5), (fr.x1 - 0.15).min(b[1] + 0.5));
                if y - 0.95 < g + 2.3 || l < 2.4 { continue; } let q = fr.at((a + c) * 0.5, y, 0.5); if !self.free(v2(q.x, q.z), 0.3, y - 0.9, y) { continue; }
                self.on(f, 0.0, 0.0, 0.0, 0.0, |k| {
                    for x in [a, c] { k.cyl(WOODP, 0.015, 0.015, v3(x, y - 0.06, 0.0), v3(x, y, 0.56), 3, false); } let (p, q) = (v3(a, y, 0.5), v3(c, y, 0.5)); washing(k, &mut rng, p, q, 0.04);
                });
            }
        }
    }
    /// Rain from the roofs, and drinking water to the kitchens.
    fn pipes(&mut self) {
        // from the roof down to the ground, stepping back in under whatever leans out
        for c in 0..N * N { let l = self.look[c].clone(); let mut n = 0; while n < l.len() {
            let mut e = n; while let Some(u) = self.up(l[e]) { if e + 1 < l.len() && l[e + 1] == u { e += 1; } else { break; } } let col = &l[n..=e]; n = e + 1; let mut rng = dice(col[0], 61);
            let fr = &self.t.fronts[col[0]]; if !fr.street || !rng.chance(0.16) || landing(fr.at(fr.x0, fr.y0, 0.1)) { continue; }
            let left = rng.chance(0.5); let x = |d: &Self, f: usize| if left { d.t.fronts[f].x0 + 0.17 } else { d.t.fronts[f].x1 - 0.17 }; let foot = self.foot(col[0], x(self, col[0]));
            if !col.iter().all(|&f| { let fr = &self.t.fronts[f]; self.bare(f, x(self, f) - 0.07, x(self, f) + 0.07, fr.y0.max(foot) + 0.05, fr.y1 - 0.05) }) { continue; }
            let mut p = Vec::new();
            for (m, &f) in col.iter().enumerate().rev() {
                let at = x(self, f); let fr = &mut self.t.fronts[f]; let (y0, y1) = (fr.y0.max(if m == 0 { foot } else { fr.y0 }), fr.y1); fr.claim(at - 0.09, at + 0.09, y0, y1);
                p.push(fr.at(at, y1 - if m + 1 == col.len() { 0.02 } else { 0.3 }, 0.08)); p.push(fr.at(at, if m == 0 { y0 + 0.2 } else { y0 - 0.12 }, 0.08));
                if m == 0 { p.push(fr.at(at, y0 + 0.11, 0.2)); }
            }
            let m = rng.pick(&[PVC, PVC, PVC.tint(0x9aa0a4), RUST, PVC.tint(0x8a5a3a), PVC.tint(0x6f9ab8)]); pipe(self.k, m, rng.r(0.035, 0.05), &p);
            if rng.chance(0.5) { let at = x(self, col[0]); self.paint(col[0], self.at.stains[3], at, foot + 0.2, 0.5, 0.5, 0x4a5a2a, 0.6, 0.0); }
        } }
        // water, along the walls at knee height or over the doors, one pipe for every family
        let mut f = 0; while f < self.t.fronts.len() {
            let mut e = f; let same = |a: &crate::town::Front, b: &crate::town::Front| a.lot == b.lot && a.side == b.side && a.storey == b.storey && b.street && (a.x1 - b.x0).abs() < 0.01;
            while e + 1 < self.t.fronts.len() && same(&self.t.fronts[e], &self.t.fronts[e + 1]) { e += 1; } let run = f..=e; f = e + 1; let mut rng = dice(e, 62);
            let fr = &self.t.fronts[*run.start()]; if !fr.street || !rng.chance(0.2) || landing(fr.at(fr.x0, fr.y0, 0.1)) { continue; }
            let (h, n, m) = (if rng.chance(0.6) { rng.r(0.25, 0.5) } else { rng.r(2.2, 2.4) }, 1 + rng.below(2) + rng.below(2), rng.pick(&[PVC, PVC.tint(0x4f86c0), PVC.tint(0x8a6a4a), RUST]));
            let mut p: Vec<(usize, f32, f32)> = Vec::new();
            for f in run {
                let fr = &self.t.fronts[f]; let (y0, y1) = (fr.g0.min(fr.g1) + h - 0.04, fr.g0.max(fr.g1) + h + 0.06 * n as f32); if y1 > fr.y1 - 0.1 { continue; } let mut v = vec![(fr.x0, fr.x1)];
                for b in &fr.busy { if b[3] > y0 && b[2] < y1 { v = v.into_iter().flat_map(|(a, c)| [(a, c.min(b[0] - 0.05)), (a.max(b[1] + 0.05), c)]).filter(|r| r.1 - r.0 > 0.1).collect(); } }
                for (a, b) in v { match p.last_mut() { Some(l) if l.2 == a => l.2 = b, _ => p.push((f, a, b)) } }
            }
            for (f, a, b) in p {
                if b - a < 0.7 { continue; } let fr = &self.t.fronts[f]; let (slope, g, x0, top) = ((fr.g1 - fr.g0) / (fr.x1 - fr.x0), fr.g0, fr.x0, fr.y1); let ground = |x: f32| g + slope * (x - x0);
                let (a, b) = (a + 0.06, b - 0.06); let tap = if h < 1.0 && rng.chance(0.4) { Some(rng.r(a, b)) } else { None };
                self.on(f, 0.0, 0.0, 0.0, 0.0, |k| {
                    for i in 0..n {
                        let (y, z, u) = (h + i as f32 * 0.06, 0.035, i as f32 * 0.05); let (p, q) = (v3(a + u, ground(a + u) + y, z), v3(b - u, ground(b - u) + y, z));
                        if h < 1.0 {
                            pipe(k, m, 0.018, &[v3(p.x, ground(a) - 0.05, z), p, q, v3(q.x, ground(b) - 0.05, z)]);
                        } else { pipe(k, m, 0.018, &[v3(p.x, top - 0.02, z), p, q, v3(q.x, q.y, -0.02)]); }
                    }
                    let mut x = a + 0.5; while x < b - 0.3 { let (y, t) = (ground(x) + h, 0.06 * n as f32); k.rect_xy(TIN, x - 0.016, x + 0.016, y - 0.045, y + t - 0.015, 0.058); x += 1.1; }
                    if let Some(x) = tap {
                        let y = ground(x) + h; pipe(k, TIN, 0.014, &[v3(x, y, 0.03), v3(x, y + 0.02, 0.15), v3(x, y - 0.05, 0.17)]);
                        k.cyl(gloss(0x2f6fc8), 0.035, 0.035, v3(x, y + 0.05, 0.1), v3(x, y + 0.065, 0.1), 6, true).cyl(TIN, 0.008, 0.008, v3(x, y, 0.1), v3(x, y + 0.05, 0.1), 3, false);
                    }
                });
            }
        }
    }
    /// The big picture, on the few walls with room for it: half on this side of a joint, half on the other.
    fn murals(&mut self) {
        let r = self.at.mural; let half = (r.u0 + r.u1) * 0.5; let mut done: Vec<Vec3> = Vec::new(); let n = self.t.fronts.len();
        for f in (0..n - 1).map(|f| f * 1987 % (n - 1)) {
            let (a, b) = (&self.t.fronts[f], &self.t.fronts[f + 1]);
            if done.len() > 5 || !a.open || !b.open || (a.lot, a.side, a.storey) != (b.lot, b.side, b.storey) || (a.x1 - b.x0).abs() > 0.01 { continue; }
            let (g, m) = (a.g0.max(a.g1).max(b.g0).max(b.g1), a.x1); let w = ((a.x1 - a.x0).min(b.x1 - b.x0) - 0.15).min(r.aspect * 1.1);
            let (h, y) = (w * 2.0 / r.aspect, a.y0.max(b.y0).max(g + 0.45) + 0.1); let p = a.at(m, y, 0.0);
            if y > g + 4.2 || landing(p) || done.iter().any(|q| q.distance(p) < 26.0) || !self.bare(f, m - w, m, y, y + h) || !self.bare(f + 1, m, m + w, y, y + h) { continue; } done.push(p);
            for (f, r, x) in [(f, Rect { u1: half, aspect: r.aspect * 0.5, ..r }, m - w * 0.5), (f + 1, Rect { u0: half, aspect: r.aspect * 0.5, ..r }, m + w * 0.5)] {
                self.t.fronts[f].busy.push([x - w * 0.5, x + w * 0.5, y, y + h]); self.paint(f, r, x, y + h * 0.5, w, h, 0xffffff, 1.0, 0.0);
            }
        }
    }
    /// Paint, paper, water and dirt.
    fn paintwork(&mut self) {
        let mut last = 0;
        for f in 0..self.t.fronts.len() {
            let fr = &self.t.fronts[f]; if !fr.open { continue; } let mut rng = dice(f, 81); let (x0, x1, y0, y1, g0, g1) = (fr.x0, fr.x1, fr.y0, fr.y1, fr.g0, fr.g1);
            let (l, hi, lo, xm) = (x1 - x0, g0.max(g1), g0.min(g1), (x0 + x1) * 0.5); let st = self.at.stains;
            if fr.street {
                let what = rng.f() * if self.thick(fr.at(xm, hi, 0.2)) { 0.75 } else { 1.0 };
                if what < 0.26 { // somebody's name
                    last = (last + 1 + rng.below(3)) % self.at.tags.len(); let r = self.at.tags[last]; let y = hi + rng.r(0.9, 1.5); let w = (l - 0.2).min(rng.r(1.7, 2.7));
                    for w in [w, 1.25] {
                        let h = w / r.aspect;
                        if let Some(x) = self.spot(f, &mut rng, w * 0.94, y - h * 0.5, y + h * 0.5) {
                            self.t.fronts[f].claim(x - w * 0.46, x + w * 0.46, y - h * 0.5, y + h * 0.5); let c = rng.pick(&SPRAY); self.paint(f, r, x, y, w, h, c, 0.94, rng.r(-0.05, 0.05)); break;
                        }
                    }
                } else if what < 0.38 { // the King was here
                    let r = if rng.chance(0.3) { self.at.king } else { self.at.bear }; let h = rng.r(0.9, 1.6);
                    for h in [h, 0.7] {
                        let w = h * r.aspect; let y = hi + 0.35 + h * 0.5;
                        if let Some(x) = self.spot(f, &mut rng, w * 0.9, y - h * 0.5, y + h * 0.45) {
                            self.t.fronts[f].claim(x - w * 0.42, x + w * 0.42, y - h * 0.5, y + h * 0.45); self.paint(f, r, x, y, w, h, rng.pick(&SPRAY), 0.94, rng.r(-0.04, 0.04)); break;
                        }
                    }
                } else if what < 0.58 { // and what is on this week
                    let n = 1 + rng.below(4); let y = hi + rng.r(1.35, 1.6); let r = rng.below(6);
                    for n in (1..=n).rev() {
                        let w = n as f32 * 0.47; let Some(x) = self.spot(f, &mut rng, w, y - 0.33, y + 0.33) else { continue }; self.t.fronts[f].claim(x - w * 0.5, x + w * 0.5, y - 0.33, y + 0.33);
                        for i in 0..n {
                            let p = self.at.posters[(r + i / 2) % self.at.posters.len()];
                            self.paint(f, p, x + (i as f32 + 0.5) * 0.47 - w * 0.5, y + rng.r(-0.03, 0.03), 0.43, 0.645, 0xffffff, 0.96, rng.r(-0.05, 0.05));
                        }
                        break;
                    }
                }
                if self.t.fronts[f].doors.is_empty() && rng.chance(0.08) {
                    let h = rng.r(0.5, 0.95); let tilt = ((g1 - g0) / l).atan(); let (r, c, a) = if rng.chance(0.35) { (st[3], 0x46602a, 0.7) } else { (st[1], 0x3a2c20, rng.r(0.4, 0.65)) };
                    self.paint(f, r, xm, (g0 + g1) * 0.5 + h * 0.5 - 0.08, l / tilt.cos(), h, c, a, tilt);
                }
            }
            if y1 - y0 > 1.8 && rng.chance(if self.t.fronts[f].street { 0.13 } else { 0.03 }) {
                let (w, h) = (rng.r(0.5, 1.3), rng.r(0.8, 1.7).min(y1 - 0.2 - y0.max(lo))); let x = rng.r(x0 + w * 0.5, x1 - w * 0.5);
                if self.bare(f, x - w * 0.4, x + w * 0.4, y1 - 0.2 - h, y1 - 0.2) {
                    self.paint(f, st[0], x, y1 - 0.17 - h * 0.5, w, h, rng.pick(&[0x2a241e, 0x1e2018, 0x3a2a1e]), rng.r(0.35, 0.6), 0.0);
                }
            }
            if let Some(&b) = self.t.fronts[f].busy.first() {
                if b[2] > hi + 0.5 && rng.chance(0.09) {
                    let (w, h) = ((b[1] - b[0]) * 0.9, rng.r(0.5, 0.9)); let y = b[2] + 0.02 - h * 0.5;
                    if y - h * 0.5 > lo { self.paint(f, st[0], (b[0] + b[1]) * 0.5, y, w, h, 0x2a241e, rng.r(0.35, 0.55), 0.0); }
                }
            }
        }
    }
}

// ───────────────────────── strung across ─────────────────────────
impl Dress<'_> {
    /// From the middle of a row of cells, a line to the walls on both sides, at a given height.
    fn wall_to_wall(&self, m: Vec3, d: Vec3) -> Option<(Vec3, Vec3)> { let step = |d: Vec3| self.across(m + d * -0.31, d, 3.4); Some((step(-d)?, step(d)?)) }
    /// Bunting, bulbs, washing, umbrellas, and what got caught.
    fn strung(&mut self) {
        let mut rng = Rng(2024);
        // the square under a big top of lights, hung from a mast on the water tank
        let top = v3(0.0, SQUARE_Y + 9.6, 0.0); self.k.cyl(gloss(0xf4f0e6), 0.07, 0.045, v3(0.0, SQUARE_Y + 5.6, 0.0), top + Vec3::Y * 0.5, 6, false);
        bead(self.k, gloss(0xffd23f), Vec3::splat(0.2), top + Vec3::Y * 0.6, true);
        for i in 0..22 {
            let a = i as f32 / 22.0 * TAU + rng.r(-0.05, 0.05); let mut hit = None;
            for drop in [2.4, 3.2, 4.0, 4.8] { let d = v3(a.sin(), 0.0, a.cos()); let y = top.y - drop; if let Some(q) = self.across(v3(0.0, y, 0.0) + d * 10.0, d, 11.0) { hit = Some(q); break; } }
            if let Some(q) = hit { let s = top.distance(q) * 0.055; if self.hangs(top, q, s, 2.0) { garland(self.k, &mut rng, top, q, s, if i % 2 == 0 { Trim::Bulbs } else { Trim::Flags }); } }
        }
        // flags and lights over the market street and the stairs, washing over the alleys
        for f in 0..self.t.fronts.len() {
            let fr = &self.t.fronts[f]; let g = fr.g0.max(fr.g1); if !fr.open || fr.y1 < g + 3.9 || fr.x1 - fr.x0 < 1.6 || fr.cell.1 > QUAY as i32 { continue; } let mut rng = dice(f, 91);
            let (i, j) = (fr.cell.0 as usize, fr.cell.1 as usize); let out = fr.xf.z_axis.truncate();
            let market = (35..=50).contains(&i) && (36..=50).contains(&j); let stairs = FLIGHTS.iter().any(|q| i >= q.0 && i < q.0 + 3 && j + 1 >= q.1 && j <= q.2 + 1);
            let within = |p: [usize; 4]| i >= p[0] && j >= p[1] && i <= p[2] && j <= p[3]; if within(SQUARE) { continue; }
            let n = if market { ((fr.x1 - fr.x0) / 0.95).round() as i32 } else { 1 };
            for n in (0..n).map(|m| (m as f32 + 0.5) / n as f32) {
                let fr = &self.t.fronts[f]; let x = fr.x0 + (fr.x1 - fr.x0) * if market { n } else { rng.r(0.25, 0.75) }; let y = g + if market { 4.3 + rng.r(-0.35, 0.9) } else { rng.r(3.8, 5.6) };
                if y > fr.y1 - 0.1 || y < fr.y0 { continue; } let p = fr.at(x, y, 0.03);
                let d = (out + fr.xf.x_axis.truncate() * if market { rng.r(-0.12, 0.12) } else { rng.r(-0.3, 0.3) }).normalize();
                if market || stairs {
                    if fr.side == 0 || fr.side == 3 || stairs && !rng.chance(0.5) { continue; } let Some(q) = self.across(p, d, 11.5) else { continue }; let s = p.distance(q) * 0.05;
                    if self.hangs(p, q, s, 3.0) { let what = if rng.chance(0.25) { Trim::Bulbs } else if j < 40 { Trim::Ribbons } else { Trim::Flags }; garland(self.k, &mut rng, p, q, s, what); }
                }
                else if rng.chance(0.4) { let Some(q) = self.across(p, d, 5.6) else { continue }; if self.hangs(p, q, 0.12, 3.66) { washing(self.k, &mut rng, p, q, 0.1); } }
            }
        }
        // one alley under umbrellas, one under sweets the size of pillows
        for (sweets, j, i0, i1) in [(false, 43, 15, 23), (true, 39, 18, 25)] {
            let y = self.t.cell(i0 as i32, j).y; let (a, b) = (self.t.centre(i0, j as usize), self.t.centre(i1, j as usize)); let n = (a.distance(b) / if sweets { 1.35 } else { 0.95 }) as i32;
            for c in 0..=n {
                let t = c as f32 / n as f32 * (i1 - i0) as f32; let i = (t as usize).min(i1 - i0 - 1); let (p, q) = (self.t.centre(i0 + i, j as usize), self.t.centre(i0 + i + 1, j as usize));
                let m = p.lerp(q, t - i as f32); let d = (q - p).normalize(); let side = v3(-d.y, 0.0, d.x); let h = y + rng.r(3.75, 3.95); let m = v3(m.x, h, m.y);
                if c % 2 == 0 { if let Some((a, b)) = self.wall_to_wall(m, side) { wire(self.k, WIRE, 0.008, a, b, 0.1, 5); } }
                for &s in if sweets { &[-0.8, 0.75][..] } else { &[-1.02, 0.0, 1.02] } {
                    let p = m + side * (s + rng.r(-0.1, 0.1)) + v3(0.0, rng.r(-0.12, 0.1), 0.0); if !self.free(v2(p.x, p.z), 0.42, p.y - 0.6, p.y + 0.1) { continue; }
                    if sweets {
                        let r = rng.r(0.16, 0.24); let hex = rng.pick(&SWEETS); wire(self.k, WIRE, 0.006, p + Vec3::Y * 0.1, p - Vec3::Y * (0.35 - r), 0.0, 1);
                        let old = self.k.push(Mat4::from_translation(p - Vec3::Y * 0.35) * Mat4::from_rotation_y(rng.r(0.0, TAU)) * Mat4::from_rotation_z(rng.r(-0.3, 0.3)));
                        sweet(self.k, gloss(hex).glow(0.09), r);
                        for x in [-0.45, 0.45] { self.k.cyl(gloss(0xfff6ea).glow(0.05), r * 0.95, r * 0.95, v3(x * r - 0.02, 0.0, 0.0), v3(x * r + 0.02, 0.0, 0.0), 8, false); } self.k.pop(old);
                    } else { umbrella(self.k, &mut rng, p, 0.6); }
                }
            }
        }
        // what always ends up hanging over a cable
        let l = self.spans.clone(); let mut hung: Vec<Vec3> = Vec::new(); let mut kites = 0;
        for (n, &(a, b, s)) in l.iter().enumerate() {
            let mut rng = dice(n, 95); let p = sag(a, b, s, rng.r(0.35, 0.65)); let Some(y) = self.below(p) else { continue }; let Some((i, j)) = self.t.find(p.x, p.z) else { continue };
            if !self.t.cells[j * N + i].kind.walkable() || hung.iter().any(|h| h.distance(p) < 11.0) { continue; }
            if p.y - y > 3.9 && p.y - y < 6.5 && hung.len() < 11 {
                hung.push(p); let d = (b - a).normalize_or_zero();
                for s in [-1.0, 1.0] {
                    let q = p + d * s * 0.09 - Vec3::Y * rng.r(0.3, 0.6); wire(self.k, mat(L_FLAT, 0xf4f0e6, 0.8, 0.0), 0.007, p, q, 0.0, 1); let h = rng.r(0.36, 0.44);
                    let old = self.k.push(Mat4::from_translation(q - Vec3::Y * h * 0.86) * Mat4::from_rotation_y(rng.r(0.0, TAU)) * Mat4::from_rotation_z(rng.r(-0.25, 0.25)));
                    gummy(self.k, rng.pick(&SWEETS), h); self.k.pop(old);
                }
            }
            else if p.y - y > 4.0 && kites < 6 && rng.chance(0.3) {
                kites += 1; hung.push(p); let turn = Mat4::from_rotation_y(rng.r(0.0, TAU)) * Mat4::from_rotation_z(rng.r(0.3, 0.9)); kite(self.k, &mut rng, Mat4::from_translation(p) * turn);
            }
        }
    }

    /// Underfoot: wrappers, puddles, manholes, gutters, weeds and a game that never ends.
    fn ground(&mut self) {
        let flat = |c: crate::town::Cell| matches!(c.kind, Kind::Open | Kind::Under); let mut lids = 0;
        for j in 0..=QUAY { for i in 0..N {
            let c = self.t.cells[j * N + i]; if !c.kind.walkable() || matches!(c.kind, Kind::Room(_)) { continue; } let mut rng = dice(j * N + i, 101); let q = self.t.quad(i, j);
            let h = Town::slope(c);
            let spot = |rng: &mut Rng| {
                let (u, v) = (rng.r(0.1, 0.9), rng.r(0.1, 0.9)); let p = q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v);
                let y = (h[0] * (1.0 - u) + h[1] * u) * (1.0 - v) + (h[3] * (1.0 - u) + h[2] * u) * v; (p, y)
            };
            // litter: wrappers, mostly
            if !matches!(c.kind, Kind::Stairs(_)) {
                for _ in 0..rng.below(3) {
                    let (p, y) = spot(&mut rng); let a = rng.r(0.0, TAU); let (d, e) = (v3(a.cos(), 0.0, a.sin()), v3(-a.sin(), 0.0, a.cos())); let m = gloss(rng.pick(&SWEETS));
                    let p = v3(p.x, y + 0.012, p.y); let w = rng.r(0.02, 0.035); if self.below(p + Vec3::Y * 0.3).is_none_or(|f| f > y + 0.05) { continue; }
                    self.k.quad(m, p - d * 0.03 - e * w, p - d * 0.03 + e * w, p + d * 0.03 + e * w, p + d * 0.03 - e * w);
                    for s in [-1.0, 1.0] { tri(self.k, m, p + d * s * 0.03, p + d * s * 0.075 - e * 0.03 + Vec3::Y * 0.012, p + d * s * 0.075 + e * 0.03 + Vec3::Y * 0.006); }
                }
            }
            if c.kind == Kind::Open && j < QUAY && rng.chance(0.11) { // rain that has nowhere to go
                let (p, y) = spot(&mut rng); let (w, a, b) = (rng.r(0.45, 0.8), rng.r(0.0, TAU), rng.r(0.0, TAU));
                let level = |n: i32| { let t = n as f32 * PI * 0.2; self.below(v3(p.x + t.cos() * w * 1.1, y + 0.3, p.y + t.sin() * w * 1.1)).is_some_and(|g| (g - y).abs() < 0.01) };
                if !self.free(p, w, y + 0.1, y + 0.6) || !(0..10).all(level) { continue; }
                let m = Mat4::from_translation(v3(p.x, y, p.y)) * Mat4::from_rotation_y(rng.r(0.0, TAU)) * Mat4::from_rotation_x(-PI * 0.5);
                let old = self.dk.push(m); decal(self.dk, self.at.stains[2], 0.0, 0.0, 0.012, w * 3.0, w * 2.3, 0x2a2724, 0.55, 0.0, 0.5); self.dk.pop(old);
                let old = self.k.push(m);
                let rim = |i: i32| { let t = i as f32 / 18.0 * TAU; let r = w * (0.76 + 0.2 * (t * 2.0 + a).sin() + 0.12 * (t * 3.0 + b).sin()); v3(t.cos() * r, t.sin() * r * 0.7, 0.018) };
                for i in 0..18 { tri(self.k, mat(L_FLAT, 0x7d8890, 0.03, 0.5), v3(0.0, 0.0, 0.018), rim(i), rim(i + 1)); } self.k.pop(old);
            }
            else if flat(c) && j < QUAY && lids < 24 && rng.chance(0.045) {
                let (p, y) = spot(&mut rng); if !self.free(p, 0.45, y + 0.1, y + 0.6) { continue; } lids += 1;
                let old = self.k.push(Mat4::from_translation(v3(p.x, y, p.y)) * Mat4::from_rotation_y(rng.r(0.0, TAU)) * Mat4::from_rotation_x(-PI * 0.5)); let m = mat(L_METAL, 0x5a5650, 0.55, 0.7);
                let k = &mut *self.k;
                for x in [-0.23, 0.23] { disc(k, m, v3(x, 0.27, 0.012), 0.12, 10); } disc(k, m.shade(0.55), v3(0.0, 0.0, 0.013), 0.34, 18); disc(k, m, v3(0.0, 0.0, 0.016), 0.3, 18);
                for (x, y, r) in [(-0.11, 0.06, 0.035), (0.11, 0.06, 0.035), (0.0, -0.06, 0.05)] { disc(k, m.shade(0.4), v3(x, y, 0.019), r, 8); } self.k.pop(old);
            }
        } }
        // hopscotch, up to the bear's head
        let mut done: Vec<Vec2> = Vec::new();
        for c in (0..N * QUAY).map(|c| c * 1987 % (N * QUAY)) {
            let (i, j) = (c % N, c / N); let p = self.t.centre(i, j); let y = self.t.cells[c].y;
            if done.len() > 4 || self.t.cells[c].kind != Kind::Open || done.iter().any(|q| q.distance(p) < 24.0) { continue; }
            let like = |a: usize, b: usize| { let c = self.t.cells[b * N + a]; c.kind == Kind::Open && c.y == y };
            if i == 0 || j == 0 || i + 1 == N || (i <= PITCH[2] && (PITCH[1]..=PITCH[3]).contains(&j)) { continue; }
            let (a, b) = if like(i, j - 1) && like(i, j + 1) { (0, 1) } else if like(i - 1, j) && like(i + 1, j) { (1, 0) } else { continue };
            let up = (self.t.centre(i - a, j - b) - self.t.centre(i + a, j + b)).normalize();
            if ![-1.5, 0.0, 1.5].iter().all(|t| self.free(p + up * *t, 0.62, y + 0.05, y + 1.0)) { continue; } done.push(p);
            let old = self.k.push(Mat4::from_translation(v3(p.x, y + 0.014, p.y)) * Mat4::from_rotation_y((-up.x).atan2(-up.y)) * Mat4::from_rotation_x(-PI * 0.5)); let m = paint(0xfaf4e4);
            let k = &mut *self.k;
            for (n, &(x, y)) in [(0.0, 0.0), (0.0, 1.0), (0.0, 2.0), (-0.5, 3.0), (0.5, 3.0), (0.0, 4.0), (-0.5, 5.0), (0.5, 5.0), (0.0, 6.0)].iter().enumerate() {
                let (x, y, h) = (x * 0.42, y * 0.42 - 1.75, 0.21); write(k, paint(SWEETS[n % 8]), &(n + 1).to_string(), x, y + 0.09, 0.0, 0.23);
                for (a, b, c, d) in [(-h, h, 0.0, 0.025), (-h, h, 0.4, 0.425), (-h, 0.025 - h, 0.0, 0.42), (h - 0.025, h, 0.0, 0.42)] { k.rect_xy(m, x + a, x + b, y + c, y + d, 0.001); }
            }
            for (x, y, r) in [(0.0, 1.46, 0.27), (-0.2, 1.7, 0.1), (0.2, 1.7, 0.1)] { disc(k, paint(0xff3b6b), v3(x, y, 0.001), r, 12); }
            for x in [-0.09, 0.09] { disc(k, m, v3(x, 1.52, 0.003), 0.03, 6); } disc(k, m, v3(0.0, 1.4, 0.003), 0.05, 8); self.k.pop(old);
        }
        // the King's face on the quay, for whoever comes down by parachute to aim at
        let old = self.k.push(Mat4::from_translation(v3(0.0, 0.012, 69.2)) * Mat4::from_rotation_x(-PI * 0.5)); let k = &mut *self.k; let (white, red, dark, gold) = (0xd6d1c6, 0xb94354, 0x43363a, 0xd6ab4a);
        let mut dot = |n: i32, c: u32, x: f32, y: f32, r: f32| for s in if x == 0.0 { &[1.0][..] } else { &[-1.0, 1.0] } { disc(k, paint(c), v3(x * s, y, n as f32 * 0.003), r, 36); };
        for (n, c, x, y, r) in [(0, white, 2.95, 2.95, 1.62), (0, white, 0.0, 0.0, 4.2), (1, red, 2.95, 2.95, 1.4), (1, red, 0.0, 0.0, 3.98), (2, 0xd38a9a, 2.95, 2.95, 0.82), (2, 0xd9bd9a, 0.0, -1.25, 1.55), (2, 0xcf7482, 2.6, -0.75, 0.55),
            (3, dark, 1.4, 0.75, 0.46), (3, dark, 0.0, -0.75, 0.52), (4, white, 1.27, 0.93, 0.15), (4, white, 0.0, -0.6, 0.12)] { dot(n, c, x, y, r); }
        for (x, h) in [(-1.15, 1.35), (0.0, 1.75), (1.15, 1.35)] { for (n, c, e) in [(5, white, 0.2), (6, gold, 0.0)] {
            tri(k, paint(c), v3(x - 0.62 - e, 3.0 - e, n as f32 * 0.003), v3(x + 0.62 + e, 3.0 - e, n as f32 * 0.003), v3(x, 3.0 + h + e * 1.6, n as f32 * 0.003));
        } disc(k, paint(gold), v3(x, 3.0 + h, 0.021), 0.2, 12); }
        self.k.pop(old); let old = self.dk.push(Mat4::from_translation(v3(0.0, 0.037, 69.2)) * Mat4::from_rotation_x(-PI * 0.5));
        for (n, x, y, a) in [(0, -1.6, 0.4, 0.3), (1, 2.0, -1.8, 1.9), (3, 0.6, 3.2, 4.0)] { decal(self.dk, self.at.stains[n], x, y, 0.0, 5.0, 4.0, 0x4a433c, 0.7, a, 0.7); }
        self.dk.pop(old);
        // a gutter down one side of some alleys, with a grate here and there
        for i in 1..N - 1 { let mut j = 0; while j <= QUAY {
            let ok = |j: usize| flat(self.t.cells[j * N + i]) && [i - 1, i + 1].iter().all(|&a| self.t.cells[j * N + a].kind == Kind::House); let mut e = j; while e < QUAY && ok(e) { e += 1; }
            if e - j >= 2 && dice(j * N + i, 103).chance(0.75) { for b in j..e { self.gutter(i, b, b == j, b + 1 == e); } } j = e + 1;
        } }
        // weeds, where nobody walks
        for f in 0..self.t.fronts.len() {
            let fr = &self.t.fronts[f]; if !fr.street || landing(fr.at(fr.x0, fr.g0, 0.1)) { continue; } let mut rng = dice(f, 104); if !rng.chance(0.22) { continue; }
            for _ in 0..1 + rng.below(3) {
                let fr = &self.t.fronts[f]; let x = rng.r(fr.x0 + 0.05, fr.x1 - 0.05); if fr.doors.iter().any(|o| x > o.x0 - 0.1 && x < o.x1 + 0.1) { continue; } let y = self.foot(f, x);
                let h = rng.r(0.1, 0.28); let m = BLADE.tint(rng.pick(&GREENS)).shade(rng.r(0.8, 1.3));
                self.on(f, x, y - 0.01, 0.03, 0.0, |k| for n in 0..3 { let a = n as f32 * 1.2 + 0.4; leaf(k, m, Vec3::ZERO, v3(a.cos() * 0.6, rng.r(0.7, 1.4), a.sin() * 0.6) * h, 0.045, h * 0.1); });
            }
        }
    }
    /// One cell of gutter along the west side of an alley: cement edges, two slopes and a wet line in the middle, closed off where it `starts` and `ends`.
    fn gutter(&mut self, i: usize, j: usize, starts: bool, ends: bool) {
        let (q, y) = (self.t.quad(i, j), self.t.cells[j * N + i].y);
        let p = |t: f32, x: f32, up: f32| { let a = q[0].lerp(q[3], t); let p = a + (q[1].lerp(q[2], t) - a).normalize() * (x + 0.62); v3(p.x, y + 0.012 + up, p.y) };
        let mut strip = |m: Mat, a: f32, b: f32, s: f32, t: f32, y: f32| { self.k.quad(m, p(t, a, y), p(t, b, y), p(s, b, y), p(s, a, y)); }; let edge = SLAB.shade(1.12);
        for (a, b, m, y) in [(-0.15, -0.1, edge, 0.0), (-0.1, -0.03, SLAB.shade(0.5), -0.004), (-0.03, 0.03, mat(L_FLAT, 0x1c1b1a, 0.05, 0.0), -0.004), (0.03, 0.1, SLAB.shade(0.3), -0.004),
            (0.1, 0.15, edge, 0.0)] { strip(m, a, b, 0.0, 1.0, y); }
        if starts { strip(edge, -0.15, 0.15, 0.0, 0.018, 0.001); } if ends { strip(edge, -0.15, 0.15, 0.982, 1.0, 0.001); }
        if (i + j) % 2 == 0 { for n in 0..9 { let t = 0.3 + n as f32 * 0.03; strip(BARS, -0.12, 0.12, t, t + 0.014, 0.004); } }
    }
}

pub fn build(t: &mut Town, at: &Atlas, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>) {
    let mut look = vec![Vec::new(); N * N]; for (n, f) in t.fronts.iter().enumerate() { if f.open { look[f.cell.1 as usize * N + f.cell.0 as usize].push(n); } }
    for l in &mut look { l.sort_by(|&a, &b| { let (a, b) = (&t.fronts[a], &t.fronts[b]); a.side.cmp(&b.side).then(a.y0.total_cmp(&b.y0)) }); }
    let all = std::mem::take(solids); solids.reserve(all.len() + 700); let mut d = Dress { t, at, k, dk, solids, lamps, look, near: vec![Vec::new(); 64 * 64], spans: Vec::new() };
    for s in all { d.solid(s); }
    d.stairway(); d.murals(); d.steps(); let posts = d.poles(); d.shops(); d.names(); d.doors(); d.lights(); d.cables(&posts); d.boxes(); d.pipes(); d.strung(); d.paintwork(); d.ground();
}
