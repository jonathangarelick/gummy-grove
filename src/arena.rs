//! What stands in the streets, different in every mission: cars, stalls, crates, barricades, sweets as tall as a person, and the King's propaganda.
//! Everything is put together on a `Bench` first, in its own frame: X along its front, Y up, Z towards whoever is looking at it.
//! Then a `Walk` through town finds a place for it where nobody's way is cut off.
use crate::house::*;
use crate::mesh::{mat, Kit, Mat, Vertex};
use crate::nav::{Nav, S};
use crate::tex::*;
use crate::town::*;
use crate::world::{Lamp, Rng, Solid, Statue, World, SPAWN, SQUARE_Y};
use glam::{Mat4, Vec2, Vec3};
use std::collections::VecDeque;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// Strawberry, honey, lime, blueberry, orange, grape, bubble gum, cream.
const SWEET: [u32; 8] = [0xff2f5e, 0xffb81c, 0x2fc94f, 0x24a6e8, 0xff7318, 0xa546f0, 0xff86c0, 0xfff3e2];
/// Car paint after thirty summers.
const FADED: [u32; 8] = [0xe49bb0, 0x92cbb0, 0xe9cb78, 0x86b2d6, 0xb89ad2, 0xe6ddc6, 0xdc8257, 0x6fb3b0];
const CREAM: u32 = 0xfff3e2;
const CHROME: Mat = mat(L_METAL, 0xdfe2e6, 0.2, 0.9);
const GOLD: Mat = mat(L_METAL, 0xf2bd3a, 0.28, 0.8);
const DARK: Mat = mat(L_FLAT, 0x15161a, 0.7, 0.0);
const RUBBER: Mat = mat(L_FLAT, 0x1c1c20, 0.82, 0.0);
const LENS: Mat = mat(L_FLAT, 0xf4f0dc, 0.08, 0.0);
const PLANK: Mat = mat(L_WOOD, 0xfbe6c8, 0.0, 0.0).tile(0.9);
const JUTE: Mat = mat(L_FABRIC, 0xe2cfa8, 0.0, 0.0).tile(1.2);
/// Boiled sweets: hard and shiny.
fn boiled(hex: u32) -> Mat { mat(L_FLAT, hex, 0.12, 0.0) }
fn enamel(hex: u32) -> Mat { mat(L_METAL, hex, 0.34, 0.06) }
/// Marshmallow, dough, icing.
fn soft(hex: u32) -> Mat { mat(L_FLAT, hex, 0.8, 0.0) }
fn all(m: Mat) -> impl Fn(usize, usize) -> Mat { move |_, _| m }
fn at3(x: f32, y: f32, z: f32) -> Mat4 { Mat4::from_translation(v3(x, y, z)) }
fn rx(a: f32) -> Mat4 { Mat4::from_rotation_x(a) }
fn ry(a: f32) -> Mat4 { Mat4::from_rotation_y(a) }
fn rz(a: f32) -> Mat4 { Mat4::from_rotation_z(a) }

// ───────────────────────── round shapes ─────────────────────────
/// A skin over rows of points, smooth except where two rows lie on the same spot. With `ring` the last column meets the first. `m` says what each patch is made of.
fn skin(k: &mut Kit, p: &[Vec<Vec3>], ring: bool, m: impl Fn(usize, usize) -> Mat) {
    let (h, w) = (p.len(), p[0].len()); let mut n = Vec::with_capacity(h * w);
    for r in 0..h { for c in 0..w {
        let (a, b) = if ring { (if c == 0 { w - 2 } else { c - 1 }, if c == w - 1 { 1 } else { c + 1 }) } else { (c.max(1) - 1, (c + 1).min(w - 1)) };
        let up = p[(r + 1).min(h - 1)][c] - p[r.max(1) - 1][c]; n.push(k.base.transform_vector3((p[r][b] - p[r][a]).normalize_or_zero().cross(up.normalize_or_zero())).normalize_or_zero().to_array());
    } }
    let wide = p.iter().map(|r| r.windows(2).map(|s| s[0].distance(s[1])).sum::<f32>()).fold(0.0, f32::max) / (w - 1) as f32; let mut v = 0.0;
    // a row drawn together to a point ends in that very point, or one looks in between the patches
    let tip: Vec<Option<Vec3>> = p.iter().map(|r| r.iter().all(|q| q.distance_squared(r[0]) < 2e-5).then(|| r[1..].iter().copied().sum::<Vec3>() / (w - 1) as f32)).collect();
    for r in 0..h - 1 {
        let step = (0..w).map(|c| p[r][c].distance(p[r + 1][c])).fold(0.0, f32::max); if step < 1e-4 { continue; }
        for c in 0..w - 1 {
            let mt = m(r, c); let b = k.m.v.len() as u32;
            for (i, j, t) in [(r, c, v), (r, c + 1, v), (r + 1, c + 1, v + step), (r + 1, c, v + step)] {
                let (pos, uv) = (k.base.transform_point3(tip[i].unwrap_or(p[i][j])).to_array(), [j as f32 * wide * mt.tile, t * mt.tile]);
                k.m.v.push(Vertex { pos, nrm: n[i * w + j], uv, color: mt.color, mat: [mt.layer, mt.rough, mt.metal, mt.emissive] });
            }
            if p[r][c].distance_squared(p[r][c + 1]) > 1e-5 { k.m.i.extend([b, b + 1, b + 2]); } if p[r + 1][c].distance_squared(p[r + 1][c + 1]) > 1e-5 { k.m.i.extend([b, b + 2, b + 3]); }
        }
        v += step;
    }
}
/// Turned on a lathe round the Y axis: (radius, height) from the bottom up. Repeat a point for a sharp edge. Each step turned a little further by `twist` makes stripes wind round.
fn turn(k: &mut Kit, line: &[(f32, f32)], seg: usize, twist: f32, m: impl Fn(usize, usize) -> Mat) {
    let p = |i: usize, s: usize| { let (sin, cos) = (s as f32 / seg as f32 * TAU + twist * i as f32).sin_cos(); let r = line[i].0.max(2e-3); v3(r * sin, line[i].1, r * cos) };
    skin(k, &(0..line.len()).map(|i| (0..=seg).map(|s| p(i, s)).collect()).collect::<Vec<Vec<Vec3>>>(), true, m);
}
/// Part of an egg: between two angles from the top and two headings from +Z, in degrees, in `n` rows and columns.
fn egg(k: &mut Kit, c: Vec3, r: Vec3, t: [f32; 2], a: [f32; 2], n: (usize, usize), m: impl Fn(usize, usize) -> Mat) {
    let mix = |v: [f32; 2], i: usize, n: usize| (v[0] + (v[1] - v[0]) * i as f32 / n as f32).to_radians().sin_cos();
    let p = |i: usize, j: usize| { let ((st, ct), (sa, ca)) = (mix([t[1], t[0].max(0.5)], i, n.0), mix(a, j, n.1)); c + r * v3(st * sa, ct, st * ca) };
    skin(k, &(0..=n.0).map(|i| (0..=n.1).map(|j| p(i, j)).collect()).collect::<Vec<Vec<Vec3>>>(), a[1] - a[0] > 359.0, m);
}
/// A tube through a row of points; `m` by step and by side, and `twist` as on the lathe.
fn pipe(k: &mut Kit, line: &[Vec3], r: f32, seg: usize, twist: f32, m: impl Fn(usize, usize) -> Mat) {
    let p: Vec<Vec<Vec3>> = (0..line.len()).map(|i| {
        let d = (line[(i + 1).min(line.len() - 1)] - line[i.max(1) - 1]).normalize_or_zero(); let u = if d.x.abs() > 0.9 { Vec3::Y } else { Vec3::X }; let u = (u - d * u.dot(d)).normalize_or_zero();
        let w = d.cross(u);
        (0..=seg).map(|s| { let (b, a) = (s as f32 / seg as f32 * TAU + twist * i as f32).sin_cos(); line[i] + (u * a + w * b) * r }).collect()
    }).collect();
    skin(k, &p, true, m);
}
/// Something stuffed: a sack, a cushion, a mattress. It lies on y 0.
fn pillow(k: &mut Kit, w: f32, h: f32, d: f32, m: Mat) {
    let sp = |v: f32, e: f32| v.signum() * v.abs().powf(e);
    let p = |i: usize, j: usize| {
        let ((s, c), (b, a)) = ((PI * (1.0 - i as f32 / 4.0)).sin_cos(), (j as f32 / 10.0 * TAU).sin_cos()); let s = sp(s.max(1e-3), 0.45);
        v3(w * 0.5 * sp(b, 0.45) * s, h * 0.5 * (1.0 + sp(c, 0.8)), d * 0.5 * sp(a, 0.45) * s)
    };
    skin(k, &(0..=4).map(|i| (0..=10).map(|j| p(i, j)).collect()).collect::<Vec<Vec<Vec3>>>(), true, all(m));
}

// ───────────────────────── small things ─────────────────────────
/// A small round thing in a heap: five-sided, and without the underside nobody sees.
fn bead(k: &mut Kit, m: Mat, r: Vec3, c: Vec3) {
    let b = k.m.v.len() as u32;
    let mut dot = |d: Vec3| {
        let (p, n) = (k.base.transform_point3(c + r * d), k.base.transform_vector3(d / r).normalize_or_zero());
        k.m.v.push(Vertex { pos: p.to_array(), nrm: n.to_array(), uv: [0.0; 2], color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive] });
    };
    for (y, w) in [(-0.35, 0.94), (0.62, 0.78)] { for i in 0..5 { let (s, c) = (i as f32 * TAU / 5.0).sin_cos(); dot(v3(s * w, y, c * w)); } } dot(Vec3::Y);
    for i in 0..5 { let j = (i + 1) % 5; k.m.i.extend([b + i, b + j, b + 5 + j, b + i, b + 5 + j, b + 5 + i, b + 5 + i, b + 5 + j, b + 10]); }
}
/// Four thin walls round a box without a lid.
fn bin(k: &mut Kit, m: Mat, w: f32, h: f32, d: f32) {
    for i in 0..4 {
        let (a, b) = if i % 2 == 0 { (w, d) } else { (d, w) }; let old = k.push(ry(i as f32 * PI / 2.0)); k.rect_xy(m, -a / 2.0, a / 2.0, 0.0, h, b / 2.0);
        k.quad(m, v3(-a / 2.0, h, b / 2.0), v3(a / 2.0, h, b / 2.0), v3(a / 2.0 - 0.03, h, b / 2.0 - 0.03), v3(0.03 - a / 2.0, h, b / 2.0 - 0.03)); k.pop(old);
    }
}
/// A striped cloth from a high edge to a low one, `w` wide, with a scalloped border `hem` deep.
fn awning(k: &mut Kit, w: f32, a: Vec3, b: Vec3, hex: u32, hem: f32) {
    let n = (w / 0.3).round().max(3.0) as usize | 1; let x = |i: usize| w * (i as f32 / n as f32 - 0.5); let c = |i: usize| cloth(if i % 2 == 0 { hex } else { 0xf6efe2 });
    let row = |r: usize| { let t = r as f32 / 4.0; b.lerp(a, t) - Vec3::Y * 0.07 * (t * PI).sin() };
    skin(k, &(0..=4).map(|r| (0..=n).map(|i| v3(x(i), row(r).y, row(r).z)).collect()).collect::<Vec<Vec<Vec3>>>(), false, |_, i| c(i));
    for i in 0..if hem > 0.0 { n } else { 0 } {
        let (x0, x1) = (x(i), x(i + 1)); let q = (x1 - x0) * 0.25; let p = |x: f32, y: f32| v3(x, b.y - y, b.z + 0.01);
        k.quad(c(i), p(x0, hem * 0.6), p(x1, hem * 0.6), p(x1, 0.0), p(x0, 0.0)); k.quad(c(i), p(x0 + q, hem), p(x1 - q, hem), p(x1, hem * 0.6), p(x0, hem * 0.6));
    }
}
/// A little jar of sweets for a shelf.
fn jar(k: &mut Kit, r: f32, h: f32, hex: u32) { turn(k, &[(r * 0.95, 0.0), (r, h * 0.75), (r * 0.75, h * 0.84), (r * 0.75, h), (0.0, h)], 7, 0.0, |n, _| if n < 2 { boiled(hex) } else { CHROME }); }
/// A sweet in a twist of paper, lying along X.
fn wrapped(k: &mut Kit, r: f32, l: f32, hex: u32, seg: usize) {
    let old = k.push(rz(-PI / 2.0)); let half = [(r * 1.04, 0.0), (r, l * 0.55), (r * 0.62, l + r * 0.05), (r * 0.16, l + r * 0.35), (r * 0.5, l + r * 0.75), (r * 0.85, l + r * 1.1)];
    let line: Vec<(f32, f32)> = half[1..].iter().rev().map(|p| (p.0, -p.1)).chain(half).collect(); turn(k, &line, seg, 0.24, |_, c| boiled(if c % 4 < 2 { hex } else { CREAM })); k.pop(old);
}
/// A gummy fish on its side, nose along X.
fn fish(k: &mut Kit, l: f32, hex: u32) {
    let m = boiled(hex); egg(k, Vec3::ZERO, v3(l * 0.36, l * 0.08, l * 0.16), [0.0, 100.0], [0.0, 360.0], (2, 8), all(m));
    k.quad(m, v3(-l * 0.3, 0.02, 0.0), v3(-l * 0.54, 0.02, l * 0.17), v3(-l * 0.44, 0.03, 0.0), v3(-l * 0.54, 0.02, -l * 0.17));
}
/// A stick of rock with a crook, `h` tall, bent towards +X.
fn cane(k: &mut Kit, h: f32, r: f32, hex: u32) {
    let b = h * 0.14; let n = (h / 0.24) as usize; let mut p: Vec<Vec3> = (0..n).map(|i| v3(0.0, (h - b) * i as f32 / n as f32, 0.0)).collect();
    p.extend((0..=6).map(|i| { let a = PI * i as f32 / 6.0; v3(b - b * a.cos(), h - b + b * a.sin(), 0.0) }));
    pipe(k, &p, r, 8, 0.8, |_, s| boiled(if s % 4 < 2 { hex } else { CREAM }));
}
/// A lollipop on its stick, a swirl on either side.
fn lolly(k: &mut Kit, r: f32, h: f32, c: [u32; 2]) {
    k.cyl(soft(0xfff8ee), 0.035, 0.035, Vec3::ZERO, v3(0.0, h - r * 0.7, 0.0), 8, true);
    let paint = |j: usize| boiled(if j % 6 < 3 { c[0] } else if j % 12 < 6 { CREAM } else { c[1] });
    for side in [1.0f32, -1.0] {
        let p = |i: usize, j: usize| {
            let q = (1.0 - i as f32 / 4.0).max(0.004); let (s, c) = (side * j as f32 / 24.0 * TAU + (1.0 - q) * 2.6).sin_cos();
            v3(c * r * q, h + s * r * q, side * (0.14 * r * (1.0 - q.powi(4)).max(0.0).sqrt() + 0.012))
        };
        skin(k, &(0..=4).map(|i| (0..=24).map(|j| p(i, j)).collect()).collect::<Vec<Vec<Vec3>>>(), true, |_, j| paint(j));
    }
    let old = k.push(at3(0.0, h, 0.0) * rx(PI / 2.0)); turn(k, &[(r * 1.005, -0.02), (r * 1.005, 0.02)], 24, 0.0, |_, j| paint(j + 18)); k.pop(old);
}

// ───────────────────────── the bench ─────────────────────────
/// Something to bump into: a box turned by `rot`, or a disc if it has no depth.
#[derive(Clone, Copy)]
struct Block { x: f32, z: f32, hx: f32, hz: f32, rot: f32, y0: f32, y1: f32, top: bool }
impl Block {
    /// How far a spot in the same frame is from it, or how deep inside, as a negative number.
    fn off(&self, q: Vec2) -> f32 {
        let l = into(v3(self.x, 0.0, self.z), self.rot, q); if self.hz == 0.0 { return l.length() - self.hx; } let d = l.abs() - v2(self.hx, self.hz);
        d.max(Vec2::ZERO).length() + d.max_element().min(0.0)
    }
}
/// Where a thing is put together.
struct Bench<'a> { at: &'a Atlas, k: Kit, dk: Kit, s: Vec<Block>, lamps: Vec<Lamp>, statues: Vec<Statue>, rng: Rng }
impl Bench<'_> {
    /// Build something in a frame of its own.
    fn nest(&mut self, m: Mat4, f: impl FnOnce(&mut Self)) { let (a, b) = (self.k.push(m), self.dk.push(m)); f(self); self.k.pop(a); self.dk.pop(b); }
    /// What one bumps into: a box round (x, z), half as wide and deep as given, or a disc.
    fn boxy(&mut self, x: f32, z: f32, hx: f32, hz: f32, y0: f32, y1: f32, top: bool) {
        let (p, d) = (self.k.base.transform_point3(v3(x, 0.0, z)), self.k.base.transform_vector3(Vec3::X));
        self.s.push(Block { x: p.x, z: p.z, hx, hz, rot: (-d.z).atan2(d.x), y0: p.y + y0, y1: p.y + y1, top });
    }
    fn disc(&mut self, x: f32, z: f32, r: f32, y0: f32, y1: f32, top: bool) { self.boxy(x, z, r, 0.0, y0, y1, top); }
    fn lamp(&mut self, x: f32, y: f32, z: f32, color: Vec3) { self.lamps.push(Lamp { pos: self.k.base.transform_point3(v3(x, y, z)), color, day: false }); }
    fn faded(&mut self) -> u32 { self.rng.pick(&FADED) }

    // ── vehicles: nose along +Z, turned side-on at the end ──
    fn wheel(&mut self, x: f32, z: f32, r: f32) {
        let rim = enamel(0xb9b6ac); let line = [(0.0, -0.1), (0.95, -0.1), (1.0, 0.0), (0.94, 0.09), (0.66, 0.095), (0.4, 0.05), (0.0, 0.12)];
        self.nest(at3(x, r, z) * rz(-x.signum() * PI / 2.0), |b| turn(&mut b.k, &line.map(|p| (p.0 * r, p.1)), 11, 0.0, |n, _| if n < 4 { RUBBER } else if n < 5 { rim } else { CHROME }));
    }
    fn headlight(&mut self, x: f32, y: f32, z: f32, r: f32, tilt: f32) {
        self.nest(at3(x, y, z) * rx(PI / 2.0 - tilt), |b| turn(&mut b.k, &[(r, -0.05), (r, 0.02), (r * 0.8, 0.03), (0.0, 0.065)], 10, 0.0, |n, _| if n < 2 { CHROME } else { LENS }));
    }
    /// Rust where the paint gave up.
    fn wear(&mut self, x: f32, len: f32) {
        for _ in 0..5 {
            let (s, z, y, w, t) = (self.rng.sign(), self.rng.r(-len, len), self.rng.r(0.4, 0.62), self.rng.r(0.16, 0.42), self.at.splat);
            self.nest(at3(s * (x + 0.006), y, z) * ry(s * PI / 2.0), |b| decal(&mut b.dk, t, 0.0, 0.0, 0.0, w, w * 0.6, 0x7a4a2c, 0.5, 0.4, 0.95));
        }
    }
    /// The round one everybody's uncle had.
    fn beetle(&mut self, hex: u32) {
        let odd = if self.rng.chance(0.4) { self.faded() } else { hex }; let (m, odd, k) = (enamel(hex), enamel(odd), &mut self.k);
        k.bx(DARK, 1.0, 0.24, 3.3, 0.0, 0.34, 0.0).bx(RUBBER, 1.44, 0.06, 1.7, 0.0, 0.33, 0.0).bx(CHROME, 1.46, 0.02, 1.6, 0.0, 0.33, 0.0);
        let (cab, r) = (v3(0.0, 0.52, -0.32), v3(0.69, 0.98, 1.42)); let round = [0.0, 360.0];
        egg(k, cab, r, [0.0, 98.0], round, (8, 22), all(m)); egg(k, v3(0.0, 0.42, 0.68), v3(0.5, 0.56, 1.2), [0.0, 98.0], [-90.0, 90.0], (6, 12), all(m));
        for (a0, a1, t0, t1) in [(-46.0, 46.0, 33.0, 58.0), (57.0, 90.0, 33.0, 60.0), (95.0, 126.0, 34.0, 60.0), (-90.0, -57.0, 33.0, 60.0), (-126.0, -95.0, 34.0, 60.0), (155.0, 205.0, 32.0, 50.0)] {
            egg(k, cab, r * 1.006, [t0 - 1.5, t1 + 1.5], [a0 - 1.8, a1 + 1.8], (2, 5), all(CHROME)); egg(k, cab, r * 1.013, [t0, t1], [a0, a1], (2, 5), all(GLASS));
        }
        for s in [-1.0, 1.0] {
            let k = &mut self.k; egg(k, v3(s * 0.56, 0.38, 1.18), v3(0.22, 0.37, 0.64), [0.0, 92.0], round, (4, 12), all(if s > 0.0 { odd } else { m }));
            egg(k, v3(s * 0.57, 0.38, -1.22), v3(0.21, 0.39, 0.62), [0.0, 92.0], round, (4, 12), all(m));
            k.ellipsoid(boiled(0xc02018), v3(0.05, 0.07, 0.04), v3(s * 0.57, 0.62, -1.76), 6, false).bx(CHROME, 0.02, 0.025, 0.13, s * 0.7, 0.86, -0.3);
            for z in [-1.22, 1.2] { self.wheel(s * 0.66, z, 0.31); }
            self.headlight(s * 0.56, 0.59, 1.67, 0.13, 0.35);
            for (z, e) in [(1.93, 0.1), (-1.88, -0.1)] { pipe(&mut self.k, &[v3(0.0, 0.42, z), v3(s * 0.5, 0.42, z - e * 0.3), v3(s * 0.74, 0.42, z - e * 1.6)], 0.045, 6, 0.0, all(CHROME)); }
        }
        self.k.bx(FRAME, 0.34, 0.12, 0.02, 0.0, 0.5, 1.95).bx(FRAME, 0.34, 0.12, 0.02, 0.0, 0.62, -1.78);
        self.boxy(0.0, 0.0, 0.74, 1.86, 0.0, 0.62, true); self.boxy(0.0, -0.05, 0.6, 1.62, 0.0, 0.92, true); self.boxy(0.0, -0.32, 0.54, 0.86, 0.0, 1.42, true);
    }
    /// The boxy saloon that replaced it.
    fn saloon(&mut self, hex: u32) {
        let (m, k) = (enamel(hex), &mut self.k); let arch = |z: f32| [[z + 0.39, 0.3, z + 0.39, 0.34], [z + 0.38, 0.72, z, 0.72], [z - 0.38, 0.72, z - 0.39, 0.34]];
        let (f, r) = (arch(1.24), arch(-1.22));
        let body: [&[f32]; 16] = [&[-2.0, 0.34], &[-2.06, 0.6], &[-2.02, 0.88], &[-1.94, 0.93], &[-1.1, 0.97], &[0.72, 0.95], &[1.72, 0.87], &[2.0, 0.8], &[2.06, 0.6], &[2.02, 0.34], &f[0][2..],
            &f[1], &f[2], &r[0][2..], &r[1], &r[2]];
        k.prof(m, &body, 1.62, 0.0, 0.07); k.prof(m, &[&[-1.42, 0.92], &[-0.98, 1.33], &[-0.86, 1.37], &[0.14, 1.38], &[0.24, 1.34], &[0.8, 0.92]], 1.34, 0.0, 0.07);
        k.bx(DARK, 1.3, 0.3, 3.6, 0.0, 0.42, 0.0);
        for s in [-1.0f32, 1.0] {
            for q in [[(-1.18, 0.99), (-0.44, 0.99), (-0.44, 1.31), (-0.92, 1.3)], [(-0.37, 0.99), (0.6, 0.99), (0.2, 1.31), (-0.37, 1.31)]] {
                let mut v = q.map(|(z, y)| v3(s * 0.677, y, z)); if s > 0.0 { v.reverse(); } k.quad(GLASS, v[0], v[1], v[2], v[3]);
            }
            k.bx(CHROME, 0.02, 0.03, 3.9, s * 0.812, 0.68, 0.0).bx(CHROME, 0.03, 0.03, 0.14, s * 0.82, 0.82, -0.25).bx(boiled(0xb81c14), 0.3, 0.13, 0.02, s * 0.6, 0.74, -2.06)
                .bx(boiled(0xff9a1a), 0.14, 0.1, 0.02, s * 0.72, 0.68, 2.06);
        }
        k.quad(GLASS, v3(-0.58, 0.98, 0.735), v3(0.58, 0.98, 0.735), v3(0.54, 1.32, 0.283), v3(-0.54, 1.32, 0.283));
        k.quad(GLASS, v3(0.56, 0.98, -1.37), v3(-0.56, 0.98, -1.37), v3(-0.52, 1.3, -1.02), v3(0.52, 1.3, -1.02));
        k.bx(DARK, 0.7, 0.16, 0.02, 0.0, 0.69, 2.055).bx(CHROME, 1.68, 0.1, 0.1, 0.0, 0.46, 2.08).bx(CHROME, 1.68, 0.1, 0.1, 0.0, 0.46, -2.08).bx(FRAME, 0.36, 0.12, 0.02, 0.0, 0.62, -2.07);
        for s in [-1.0, 1.0] { self.headlight(s * 0.52, 0.69, 2.04, 0.11, 0.0); for z in [-1.22, 1.24] { self.wheel(s * 0.72, z, 0.31); } }
        self.wear(0.81, 1.8); self.boxy(0.0, 0.0, 0.81, 2.08, 0.0, 0.93, true); self.boxy(0.0, -0.33, 0.67, 0.85, 0.0, 1.38, true);
    }
    /// The camper with a split windscreen, in two colours. As a sweet shop it opens on its left side.
    fn van(&mut self, hex: u32, shop: bool) {
        let (m, top) = (enamel(hex), enamel(0xf1e9d6)); let slope = |y: f32| (y - 1.05).max(0.0) * 0.32;
        let half = [(0.0, 0.34), (0.8, 0.34), (0.86, 0.42), (0.88, 0.98), (0.88, 1.08), (0.84, 1.66), (0.77, 1.84), (0.58, 1.93), (0.0, 1.97)];
        let line: Vec<(f32, f32)> = half.into_iter().chain(half[1..8].iter().rev().map(|&(x, y)| (-x, y))).chain([half[0]]).collect(); let last = line.len() - 2;
        let rows = [(-2.1, 0.0, -0.4), (-2.1, 0.8, -0.4), (-2.03, 0.94, -0.4), (-1.86, 1.0, -0.2), (1.7, 1.0, 0.4), (1.96, 0.95, 1.0), (2.08, 0.84, 1.0), (2.08, 0.0, 1.0)]
            .map(|(z, s, f)| line.iter().map(|&(x, y)| v3(x * s, y, z - slope(y) * f)).collect::<Vec<_>>());
        let k = &mut self.k; skin(k, &rows, true, |_, c| { let c = c.min(last - c); if c < 1 { DARK } else if c < 4 { m } else { top } });
        for s in [-1.0f32, 1.0] {
            let pane = |k: &mut Kit, m: Mat, z0: f32, z1: f32, y0: f32, y1: f32, o: f32| {
                let p = |z: f32, y: f32| v3(s * (0.956 - y * 0.07 + o), y, z); let (a, b) = if s > 0.0 { (z1, z0) } else { (z0, z1) }; k.quad(m, p(a, y0), p(b, y0), p(b, y1), p(a, y1));
            };
            for (i, (z0, z1)) in [(1.0, 1.6), (0.12, 0.86), (-0.78, -0.04), (-1.68, -0.94)].into_iter().enumerate() {
                if !shop || s > 0.0 || i == 0 { pane(k, CHROME, z0 - 0.03, z1 + 0.03, 1.15, 1.63, 0.004); pane(k, GLASS, z0, z1, 1.18, 1.6, 0.009); }
            }
            pane(k, CHROME, -1.9, 1.8, 1.03, 1.06, 0.006); pane(k, DARK, 0.93, 0.94, 0.45, 1.75, 0.006);
            for (e, m, o) in [(0.32, CHROME, 0.006), (0.3, GLASS, 0.012)] {
                let p = |x: f32, y: f32| v3(s * 0.33 + x, y, 2.08 - slope(y) + o); let (y0, y1) = (1.47 - e, 1.33 + e); k.quad(m, p(-e, y0), p(e, y0), p(e, y1), p(-e, y1));
            }
            for z in [-1.26, 1.26] {
                let c = v3(s * 0.884, 0.34, z); let p = |i: usize| { let (y, x) = (i as f32 / 8.0 * PI).sin_cos(); c + v3(0.0, 0.41 * y, -s * 0.41 * x) };
                for i in 0..8 { k.quad(DARK, c, p(i), p(i + 1), c); }
            }
            k.bx(boiled(0xb81c14), 0.1, 0.26, 0.03, s * 0.66, 0.86, -2.1);
        }
        k.quad(top, v3(-0.62, 1.04, 2.086), v3(0.0, 0.46, 2.086), v3(0.0, 0.46, 2.086), v3(0.62, 1.04, 2.086));
        for z in [2.16f32, -2.17] {
            let d = z.signum(); pipe(k, &[(-0.88, 0.3), (-0.78, 0.05), (-0.5, 0.0), (0.5, 0.0), (0.78, 0.05), (0.88, 0.3)].map(|(x, b)| v3(x, 0.44, z - d * b)), 0.06, 6, 0.0, all(top));
        }
        let bear = self.at.bear; decal(&mut self.dk, bear, 0.0, 0.86, 2.094, 0.26, 0.26 / bear.aspect, 0x8a2a2a, 1.0, 0.0, 0.6);
        for s in [-1.0, 1.0] { self.headlight(s * 0.55, 0.84, 2.06, 0.15, 0.0); for z in [-1.26, 1.26] { self.wheel(s * 0.82, z, 0.32); } }
        if shop { self.nest(at3(-0.88, 0.0, -0.55) * ry(-PI / 2.0), |b| {
            b.k.rect_xy(mat(L_FLAT, 0x4a2c18, 0.8, 0.0).night(0.45), -1.2, 1.2, 1.08, 1.74, 0.012); b.k.bx(PLANK, 2.5, 0.05, 0.42, 0.0, 1.06, 0.2).bx(PLANK, 2.4, 0.03, 0.14, 0.0, 1.42, 0.08);
            for i in 0..11 { let c = b.rng.pick(&SWEET); b.nest(at3(-1.08 + i as f32 * 0.216, 1.435, 0.09), |b| jar(&mut b.k, 0.07, 0.19, c)); }
            for i in 0..4 { let what = b.rng.below(7); b.nest(at3(-0.9 + i as f32 * 0.6, 1.085, 0.22), |b| b.heap(what, 0.5, 0.3)); }
            awning(&mut b.k, 2.5, v3(0.0, 1.8, 0.02), v3(0.0, 2.2, 1.0), 0xe8364f, 0.0); b.boxy(0.0, 0.2, 1.25, 0.21, 0.9, 1.1, false);
            let sign = b.at.signs[2]; b.k.bx(DARK, 2.24, 0.46, 0.06, 0.0, 2.68, -0.1); for x in [-0.9, 0.9] { b.k.cyl(DARK, 0.02, 0.02, v3(x, 1.8, -0.35), v3(x, 2.66, -0.13), 4, false); }
            decal(&mut b.dk, sign, 0.0, 2.68, -0.062, 2.2, 0.42, 0xffffff, 1.0, 0.0, 0.5); b.lamp(0.0, 1.9, 0.9, Lamp::WARM * 0.6);
        }); } else { self.wear(0.88, 1.7); }
        self.boxy(0.0, 0.0, 0.88, 2.12, 0.0, 1.6, true); self.boxy(0.0, 0.0, 0.74, 1.9, 0.0, 1.94, true);
    }
    /// A pickup and whatever it is delivering today.
    fn pickup(&mut self, hex: u32) {
        let (m, k) = (enamel(hex), &mut self.k); let arch = |z: f32| [[z + 0.41, 0.34, z + 0.41, 0.36], [z + 0.4, 0.76, z, 0.76], [z - 0.4, 0.76, z - 0.41, 0.36]];
        let (f, r) = (arch(1.4), arch(-1.35));
        let body: [&[f32]; 15] = [&[-2.2, 0.36], &[-2.2, 0.8], &[-0.2, 0.8], &[-0.2, 0.98], &[0.85, 1.0], &[1.95, 0.93], &[2.2, 0.84], &[2.24, 0.6], &[2.2, 0.36], &f[0][2..], &f[1], &f[2], &r[0][2..],
            &r[1], &r[2]];
        k.prof(m, &body, 1.66, 0.0, 0.05); k.prof(m, &[&[-0.2, 0.95], &[-0.16, 1.5], &[-0.06, 1.56], &[0.56, 1.56], &[0.68, 1.5], &[1.05, 0.95]], 1.46, 0.0, 0.07);
        k.bx(DARK, 1.3, 0.3, 4.0, 0.0, 0.44, 0.0).bx(m, 1.66, 0.3, 0.06, 0.0, 0.88, -2.17).bx(CHROME, 1.74, 0.12, 0.12, 0.0, 0.5, 2.26).bx(CHROME, 1.7, 0.1, 0.08, 0.0, 0.48, -2.25)
            .bx(DARK, 0.86, 0.2, 0.02, 0.0, 0.72, 2.235).bx(FRAME, 0.36, 0.12, 0.02, 0.0, 0.86, -2.21);
        k.quad(GLASS, v3(-0.62, 1.0, 1.03), v3(0.62, 1.0, 1.03), v3(0.58, 1.49, 0.703), v3(-0.58, 1.49, 0.703));
        k.quad(GLASS, v3(0.6, 1.05, -0.203), v3(-0.6, 1.05, -0.203), v3(-0.58, 1.46, -0.172), v3(0.58, 1.46, -0.172));
        for s in [-1.0f32, 1.0] {
            k.bx(m, 0.06, 0.3, 2.0, s * 0.8, 0.88, -1.2).bx(CHROME, 0.02, 0.03, 4.2, s * 0.835, 0.72, 0.0).bx(CHROME, 0.03, 0.03, 0.14, s * 0.845, 0.86, 0.0)
                .bx(boiled(0xb81c14), 0.12, 0.2, 0.02, s * 0.74, 0.86, -2.205);
            let mut v = [(-0.08, 1.02), (0.9, 1.02), (0.6, 1.48), (-0.04, 1.48)].map(|(z, y)| v3(s * 0.737, y, z)); if s > 0.0 { v.reverse(); } k.quad(GLASS, v[0], v[1], v[2], v[3]);
        }
        for s in [-1.0, 1.0] { self.headlight(s * 0.64, 0.72, 2.22, 0.12, 0.0); for z in [-1.35, 1.4] { self.wheel(s * 0.74, z, 0.34); } }
        let (what, load) = self.rng.pick(&[(0, 1.2), (1, 1.42), (2, 1.24)]); if what == 1 { self.boxy(0.05, -1.1, 0.5, 0.26, 1.4, 1.9, false); }
        match what {
            0 => for i in 0..7 {
                let (x, z, y, a) = ([-0.36, 0.36][i % 2], -0.62 - (i / 2 % 3) as f32 * 0.6, if i < 6 { 0.79 } else { 1.06 }, self.rng.r(-0.15, 0.15));
                self.nest(at3(x, y, z) * ry(a), |b| b.sack(0.68, 0.3, 0.52));
            },
            1 => for (i, (x, y, z)) in [(-0.28, 1.12, -0.7), (0.3, 1.12, -1.35), (-0.2, 1.12, -1.84), (0.05, 1.62, -1.1)].into_iter().enumerate() {
                let a = self.rng.r(-0.3, 0.3); self.nest(at3(x, y, z) * ry(a) * rz(a * 0.6), |b| wrapped(&mut b.k, 0.32, 0.3, SWEET[i * 3 % 8], 16));
            },
            _ => for (x, z, y, what) in [(-0.38, -0.62, 0.8, 1), (0.38, -0.62, 0.8, 3), (-0.38, -1.24, 0.8, 4), (0.38, -1.24, 0.8, 8), (0.0, -1.82, 0.8, 3), (-0.2, -0.95, 1.14, 7)] {
                self.nest(at3(x, y, z), |b| b.tray(what, 0.68, 0.34, 0.56));
            },
        }
        self.wear(0.83, 1.9); self.boxy(0.0, 0.0, 0.83, 2.24, 0.0, 0.98, true); self.boxy(0.0, 0.42, 0.72, 0.6, 0.0, 1.56, true); self.boxy(0.0, -1.2, 0.72, 0.96, 0.6, load, true);
    }
    fn a_car(&mut self) { let (c, s, round) = (self.faded(), self.rng.sign(), self.rng.chance(0.55)); self.nest(ry(s * PI / 2.0), |b| if round { b.beetle(c) } else { b.saloon(c) }); }
    fn a_van(&mut self) { let (c, s) = (self.faded(), self.rng.sign()); self.nest(ry(s * PI / 2.0), |b| b.van(c, false)); }
    fn a_shop(&mut self) { let c = self.faded(); self.nest(ry(PI / 2.0), |b| b.van(c, true)); }
    fn a_pickup(&mut self) { let (c, s) = (self.faded(), self.rng.sign()); self.nest(ry(s * PI / 2.0), |b| b.pickup(c)); }

    // ── sacks, crates, drums and what is in them ──
    fn sack(&mut self, w: f32, h: f32, d: f32) { let m = JUTE.shade(self.rng.r(0.86, 1.0)); pillow(&mut self.k, w, h, d, m); }
    /// A wall of sugar sacks, laid like sandbags.
    fn sacks(&mut self, long: f32, rows: usize) {
        let n = (long / 0.62).round() as usize; let w = long / n as f32;
        for r in 0..rows {
            for i in 0..n - r % 2 {
                let (x, a) = ((i as f32 + 0.5 + (r % 2) as f32 * 0.5) * w - long * 0.5 + self.rng.r(-0.02, 0.02), self.rng.r(-0.07, 0.07));
                self.nest(at3(x, r as f32 * 0.23, 0.0) * ry(a), |b| b.sack(w * 1.04, 0.265, 0.46));
            }
        }
        self.boxy(0.0, 0.0, long / 2.0 - 0.04, 0.21, 0.0, rows as f32 * 0.23 + 0.02, true);
    }
    /// A closed crate with battens at the corners.
    fn chest(&mut self, w: f32, h: f32, d: f32) {
        let v = self.rng.r(0.86, 1.04); let (m, e) = (PLANK.tile(1.05).shade(v), PLANK.tile(0.8).shade(v * 0.84)); let k = &mut self.k; k.bx(m, w, h, d, 0.0, h / 2.0, 0.0);
        for x in [-0.5, 0.5] { for z in [-0.5, 0.5] { k.bx(e, 0.09, h + 0.01, 0.09, x * (w - 0.06), h / 2.0, z * (d - 0.06)); } }
        for z in [-0.5, 0.5] { k.bx(e, w, 0.08, 0.03, 0.0, h - 0.04, z * (d + 0.01)); }
        let l = self.at.crate_label; let lw = (w * 0.62).min(h * 1.3); decal(&mut self.dk, l, 0.0, h * 0.48, d / 2.0 + 0.004, lw, lw / l.aspect, 0xffffff, 0.8, 0.0, 0.8);
    }
    /// An open box, full to the brim.
    fn tray(&mut self, what: usize, w: f32, h: f32, d: f32) {
        bin(&mut self.k, PLANK.tile(1.1), w, h, d); self.nest(at3(0.0, h - 0.06, 0.0), |b| b.heap(what, w - 0.08, d - 0.08));
    }
    /// A heap of something good to eat, `w` by `d`: gumballs, oranges, jelly beans, watermelons, bananas, lollipops, rock, truffles, mangoes, gummy fish.
    fn heap(&mut self, what: usize, w: f32, d: f32) {
        let (base, r) = [(0x8a2a4a, 0.066), (0x9a4a10, 0.075), (0x6a3a7a, 0.055), (0x1c3a18, 0.14), (0x8a6a10, 0.0), (0xe8dcc4, 0.0), (0xe8dcc4, 0.0), (0x3a2012, 0.06), (0x8a4a18, 0.08),
            (0xdfeaf0, 0.0)][what];
        let mut rng = Rng((self.rng.f() * 1e6) as u32); let (k, x, z) = (&mut self.k, w / 2.0, d / 2.0);
        k.quad(mat(L_FLAT, base, 0.8, 0.0), v3(-x, 0.02, z), v3(x, 0.02, z), v3(x, 0.02, -z), v3(-x, 0.02, -z));
        match what {
            3 => {
                let n = ((w / 0.3) as usize).max(1);
                for i in 0..n {
                    let old = k.push(at3((i as f32 + 0.5) / n as f32 * w - x, 0.13, 0.0) * ry(rng.r(-0.4, 0.4)));
                    egg(k, Vec3::ZERO, v3(r, r, d * 0.46), [0.0, 105.0], [0.0, 360.0], (3, 12), |_, c| boiled(if c % 3 < 2 { 0x1f5c26 } else { 0x86b552 })); k.pop(old);
                }
            }
            4 => for i in 0..(w / 0.13) as usize {
                let (a, c) = (0.07 - x + i as f32 * 0.13, rng.r(-0.2, 0.2));
                pipe(k, &[-1.0f32, -0.4, 0.3, 1.0].map(|t| v3(a + c * t * 0.2, 0.16 - 0.1 * t * t, t * d * 0.44)), 0.045, 5, 0.0, all(mat(L_FLAT, 0xf6cf2a, 0.45, 0.0)));
            },
            5 => for i in 0..(w / 0.11) as usize * 2 {
                let (a, b, h, c) = (0.06 - x + (i / 2) as f32 * 0.11, if i % 2 == 0 { 0.07 } else { -0.08 }, rng.r(0.16, 0.26), rng.pick(&SWEET));
                k.cyl(FRAME, 0.008, 0.008, v3(a, 0.0, b), v3(a, h, b), 3, false); bead(k, boiled(c), Vec3::splat(0.058), v3(a, h + 0.03, b));
            },
            6 => for i in 0..(w / 0.075) as usize {
                let (a, c, l) = (0.04 - x + i as f32 * 0.075, [0xe8203c, 0x1fa04a, 0xe8203c][i % 3], d * rng.r(0.4, 0.48)); let y = 0.05 + (i % 2) as f32 * 0.05;
                pipe(k, &[-1.0f32, 0.0, 1.0].map(|t| v3(a, y, t * l)), 0.035, 6, 1.2, |_, s| boiled(if s % 3 == 0 { c } else { CREAM }));
            },
            9 => for _ in 0..(w * d * 34.0) as usize {
                let (a, b, y) = (rng.r(-x, x) * 0.8, rng.r(-z, z) * 0.75, rng.r(0.03, 0.1)); let old = k.push(at3(a, y, b) * ry(rng.r(0.0, TAU)) * rx(rng.r(-0.3, 0.3)));
                fish(k, 0.24, rng.pick(&SWEET[..7])); k.pop(old);
            },
            _ => { // round things, stacked the way they always are
                let (nx, nz, s) = ((w / (2.0 * r)) as i32, (d / (2.0 * r)) as i32, if what == 2 { v3(1.0, 0.72, 1.3) } else { Vec3::ONE });
                for l in 0..3 { let (a, b) = (nx - l * 2, nz - l); for i in 0..a.max(0) * b.max(0) {
                    let p = v3(((i % a) as f32 - (a - 1) as f32 * 0.5) * w / nx as f32, 0.02 + r * (0.6 + l as f32 * 1.35), ((i / a) as f32 - (b - 1) as f32 * 0.5) * d / nz as f32);
                    let p = p + v3(rng.r(-0.1, 0.1), 0.0, rng.r(-0.1, 0.1)) * r;
                    let m = match what {
                        1 => mat(L_FLAT, 0xf08a1c, 0.42, 0.0), 7 => mat(L_FLAT, 0x4a2614, 0.5, 0.0), 8 => mat(L_FLAT, rng.pick(&[0xd9422a, 0xe8a02c, 0xc23a30]), 0.3, 0.0),
                        _ => boiled(rng.pick(&SWEET))
                    };
                    bead(k, m, s * r, p);
                } }
            }
        }
    }
    /// Crates stacked the way they came off the lorry: chest high, or taller than you.
    fn pile(&mut self, tall: bool) {
        let what = self.rng.below(9); let a: [f32; 4] = std::array::from_fn(|_| self.rng.r(-0.12, 0.12));
        self.nest(at3(-0.5, 0.0, 0.0) * ry(a[0] * 0.4), |b| b.chest(0.96, 0.8, 0.9)); self.nest(at3(0.5, 0.0, 0.02) * ry(a[1] * 0.4), |b| b.chest(0.92, 0.74, 0.86));
        self.nest(at3(-0.42, 0.8, 0.0) * ry(a[2] * 2.0), |b| b.chest(0.8, 0.62, 0.74)); self.nest(at3(0.52, 0.74, 0.04) * ry(a[3]), |b| b.tray(what, 0.72, 0.3, 0.6));
        if tall { self.nest(at3(-0.36, 1.42, 0.0) * ry(a[3] * 3.0), |b| b.chest(0.7, 0.56, 0.62)); self.nest(at3(-0.36, 2.12, 0.0) * ry(0.5), |b| wrapped(&mut b.k, 0.16, 0.18, SWEET[what % 7], 8)); }
        self.boxy(-0.5, 0.0, 0.48, 0.45, 0.0, 0.8, true); self.boxy(0.5, 0.02, 0.46, 0.43, 0.0, 1.05, true); self.boxy(-0.42, 0.0, 0.42, 0.4, 0.0, if tall { 1.98 } else { 1.42 }, true);
    }
    fn a_pile(&mut self) { self.pile(false) }
    fn a_tower(&mut self) { self.pile(true) }
    fn a_drum(&mut self, m: Mat) {
        let line = [(0.29, 0.0), (0.29, 0.28), (0.31, 0.3), (0.29, 0.32), (0.29, 0.57), (0.31, 0.59), (0.29, 0.61), (0.3, 0.89), (0.27, 0.89), (0.27, 0.86), (0.0, 0.86)];
        turn(&mut self.k, &line, 12, 0.0, all(m));
    }
    /// Drums that held syrup, a second one on top.
    fn drums(&mut self) {
        for (i, (x, z, y)) in [(-0.62, -0.06, 0.0), (0.0, 0.1, 0.0), (0.62, -0.08, 0.0), (-0.3, 0.0, 0.89)].into_iter().enumerate() {
            let m = if i == 1 { RUST } else { mat(L_METAL, self.faded(), 0.5, 0.1) }; self.nest(at3(x, y, z), |b| b.a_drum(m)); self.disc(x, z, 0.31, y, y + 0.89, true);
        }
        self.nest(at3(0.42, 0.87, 0.0), |b| b.heap(0, 0.5, 0.45));
    }
    /// A market stall: tilted trays, a striped awning, and more of everything underneath.
    fn stall(&mut self) {
        let hex = self.rng.pick(&[0xe8364f, 0x2587cc, 0x27a058, 0xf09a1c, 0xd04a9e, 0x7a4fc0]); let first = self.rng.below(10); let (board, k) = (paint(self.faded()), &mut self.k);
        for x in [-1.32, 1.32] {
            k.cyl(PLANK, 0.04, 0.04, v3(x, 0.0, -0.6), v3(x, 2.62, -0.6), 6, false).cyl(PLANK, 0.04, 0.04, v3(x, 0.0, 0.62), v3(x, 2.3, 0.62), 6, false)
                .cyl(PLANK, 0.03, 0.03, v3(x, 2.6, -0.62), v3(x, 2.18, 1.04), 5, false);
        }
        for (y, z) in [(2.6, -0.6), (2.27, 0.62), (0.9, -0.6)] { k.cyl(PLANK, 0.03, 0.03, v3(-1.36, y, z), v3(1.36, y, z), 5, false); }
        k.bxr(PLANK, 2.66, 0.05, 1.12, 0.0, 0.93, 0.1, 0.2, 0.0, 0.0).bx(board, 2.62, 0.52, 0.04, 0.0, 0.55, 0.57).bx(PLANK.shade(0.8), 2.5, 0.05, 0.8, 0.0, 0.2, 0.0);
        awning(k, 3.0, v3(0.0, 2.66, -0.78), v3(0.0, 2.2, 1.12), hex, 0.2);
        let sign = self.rng.pick(&[1, 2, 3, 6]); let sign = self.at.signs[sign]; decal(&mut self.dk, sign, 0.0, 0.55, 0.596, 1.9, 1.9 / sign.aspect, 0xffffff, 1.0, 0.0, 0.6);
        for i in 0..8 {
            let (x, z) = ((i % 4) as f32 * 0.64 - 0.96, if i < 4 { 0.37 } else { -0.12 }); let what = [0, 6, 5, 7, 1, 3, 4, 8, 2, 9][(first + i % 4 + i / 4 * 2) % 10];
            self.nest(at3(x, 0.96 - (z - 0.1) * 0.2, z) * rx(0.2), |b| b.tray(what, 0.61, 0.13, 0.46)); if i < 4 { self.k.bxr(FRAME, 0.15, 0.1, 0.01, x + 0.14, 1.06, 0.64, -0.2, 0.0, 0.05); }
        }
        self.bulbs(v3(-1.32, 2.2, 0.66), v3(1.32, 2.2, 0.66), 0.12, 5); self.lamp(0.0, 1.9, 0.9, Lamp::WARM * 0.7); self.boxy(0.0, 0.02, 1.36, 0.6, 0.0, 1.12, false);
    }
    /// A string of bulbs from one place to another.
    fn bulbs(&mut self, a: Vec3, b: Vec3, sag: f32, n: usize) {
        let p = |i: usize| { let t = i as f32 / n as f32; a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t) };
        for i in 0..n {
            let (q, r) = (p(i), p(i + 1)); self.k.cyl(WIRE, 0.008, 0.008, q, r, 3, false);
            self.nest(Mat4::from_translation((q + r) * 0.5), |b| turn(&mut b.k, &[(0.0, -0.11), (0.036, -0.075), (0.03, -0.03), (0.012, 0.0)], 6, 0.0, |r, _| if r < 2 { LAMP } else { DARK }));
        }
    }

    // ── sweets, far too big ──
    /// A gumdrop rolled in sugar.
    fn gumdrop(&mut self, r: f32, h: f32, hex: u32) {
        let line = [(0.9, 0.0), (0.99, 0.05), (1.0, 0.16), (0.95, 0.36), (0.83, 0.58), (0.66, 0.77), (0.43, 0.92), (0.2, 0.985), (0.0, 1.0)].map(|(a, b)| (a * r, b * h));
        turn(&mut self.k, &line, 20, 0.0, all(mat(L_SAND, hex, 0.5, 0.0).tile(2.0).glow(0.015)));
        for _ in 0..(r * h * 320.0) as usize { // the sugar
            let t = self.rng.f().powf(1.3) * 7.99; let (a, b, f) = (line[t as usize], line[t as usize + 1], t.fract());
            let (q, y, (sin, cos)) = (a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, self.rng.r(0.0, TAU).sin_cos()); let s = self.rng.r(0.01, 0.024);
            let u = v3(cos, 0.0, -sin) * s; let n = v3((b.1 - a.1) * sin, a.0 - b.0, (b.1 - a.1) * cos).normalize_or_zero(); let (p, w) = (v3(q * sin, y, q * cos) + n * 0.006, n.cross(u));
            self.k.quad(mat(L_FLAT, 0xffffff, 0.25, 0.0), p + u, p + w, p - u, p - w);
        }
        for (a, b) in [(0.98, 0.38), (0.9, 0.56), (0.74, 0.76), (0.48, 0.94)] { self.disc(0.0, 0.0, r * a, 0.0, h * b, true); }
    }
    fn gumdrops(&mut self) {
        let c = self.rng.below(7); let a = self.rng.r(0.0, 0.4); self.gumdrop(0.82, 1.22, SWEET[c]); self.nest(ry(a) * at3(1.52, 0.0, 0.1), |b| b.gumdrop(0.62, 0.92, SWEET[(c + 2) % 7]));
    }
    fn mallow(&mut self, r: f32, h: f32, hex: u32) {
        let line = [(0.0, 0.0), (0.82, 0.0), (0.96, 0.05), (1.0, 0.16), (1.02, 0.5), (1.0, 0.84), (0.95, 0.94), (0.8, 0.995), (0.4, 0.985), (0.0, 0.98)];
        turn(&mut self.k, &line.map(|(a, b)| (a * r, b * h)), 16, 0.0, all(soft(hex).glow(0.01))); self.disc(0.0, 0.0, r, 0.0, h, true);
    }
    fn mallows(&mut self) {
        let (o, t) = (self.rng.below(3), self.rng.r(-0.06, 0.06));
        for (i, (x, y, z, r, h)) in [(-0.62, 0.0, 0.0, 0.6, 0.86), (0.6, 0.0, 0.08, 0.57, 0.8), (-0.05, 0.84, 0.02, 0.52, 0.72)].into_iter().enumerate() {
            self.nest(at3(x, y, z) * rz(if i == 2 { t } else { 0.0 }), |b| b.mallow(r, h, [0xffc4d2, 0xfffaf2, 0xffeca6][(i + o) % 3]));
        }
    }
    /// A bunch of lollipops planted in a tyre full of cement.
    fn lollies(&mut self) {
        turn(&mut self.k, &[(0.42, 0.0), (0.5, 0.05), (0.5, 0.2), (0.42, 0.26), (0.3, 0.26), (0.28, 0.2), (0.0, 0.2)], 16, 0.0, |n, _| if n < 5 { RUBBER } else { CONC }); let o = self.rng.below(7);
        for (i, (x, z, t, r, h)) in [(0.0, 0.0, 0.03, 0.62, 2.35), (-0.14, 0.06, 0.42, 0.44, 1.55), (0.15, 0.05, -0.36, 0.48, 1.85)].into_iter().enumerate() {
            let a = self.rng.r(-0.3, 0.3); self.nest(at3(x, 0.12, z) * rz(t) * ry(a), |b| lolly(&mut b.k, r, h, [SWEET[(o + i * 3) % 7], SWEET[(o + i * 3 + 2) % 7]]));
        }
        self.disc(0.0, 0.0, 0.48, 0.0, 0.26, true); for (x, y, r) in [(0.0, 2.47, 0.56), (-0.77, 1.53, 0.4), (0.8, 1.85, 0.44)] { self.boxy(x, 0.05, r, 0.08, y - r, y + r, false); }
    }
    /// A barrel of boiled sugar with a twist of stripes.
    fn keg(&mut self, hex: u32) {
        let bulge = |t: f32| 0.36 + 0.09 * (1.0 - (2.0 * t - 1.0) * (2.0 * t - 1.0)); let line: Vec<(f32, f32)> = (0..=6).map(|i| (bulge(i as f32 / 6.0), i as f32 / 6.0 * 1.06)).collect();
        turn(&mut self.k, &line, 18, 0.16, |_, c| boiled(if c % 6 < 3 { hex } else { CREAM }));
        for y in [0.05, 0.3, 0.74, 0.99] { let r = bulge(y / 1.06); turn(&mut self.k, &[(r + 0.012, y - 0.03), (r + 0.012, y + 0.03)], 18, 0.0, all(GOLD)); }
    }
    fn kegs(&mut self) {
        let c = self.rng.below(4); let c = |i: usize| [0xe8203c, 0x24a6e8, 0x1fa04a, 0xff7318][(c + i) % 4];
        for (i, x) in [-0.48, 0.46].into_iter().enumerate() {
            self.nest(at3(x, 0.0, 0.0), |b| { b.keg(c(i)); b.nest(at3(0.0, 1.0, 0.0), |b| b.heap(0, 0.52, 0.52)); b.disc(0.0, 0.0, 0.44, 0.0, 1.08, true); });
        }
        self.nest(at3(1.02, 0.45, 0.95) * ry(0.5) * rx(PI / 2.0), |b| {
            b.keg(c(2)); b.nest(at3(0.0, 0.05, 0.0) * rx(PI), |b| b.heap(0, 0.5, 0.5)); b.k.cyl(soft(0x3a2030), 0.35, 0.35, v3(0.0, 0.9, 0.0), v3(0.0, 0.92, 0.0), 10, true);
        });
        self.nest(at3(1.02, 0.0, 0.95) * ry(0.5), |b| { b.boxy(0.0, 0.53, 0.42, 0.5, 0.0, 0.62, true); b.boxy(0.0, 0.53, 0.28, 0.5, 0.0, 0.86, true); });
        for _ in 0..20 { let (x, z, c) = (self.rng.r(1.0, 2.0), self.rng.r(1.95, 2.6), self.rng.pick(&SWEET)); bead(&mut self.k, boiled(c), Vec3::splat(0.066), v3(x, 0.04, z)); }
    }
    /// A sweet jar as tall as a person. Only the gleam of the glass is drawn, so the sweets show through.
    fn great_jar(&mut self) {
        let (r, h, n) = (0.62, 1.62, 11usize); turn(&mut self.k, &[(r - 0.17, 0.08), (r - 0.17, h - 0.1)], 14, 0.0, all(mat(L_FLAT, 0x5a2a3a, 0.8, 0.0)));
        for i in 0..9 * n {
            let l = i / n; let a = ((i % n) as f32 + (l % 2) as f32 * 0.5) / n as f32 * TAU; let (c, q) = (self.rng.pick(&SWEET[..7]), self.rng.r(0.95, 1.03));
            self.nest(ry(a) * at3(0.0, 0.21 + l as f32 * 0.163, r - 0.175) * rx(PI / 2.0), |b| turn(&mut b.k, &[(0.17 * q, 0.0), (0.12 * q, 0.11 * q), (0.0, 0.16 * q)], 6, 0.0, all(boiled(c))));
        }
        self.nest(at3(0.0, h - 0.1, 0.0), |b| b.heap(0, 0.7, 0.7)); let (k, glass) = (&mut self.k, mat(L_FLAT, 0xd8eef0, 0.06, 0.0));
        turn(k, &[(0.0, 0.0), (r - 0.04, 0.0), (r + 0.01, 0.03), (r + 0.01, 0.07), (r - 0.03, 0.09)], 24, 0.0, all(glass));
        turn(k, &[(r - 0.16, h + 0.12), (r - 0.1, h + 0.12), (r - 0.08, h + 0.16), (r - 0.1, h + 0.2), (r - 0.16, h + 0.2)], 24, 0.0, all(glass));
        turn(k, &[(r - 0.1, h + 0.2), (r - 0.04, h + 0.21), (r - 0.04, h + 0.4), (r - 0.1, h + 0.44), (0.0, h + 0.47)], 24, 0.0, |_, c| enamel(if c % 2 == 0 { 0xe0304a } else { 0xd42a44 }));
        let (from, w, gleam) = (self.dk.m.v.len(), self.at.white, Mat { color: [225, 240, 244, 70], ..mat(L_FLAT, 0, 0.05, 0.0) });
        turn(&mut self.dk, &[(r + 0.005, 0.07), (r + 0.01, 0.2), (r + 0.01, h - 0.16), (r - 0.03, h), (r - 0.13, h + 0.12)], 24, 0.0, all(gleam));
        for v in &mut self.dk.m.v[from..] { v.uv = [(w.u0 + w.u1) * 0.5, (w.v0 + w.v1) * 0.5]; }
        self.disc(0.0, 0.0, r + 0.01, 0.0, h + 0.05, false); self.disc(0.0, 0.0, r - 0.04, h, h + 0.46, false);
    }
    /// Liquorice allsorts the size of crates.
    fn allsort(&mut self, s: f32, kind: usize) {
        const L: u32 = 0x1b1519; let c = |h: u32| mat(L_FLAT, h, if h == L { 0.35 } else { 0.6 }, 0.0); let k = &mut self.k;
        if kind % 5 == 4 {
            turn(k, &[(0.0, 0.0), (0.5, 0.0), (0.54, 0.05), (0.54, 0.75), (0.5, 0.8), (0.2, 0.8), (0.2, 0.81), (0.0, 0.81)].map(|(a, b)| (a * s, b * s)), 18, 0.0, |n,
                _| c(if n < 5 { 0xf58ab8 } else { L }));
            return;
        }
        let layers = [&[L, CREAM, L, 0xf58ab8, L][..], &[0xf7b733, L, 0xf7b733], &[L, 0xf58ab8, L], &[CREAM, L, 0x7fc97a, L, CREAM]][kind % 5]; let h = s * 0.9 / layers.len() as f32;
        for (i, &m) in layers.iter().enumerate() { let e = (i % 2) as f32 * 0.012; k.bx(c(m), s - e, h, s - e, 0.0, (i as f32 + 0.5) * h, 0.0); }
    }
    fn allsorts(&mut self) {
        let o = self.rng.below(5);
        for (i, (x, y, z, a, s)) in [(-0.5, 0.0, 0.0, 0.0, 0.9), (0.5, 0.0, 0.05, 0.0, 0.88), (-0.2, 0.8, 0.0, 0.4, 0.74)].into_iter().enumerate() {
            let a = a + self.rng.r(-0.15, 0.15); self.nest(at3(x, y, z) * ry(a), |b| b.allsort(s, o + i));
        }
        self.boxy(-0.5, 0.0, 0.46, 0.46, 0.0, 0.8, true); self.boxy(0.5, 0.05, 0.44, 0.44, 0.0, 0.76, true); self.boxy(-0.2, 0.0, 0.4, 0.4, 0.8, 1.45, true);
    }
    /// A doughnut the size of a tyre.
    fn doughnut(&mut self, big: f32, r: f32, icing: u32) {
        let line: Vec<(f32, f32)> = (0..=8).map(|i| { let (s, c) = ((i as f32 / 8.0 - 0.25) * TAU).sin_cos(); (big + r * c, r * 0.85 * (1.0 + s)) }).collect();
        turn(&mut self.k, &line, 15, 0.0, |n, c| if n >= 2 + (c * 7 % 5 < 2) as usize && n < 6 { mat(L_FLAT, icing, 0.25, 0.0) } else { soft(0xd99a52) });
        for _ in 0..(big * 34.0) as usize {
            let ((s, c), (sa, ca)) = (self.rng.r(0.6, 2.4).sin_cos(), self.rng.r(0.0, TAU).sin_cos()); let p = v3((big + r * c) * sa, r * 0.85 * (1.0 + s) + 0.006, (big + r * c) * ca);
            let d = v3(self.rng.r(-1.0, 1.0), 0.0, self.rng.r(-1.0, 1.0)).normalize_or_zero() * 0.024; let c = self.rng.pick(&SWEET); self.k.cyl(boiled(c), 0.01, 0.01, p - d, p + d, 4, false);
        }
    }
    fn tyre(&mut self, r: f32, h: f32) { turn(&mut self.k, &[(r * 0.6, h * 0.1), (r * 0.8, 0.0), (r, h * 0.2), (r, h * 0.8), (r * 0.8, h), (r * 0.6, h * 0.9)], 14, 0.0, all(RUBBER)); }
    /// Tyres and doughnuts in one pile: somebody was hungry, or in a hurry.
    fn rings(&mut self) {
        for (x, n) in [(-0.56, 4), (0.56, 3)] {
            let sweet = self.rng.below(2);
            for i in 0..n {
                let (a, c) = (self.rng.r(-0.05, 0.05), self.rng.pick(&[0xff6fa8, 0x5a2e18, CREAM, 0x7fd0c0]));
                self.nest(at3(x + a, i as f32 * 0.3, a), |b| if i % 2 == sweet { b.doughnut(0.36, 0.18, c) } else { b.tyre(0.54, 0.3) });
            }
            self.disc(x, 0.0, 0.53, 0.0, n as f32 * 0.3, true);
        }
    }
    /// Two sweets in their papers, as big as a cow.
    fn wrappers(&mut self) {
        let c = self.rng.below(7); self.nest(at3(0.0, 0.52, 0.0), |b| wrapped(&mut b.k, 0.52, 0.5, SWEET[c], 20)); self.boxy(0.0, 0.0, 0.5, 0.46, 0.0, 0.78, true);
        self.boxy(0.0, 0.0, 0.5, 0.26, 0.0, 1.0, true); self.boxy(0.0, 0.0, 1.05, 0.28, 0.2, 0.8, false);
        self.nest(at3(0.5, 0.34, 0.92) * ry(0.4), |b| wrapped(&mut b.k, 0.34, 0.32, SWEET[(c + 3) % 7], 16));
        self.nest(at3(0.5, 0.0, 0.92) * ry(0.4), |b| b.boxy(0.0, 0.0, 0.5, 0.27, 0.0, 0.64, true));
    }
    /// A bar of chocolate stood on edge as a shield, half out of its paper.
    fn chocolate(&mut self) {
        let (m, foil, paper) = (mat(L_FLAT, 0x5a301a, 0.32, 0.0), mat(L_METAL, 0xe2e4ea, 0.3, 0.8), boiled(self.rng.pick(&[0xd42a4c, 0x2a5fc0, 0x8a3ab0]))); let bear = self.at.bear;
        self.nest(at3(0.0, 0.02, 0.1) * rx(-0.16), |b| {
            b.k.bx(m, 2.2, 1.36, 0.12, 0.0, 0.7, 0.0);
            for i in 0..30 { // squares with sloping sides, and somebody has had one
                let (x, y, s) = ((i % 5) as f32 * 0.44 - 0.88, (i / 5 % 3) as f32 * 0.45 + 0.25, if i < 15 { 1.0 } else { -1.0 }); if i % 15 == 14 { continue; }
                b.nest(at3(x, y, s * 0.06) * ry(if s > 0.0 { 0.0 } else { PI }), |b| {
                    let c = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]; let p = |i: usize, w: f32, z: f32| v3(c[i % 4].0 * 0.205 * w, c[i % 4].1 * 0.21 * w, z);
                    b.k.quad(m, p(0, 0.72, 0.07), p(1, 0.72, 0.07), p(2, 0.72, 0.07), p(3, 0.72, 0.07));
                    for i in 0..4 { b.k.quad(m, p(i, 1.0, 0.0), p(i + 1, 1.0, 0.0), p(i + 1, 0.72, 0.07), p(i, 0.72, 0.07)); }
                });
            }
            b.k.bx(foil, 2.28, 0.5, 0.3, 0.0, 0.24, 0.0).bx(paper, 2.3, 0.38, 0.32, 0.0, 0.18, 0.0);
            for i in 0..12 {
                let x = i as f32 * 0.19 - 1.045; let h = 0.05 + 0.06 * ((i * 7 % 5) as f32 / 4.0);
                for s in [-1.0, 1.0] { b.k.bxr(foil, 0.17, h * 2.0, 0.01, x, 0.5, s * 0.17, s * 0.5, 0.0, 0.2 * (i % 3) as f32 - 0.2); }
            }
            decal(&mut b.dk, bear, 0.0, 0.18, 0.166, 0.2, 0.2 / bear.aspect, 0xffe08a, 1.0, 0.0, 0.5);
        });
        for x in [-0.7, 0.75] { self.nest(at3(x, 0.0, -0.46), |b| b.chest(0.55, 0.5, 0.5)); self.boxy(x, -0.46, 0.27, 0.25, 0.0, 0.5, true); } self.boxy(0.0, 0.06, 1.12, 0.17, 0.0, 0.7, true);
        self.boxy(0.0, -0.06, 1.1, 0.15, 0.0, 1.34, true);
    }
    /// Somebody dropped an ice cream.
    fn cornet(&mut self) {
        let c = self.rng.pick(&[0xffa3bd, 0xbfe6b4, 0x6a3a24, 0xffe9b0]); let ice = soft(c);
        let wave = |i: usize, s: usize| if (1..4).contains(&i) { 1.0 + 0.09 * ((s * 5 + i * 3) as f32).sin() } else { 1.0 };
        let line = [(0.95, 0.0), (1.06, 0.03), (1.0, 0.1), (0.82, 0.19), (0.75, 0.36), (0.73, 0.55), (0.64, 0.78), (0.44, 0.96), (0.2, 1.04)];
        let p = |i: usize, s: usize| { let (a, b) = (s as f32 / 22.0 * TAU).sin_cos(); let r = line[i].0 * wave(i, s % 22); v3(r * a, line[i].1, r * b) };
        skin(&mut self.k, &(0..9).map(|i| (0..=22).map(|s| p(i, s)).collect()).collect::<Vec<Vec<Vec3>>>(), true, all(ice));
        let cone = [(0.6, 0.0), (0.66, 0.02), (0.66, 0.14), (0.55, 0.16), (0.41, 0.52), (0.27, 0.9), (0.13, 1.28), (0.02, 1.56)];
        let wafer = |n: usize, c: usize| mat(L_FLAT, if (c + n) % 2 == 0 { 0xdf9f52 } else { 0xc98743 }, 0.75, 0.0);
        self.nest(at3(0.05, 0.62, 0.0) * rz(-0.2) * rx(0.1), |b| turn(&mut b.k, &cone, 16, 0.196, wafer));
        self.disc(0.0, 0.0, 0.8, 0.0, 0.72, true); self.disc(0.05, 0.0, 0.62, 0.0, 1.0, false); self.disc(0.17, 0.05, 0.36, 0.9, 1.5, false);
    }

    // ── building site and quay ──
    /// Hollow clay blocks, the stuff this town is made of.
    fn bricks(&mut self) {
        let clay = |v: f32| mat(L_FLAT, 0xc8663e, 0.9, 0.0).shade(v); self.k.bx(clay(0.8), 1.44, 0.98, 0.86, 0.0, 0.49, 0.0);
        for i in 0..50 { let (s, r) = (if i < 25 { 1.0 } else { -1.0 }, i / 5 % 5); if r == 4 && i % 5 == 1 { continue; } let (x, v, o) = ((i % 5) as f32 * 0.3 - 0.6, self.rng.r(0.82, 1.08),
            self.rng.r(-0.02, 0.025)); self.nest(at3(x, r as f32 * 0.2 + 0.1, s * 0.4 + o) * ry(if s > 0.0 { 0.0 } else { PI }), |b| {
            b.k.bx(clay(v), 0.29, 0.19, 0.1, 0.0, 0.0, 0.0);
            for h in 0..6 { let (x, y) = ((h % 3) as f32 * 0.088 - 0.088, (h / 3) as f32 * 0.084 - 0.042); b.k.rect_xy(clay(0.22), x - 0.034, x + 0.034, y - 0.03, y + 0.03, 0.053); } }); }
        for (x, z, a) in [(-0.4, 0.1, 0.2), (0.1, -0.15, 1.2), (0.45, 0.15, -0.3), (0.9, 0.62, 0.6)] {
            let v = self.rng.r(0.85, 1.05); let y = if x < 0.8 { 1.08 } else { 0.1 }; self.nest(at3(x, y, z) * ry(a), |b| { b.k.bx(clay(v), 0.29, 0.19, 0.19, 0.0, 0.0, 0.0); });
        }
        self.boxy(0.0, 0.0, 0.74, 0.45, 0.0, 1.0, true);
    }
    /// Concrete pipes for a drain that was promised in spring.
    fn drains(&mut self) {
        let m = CONC.shade(self.rng.r(0.86, 1.0));
        let line = [(0.42, -0.95), (0.54, -0.95), (0.54, -0.95), (0.54, 0.7), (0.54, 0.7), (0.6, 0.72), (0.6, 0.95), (0.6, 0.95), (0.42, 0.95), (0.42, 0.95), (0.42, -0.95)];
        for (i, (z, y)) in [(-0.6, 0.54), (0.6, 0.54), (0.02, 1.47)].into_iter().enumerate() {
            let x = self.rng.r(-0.12, 0.12); self.nest(at3(x, y, z) * rz(-PI / 2.0) * ry(i as f32), |b| turn(&mut b.k, &line, 18, 0.0, |n, _| if n == 9 { m.shade(0.5) } else { m }));
        }
        for (x, z) in [(0.5, 1.22), (-0.5, -1.22)] { self.k.bxr(PLANK, 0.2, 0.14, 0.16, x, 0.07, z, 0.4 * z.signum(), 0.0, 0.0); } self.boxy(0.0, 0.0, 0.95, 1.12, 0.0, 1.0, true);
        self.boxy(0.0, 0.02, 0.95, 0.5, 1.0, 1.96, true);
    }
    /// Sand, or sugar: the King's builders are not always sure which.
    fn sand(&mut self) {
        let m = if self.rng.chance(0.5) { SAND.tint(0xf2dcae) } else { mat(L_SAND, 0xfff4ee, 0.0, 0.0).tile(0.6) };
        let line = [(1.3, 0.0), (1.02, 0.18), (0.78, 0.42), (0.52, 0.68), (0.26, 0.88), (0.0, 0.94)];
        let p = |i: usize, s: usize| { let a = s as f32 / 18.0 * TAU; let r = line[i].0 * (1.0 + 0.07 * ((s % 18) as f32 * 2.3 + i as f32).sin()); v3(r * a.sin(), line[i].1, r * a.cos() * 0.85) };
        skin(&mut self.k, &(0..6).map(|i| (0..=18).map(|s| p(i, s)).collect()).collect::<Vec<Vec<Vec3>>>(), true, all(m));
        self.nest(at3(0.35, 0.5, 0.3) * rz(-0.35) * rx(0.25), |b| {
            b.k.cyl(PLANK, 0.02, 0.02, v3(0.0, 0.1, 0.0), v3(0.0, 1.1, 0.0), 5, false).bx(BARS, 0.24, 0.3, 0.02, 0.0, 0.0, 0.0).bx(PLANK, 0.14, 0.03, 0.03, 0.0, 1.1, 0.0);
        });
        for (r, h) in [(1.02, 0.28), (0.78, 0.5), (0.54, 0.74), (0.3, 0.9)] { self.disc(0.0, 0.0, r * 0.95, 0.0, h, true); }
    }
    /// A cement mixer full of pink icing.
    fn mixer(&mut self) {
        let hex = self.rng.pick(&[0xe9b23a, 0xe07a3a, 0x5aa6b8]); let (m, k) = (mat(L_METAL, hex, 0.5, 0.1), &mut self.k);
        for z in [-0.34, 0.34] {
            k.cyl(BARS, 0.03, 0.03, v3(-0.45, 0.02, z), v3(-0.1, 0.82, z), 5, false).cyl(BARS, 0.03, 0.03, v3(0.45, 0.2, z), v3(0.0, 0.82, z), 5, false)
                .cyl(BARS, 0.03, 0.03, v3(-0.45, 0.04, z), v3(0.45, 0.22, z), 5, false);
        }
        k.cyl(BARS, 0.03, 0.03, v3(-0.45, 0.04, -0.34), v3(-0.45, 0.04, 0.34), 5, false).bx(m, 0.26, 0.4, 0.3, 0.42, 0.55, 0.0);
        for z in [-0.4, 0.4] { self.nest(at3(0.45, 0.19, z) * rx(PI / 2.0), |b| b.nest(at3(0.0, -0.04, 0.0), |b| b.tyre(0.19, 0.08))); }
        self.nest(at3(-0.04, 0.84, 0.0) * rz(0.62), |b| {
            turn(&mut b.k,
                &[(0.0, -0.42), (0.2, -0.42), (0.36, -0.3), (0.41, -0.12), (0.43, -0.1), (0.43, 0.0), (0.41, 0.02), (0.39, 0.16), (0.24, 0.5), (0.26, 0.52), (0.23, 0.52), (0.22, 0.42), (0.0, 0.42)],
                16, 0.0, |n, _| if n == 4 { BARS } else if n > 10 { soft(0xffa9cc) } else { m });
        });
        turn(&mut self.k, &[(0.5, 0.0), (0.42, 0.035), (0.2, 0.05), (0.0, 0.05)], 14, 0.0, all(mat(L_FLAT, 0xffa9cc, 0.3, 0.0)));
        self.nest(at3(-0.75, 0.0, 0.1), |b| turn(&mut b.k, &[(0.4, 0.004), (0.33, 0.03), (0.15, 0.045), (0.0, 0.045)], 12, 0.0, all(mat(L_FLAT, 0xffa9cc, 0.3, 0.0))));
        self.boxy(0.0, 0.0, 0.5, 0.42, 0.0, 1.3, false);
    }
    /// A fishing boat turned over on trestles for a coat of paint.
    fn boat(&mut self) {
        let c = self.rng.pick(&[[0x3fa7c4, 0xf6ead2, 0xe0503f], [0xf0bf4a, 0x2f9a78, 0xf6ead2], [0xe8849e, 0xf6efe2, 0x3a86c4]]).map(|h| mat(L_PLASTER, h, 0.45, 0.0)); let l = 2.25;
        let p = |i: usize, j: usize| { // i along the keel, j from one side over the top to the other
            let (t, (s, c)) = (i as f32 / 6.0 - 1.0, ((j as f32 / 10.0 - 0.5) * PI).sin_cos()); let (f, a) = (t.max(0.0), (-t).max(0.0));
            let w = 0.68 * (1.0 - f.powf(2.4)).max(0.0).sqrt() * (1.0 - 0.22 * a * a) + 0.012;
            v3(t * l, 0.5 - 0.1 * t * t + (0.68 - 0.1 * f * f * f) * c.max(0.0).powf(0.72) * (0.86 + 0.14 * w / 0.68), w * s.signum() * s.abs().powf(0.8))
        };
        let hull: Vec<Vec<Vec3>> = (0..=10).rev().map(|j| (0..=12).map(|i| p(i, j)).collect()).collect();
        skin(&mut self.k, &hull, false, |j, _| match j.min(9 - j) { 0 => c[2], 1 => c[1], _ => c[0] });
        let rim = |j: usize| (0..=12).map(|i| p(i, j)).collect::<Vec<Vec3>>(); skin(&mut self.k, &[rim(0), rim(10)], false, all(DARK));
        skin(&mut self.k, &[(0..=10).map(|j| v3(-l, p(0, 0).y, p(0, j).z)).collect(), (0..=10).map(|j| p(0, j)).collect()], false, all(c[1]));
        for i in 0..11 { self.k.cyl(c[2], 0.035, 0.035, p(i, 5), p(i + 1, 5), 4, false); }
        for x in [-1.1, 1.0] {
            for s in [-1.0, 1.0] {
                self.k.cyl(PLANK, 0.035, 0.035, v3(x - 0.12, 0.0, s * 0.62), v3(x, 0.5, s * 0.5), 5, false).cyl(PLANK, 0.035, 0.035, v3(x + 0.14, 0.0, s * 0.62), v3(x, 0.5, s * 0.5), 5, false);
            }
            self.k.bx(PLANK, 0.09, 0.08, 1.4, x, 0.47, 0.0);
        }
        let name = self.at.tags[5];
        for s in [1.0f32, -1.0] {
            self.nest(ry(if s > 0.0 { 0.0 } else { PI }) * at3(s * -0.1, 0.85, 0.683) * rx(-0.12), |b| decal(&mut b.dk, name, 0.0, 0.0, 0.0, 1.5, 1.5 / name.aspect, 0x24324a, 0.95, 0.0, 0.7));
        }
        self.boxy(-0.35, 0.0, 1.85, 0.62, 0.0, 1.14, true); self.boxy(1.7, 0.0, 0.4, 0.36, 0.0, 1.05, true);
    }
    /// This morning's catch: gummy fish, on ice.
    fn catch(&mut self) {
        let c = self.rng.pick(&[0x2f7fc4, 0xd8583a, 0x2c9a72]);
        for (x, n) in [(-0.84, 4), (0.0, 3), (0.84, 2)] { for i in 0..n {
            let (a, v) = (self.rng.r(-0.06, 0.06), self.rng.r(0.85, 1.1)); let m = mat(L_FLAT, c, 0.45, 0.0).shade(v);
            self.nest(at3(x, i as f32 * 0.29, 0.0) * ry(a), |b| {
                b.k.bx(m, 0.72, 0.25, 0.5, 0.0, 0.125, 0.0).bx(m, 0.78, 0.04, 0.56, 0.0, 0.26, 0.0); for s in [-0.2, 0.0, 0.2] { b.k.rect_xy(m.shade(0.4), s - 0.07, s + 0.07, 0.08, 0.17, 0.254); }
            });
        }
            let y = n as f32 * 0.29; self.nest(at3(x, y - 0.03, 0.0), |b| b.heap(9, 0.7, 0.48)); self.boxy(x, 0.0, 0.4, 0.29, 0.0, y + 0.04, true); }
    }
    /// Nets in a heap with their floats still on, and a coil of rope.
    fn nets(&mut self) {
        let hex = self.rng.pick(&[0x2f8f84, 0x3f78b8, 0xd07a3a]); let (under, line, k) = (mat(L_FABRIC, hex, 0.0, 0.0).tile(0.5).shade(0.3), mat(L_FLAT, hex, 0.8, 0.0).shade(1.25), &mut self.k);
        for (c, r, n) in [(v3(-0.25, 0.0, 0.0), v3(0.95, 0.46, 0.7), 22), (v3(0.4, 0.0, 0.22), v3(0.72, 0.32, 0.62), 18)] {
            // folds that run down from the top, and the mesh over them in both directions
            let p = |t: f32, a: f32, up: f32| {
                let (s, y) = ((t * PI / 2.0).sin(), (t * PI / 2.0).cos()); let f = 1.0 + up + 0.09 * t * (a * 5.0 + c.x * 9.0).sin();
                c + v3(r.x * s * a.sin() * f, r.y * y * (1.0 + up) + 0.01, r.z * s * a.cos() * f)
            };
            skin(k, &(0..=4).rev().map(|i| (0..=16).map(|j| p(i as f32 / 4.0, j as f32 / 16.0 * TAU, 0.0)).collect()).collect::<Vec<Vec<Vec3>>>(), true, all(under));
            for i in 0..n * 2 {
                let q = |t: f32, o: f32| p(t, (i / 2) as f32 / n as f32 * TAU + (t * 1.5) * if i % 2 == 0 { 1.0 } else { -1.0 } + o / t.max(0.12), 0.035);
                for j in 1..5 { let (a, b) = (j as f32 * 0.2, j as f32 * 0.2 + 0.2); k.quad(line, q(a, -0.013), q(a, 0.013), q(b, 0.013), q(b, -0.013)); }
            }
        }
        for i in 0..11 {
            let a = i as f32 / 11.0 * TAU;
            bead(k, mat(L_FLAT, if i % 3 == 0 { CREAM } else { 0xff7a2a }, 0.5, 0.0), v3(0.1, 0.075, 0.075), v3(a.cos() * 0.86 - 0.1, 0.26 + 0.1 * (a * 3.0).sin(), a.sin() * 0.62));
        }
        pipe(k, &(0..=30).map(|i| { let (s, c) = (i as f32 * 0.63).sin_cos(); v3(1.25 + s * 0.24, 0.035 + i as f32 * 0.007, c * 0.24 - 0.1) }).collect::<Vec<_>>(), 0.035, 4, 0.0, all(JUTE));
        egg(k, v3(-0.9, 0.25, 0.62), Vec3::splat(0.26), [0.0, 180.0], [0.0, 360.0], (6, 12), |n, _| mat(L_FLAT, if n / 2 % 2 == 0 { 0xe8364f } else { CREAM }, 0.4, 0.0));
        self.disc(-0.2, 0.05, 0.7, 0.0, 0.34, true);
    }

    // ── the King and his people ──
    /// King Gummy in jelly on his plinth, with what people had to bring him.
    fn king(&mut self) {
        let (hex, pose) = (self.rng.pick(&[0xff3b4e, 0x3fd45c, 0xffc21f, 0xff8a1f, 0xa050e8]), self.rng.pick(&[0u8, 0, 1])); let (rose, king, viva) = (paint(0xeeb7a8), self.at.king, self.at.tags[0]);
        self.k.bx(CONC, 3.5, 0.3, 3.5, 0.0, 0.15, 0.0).bx(rose, 2.7, 1.1, 2.7, 0.0, 0.85, 0.0).bx(GOLD, 2.78, 0.09, 2.78, 0.0, 0.36, 0.0).bx(CONC, 3.1, 0.2, 3.1, 0.0, 1.5, 0.0)
            .bx(GOLD, 2.8, 0.06, 2.8, 0.0, 1.37, 0.0);
        self.nest(at3(0.0, 1.6, 0.0), |b| {
            pillow(&mut b.k, 3.0, 0.3, 2.7, cloth(0xb3123a));
            for i in 0..4 { let (x, z) = ([-1.36, 1.36][i % 2], [-1.2, 1.2][i / 2]); b.k.ellipsoid(GOLD, v3(0.1, 0.12, 0.1), v3(x, 0.15, z), 7, false); }
        });
        for i in 0..4 {
            self.nest(ry(i as f32 * PI / 2.0), |b| {
                decal(&mut b.dk, king, if i == 0 { -0.95 } else { 0.0 }, 0.86, 1.356, 0.55, 0.55 / king.aspect, 0x8a2030, 0.95, 0.0, 0.7);
                if i == 0 { decal(&mut b.dk, viva, 0.32, 0.86, 1.356, 1.75, 1.75 / viva.aspect, 0x8a2030, 0.95, 0.03, 0.7); }
            });
        }
        for s in [-1.0, 1.0] {
            let c = self.rng.below(7); self.nest(at3(s * 1.64, 0.3, 1.64) * ry(if s > 0.0 { PI } else { 0.0 }), |b| cane(&mut b.k, 2.5, 0.07, 0xe8203c));
            self.nest(at3(s * 0.95, 0.3, 1.56), |b| { b.nest(at3(0.0, 0.16, 0.0) * ry(s * 0.4), |b| wrapped(&mut b.k, 0.16, 0.17, SWEET[c], 8)); });
        }
        for (i, x) in [-0.35, 0.0, 0.32].into_iter().enumerate() {
            let c = self.rng.pick(&SWEET[..7]);
            self.nest(at3(x, 0.3, 1.56), |b| if i == 1 { jar(&mut b.k, 0.14, 0.36, c) } else { turn(&mut b.k, &[(0.13, 0.0), (0.14, 0.05), (0.11, 0.14), (0.0, 0.2)], 10, 0.0, all(soft(c))) });
        }
        self.statues.push(Statue { pos: v3(0.0, 1.56, -0.25), scale: 3.4, yaw: 0.0, color: hex, pose, crown: true }); self.boxy(0.0, 0.0, 1.75, 1.75, 0.0, 0.3, true);
        self.boxy(0.0, 0.0, 1.48, 1.48, 0.0, 1.6, true); self.disc(0.0, -0.1, 1.64, 1.6, 8.0, false);
    }
    /// So that nobody misses a word of the King's speeches.
    fn speakers(&mut self) {
        let m = enamel(self.faded()); let (king, k) = (self.at.king, &mut self.k); k.cyl(POLE, 0.1, 0.075, Vec3::ZERO, v3(0.0, 4.7, 0.0), 8, true).bx(enamel(0x8d9790), 0.3, 0.42, 0.2, 0.0, 1.3, 0.13);
        k.cyl(DARK, 0.015, 0.015, v3(0.0, 1.5, 0.12), v3(0.0, 4.2, 0.1), 4, false).bx(cloth(0xd8263c), 0.56, 0.86, 0.03, 0.0, 2.65, 0.12);
        decal(&mut self.dk, king, 0.0, 2.65, 0.14, 0.44, 0.44 / king.aspect, 0xffd24a, 1.0, 0.0, 0.7);
        let horn = [(0.09, 0.0), (0.09, 0.15), (0.05, 0.16), (0.1, 0.32), (0.17, 0.42), (0.31, 0.53), (0.28, 0.52), (0.06, 0.24), (0.0, 0.26)];
        for (i, y) in [4.4, 4.1, 3.8].into_iter().enumerate() {
            let a = i as f32 * 2.2 + 0.4; self.nest(ry(a) * at3(0.0, y, 0.12) * rx(PI / 2.0 + 0.16), |b| turn(&mut b.k, &horn, 12, 0.0, |n, _| if n < 6 { m } else { m.shade(0.55) }));
        }
        self.disc(0.0, 0.0, 0.12, 0.0, 4.7, false);
    }
    /// A checkpoint: a striped sentry box, a bar of rock that has been left up, and a wall of sugar.
    fn checkpoint(&mut self) {
        let (red, white) = (enamel(0xd42a3c), enamel(0xf6ecda)); self.nest(at3(0.75, 0.0, 0.0), |b| {
            for i in 0..5 {
                let (m, a) = (if i % 2 == 0 { red } else { white }, (i as f32 - 2.0) * 0.22);
                b.k.bx(m, 0.22, 2.2, 0.05, a, 1.1, -0.52).bx(m, 0.05, 2.2, 0.22, -0.52, 1.1, a).bx(m, 0.05, 2.2, 0.22, 0.52, 1.1, a);
            }
            for i in 0..5 { b.k.bx(if i % 2 == 0 { red } else { white }, 0.22, 1.06, 0.05, (i as f32 - 2.0) * 0.22, 0.53, 0.52); }
            b.k.bx(white, 1.1, 0.24, 0.05, 0.0, 2.08, 0.52).bx(PLANK, 1.16, 0.05, 0.24, 0.0, 1.08, 0.5).rect_xy(DARK, -0.5, 0.5, 1.08, 1.98, 0.3);
            for i in 0..3 { let c = b.rng.pick(&SWEET); b.nest(at3(i as f32 * 0.2 - 0.36, 1.105, 0.5), |b| jar(&mut b.k, 0.065, 0.17, c)); }
            let r = 0.86; let top = v3(0.0, 2.82, 0.0);
            for i in 0..4 { let (a, c) = ((i as f32 + 0.5) * PI / 2.0, (i as f32 + 1.5) * PI / 2.0); let e = |a: f32| v3(a.sin() * r, 2.18, a.cos() * r); b.k.quad(red, e(a), e(c), top, top); }
            b.k.bx(DARK, 1.18, 0.02, 1.18, 0.0, 2.18, 0.0); b.nest(at3(0.0, 2.74, 0.0), |b| turn(&mut b.k, &[(0.16, 0.0), (0.17, 0.05), (0.13, 0.17), (0.0, 0.25)], 12, 0.0, all(soft(0xffb81c))));
            let king = b.at.king; for s in [-1.0, 1.0] { b.nest(ry(s * PI / 2.0), |b| decal(&mut b.dk, king, 0.0, 1.45, 0.552, 0.5, 0.5 / king.aspect, 0x5a1420, 0.95, 0.0, 0.6)); }
            b.boxy(0.0, 0.0, 0.55, 0.55, 0.0, 2.3, false);
        });
        self.k.bx(enamel(0x8d9790), 0.26, 1.0, 0.26, 1.58, 0.5, 0.3); self.boxy(1.58, 0.3, 0.13, 0.13, 0.0, 1.0, false);
        self.nest(at3(1.58, 1.0, 0.3) * rz(-0.32), |b| {
            pipe(&mut b.k, &(0..=8).map(|i| v3(0.0, i as f32 * 0.44 - 0.4, 0.0)).collect::<Vec<_>>(), 0.055, 8, 0.75, |_, s| boiled(if s % 4 < 2 { 0xe8203c } else { CREAM }));
            b.k.bx(BARS, 0.24, 0.3, 0.18, 0.0, -0.5, 0.0);
        });
        self.nest(at3(-1.0, 0.0, 0.25), |b| b.sacks(2.0, 4));
        self.nest(at3(-1.75, 0.0, -0.45), |b| {
            lolly(&mut b.k, 0.36, 2.15, [0xe8203c, 0xe8203c]); turn(&mut b.k, &[(0.24, 0.0), (0.24, 0.08), (0.04, 0.16)], 12, 0.0, all(CONC)); b.disc(0.0, 0.0, 0.1, 0.0, 2.4, false);
        });
    }
    /// A fire in half a drum, and marshmallows for whoever is on guard.
    fn brazier(&mut self) {
        let k = &mut self.k; for i in 0..3 { let (s, c) = (i as f32 * TAU / 3.0).sin_cos(); k.cyl(BARS, 0.018, 0.018, v3(s * 0.3, 0.0, c * 0.3), v3(s * 0.22, 0.3, c * 0.22), 4, false); }
        turn(k, &[(0.0, 0.26), (0.28, 0.27), (0.29, 0.5), (0.305, 0.52), (0.29, 0.54), (0.29, 0.74), (0.26, 0.64), (0.0, 0.64)], 14, 0.0, |n, _| if n < 5 { RUST } else { DARK });
        for i in 0..16 {
            let (r, a) = (self.rng.f().sqrt() * 0.22, self.rng.r(0.0, TAU));
            let (m, s) = if i % 3 == 0 { (DARK, 0.055) } else { (mat(L_FLAT, self.rng.pick(&[0xff5a14, 0xff8a1c, 0xe03408]), 0.9, 0.0).glow(0.55), 0.05) };
            bead(&mut self.k, m, Vec3::splat(s), v3(r * a.cos(), 0.68, r * a.sin()));
        }
        for i in 0..6 {
            let (a, h) = (i as f32 * 1.25, 0.34 - 0.03 * i as f32); let fire = mat(L_FLAT, [0xffb02a, 0xff7a18, 0xff9a20][i % 3], 0.9, 0.0).glow(0.9); let lean = self.rng.r(-0.22, 0.22);
            self.nest(at3(a.cos() * 0.03 * i as f32, 0.68, a.sin() * 0.03 * i as f32) * rx(lean) * rz(lean),
                |b| turn(&mut b.k, &[(0.05, 0.0), (0.066, h * 0.3), (0.03, h * 0.68), (0.0, h)], 5, 0.3, all(fire)));
        }
        for i in 0..3 {
            let a = i as f32 * 2.2 + 0.4;
            self.nest(ry(a) * at3(0.0, 0.76, 0.0) * rx(-1.15), |b| {
                b.k.cyl(BARK, 0.008, 0.008, v3(0.0, -0.62, 0.0), v3(0.0, 0.12, 0.0), 4, false);
                for j in 0..2 {
                    b.nest(at3(0.0, j as f32 * 0.09, 0.0), |b| turn(&mut b.k, &[(0.0, 0.0), (0.042, 0.005), (0.042, 0.07), (0.0, 0.075)], 7, 0.0, all(soft(if j == 0 { 0xe8b878 } else { 0xfff2e4 }))));
                }
            });
        }
        self.lamp(0.0, 1.1, 0.0, Vec3::new(7.5, 3.0, 0.8)); self.disc(0.0, 0.0, 0.31, 0.0, 0.76, false);
    }
    /// A work light on a tripod, and the generator it lives on.
    fn worklight(&mut self) {
        let yellow = enamel(0xf0b428); let k = &mut self.k;
        for i in 0..3 { let (s, c) = (i as f32 * TAU / 3.0).sin_cos(); k.cyl(yellow, 0.02, 0.02, v3(s * 0.5, 0.0, c * 0.5), v3(0.0, 0.95, 0.0), 5, false); }
        k.cyl(BARS, 0.022, 0.022, v3(0.0, 0.8, 0.0), v3(0.0, 1.95, 0.0), 6, false).bx(BARS, 0.9, 0.04, 0.04, 0.0, 1.95, 0.0);
        for x in [-0.27, 0.27] {
            self.nest(at3(x, 2.1, 0.04) * rx(0.25), |b| {
                b.k.bx(yellow, 0.42, 0.3, 0.1, 0.0, 0.0, 0.0).bx(DARK, 0.36, 0.24, 0.02, 0.0, 0.0, 0.055); b.k.rect_xy(LAMP, -0.16, 0.16, -0.1, 0.1, 0.067);
            });
        }
        let c = self.faded();
        self.nest(at3(0.95, 0.0, -0.15), |b| {
            b.k.bx(enamel(c), 0.72, 0.42, 0.46, 0.0, 0.33, 0.0).bx(DARK, 0.5, 0.28, 0.02, 0.0, 0.32, 0.235).cyl(CHROME, 0.03, 0.03, v3(-0.3, 0.54, 0.0), v3(-0.3, 0.7, 0.0), 6, true);
            for (x, z) in [(-0.4, -0.27), (0.4, -0.27), (-0.4, 0.27), (0.4, 0.27)] { b.k.cyl(BARS, 0.02, 0.02, v3(x, 0.0, z), v3(x, 0.62, z), 4, false); }
            for z in [-0.27, 0.27] { b.k.cyl(BARS, 0.02, 0.02, v3(-0.4, 0.62, z), v3(0.4, 0.62, z), 4, false); } b.boxy(0.0, 0.0, 0.42, 0.29, 0.0, 0.62, true);
        });
        pipe(&mut self.k, &[v3(0.0, 0.02, 0.0), v3(0.2, 0.02, 0.3), v3(0.5, 0.02, 0.32), v3(0.75, 0.12, 0.05)], 0.012, 4, 0.0, all(WIRE)); self.lamp(0.0, 2.3, 0.7, Vec3::new(7.0, 6.4, 5.2));
        self.disc(0.0, 0.0, 0.34, 0.0, 0.5, false); self.disc(0.0, 0.0, 0.1, 0.5, 1.95, false); self.boxy(0.0, 0.04, 0.48, 0.1, 1.93, 2.25, false);
    }
    /// A sofa that has seen better days.
    fn sofa(&mut self, hex: u32) {
        let m = cloth(hex); self.k.bx(m, 1.66, 0.3, 0.78, 0.0, 0.21, 0.0); self.nest(at3(0.0, 0.3, -0.3) * rx(-0.1), |b| pillow(&mut b.k, 1.74, 0.62, 0.26, m));
        for s in [-1.0, 1.0] { self.nest(at3(s * 0.8, 0.06, 0.02), |b| pillow(&mut b.k, 0.24, 0.6, 0.86, m)); }
        for x in [-0.35, 0.35] { let a = self.rng.r(-0.05, 0.05); self.nest(at3(x, 0.33, 0.08) * rz(a), |b| pillow(&mut b.k, 0.7, 0.2, 0.68, m.shade(1.12))); }
        self.boxy(0.0, 0.05, 0.85, 0.4, 0.0, 0.5, true); self.boxy(0.0, -0.32, 0.88, 0.12, 0.0, 0.9, true); for s in [-1.0, 1.0] { self.boxy(s * 0.8, 0.02, 0.11, 0.42, 0.0, 0.64, true); }
    }
    fn low_sacks(&mut self) { self.sacks(2.5, 5); }
    /// Where the guards sit when they should be guarding.
    fn hangout(&mut self) {
        let c = self.rng.pick(&[0xc8506a, 0x4f8a78, 0xd99a3a, 0x7a68b0, 0xb86a48]); self.nest(at3(-0.45, 0.0, -0.55), |b| b.sofa(c)); self.nest(at3(-0.35, 0.0, 0.62), |b| b.brazier());
        self.nest(at3(1.0, 0.0, 0.05) * ry(0.3), |b| {
            b.chest(0.62, 0.5, 0.6); b.boxy(0.0, 0.0, 0.32, 0.31, 0.0, 0.5, true); b.nest(at3(0.1, 0.5, 0.05), |b| jar(&mut b.k, 0.09, 0.24, SWEET[0]));
            b.nest(at3(-0.14, 0.5, 0.02), |b| b.heap(2, 0.26, 0.3));
        });
    }
    /// A banner for hanging between two walls `w` apart, its lower edge on y 0.
    fn banner(&mut self, w: f32) {
        let (hex, ink) = self.rng.pick(&[(0xd8263c, 0xffe08a), (0xf0b428, 0x8a1c30), (0x2a9a8a, 0xfff3e2), (0xd0468a, 0xfff3e2)]);
        let (b, h, words) = (w * 0.5 - 0.35, 0.8, self.rng.pick(&[0usize, 0, 8, 3])); let words = self.at.tags[words]; let king = self.at.king;
        for s in [1.0f32, -1.0] {
            let p = |i: usize, j: usize| { let (x, y) = ((i as f32 / 10.0 * 2.0 - 1.0) * s, j as f32 / 3.0); v3(x * b, y * h - 0.1 * (1.0 - x * x), s * 0.012 + 0.05 * (x * 7.0 + y).sin()) };
            skin(&mut self.k, &(0..4).map(|j| (0..=10).map(|i| p(i, j)).collect()).collect::<Vec<Vec<Vec3>>>(), false, all(cloth(hex)));
            self.nest(ry(if s > 0.0 { 0.0 } else { PI }), |d| {
                let tw = (b * 1.45).min(0.52 * words.aspect); decal(&mut d.dk, words, 0.16, h * 0.42, 0.075, tw, tw / words.aspect, ink, 1.0, 0.0, 0.7);
                decal(&mut d.dk, king, -b + 0.24, h * 0.5, 0.075, 0.32, 0.32 / king.aspect, ink, 1.0, 0.0, 0.7);
            });
            for y in [0.02, h - 0.02] { self.k.cyl(WIRE, 0.012, 0.012, v3(s * b, y, 0.0), v3(s * (w * 0.5 + 0.1), y + 0.12, 0.0), 4, false); }
        }
    }
    /// Whatever the neighbours could spare, right across the alley: `w` wide, a metre deep, and just low enough to hop over.
    fn barricade(&mut self, w: f32) {
        const PARTS: [f32; 7] = [0.95, 1.1, 0.64, 1.78, 1.24, 0.92, 1.08]; let (mut best, mut off) = (vec![0], f32::MAX);
        for _ in 0..60 {
            let mut l: Vec<usize> = Vec::new(); let mut sum = 0.0; while sum < w - 0.35 { let p = self.rng.below(7); if l.contains(&p) && l.len() < 4 { continue; } l.push(p); sum += PARTS[p]; }
            if (sum - w).abs() < off { off = (sum - w).abs(); best = l; }
        }
        let s = w / best.iter().map(|&p| PARTS[p]).sum::<f32>(); let mut x = -w * 0.5; let solids = self.s.len();
        for p in best {
            let v = PARTS[p] * s; let (a, c, d) = (self.rng.r(-0.06, 0.06), self.faded(), self.rng.below(9)); let m = at3(x + v * 0.5, 0.0, 0.0) * Mat4::from_scale(v3(s, 1.0, 1.0)); x += v;
            self.nest(m, |b| match p {
                0 => { b.nest(ry(a * 0.4), |b| b.chest(0.92, 0.62, 1.04)); b.nest(at3(0.0, 0.62, 0.0) * ry(a * 1.6), |b| b.chest(0.8, 0.56, 0.94)); }
                1 => for i in 0..4 { b.nest(at3(a * (i % 2) as f32, i as f32 * 0.295, 0.0), |b| if i == 2 { b.doughnut(0.36, 0.175, 0xff6fa8) } else { b.tyre(0.54, 0.295) }); },
                2 => for z in [-0.29, 0.29] {
                    b.nest(at3(0.0, 0.0, z), |b| {
                        let m = if z > 0.0 { mat(L_METAL, c, 0.5, 0.1) } else { RUST }; b.a_drum(m); b.nest(at3(0.0, 0.88, 0.0) * ry(a * 4.0), |b| b.sack(0.6, 0.3, 0.5));
                    });
                },
                3 => {
                    b.nest(at3(0.0, 0.0, 0.06), |b| b.sofa([0xc8506a, 0x4f8a78, 0xd99a3a, 0x7a68b0][d % 4]));
                    for i in 0..4 { b.nest(at3([-0.4, 0.4][i % 2], 0.5 + (i / 2) as f32 * 0.25, 0.1) * ry(a), |b| b.sack(0.74, 0.28, 0.6)); }
                    b.k.bxr(PLANK, 1.72, 0.05, 0.3, 0.0, 1.14, -0.34, 0.0, a * 0.3, 0.0); for x in [-0.6, 0.6] { b.k.bx(PLANK, 0.08, 0.9, 0.06, x, 0.72, -0.45); }
                }
                4 => for i in 0..8 { let r = i / 2; b.nest(at3((i % 2) as f32 * 0.62 - 0.31 + a * (r % 2) as f32, r as f32 * 0.29, a * (r % 3) as f32) * ry(a), |b| b.sack(0.64, 0.33, 1.04)); },
                5 => { b.keg([0xe8203c, 0x24a6e8, 0x1fa04a][d % 3]); b.k.bxr(PLANK, 0.86, 0.05, 0.96, 0.0, 1.09, 0.0, 0.0, a * 3.0, 0.0); b.nest(at3(0.0, 1.1, 0.0), |b| b.heap(d % 3, 0.4, 0.4)); }
                _ => for i in 0..2 { b.nest(at3(a, i as f32 * 0.59, 0.0), |b| b.mallow(0.53, 0.6, [0xffc4d2, 0xfffaf2][(d + i) % 2])); },
            });
        }
        // a shutter leaning on it, a door across the top, and a word of warning on either side
        let (a, c) = (self.rng.r(-0.3, 0.3) * w, self.faded());
        self.k.bxr(mat(L_SHUTTER, c, 0.0, 0.3), 0.95, 1.05, 0.03, a, 0.52, -0.58, 0.1, 0.0, 0.04).bxr(mat(L_DOOR, c, 0.0, 0.0), (w - 0.5).min(1.9), 0.045, 0.72, -a * 0.4, 1.2, 0.05, 0.0, 0.05, 0.0);
        for s in [1.0f32, -1.0] {
            let words = self.at.tags[if s > 0.0 { 7 } else { 1 }]; let tilt = self.rng.r(-0.06, 0.06);
            self.nest(ry(if s > 0.0 { 0.0 } else { PI }) * at3(a * 0.4, 0.82, 0.6) * rz(tilt), |b| {
                b.k.bx(paint(0xf6ead2), 1.36, 0.36, 0.03, 0.0, 0.0, 0.0); for (x, y) in [(-0.62, 0.12), (0.62, 0.12), (-0.62, -0.12), (0.62, -0.12)] { b.k.bx(BARS, 0.03, 0.03, 0.02, x, y, 0.02); }
                decal(&mut b.dk, words, 0.0, 0.0, 0.02, 1.16, (1.16 / words.aspect).min(0.3), 0xb01c2c, 1.0, 0.0, 0.8);
            });
        }
        self.s.truncate(solids); self.boxy(0.0, 0.0, w * 0.5 + 0.08, 0.56, 0.0, 1.2, true);
    }
}

// ───────────────────────── finding a place ─────────────────────────
/// Something and its place: where it stands, which way it is turned, and the middle and half size of what is drawn and of what is solid, in its own frame.
struct Thing<'a> { b: Bench<'a>, p: Vec3, rot: f32, c: Vec2, h: Vec2, core: (Vec2, Vec2), tall: f32 }
/// From a thing's own frame out into the world, turned the same way as `Mat4::from_rotation_y`, and back.
fn out(p: Vec3, rot: f32, q: Vec2) -> Vec2 { let (s, c) = rot.sin_cos(); v2(p.x + q.x * c + q.y * s, p.z - q.x * s + q.y * c) }
fn into(p: Vec3, rot: f32, q: Vec2) -> Vec2 { let (s, c) = rot.sin_cos(); let d = q - v2(p.x, p.z); v2(d.x * c - d.y * s, d.x * s + d.y * c) }
impl<'a> Thing<'a> {
    fn new(b: Bench<'a>) -> Thing<'a> {
        let (mut lo, mut hi, mut a, mut e) = (Vec3::MAX, Vec3::MIN, Vec2::MAX, Vec2::MIN); for v in &b.k.m.v { lo = lo.min(Vec3::from(v.pos)); hi = hi.max(Vec3::from(v.pos)); }
        for s in &b.s {
            let (n, c) = s.rot.sin_cos(); let r = if s.hz == 0.0 { v2(s.hx, s.hx) } else { v2(s.hx * c.abs() + s.hz * n.abs(), s.hx * n.abs() + s.hz * c.abs()) }; a = a.min(v2(s.x, s.z) - r);
            e = e.max(v2(s.x, s.z) + r); hi.y = hi.y.max(s.y1);
        }
        let (l, g) = (v2(lo.x, lo.z).min(a), v2(hi.x, hi.z).max(e)); Thing { b, p: Vec3::ZERO, rot: 0.0, c: (l + g) * 0.5, h: (g - l) * 0.5, core: ((a + e) * 0.5, (e - a) * 0.5), tall: hi.y }
    }
    /// Does a body of radius `rad` at `q` touch any part of it that stands more than `lift` off the ground?
    fn near(&self, q: Vec2, rad: f32, lift: f32) -> bool {
        let q = into(self.p, self.rot, q); if ((q - self.c).abs() - self.h).max_element() > rad { return false; }
        self.b.s.iter().any(|b| b.y1 > lift && b.off(q) < rad)
    }
    /// Can one hop up and stand on it at `q`?
    fn stand(&self, q: Vec2) -> bool {
        let q = into(self.p, self.rot, q); self.b.s.iter().filter(|b| b.off(q) < 0.35).max_by(|a, b| a.y1.total_cmp(&b.y1)).is_some_and(|b| b.top && b.y1 < 1.4 && b.off(q) < -0.1)
    }
    /// What it adds to the collision, reaching a little into the ground so that nobody stands under it.
    fn solids(&self) -> impl Iterator<Item = Solid> + '_ {
        self.b.s.iter().map(|b| {
            let c = out(self.p, self.rot, v2(b.x, b.z)); let (y0, y1) = (self.p.y + if b.y0 < 0.05 { -0.2 } else { b.y0 }, self.p.y + b.y1);
            if b.hz == 0.0 { Solid::disc(c.x, c.y, b.hx, y0, y1, b.top) } else { Solid::boxy(c.x, c.y, b.hx, b.hz, self.rot + b.rot, y0, y1, b.top) }
        })
    }
}

/// Every spot where the King can set down his paws, on the bears' own grid (see nav.rs), and how many there were to begin with.
#[derive(Clone)]
struct Parade { free: Vec<bool>, left: usize, all: usize }
const PW: i32 = 320;
/// What he has in the bare town. It is the same for every mission, so it is worked out only once.
static STREETS: OnceLock<Parade> = OnceLock::new();
impl Parade {
    fn new(w: &World) -> Parade {
        let mut nav = Nav::build(w); nav.seek_now(v3(SPAWN.0, 0.0, SPAWN.1), true); let mut p = Parade { free: vec![false; (PW * PW) as usize], left: 0, all: 0 };
        for n in 0..nav.len() as u32 { if nav.dist(n, true).is_some() { let q = nav.pos(n); p.free[Parade::at(q.x, q.z)] = true; p.all += 1; } }
        p.left = p.all; p
    }
    fn at(x: f32, z: f32) -> usize { let i = |v: f32| ((v / S).floor() as i32 + PW / 2).clamp(1, PW - 2); (i(z) * PW + i(x)) as usize }
    /// The spots he would lose to a thing.
    fn lost(&self, t: &Thing) -> Vec<usize> {
        let mid = out(t.p, t.rot, t.c); let r = ((t.h.length() + 1.8) / S) as i32 + 1; let mut l = Vec::new();
        for b in -r..=r {
            for a in -r..=r {
                let q = v2(((mid.x / S).floor() + a as f32 + 0.5) * S, ((mid.y / S).floor() + b as f32 + 0.5) * S); let i = Parade::at(q.x, q.y);
                if self.free[i] && (t.near(q, 1.76, 0.7) || t.near(q, 1.3, 0.4)) { l.push(i); }
            }
        }
        l
    }
    /// Would he still have nine tenths of his places, and could he still get from any of them to any other?
    fn lets(&self, t: &Thing) -> bool {
        let gone = self.lost(t); if gone.is_empty() { return true; } if (self.left - gone.len()) * 1000 < self.all * 904 { return false; }
        let mut free = self.free.clone(); for &i in &gone { free[i] = false; } let next = |i: usize| [i + 1, i - 1, i + PW as usize, i - PW as usize];
        let mut rim: Vec<usize> = gone.iter().flat_map(|&i| next(i)).filter(|&i| free[i]).collect(); rim.sort_unstable(); rim.dedup(); let Some(&a) = rim.first() else { return true };
        let (mut todo, mut left) = (VecDeque::from([a]), rim.len()); free[a] = false;
        while let Some(i) = todo.pop_front() { if rim.binary_search(&i).is_ok() { left -= 1; if left == 0 { return true; } } for j in next(i) { if free[j] { free[j] = false; todo.push_back(j); } } }
        false
    }
    fn close(&mut self, t: &Thing) { for i in self.lost(t) { self.free[i] = false; self.left -= 1; } }
}

/// Everything drawn here may have this many triangles.
const BUDGET: usize = 60000;
type Make<'a> = fn(&mut Bench<'a>);
/// Somebody going through town with a handcart, looking for a place for everything.
struct Walk<'w, 'a> { w: &'w World, at: &'a Atlas, rng: Rng, things: Vec<Thing<'a>>, doors: Vec<Vec2>, tris: usize, king: Parade }
impl<'a> Walk<'_, 'a> {
    fn bench(&mut self, make: impl FnOnce(&mut Bench<'a>)) -> Thing<'a> {
        let mut b = Bench { at: self.at, k: Kit::new(), dk: Kit::new(), s: Vec::new(), lamps: Vec::new(), statues: Vec::new(), rng: Rng((self.rng.f() * 4e9) as u32) }; make(&mut b); Thing::new(b)
    }
    fn shuffle<T>(&mut self, l: &mut [T]) { for i in (1..l.len()).rev() { let j = self.rng.below(i + 1); l.swap(i, j); } }
    /// Where nothing may stand: the landing, the house in the square and its steps, the middle of the pitch, the ends of stairs, and the mouths of passages and rooms.
    fn kept(&self, q: Vec2, y: f32) -> bool {
        if q.x.abs() < 5.3 && q.y > 57.0 || q.distance(v2(SPAWN.0, SPAWN.1)) < 6.4 || q.x.abs() < 7.9 && q.y.abs() < 7.9 || q.x.abs() < 2.6 && q.y > 0.0 && q.y < 11.0 { return true; }
        let Some((i, j)) = self.w.town.find(q.x, q.y) else { return true }; let (a, b) = (i as i32, j as i32); let c = self.w.town.cell(a, b); let mid = (PITCH[1] + PITCH[3]) / 2;
        if j < QUAY && (c.kind != Kind::Open || (c.y - y).abs() > 0.1) || (PITCH[0]..=PITCH[2]).contains(&i) && (mid - 1..=mid + 1).contains(&j) { return true; }
        D4.iter().enumerate().any(|(d, s)| match self.w.town.cell(a + s.0, b + s.1).kind { Kind::Stairs(e) => e % 2 == d % 2, Kind::Under | Kind::Room(_) => true, _ => false })
    }
    /// Go once round a thing, just far enough away for a body of radius `rad` to get past.
    /// The free part of the way must be a single stretch, or the thing would come between two places.
    fn ring(&self, t: &Thing, close: &[&Thing], rad: f32) -> bool {
        let (c, h) = t.core; let mut free = Vec::with_capacity(64); let corner = [v2(h.x, h.y), v2(h.x, -h.y), v2(-h.x, -h.y), v2(-h.x, h.y)];
        for k in 0..4 { // a side, then the corner after it
            let (a, b, n) = (corner[k], corner[(k + 1) % 4], [v2(1.0, 0.0), v2(0.0, -1.0), v2(-1.0, 0.0), v2(0.0, 1.0)][k]); let s = (a.distance(b) / 0.34).ceil() as usize;
            for i in 0..s + 4 {
                let q = if i < s { a.lerp(b, i as f32 / s as f32) + n * (rad + 0.01) } else { let (y, x) = ((i - s) as f32 / 8.0 * PI).sin_cos(); b + (n * x + v2(n.y, -n.x) * y) * (rad + 0.01) };
                free.push(self.free(out(t.p, t.rot, c + q), t.p.y, close, rad));
            }
        }
        (0..free.len()).filter(|&i| free[i] && !free[(i + 1) % free.len()]).count() <= 1 && free.iter().any(|&f| f)
    }
    /// Room for a body of radius `rad`, on ground no more than a step from `y`.
    fn free(&self, q: Vec2, y: f32, close: &[&Thing], rad: f32) -> bool {
        let f = self.w.floor_at(q.x, q.y, y + 0.3); (f - y).abs() < 0.6 && !close.iter().any(|t| t.near(q, rad, 0.45)) && self.w.clear(q.x, q.y, rad, f + 0.45, f + 1.9)
    }
    /// Does it stand on level ground, touch nothing, block no door, and let everybody past?
    fn fits(&self, t: &Thing) -> bool {
        let (w, y, mid) = (self.w, t.p.y, out(t.p, t.rot, t.c)); let far = t.h.length() + 3.0;
        let close: Vec<&Thing> = self.things.iter().filter(|o| out(o.p, o.rot, o.c).distance(mid) < far + o.h.length()).collect();
        let n = [t.h.x, t.h.y].map(|h| (h * 2.0 / 0.45).ceil() as i32);
        let grid = |i: i32, j: i32| out(t.p, t.rot, t.c + t.h * v2(i as f32 / n[0] as f32 * 2.0 - 1.0, j as f32 / n[1] as f32 * 2.0 - 1.0));
        let on = |o: &Thing, q: Vec2| ((into(o.p, o.rot, q) - o.c).abs() - o.h).max_element() < 0.05;
        let good = |q: Vec2| (w.floor_at(q.x, q.y, y + 0.3) - y).abs() < 0.06 && !self.kept(q, y) && w.clear(q.x, q.y, 0.05, y + 0.15, y + t.tall) && !close.iter().any(|o| on(o, q));
        if !(0..=n[0]).all(|i| (0..=n[1]).all(|j| good(grid(i, j)))) { return false; }
        // the grid steps over goal posts, lamp posts and table legs
        if w.solids.iter().any(|s| s.r < 0.35 && s.y0 < y + t.tall && s.y1 > y + 0.15 && ((into(t.p, t.rot, v2(s.x, s.z)) - t.c).abs() - t.h).max_element() < s.r * 0.7) { return false; }
        let shuts = |&d: &Vec2| ((into(t.p, t.rot, d) - t.core.0).abs() - t.core.1).max(Vec2::ZERO).length() < 0.9;
        if self.doors.iter().any(shuts) || !self.ring(t, &close, 0.675) || !self.ring(t, &close, 0.41) { return false; }
        // whoever asks for the way to the middle of a cell must find a spot to stand on near it: on top, or beside
        let Some((i, j)) = w.town.find(mid.x, mid.y) else { return false }; let all: Vec<&Thing> = close.iter().copied().chain([t]).collect();
        let beside = |q: Vec2| (0..8).any(|k| { let (s, c) = (k as f32 * PI / 4.0).sin_cos(); self.free(q + v2(c, s) * 0.95, y, &all, 0.42) });
        let stuck = |q: Vec2| t.near(q, 0.42, 0.45) && !t.stand(q) && !beside(q);
        !(0..25).any(|k| stuck(w.town.centre((i + k % 5).saturating_sub(2).min(N - 1), (j + k / 5).saturating_sub(2).min(N - 1)))) && self.king.lets(t)
    }
    /// Leave a thing at the first of these places where it fits.
    fn place(&mut self, mut t: Thing<'a>, spots: impl IntoIterator<Item = (Vec3, f32)>) -> bool {
        let tris = (t.b.k.m.i.len() + t.b.dk.m.i.len()) / 3; if self.tris + tris > BUDGET { return false; }
        for (p, rot) in spots { (t.p, t.rot) = (p, rot); if self.fits(&t) { self.king.close(&t); self.tris += tris; self.things.push(t); return true; } }
        false
    }
    /// How far it is to the next thing.
    fn lonely(&self, p: Vec3) -> f32 { self.things.iter().map(|t| t.p.distance(p) - t.h.max_element()).fold(30.0, f32::min) }
    /// Find a place for a thing, far from what is there already: with its back to a wall, or out in the open and facing the middle.
    fn put(&mut self, z: &Zone, wall: bool, make: Make<'a>) -> bool {
        if z.open.is_empty() { return false; } let t = self.bench(make); let mut spots: Vec<(f32, Vec3, f32)> = Vec::new(); let wall = wall && !z.walls.is_empty();
        for _ in 0..40 {
            let (p, rot) = if wall {
                let (p, a) = self.rng.pick(&z.walls); let q = out(p, a, v2(self.rng.r(-1.5, 1.5), 0.08 - t.c.y + t.h.y)); (v3(q.x, p.y, q.y), a)
            } else {
                let (i, j) = self.rng.pick(&z.open); let q = self.w.town.centre(i, j) + v2(self.rng.r(-1.5, 1.5), self.rng.r(-1.5, 1.5)); let d = z.mid - q;
                (v3(q.x, self.level(i, j), q.y), (d.x.atan2(d.y) / (PI / 2.0)).round() * PI / 2.0 + self.rng.r(-0.25, 0.25))
            };
            spots.push((self.rng.f() - self.lonely(p).min(if wall { 5.5 } else { 8.0 }), p, rot));
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0)); self.place(t, spots.into_iter().map(|s| (s.1, s.2)))
    }
    /// Put something right next to the last thing, as if they belonged together.
    fn beside(&mut self, make: Make<'a>) -> bool {
        let t = self.bench(make); let Some(o) = self.things.last() else { return false }; let mut spots = Vec::new();
        for g in [0.12, 0.4] {
            for x in [o.c.x + o.h.x + g + t.h.x - t.c.x, o.c.x - o.h.x - g - t.h.x - t.c.x] {
                for z in [0.0, 0.25] { let q = out(o.p, o.rot, v2(x, o.c.y - o.h.y - t.c.y + t.h.y + z)); spots.push((v3(q.x, o.p.y, q.y), o.rot)); }
            }
        }
        self.place(t, spots)
    }
    fn level(&self, i: usize, j: usize) -> f32 { let q = self.w.town.centre(i, j); self.w.floor_at(q.x, q.y, self.w.town.cell(i as i32, j as i32).y.max(0.0) + 0.3) }
    /// The open ground in some rows and columns of the plan, leaving out alleys: cells that belong to a block of at least two by two at one height.
    fn zone(&self, r: [usize; 4], ours: impl Fn(usize, usize) -> bool) -> Zone {
        const Q: [(i32, i32); 4] = [(0, 0), (1, 0), (0, 1), (1, 1)]; let t = &self.w.town;
        let block = |i: i32, j: i32| { let y = t.cell(i, j).y; Q.iter().any(|a| Q.iter().all(|b| { let c = t.cell(i + b.0 - a.0, j + b.1 - a.1); c.kind == Kind::Open && (c.y - y).abs() < 0.1 })) };
        let open: Vec<(usize, usize)> = (r[1]..=r[3]).flat_map(|j| (r[0]..=r[2]).map(move |i| (i, j))).filter(|&(i, j)| block(i as i32, j as i32) && ours(i, j)).collect(); let mut walls = Vec::new();
        for &(i, j) in &open { for d in 0..4 {
            // two looks at whatever is there tell which way it runs
            let (q, y) = (t.centre(i, j), self.level(i, j));
            let (u, s) = ([v2(0.0, -1.0), v2(1.0, 0.0), v2(0.0, 1.0), v2(-1.0, 0.0)][d], [v2(1.0, 0.0), v2(0.0, 1.0), v2(-1.0, 0.0), v2(0.0, -1.0)][d]);
            let look = |o: f32| { let a = v3(q.x + s.x * o, y + 0.4, q.y + s.y * o); let f = self.w.way_blocked(a, a + v3(u.x, 0.0, u.y) * 4.4); if f < 0.0 { 99.0 } else { f * 4.4 } };
            let (l, r) = (look(-0.6), look(0.6)); if l.max(r) > 4.4 || (l - r).abs() > 0.7 { continue; }
            let (m, n) = (q + u * (l + r) * 0.5, -(u * 1.2 - s * (r - l))); walls.push((v3(m.x, y, m.y), n.x.atan2(n.y)));
        } }
        let mid = open.iter().map(|c| t.centre(c.0, c.1)).sum::<Vec2>() / open.len().max(1) as f32; Zone { open, walls, mid }
    }
}
/// A piece of town to furnish: its cells, spots at the foot of walls with the way they face, and its middle.
struct Zone { open: Vec<(usize, usize)>, walls: Vec<(Vec3, f32)>, mid: Vec2 }
/// The market street, which the King needs for himself.
const MARKET: [usize; 4] = [35, 34, 50, 50];
fn within(r: [usize; 4], i: usize, j: usize) -> bool { (r[0]..=r[2]).contains(&i) && (r[1]..=r[3]).contains(&j) }
impl<'a> Walk<'_, 'a> {
    /// The alleys that get a barricade: level, with houses on both sides, and with a way round that is a detour but not a journey.
    fn barricades(&mut self, n: usize) {
        let t = &self.w.town; let id = |c: (i32, i32)| c.1 as usize * N + c.0 as usize;
        // how far one has to walk from one side of a cell to the other if it is shut
        let detour = |a: (i32, i32), b: (i32, i32), shut: (i32, i32)| -> usize {
            let (mut seen, mut edge) = (vec![false; N * N], vec![a]); seen[id(a)] = true; seen[id(shut)] = true;
            for d in 1..34 {
                let mut next = Vec::new();
                for (i, j) in edge { for s in D4 {
                    let c = (i + s.0, j + s.1); if c == b { return d; }
                    if t.cell(c.0, c.1).kind.walkable() && !seen[id(c)] { seen[id(c)] = true; next.push(c); }
                } }
                edge = next;
            }
            99
        };
        let mut all: Vec<(f32, usize, usize, usize)> = Vec::new();
        for j in 6..QUAY - 1 { for i in 1..N - 1 {
            let (a, b) = (i as i32, j as i32); let c = t.cell(a, b); if c.kind != Kind::Open || self.kept(t.centre(i, j), c.y) || within(MARKET, i, j) { continue; }
            for d in 0..2 {
                let (s, f) = (D4[d], D4[d + 1]); let on = |k: i32| { let e = t.cell(a + s.0 * k, b + s.1 * k); e.kind == Kind::Open && (e.y - c.y).abs() < 0.1 };
                if [1, -1].iter().any(|&k| !on(k) || t.cell(a + f.0 * k, b + f.1 * k).kind != Kind::House) { continue; }
                if (6..34).contains(&detour((a + s.0, b + s.1), (a - s.0, b - s.1), (a, b))) { all.push((self.rng.f(), i, j, d)); }
            }
        } }
        all.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut done: Vec<Vec2> = Vec::new();
        for (_, i, j, d) in all {
            if done.len() == n { break; } let (c, y) = (t.centre(i, j), t.cell(i as i32, j as i32).y); if done.iter().any(|p| p.distance(c) < 15.0) { continue; }
            let q = t.quad(i, j); let u = if d == 0 { q[1] + q[2] - q[0] - q[3] } else { q[2] + q[3] - q[0] - q[1] }.normalize(); let v = v2(-u.y, u.x);
            for shift in [0.0, 0.8, -0.8] {
                // from the middle to whatever stands at either side, and once more when it is clear which way the alley runs
                let q = c + v * shift;
                let ray = |u: Vec2, s: f32, e: f32, h: f32| {
                    let a = v3(q.x - u.y * e, y + h, q.y + u.x * e); let f = self.w.way_blocked(a, a + v3(u.x, 0.0, u.y) * s * 3.0); if f < 0.0 { 9.0 } else { f * 3.0 }
                };
                let look = |u: Vec2| [-1.0, 1.0].map(|s| [(-0.55, 0.3), (0.55, 0.3), (-0.55, 1.1), (0.55, 1.1), (0.0, 0.7)].map(|(e, h)| ray(u, s, e, h))); let [l, r] = look(u);
                let u = (u - v * ((r[1] - r[0] - l[1] + l[0]) / 2.2)).normalize();
                let ([l, r], v) = (look(u), v2(-u.y, u.x)); let least = |a: [f32; 5]| a.into_iter().fold(9.0, f32::min); let most = |a: [f32; 5]| a.into_iter().fold(0.0, f32::max);
                let (w, off) = (least(l) + least(r), (least(r) - least(l)) * 0.5); if most(l) + most(r) > w + 0.3 || !(1.8..3.7).contains(&w) { continue; }
                let p = q + u * off; if !self.w.clear(p.x, p.y, 0.45, y + 1.3, y + 3.3) || self.doors.iter().any(|&d| (d - p).dot(v).abs() < 1.15 && (d - p).dot(u).abs() < w) { continue; }
                let (a, b) = (ray(u, -1.0, 0.0, 3.6), ray(u, 1.0, 0.0, 3.6)); let banner = self.rng.chance(0.6) && a.min(b) > 0.9 && a.max(b) < 2.5;
                let mut b = self.bench(|k| { k.barricade(w); if banner { k.nest(at3((b - a) * 0.5 - off, 3.4, 0.0), |k| k.banner(a + b)); } }); (b.p, b.rot) = (v3(p.x, y, p.y), (-u.y).atan2(u.x));
                self.tris += b.b.k.m.i.len() / 3; self.things.push(b); done.push(c); break;
            }
        }
    }
    /// Put a thing as near to `q` as it goes, facing `look`.
    fn around(&mut self, q: Vec2, y: f32, look: Vec2, make: Make<'a>) -> bool {
        let t = self.bench(make); let mut spots: Vec<(f32, Vec3, f32)> = Vec::new();
        for i in 0..120 {
            let p = q + v2(self.rng.r(-3.4, 3.4), self.rng.r(-3.4, 3.4)); if y == SQUARE_Y && p.length() < 15.2 { continue; } let d = look - p; let a = d.x.atan2(d.y);
            spots.push((q.distance(p), v3(p.x, y, p.y), if i % 2 == 0 { a } else { (a / (PI / 2.0)).round() * PI / 2.0 }));
        }
        spots.sort_by(|a, b| a.0.total_cmp(&b.0)); self.place(t, spots.into_iter().map(|s| (s.1, s.2)))
    }
    /// What there is in this mission, the most important things first.
    fn furnish(&mut self, layout: &[(&str, u32)]) {
        let n = |word: &str| layout.iter().find(|l| l.0 == word).map_or(0, |l| l.1 as usize); let (t, all, mid) = (&self.w.town, |_, _| true, (PITCH[1] + PITCH[3]) / 2);
        let (square, lookout, market) = (self.zone(SQUARE, all), self.zone(LOOKOUT, all), self.zone(MARKET, all));
        let (west, east) = (self.zone([11, QUAY, 27, 58], all), self.zone([32, QUAY, 48, 58], all));
        let (north, south) = (self.zone([PITCH[0], PITCH[1], PITCH[2], mid - 2], all), self.zone([PITCH[0], mid + 2, PITCH[2], PITCH[3]], all));
        let yards = self.zone([1, 6, 57, QUAY - 2], |i, j| ![SQUARE, PITCH, LOOKOUT, MARKET].iter().any(|&r| within(r, i, j)));
        self.barricades(5 + (1 + n("walls")) / 3);
        // the King takes the best places: corners of the square, one end of the pitch, and the lookout
        let mut corners = [v2(-11.8, -11.8), v2(11.8, -11.8), v2(11.8, 11.8), v2(-11.8, 11.8)]; self.shuffle(&mut corners); let mut left = 1 + n("statues").div_ceil(2);
        for c in corners { if left > 0 && self.around(c, SQUARE_Y, Vec2::ZERO, Bench::king) { left -= 1; } }
        let (goal, view, aside) = (t.centre(9, if self.rng.chance(0.5) { 20 } else { 27 }), t.centre(32, 3), self.rng.r(-8.0, 8.0));
        self.around(goal, t.cell(9, 20).y, t.centre(9, 24), Bench::king); self.around(view + v2(aside, 0.0), t.cell(32, 3).y, view + v2(0.0, 40.0), Bench::king);
        // a bit of everything sweet, and more of what the mission is known for
        let mut sweets: Vec<Make> = vec![Bench::gumdrops, Bench::mallows, Bench::lollies, Bench::kegs, Bench::great_jar, Bench::allsorts, Bench::rings, Bench::wrappers, Bench::cornet,
            Bench::chocolate, Bench::allsorts, Bench::mallows, Bench::wrappers];
        self.shuffle(&mut sweets);
        for (word, make) in [("drops", Bench::gumdrops as Make), ("pops", Bench::lollies), ("mallows", Bench::mallows)] {
            for i in 0..n(word).div_ceil(2) { sweets.insert((i * 2).min(sweets.len()), make); }
        }
        // and what one finds in any street, more crates if it is about crates
        let mut plain: Vec<Make> = vec![Bench::a_pile, Bench::drums, Bench::low_sacks, Bench::drains, Bench::a_tower, Bench::bricks, Bench::a_car, Bench::low_sacks, Bench::a_pile, Bench::sand];
        self.shuffle(&mut plain);
        for i in 0..n("crates") / 2 { plain.insert((i * 2).min(plain.len()), if i % 2 == 0 { Bench::a_tower } else { Bench::a_pile }); }
        let (mut sweets, mut plain) = (sweets.into_iter(), plain.into_iter().cycle());
        // the square and the market street: somebody is always selling something
        self.put(&square, true, Bench::stall); self.beside(Bench::a_pile); self.put(&square, true, Bench::a_car); self.put(&square, false, Bench::hangout); self.put(&square, true, Bench::speakers);
        for wall in [true, false, true] { if let Some(m) = sweets.next() { self.put(&square, wall, m); } }
        self.put(&market, true, Bench::stall); self.put(&market, true, Bench::a_car); self.put(&market, true, Bench::a_pile); self.put(&market, true, Bench::speakers);
        // the quay: something sweet on either side of the way in, fishermen in the west, the market in the east
        let mut gate: [Make; 5] = [Bench::gumdrops, Bench::lollies, Bench::kegs, Bench::great_jar, Bench::mallows]; self.shuffle(&mut gate);
        for (x, make) in [-8.6, 8.6].into_iter().zip(gate) { self.around(v2(x, 71.0), 0.0, v2(0.0, SPAWN.1), make); }
        self.put(&east, true, Bench::stall); self.beside(Bench::a_shop); self.put(&west, true, Bench::a_van); self.put(&west, false, Bench::boat); self.beside(Bench::nets);
        self.put(&east, true, Bench::a_pickup); self.beside(Bench::a_tower); self.put(&west, true, Bench::catch); self.put(&east, true, Bench::stall);
        self.put(&lookout, false, Bench::checkpoint); self.put(&lookout, false, Bench::worklight); self.put(&yards, true, Bench::bricks); self.beside(Bench::mixer);
        // then round and round with whatever is left on the cart: first out in the open, then along the walls
        let round = [(&north, 2), (&south, 2), (&lookout, 2), (&yards, 0), (&yards, 1), (&square, 1), (&west, 1), (&east, 1)];
        for r in 0..9 { for (z, open) in round.into_iter().take(if r < 5 { 8 } else { 5 }) {
            let m = if self.rng.chance(0.55) { sweets.next().or_else(|| plain.next()) } else { plain.next() }; if let Some(m) = m { self.put(z, r >= open, m); }
        } }
    }
}

/// Walk to the middle of every cell, and send the King round his streets: where they can get to, and where they cannot.
fn walked(w: &World, nav: &Nav, parade: &Parade) -> (Vec<Vec3>, Vec<Vec3>) {
    let (mut fine, mut lost) = (Vec::new(), Vec::new());
    for j in 0..N { for i in 0..N {
        let c = w.town.cell(i as i32, j as i32); let q = w.town.centre(i, j); if !c.kind.walkable() || q.x.abs().max(q.y.abs()) < 4.0 { continue; }
        let p = v3(q.x, w.floor_at(q.x, q.y, c.y + 1.2), q.y);
        let king = if parade.free[Parade::at(q.x, q.y)] {
            nav.spot(v3(q.x, c.y.max(0.0), q.y), true).filter(|&n| nav.pos(n).y < c.y.max(0.0) + 0.5).map(|n| nav.dist(n, true).is_some())
        } else { None };
        if king == Some(false) || !nav.spot(p, false).is_some_and(|n| nav.dist(n, false).is_some()) { lost.push(p); } else { fine.push(p); }
    } }
    (fine, lost)
}

/// `w` already holds the town and everything else that never changes; add solids, lamps and statues to it, and shapes to `k` and `dk`.
pub fn build(w: &mut World, at: &Atlas, seed: u32, layout: &[(&str, u32)], k: &mut Kit, dk: &mut Kit) {
    let mut doors = Vec::new();
    for f in w.town.fronts.iter().filter(|f| f.street) { for d in &f.doors {
        if !matches!(d.kind, Op::Window | Op::Shop) && d.y0 < f.ground(d.x0) + 0.8 { let p = f.at((d.x0 + d.x1) * 0.5, 0.0, 0.5); doors.push(v2(p.x, p.z)); }
    } }
    let streets = STREETS.get_or_init(|| Parade::new(w)); let mut walk = Walk { w, at, rng: Rng(seed.wrapping_mul(0x9e3779b9)), things: Vec::new(), doors, tris: 0, king: streets.clone() };
    walk.furnish(layout); let mut things = walk.things; let bare = w.solids.len();
    // walk it all once; whatever turns out to be in somebody's way goes back on the cart
    for reach in [3.0, 6.0, 12.0, 1e3] {
        w.solids.truncate(bare); for t in &things { w.solids.extend(t.solids()); } w.regrid(); let mut nav = Nav::build(w); nav.seek_now(v3(SPAWN.0, 0.0, SPAWN.1), true);
        let (fine, lost) = walked(w, &nav, streets);
        if lost.is_empty() { break; }
        things.retain(|t| { let near = |l: &[Vec3]| l.iter().any(|p| p.distance(t.p) < reach + t.h.max_element()); !near(&lost) || !near(&fine) });
    }
    w.solids.truncate(bare); for t in &things { w.solids.extend(t.solids()); } // the last round may have taken something away
    for t in things {
        let xf = Mat4::from_translation(t.p) * ry(t.rot); k.m.append(&t.b.k.m, xf); dk.m.append(&t.b.dk.m, xf);
        w.lamps.extend(t.b.lamps.iter().map(|l| Lamp { pos: xf.transform_point3(l.pos), ..*l }));
        w.statues.extend(t.b.statues.iter().map(|s| Statue { pos: xf.transform_point3(s.pos), yaw: s.yaw + t.rot, ..*s }));
    }
}
