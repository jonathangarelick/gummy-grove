//! The world: collision, lighting palettes, the town and what surrounds it, and each mission's street furniture.
use crate::house::*;
use crate::mesh::{Kit, Mesh};
use crate::nav::Nav;
use crate::tex::{Atlas, SPRAY};
use crate::town::Town;
use crate::{arena, backdrop, dress, yards};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::f32::consts::PI;

pub const ARENA_R: f32 = 90.0;
/// Ground level of the square in the middle of town.
pub const SQUARE_Y: f32 = 12.0;
/// The stepped rooftops in the middle of the square: (half-size, height above the square).
pub const CAKE: [(f32, f32); 3] = [(6.5, 1.3), (4.2, 2.6), (2.2, 3.9)];
pub const WATER_Y: f32 = -0.4;
pub const SEABED: f32 = -5.2;
pub const SPAWN: (f32, f32) = (0.0, ARENA_R - 9.0);
pub const BAY: f32 = 0.72; // half-angle of the waterfront, centred on +Z
/// Anything this much above your feet or less, you simply walk up.
pub const STEP: f32 = 0.46;

/// mulberry32, so every mission's layout is the same each time.
pub struct Rng(pub u32);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let a = self.0;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64 / 4294967296.0) as f32
    }
    pub fn r(&mut self, a: f32, b: f32) -> f32 { a + self.f() * (b - a) }
    pub fn chance(&mut self, p: f32) -> bool { self.f() < p }
    pub fn pick<T: Copy>(&mut self, a: &[T]) -> T { a[((self.f() * a.len() as f32) as usize).min(a.len() - 1)] }
    pub fn sign(&mut self) -> f32 { if self.f() < 0.5 { -1.0 } else { 1.0 } }
    pub fn below(&mut self, n: usize) -> usize { ((self.f() * n as f32) as usize).min(n.saturating_sub(1)) }
}

pub fn lin(hex: u32) -> Vec3 {
    let f = |c: u32| ((c & 255) as f32 / 255.0).powf(2.2);
    Vec3::new(f(hex >> 16), f(hex >> 8), f(hex))
}
/// The light at one time of day.
#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub top: Vec3, pub mid: Vec3, pub far: Vec3, pub bot: Vec3, // the sky overhead, at the horizon toward the sun, at the horizon away from it, and below
    pub shade: Vec3, pub clouds: f32, pub haze: f32,            // the dark side of the clouds, how many there are, and how thick the air is
    pub sun_color: Vec3, pub sun_i: f32, pub sun_dir: Vec3, pub sun_size: f32, pub glow: f32, // the moon, after dark
    pub fill: f32, pub exposure: f32, pub night: f32, pub bloom: f32, pub water: Vec3, pub uw: Vec3, // `fill`: how much kinder than nature to be to the shade
    pub cool: Vec3, pub warm: Vec3, pub sat: f32,               // the grade: a tint for shadows, one for highlights, and how colourful it all is
}
pub fn palette(name: &str) -> Palette {
    let d = |x: f32, y: f32, z: f32| Vec3::new(x, y, z).normalize(); let v = Vec3::new;
    match name {
        "sunset" => Palette {
            top: lin(0x3a5aa6), mid: lin(0xffab68), far: lin(0xb996c0), bot: lin(0x7d6a68), shade: lin(0x716698), clouds: 0.5, haze: 0.0022,
            sun_color: v(1.0, 0.58, 0.28), sun_i: 7.6, sun_dir: d(-62.0, 30.0, 48.0), sun_size: 0.03, glow: 0.5,
            fill: 1.5, exposure: 1.25, night: 0.45, bloom: 0.5, water: lin(0x2f5058), uw: lin(0x3a4a4a), cool: v(0.93, 0.97, 1.12), warm: v(1.05, 1.0, 0.93), sat: 1.0,
        },
        "overcast" => Palette {
            top: lin(0x8a98a8), mid: lin(0xc9cfd2), far: lin(0xb4bcc4), bot: lin(0x8a8f92), shade: lin(0x909ca8), clouds: 0.95, haze: 0.0042,
            sun_color: v(1.0, 0.95, 0.85), sun_i: 2.5, sun_dir: d(-30.0, 80.0, 40.0), sun_size: 0.14, glow: 0.2,
            fill: 1.2, exposure: 1.1, night: 0.3, bloom: 0.35, water: lin(0x35545a), uw: lin(0x2c4444), cool: v(0.95, 1.0, 1.06), warm: v(1.04, 1.0, 0.94), sat: 1.16,
        },
        "night" => Palette {
            top: lin(0x101f48), mid: lin(0x44598c), far: lin(0x2c3e6c), bot: lin(0x181f34), shade: lin(0x232f50), clouds: 0.35, haze: 0.0035,
            sun_color: v(0.6, 0.74, 1.0), sun_i: 0.85, sun_dir: d(-42.0, 52.0, -68.0), sun_size: 0.03, glow: 0.32,
            fill: 1.2, exposure: 1.75, night: 1.0, bloom: 0.8, water: lin(0x0e2a38), uw: lin(0x061418), cool: v(0.9, 0.98, 1.14), warm: v(1.04, 1.0, 0.94), sat: 1.0,
        },
        _ => Palette {
            top: lin(0x2f74cf), mid: lin(0xcfe0ec), far: lin(0xa9cbe8), bot: lin(0x8f9aa0), shade: lin(0x9db4cc), clouds: 0.42, haze: 0.001,
            sun_color: v(1.0, 0.9, 0.72), sun_i: 6.6, sun_dir: d(42.0, 56.0, 38.0), sun_size: 0.02, glow: 0.35,
            fill: 1.15, exposure: 1.0, night: 0.0, bloom: 0.28, water: lin(0x1f6a70), uw: lin(0x1c5a5e), cool: v(0.96, 1.0, 1.06), warm: v(1.02, 1.0, 0.97), sat: 1.0,
        },
    }
}

// ───────────────────────── collision ─────────────────────────
/// Something solid: a disc or a convex four-sided footprint, between two heights. The top may slope (that is how stairs are walked).
#[derive(Clone, Copy, Debug)]
pub struct Solid {
    pub x: f32, pub z: f32, pub r: f32,       // centre and reach
    pub p: Quad, pub n: Quad,                 // corners, and the outward normal of each side
    pub round: bool,
    pub y0: f32, pub y1: f32, pub rise: f32,  // underside, top along side 0, and how much higher the top is along side 2
    pub top: bool,                            // you can stand and climb on it
    pub open: bool,                           // a railing: it stops you, but not a look or a jellybean
}
impl Solid {
    pub fn disc(x: f32, z: f32, r: f32, y0: f32, y1: f32, top: bool) -> Solid { Solid { x, z, r, p: [Vec2::ZERO; 4], n: [Vec2::ZERO; 4], round: true, y0, y1, rise: 0.0, top, open: false } }
    pub fn quad(p: Quad, y0: f32, y1: f32, rise: f32, top: bool) -> Solid {
        let c = middle(&p);
        Solid { x: c.x, z: c.y, r: p.iter().map(|q| q.distance(c)).fold(0.0, f32::max), p, n: std::array::from_fn(|k| { let d = (p[(k + 1) % 4] - p[k]).normalize_or_zero(); v2(d.y, -d.x) }), round: false, y0, y1, rise, top, open: false }
    }
    /// A box turned by `rot`, the same way as `Mat4::from_rotation_y`.
    pub fn boxy(x: f32, z: f32, hx: f32, hz: f32, rot: f32, y0: f32, y1: f32, top: bool) -> Solid {
        let (s, c) = rot.sin_cos();
        Solid::quad([(-hx, -hz), (hx, -hz), (hx, hz), (-hx, hz)].map(|(a, b)| v2(x + a * c + b * s, z - a * s + b * c)), y0, y1, 0.0, top)
    }
    pub fn holds(&self, q: Vec2) -> bool {
        if self.round { return q.distance_squared(v2(self.x, self.z)) < self.r * self.r; }
        (0..4).all(|k| self.n[k].dot(q - self.p[k]) <= 0.003)
    }
    /// Height of the top at a point (beyond the edges it stays level with the nearest end).
    pub fn top_at(&self, q: Vec2) -> f32 {
        if self.rise == 0.0 { return self.y1; }
        let (a, b) = (-self.n[0].dot(q - self.p[0]), -self.n[2].dot(q - self.p[2]));
        let w = a + b; self.y1 + self.rise * if w.abs() < 1e-4 { 0.5 } else { (a / w).clamp(0.0, 1.0) }
    }
    pub fn high(&self) -> f32 { self.y1 + self.rise.max(0.0) }
    /// Where a circle of radius `rad` at `q` has to move to stop touching this footprint.
    fn push(&self, q: Vec2, rad: f32) -> Option<Vec2> {
        if self.round {
            let (d, min) = (q - v2(self.x, self.z), self.r + rad); let d2 = d.length_squared();
            return (d2 < min * min).then(|| v2(self.x, self.z) + d / d2.sqrt().max(1e-4) * min);
        }
        let (mut best, mut at) = (f32::MIN, 0);
        for k in 0..4 { let s = self.n[k].dot(q - self.p[k]); if s >= rad { return None; } if s > best { best = s; at = k; } }
        if best <= 0.0 { return Some(q + self.n[at] * (rad - best)); }
        let (a, b) = (self.p[at], self.p[(at + 1) % 4]); let ab = b - a; let t = (q - a).dot(ab) / ab.length_squared().max(1e-9);
        if (0.0..=1.0).contains(&t) { return Some(q + self.n[at] * (rad - best)); }
        let c = if t < 0.0 { a } else { b }; let d = q - c; let l = d.length();
        // round the corner, unless the neighbouring side is the nearer one after all
        let other = if t < 0.0 { (at + 3) % 4 } else { (at + 1) % 4 }; let so = self.n[other].dot(q - self.p[other]);
        if so <= 0.0 { return Some(q + self.n[at] * (rad - best)); }
        (l < rad).then(|| c + d / l.max(1e-4) * rad)
    }
    /// The part of the line a + d·t (0..1) that runs through this solid begins at the returned t.
    fn enter(&self, a: Vec3, d: Vec3) -> Option<f32> {
        let (mut te, mut tx) = (0.0f32, 1.0f32); let (o, v) = (v2(a.x, a.z), v2(d.x, d.z));
        if self.round {
            let f = o - v2(self.x, self.z); let (qa, qb, qc) = (v.length_squared(), f.dot(v), f.length_squared() - self.r * self.r);
            if qa < 1e-9 { if qc > 0.0 { return None; } } else { let disc = qb * qb - qa * qc; if disc < 0.0 { return None; } let s = disc.sqrt(); te = te.max((-qb - s) / qa); tx = tx.min((-qb + s) / qa); }
        } else {
            for k in 0..4 { let (num, den) = (-self.n[k].dot(o - self.p[k]), self.n[k].dot(v)); if den.abs() < 1e-9 { if num < 0.0 { return None; } } else if den < 0.0 { te = te.max(num / den); } else { tx = tx.min(num / den); } }
        }
        if te > tx { return None; }
        let (p0, p1) = (a + d * te, a + d * tx);
        let over = |p: Vec3| p.y - self.top_at(v2(p.x, p.z)); let (o0, o1) = (over(p0), over(p1)); let (u0, u1) = (self.y0 - p0.y, self.y0 - p1.y);
        if o0 <= 0.0 && u0 <= 0.0 { return Some(te); }
        if o0 > 0.0 { return (o1 < 0.0).then(|| te + (tx - te) * o0 / (o0 - o1)); }
        (u1 < 0.0).then(|| te + (tx - te) * u0 / (u0 - u1))
    }
}
/// Which solids reach into each three-metre square of the map.
#[derive(Default)]
struct Grid { start: Vec<u32>, item: Vec<u16> }
const GN: i32 = 64;
const GS: f32 = 3.0;
fn gi(v: f32) -> i32 { ((v / GS).floor() as i32 + GN / 2).clamp(0, GN - 1) }
impl Grid {
    fn build(s: &[Solid]) -> Grid {
        let span = |c: &Solid| if c.round { (gi(c.x - c.r), gi(c.x + c.r), gi(c.z - c.r), gi(c.z + c.r)) } else {
            let f = |g: fn(f32, f32) -> f32, y: bool| c.p.iter().map(|p| if y { p.y } else { p.x }).reduce(g).unwrap();
            (gi(f(f32::min, false) - 0.01), gi(f(f32::max, false) + 0.01), gi(f(f32::min, true) - 0.01), gi(f(f32::max, true) + 0.01)) };
        let mut start = vec![0u32; (GN * GN + 1) as usize];
        for c in s { let (x0, x1, z0, z1) = span(c); for z in z0..=z1 { for x in x0..=x1 { start[(z * GN + x + 1) as usize] += 1; } } }
        for i in 1..start.len() { start[i] += start[i - 1]; }
        let (mut at, mut item) = (start.clone(), vec![0u16; *start.last().unwrap() as usize]);
        for (i, c) in s.iter().enumerate() { let (x0, x1, z0, z1) = span(c); for z in z0..=z1 { for x in x0..=x1 { let k = (z * GN + x) as usize; item[at[k] as usize] = i as u16; at[k] += 1; } } }
        Grid { start, item }
    }
    fn cell(&self, x: i32, z: i32) -> &[u16] { let k = (z * GN + x) as usize; &self.item[self.start[k] as usize..self.start[k + 1] as usize] }
}

/// A light bulb. `day` ones hang indoors and in passages and are always on; the rest come on at dusk.
#[derive(Clone, Copy)]
pub struct Lamp { pub pos: Vec3, pub color: Vec3, pub day: bool }
impl Lamp {
    pub const WARM: Vec3 = Vec3::new(6.5, 4.42, 2.34);
    pub fn new(pos: Vec3) -> Lamp { Lamp { pos, color: Lamp::WARM, day: false } }
    /// Position, reach and colour as the renderer wants them, or nothing if it is off.
    pub fn light(&self, night: f32) -> Option<[Vec4; 2]> { let on = if self.day { 0.7 - 0.35 * night } else if night > 0.25 { night } else { return None }; Some([self.pos.extend(if self.day { 9.0 } else { 13.0 }), (self.color * on * if self.day { 12.0 } else { 1.5 }).extend(0.0)]) }
}
#[derive(Clone, Copy)]
pub struct Statue { pub pos: Vec3, pub scale: f32, pub yaw: f32, pub color: u32, pub pose: u8, pub crown: bool }

pub struct World {
    pub town: Town, pub nav: Nav,
    pub static_mesh: Mesh, pub static_decals: Mesh, pub arena_mesh: Mesh, pub arena_decals: Mesh,
    pub solids: Vec<Solid>, fixed: usize, grid: Grid, pub last_hit: Option<usize>,
    pub lamps: Vec<Lamp>, static_lamps: Vec<Lamp>, pub statues: Vec<Statue>, static_statues: Vec<Statue>,
}

impl World {
    /// Push a body of radius `rad` and height `tall` out of everything it is standing in. Remembers what it bumped into.
    pub fn push_out(&mut self, p: &mut Vec3, rad: f32, feet: f32, tall: f32) {
        self.last_hit = None;
        for _ in 0..2 {
            let mut hit = false;
            for z in gi(p.z - rad)..=gi(p.z + rad) { for x in gi(p.x - rad)..=gi(p.x + rad) { for &i in self.grid.cell(x, z) {
                let c = &self.solids[i as usize];
                if feet + tall <= c.y0 || feet >= c.high() - STEP { continue; }
                let q = v2(p.x, p.z);
                if c.rise != 0.0 && feet >= c.top_at(q) - STEP { continue; }
                if let Some(n) = c.push(q, rad) { p.x = n.x; p.z = n.y; hit = true; if self.last_hit.map_or(true, |h| !self.solids[h].top) { self.last_hit = Some(i as usize); } }
            } } }
            if !hit { break; }
        }
    }
    /// The highest thing at (x, z) that someone with their feet at `feet` stands on or can step up to.
    pub fn floor_at(&self, x: f32, z: f32, feet: f32) -> f32 {
        let (q, mut f) = (v2(x, z), SEABED);
        for &i in self.grid.cell(gi(x), gi(z)) { let c = &self.solids[i as usize]; if !c.top && c.r < 0.3 || c.high() <= f || feet < c.y1.min(c.y1 + c.rise) - STEP { continue; } if c.holds(q) { let t = c.top_at(q); if t > f && feet >= t - STEP { f = t; } } }
        f
    }
    /// The lowest thing overhead at (x, z) for a body whose feet are at `feet`.
    pub fn ceil_at(&self, x: f32, z: f32, feet: f32) -> f32 {
        let (q, mut f) = (v2(x, z), f32::MAX);
        for &i in self.grid.cell(gi(x), gi(z)) { let c = &self.solids[i as usize]; if c.y0 > feet + 1.0 && c.y0 < f && c.holds(q) { f = c.y0; } }
        f
    }
    /// Every level one could stand on at (x, z), lowest first, with room for a walking bear above it.
    pub fn floors(&self, x: f32, z: f32, rad: f32, tall: f32, out: &mut Vec<f32>) {
        out.clear(); let q = v2(x, z); let here = self.grid.cell(gi(x), gi(z));
        for &i in here { let c = &self.solids[i as usize]; if c.top && c.high() > -1.0 && c.holds(q) { out.push(c.top_at(q)); } }
        out.retain(|&y| !here.iter().any(|&i| { let c = &self.solids[i as usize]; c.y0 < y - 0.01 && c.high() > y + 0.01 && c.holds(q) && c.top_at(q) > y + 0.01 })); // buried in something else
        out.sort_by(|a, b| a.total_cmp(b)); out.dedup();
        out.retain(|&y| self.clear(x, z, rad, y + STEP + 0.05, y + tall));
    }
    /// Is there room for a body of radius `rad` between two heights?
    pub fn clear(&self, x: f32, z: f32, rad: f32, y0: f32, y1: f32) -> bool {
        let q = v2(x, z);
        for gz in gi(z - rad)..=gi(z + rad) { for gx in gi(x - rad)..=gi(x + rad) { for &i in self.grid.cell(gx, gz) { let c = &self.solids[i as usize]; if y1 > c.y0 && y0 < c.high() && y0 < c.top_at(q) && c.push(q, rad).is_some() { return false; } } } }
        true
    }
    /// First point (0..1) where the segment a→b enters something solid, or -1. Bullets and line of sight.
    pub fn seg_blocked(&self, a: Vec3, b: Vec3) -> f32 { self.first(a, b, true) }
    /// The same for somebody walking, whom chairs and railings stop as well.
    pub fn way_blocked(&self, a: Vec3, b: Vec3) -> f32 { self.first(a, b, false) }
    fn first(&self, a: Vec3, b: Vec3, gaps: bool) -> f32 {
        let d = b - a; let (mut best, mut t0) = (f32::MAX, 0.0f32);
        let cell = |v: f32| (v / GS).floor() as i32 + GN / 2; let (mut x, mut z) = (cell(a.x), cell(a.z)); let (ex, ez) = (cell(b.x), cell(b.z));
        let (sx, sz) = (if d.x > 0.0 { 1 } else { -1 }, if d.z > 0.0 { 1 } else { -1 });
        let edge = |i: i32, s: i32| ((i - GN / 2) as f32 + if s > 0 { 1.0 } else { 0.0 }) * GS;
        for _ in 0..400 {
            let tx = if d.x.abs() < 1e-9 { f32::MAX } else { (edge(x, sx) - a.x) / d.x }; let tz = if d.z.abs() < 1e-9 { f32::MAX } else { (edge(z, sz) - a.z) / d.z };
            let t1 = tx.min(tz).min(1.0);
            if (0..GN).contains(&x) && (0..GN).contains(&z) { for &i in self.grid.cell(x, z) { let c = &self.solids[i as usize]; if gaps && c.open { continue; } if let Some(t) = c.enter(a, d) { if t < best { best = t; } } } }
            if best <= t1 + 1e-6 || (x == ex && z == ez) || t1 >= 1.0 { break; }
            t0 = t0.max(t1); if tx < tz { x += sx; } else { z += sz; }
        }
        if best <= 1.0 { best } else { -1.0 }
    }

    pub fn new(at: &Atlas) -> World {
        let town = Town::new();
        let mut w = World { nav: Nav::default(), static_mesh: Mesh::default(), static_decals: Mesh::default(), arena_mesh: Mesh::default(), arena_decals: Mesh::default(), solids: Vec::new(), fixed: 0, grid: Grid::default(), last_hit: None, lamps: Vec::new(), static_lamps: Vec::new(), statues: Vec::new(), static_statues: Vec::new(), town };
        w.build_static(at); // furnished by whoever starts a run or shows the menu
        w
    }

    /// Everything that is the same in every mission.
    fn build_static(&mut self, at: &Atlas) {
        let (mut k, mut dk) = (Kit::new(), Kit::new());
        self.town.build(&mut k, &mut self.solids, &mut self.static_lamps);
        k.origin(); dk.origin();
        self.cake(at, &mut k, &mut dk);
        yards::build(&mut self.town, at, &mut k, &mut dk, &mut self.solids, &mut self.static_lamps);
        k.origin(); dk.origin();
        dress::build(&mut self.town, at, &mut k, &mut dk, &mut self.solids, &mut self.static_lamps);
        k.origin(); dk.origin();
        backdrop::build(&self.town, at, &mut k, &mut dk, &mut self.solids, &mut self.static_lamps, &mut self.static_statues);
        self.fixed = self.solids.len();
        self.static_mesh = k.m; self.static_decals = dk.m;
    }
    /// The middle of the square: a half-built house you can climb, floor by floor.
    fn cake(&mut self, at: &Atlas, k: &mut Kit, dk: &mut Kit) {
        let (mut rng, mut cans, mut y0, sy) = (Rng(90210), Rng(77), 0.0, SQUARE_Y);
        for (i, &(half, h)) in CAKE.iter().enumerate() {
            let s = half * 2.0;
            let m = if i == 1 { paint(0x2f9c95) } else { BRICK };
            k.bx(m, s, h - y0 - 0.16, s, 0.0, sy + (h + y0 - 0.16) / 2.0, 0.0).bx(SLAB, s + 0.3, 0.16, s + 0.3, 0.0, sy + h - 0.08, 0.0);
            for side in 0..4 { // the dancing bears go all the way round, and the bricks below them belong to whoever has a spray can
                let old = dk.push(Mat4::from_rotation_y(side as f32 * PI * 0.5)); let (high, z) = (h - y0 - 0.16, half + 0.012); let mut x = -half + cans.r(0.3, 1.1);
                if i == 1 { decal(dk, at.frieze, 0.0, sy + y0 + high * 0.5, z, s * 0.96, high * 0.96, 0xffffff, 1.0, 0.0, 0.85); }
                if i == 0 { decal(dk, at.stains[1], 0.0, sy + 0.22, z - 0.005, s, 0.5, 0x3a2c20, 0.55, 0.0, 0.9); }
                while i == 0 && x < half - 1.2 {
                    let room = half - 0.2 - x; let r = cans.pick(&at.tags); let w = (cans.r(0.5, 0.68) * r.aspect).min(room);
                    if cans.chance(0.6) { decal(dk, r, x + w * 0.5, sy + cans.r(0.5, 0.66), z, w, w / r.aspect, cans.pick(&SPRAY), 0.94, cans.r(-0.04, 0.04), 0.9); x += w + cans.r(0.2, 0.9); continue; }
                    for _ in 0..(1 + cans.below(3)).min((room / 0.5) as usize) { let y = sy + 0.62 + cans.r(-0.03, 0.03); decal(dk, cans.pick(&at.posters), x + 0.25, y, z, 0.43, 0.645, 0xffffff, 0.96, cans.r(-0.05, 0.05), 0.9); x += 0.47; } x += cans.r(0.4, 1.3);
                }
                dk.pop(old);
            }
            for sx in [-1.0, 1.0] { for sz in [-1.0, 1.0] { let (px, pz) = (sx * (half - 0.25), sz * (half - 0.25)); k.cyl(RUST, 0.035, 0.035, v3(px, sy + h, pz), v3(px + rng.r(-0.1, 0.1), sy + h + rng.r(0.7, 1.4), pz), 5, false); } }
            self.solids.push(Solid::boxy(0.0, 0.0, half, half, 0.0, sy + y0 - 1.0, sy + h, true));
            y0 = h;
        }
        for i in 0..3 {
            let f = i as f32;
            for (x, z, hx, hz, h, base) in [(0.0, 6.8 + (2.0 - f) * 0.6, 1.6, 0.3, 0.325 * (f + 1.0), 0.0), (-(4.5 + (2.0 - f) * 0.6), 0.0, 0.3, 1.4, 1.3 + 0.325 * (f + 1.0), 1.3), (2.5 + (2.0 - f) * 0.6, 0.0, 0.3, 1.1, 2.6 + 0.325 * (f + 1.0), 2.6)] {
                k.bx(SLAB, hx * 2.0, h - base, hz * 2.0, x, sy + (h + base) / 2.0, z); self.solids.push(Solid::boxy(x, z, hx, hz, 0.0, sy + base - 0.1, sy + h, true));
            }
        }
        k.bx(CONC, 1.6, 0.4, 1.6, 0.0, sy + 4.1, 0.0); tank(k, 0.0, sy + 4.3, 0.0, 0.8, 1.2);
        self.solids.push(Solid::disc(0.0, 0.0, 0.9, sy + 3.5, sy + 5.8, false));
        self.static_lamps.push(Lamp::new(v3(0.0, sy + 6.6, 0.0)));
    }

    /// Take note of solids that were added by hand.
    pub fn regrid(&mut self) { self.grid = Grid::build(&self.solids); }
    /// Street furniture for one mission, from a seed.
    pub fn build_arena(&mut self, at: &Atlas, seed: u32, layout: &[(&str, u32)]) {
        self.solids.truncate(self.fixed);
        self.lamps = self.static_lamps.clone(); self.statues = self.static_statues.clone();
        self.grid = Grid::build(&self.solids);
        let (mut k, mut dk) = (Kit::new(), Kit::new());
        arena::build(self, at, seed, layout, &mut k, &mut dk);
        self.arena_mesh = k.m; self.arena_decals = dk.m;
        self.grid = Grid::build(&self.solids);
        self.nav = Nav::build(self);
    }
}
