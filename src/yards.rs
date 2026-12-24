//! Rooftops, yards, gardens and the rooms you can run through: where people live when they are not in the alley.
use crate::house::*;
use crate::mesh::{mat, Kit, Mat, Vertex};
use crate::tex::*;
use crate::town::{Front, Kind, Town, D4, N, PITCH};
use crate::world::{Lamp, Rng, Solid};
use glam::{Mat4, Vec2, Vec3};
use std::collections::HashSet;
use std::f32::consts::{PI, TAU};

/// Sweet colours: strawberry, orange, lemon, mint, blueberry, grape, bubble gum, cream.
const SWEET: [u32; 8] = [0xe5485d, 0xf58c3f, 0xf6cd45, 0x7dcfa6, 0x4c9fdd, 0x9673cf, 0xf08ab6, 0xf3e8d2];
const TUB: Mat = mat(L_FLAT, 0x1d66c9, 0.42, 0.0);
const EMBER: Mat = mat(L_FLAT, 0xff5a1c, 0.8, 0.0).glow(0.35);
const SACK: Mat = mat(L_FABRIC, 0xcfc3a6, 0.0, 0.0);
/// The breeze off the bay: washing, bunting and kites all lean the same way.
const BREEZE: Vec3 = Vec3::new(0.42, 0.0, -0.3);
fn plastic(hex: u32) -> Mat { mat(L_FLAT, hex, 0.42, 0.0) }

// ───────────────────────── shapes ─────────────────────────
/// A box standing at height `y`, without an underside.
fn on(k: &mut Kit, m: Mat, w: f32, h: f32, d: f32, x: f32, y: f32, z: f32) {
    let p = |a: f32, b: f32, c: f32| v3(x + w * a, y + h * b, z + d * c); let (l, r) = (-0.5, 0.5);
    for (a, b) in [((l, r), (r, r)), ((r, r), (r, l)), ((r, l), (l, l)), ((l, l), (l, r))] { k.quad(m, p(a.0, 0.0, a.1), p(b.0, 0.0, b.1), p(b.0, 1.0, b.1), p(a.0, 1.0, a.1)); }
    k.quad(m, p(l, 1.0, r), p(r, 1.0, r), p(r, 1.0, l), p(l, 1.0, l));
}
/// A square-cut piece of wood or metal from `a` to `b`, `w` wide and `h` thick.
fn beam(k: &mut Kit, m: Mat, a: Vec3, b: Vec3, w: f32, h: f32) {
    let l = a.distance(b).max(1e-4); let d = (b - a) / l; let s = if d.y.abs() > 0.99 { Vec3::Z } else { d.cross(Vec3::Y).normalize() }; let u = s.cross(d);
    k.boxm(m, v3(l, h, w), Mat4::from_cols(d.extend(0.0), u.extend(0.0), d.cross(u).extend(0.0), ((a + b) * 0.5).extend(1.0)));
}
fn rod(k: &mut Kit, m: Mat, r: f32, a: Vec3, b: Vec3) { k.cyl(m, r, r, a, b, 5, false); }
/// A body of revolution standing at `c`: bands between (radius, height) points from the bottom up, round the middle and crisp where they meet.
fn turn(k: &mut Kit, m: Mat, c: Vec3, pts: &[(f32, f32)], seg: u32) { sweep(k, m, c, pts, seg, 0.0, TAU) }
/// The part of one between two angles.
fn sweep(k: &mut Kit, m: Mat, c: Vec3, pts: &[(f32, f32)], seg: u32, a0: f32, a1: f32) {
    for w in pts.windows(2) {
        let ((r0, y0), (r1, y1)) = (w[0], w[1]); let at = k.m.v.len() as u32; let around = (a1 - a0) * r0.max(r1) * m.tile / seg as f32;
        for j in 0..=seg {
            let (s, o) = (a0 + (a1 - a0) * j as f32 / seg as f32).sin_cos(); let n = k.base.transform_vector3(v3(o * (y1 - y0), r0 - r1, -s * (y1 - y0))).normalize_or_zero().to_array();
            for (r, y) in [(r0, y0), (r1, y1)] {
                k.m.v.push(Vertex {
                    pos: k.base.transform_point3(c + v3(o * r, y, -s * r)).to_array(), nrm: n, uv: [j as f32 * around, (y + r) * m.tile], color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive]
                });
            }
        }
        for a in (0..seg).map(|j| at + j * 2) { if r0 > 1e-4 { k.m.i.extend([a, a + 2, a + 3]); } if r1 > 1e-4 { k.m.i.extend([a, a + 3, a + 1]); } }
    }
}
/// A leaf-sized face with a normal of our own choosing, so that a tree is lit as one round thing and not as a thousand leaves.
fn face(k: &mut Kit, m: Mat, p: [Vec3; 4], n: Vec3) {
    let (at, n) = (k.m.v.len() as u32, k.base.transform_vector3(n).normalize_or_zero().to_array());
    let (u, v, a, b) = (p[0].distance(p[1]), p[0].distance(p[3]), p[0].x * 1.7 + p[0].y, p[0].z * 1.3 - p[0].y);
    for (q, t) in p.into_iter().zip([[a, b], [a + u, b], [a + u, b + v], [a, b + v]]) {
        k.m.v.push(Vertex { pos: k.base.transform_point3(q).to_array(), nrm: n, uv: t.map(|c| c * m.tile), color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive] });
    }
    k.m.i.extend([at, at + 1, at + 2, at, at + 2, at + 3]);
}
/// A leaf: a ribbon in `n` pieces leaving `a` along `d`, `l` long, `w` wide at its broadest, its tip hanging down by `drop`.
fn blade(k: &mut Kit, m: Mat, a: Vec3, d: Vec3, l: f32, w: f32, drop: f32, n: usize) {
    let s = d.cross(Vec3::Y).normalize_or(Vec3::X); let at = |t: f32| (a + d * l * t - Vec3::Y * drop * t * t, s * w * 0.5 * (PI * (0.14 + 0.86 * t)).sin());
    for i in 0..n { let ((p, u), (q, v)) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32)); face(k, m, [p - u, p + u, q + v, q - v], (p - q).cross(s) + Vec3::Y * 0.05); }
}

// ───────────────────────── the site ─────────────────────────
/// Where things are being put: the town, the meshes, what is solid (and which solids reach into each three-metre square), the lamps, and dice.
struct Site<'a> { t: &'a mut Town, at: &'a Atlas, k: &'a mut Kit, dk: &'a mut Kit, solids: &'a mut Vec<Solid>, near: Vec<Vec<u16>>, lamps: &'a mut Vec<Lamp>, rng: Rng }
const GN: i32 = 64;
fn gi(v: f32) -> i32 { ((v / 3.0).floor() as i32 + GN / 2).clamp(0, GN - 1) }
impl Site<'_> {
    fn index(&mut self, id: usize) { let c = self.solids[id]; for z in gi(c.z - c.r)..=gi(c.z + c.r) { for x in gi(c.x - c.r)..=gi(c.x + c.r) { self.near[(z * GN + x) as usize].push(id as u16); } } }
    fn solid(&mut self, s: Solid) { self.solids.push(s); self.index(self.solids.len() - 1); }
    /// Is there nothing solid within `rad` of a point between two heights?
    fn free(&self, p: Vec2, rad: f32, y0: f32, y1: f32) -> bool {
        (if rad < 0.02 { 8 } else { 0 }..9).all(|n| {
            let q = if n == 8 { p } else { p + Vec2::from_angle(n as f32 * TAU / 8.0) * rad };
            !self.near[(gi(q.y) * GN + gi(q.x)) as usize].iter().any(|&i| { let c = &self.solids[i as usize]; y1 > c.y0 && y0 < c.top_at(q) && c.holds(q) })
        })
    }
    /// Model something in a frame of its own.
    fn frame(&mut self, m: Mat4, f: impl FnOnce(&mut Self)) { let old = (self.k.push(m), self.dk.push(m)); f(self); self.k.pop(old.0); self.dk.pop(old.1); }
    /// Model something with its feet at `p` and its front along +Z, turned by `yaw`.
    fn put(&mut self, p: Vec3, yaw: f32, f: impl FnOnce(&mut Self)) { self.frame(Mat4::from_translation(p) * Mat4::from_rotation_y(yaw), f) }
    /// Give what is being modelled some substance: a box round (x, z), or a disc. It goes a little way into the ground, or bears would take the floor under a flowerbed for a place to stand.
    fn block(&mut self, x: f32, z: f32, w: f32, d: f32, y0: f32, y1: f32, top: bool) {
        let b = self.k.base; let y = b.w_axis.y; let y0 = if y0 > 0.0 { y0 } else { -0.06 };
        self.solid(Solid::quad([(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(a, c)| {
            let q = b.transform_point3(v3(x + a * w, 0.0, z + c * d)); v2(q.x, q.z)
        }), y + y0, y + y1, 0.0, top));
    }
    fn round(&mut self, x: f32, z: f32, r: f32, y0: f32, y1: f32, top: bool) {
        let q = self.k.base.transform_point3(v3(x, 0.0, z)); let y0 = if y0 > 0.0 { y0 } else { -0.06 }; self.solid(Solid::disc(q.x, q.z, r, q.y + y0, q.y + y1, top));
    }
    /// What was made solid last is mostly gaps: it stops people, but not a look or a jellybean.
    fn gaps(&mut self) { if let Some(s) = self.solids.last_mut() { s.open = true; } }
    fn sweet(&mut self) -> u32 { self.rng.pick(&SWEET) }
    /// Stand something against the walls of a place wherever it fits best, or leave it out.
    fn set(&mut self, t: &mut Top, sides: usize, w: f32, d: f32, tall: bool, f: impl FnOnce(&mut Self)) {
        if let Some((p, yaw)) = t.nook(&mut self.rng, sides, w, d, tall) { self.put(p, yaw, f); }
    }
}

pub fn build(t: &mut Town, at: &Atlas, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>) {
    let mut s = Site { t, at, k, dk, solids, near: vec![Vec::new(); (GN * GN) as usize], lamps, rng: Rng(0x1a7e) };
    for n in 0..s.solids.len() { s.index(n); }
    let mut tops = tops(s.t);
    ways(&mut s, &mut tops);
    let mut walls = vec![Vec::new(); tops.len()]; for (n, f) in s.t.fronts.iter().enumerate() { if f.top { walls[f.lot].push(n); } }
    for n in 0..tops.len() { furnish(&mut s, &mut tops[n], n, &walls[n]); }
    rooms(&mut s); yards(&mut s); climbers(&mut s); kites(&mut s, &tops);
}

// ───────────────────────── places ─────────────────────────
/// A roof, a yard or a room, measured in metres from its north-west corner: what stands in the way, what only hangs overhead, where the windows are, what is as high as a wall,
/// and which spots must stay within reach of each other, with how much room to either side of whoever walks there.
#[derive(Default)]
struct Top {
    y: f32, o: (usize, usize), w: usize, d: usize, cells: Vec<Quad>, xs: Vec<f32>, zs: Vec<f32>, walk: f32, near: bool, yard: bool,
    busy: Vec<[f32; 4]>, over: Vec<[f32; 4]>, panes: Vec<[f32; 4]>, high: Vec<[f32; 4]>, gates: Vec<Vec2>, doors: Vec<(usize, usize, usize)>,
}
/// Do two rectangles x0, x1, z0, z1 come within `m` of each other?
fn meet(a: &[f32; 4], b: &[f32; 4], m: f32) -> bool { a[1] > b[0] - m && a[0] < b[1] + m && a[3] > b[2] - m && a[2] < b[3] + m }
impl Top {
    fn new(y: f32, o: (usize, usize), w: usize, d: usize, cells: Vec<Quad>) -> Top {
        let sum = |n: usize, f: &dyn Fn(usize) -> f32| { let mut v = vec![0.0]; for i in 0..n { v.push(v[i] + f(i)); } v };
        let wide = |q: &Quad, a: usize, b: usize| (q[a].distance(q[b]) + q[3 - a].distance(q[3 - b])) * 0.5;
        let xs = sum(w, &|i| (0..d).map(|j| wide(&cells[j * w + i], 0, 1)).sum::<f32>() / d as f32);
        let zs = sum(d, &|j| (0..w).map(|i| { let q = &cells[j * w + i]; (q[0].distance(q[3]) + q[1].distance(q[2])) * 0.5 }).sum::<f32>() / w as f32);
        Top { y, o, w, d, cells, xs, zs, walk: 0.4, near: true, ..Default::default() }
    }
    fn size(&self) -> Vec2 { v2(self.xs[self.w], self.zs[self.d]) }
    /// Where a spot is in the world, and how far something there has to turn to stand square to the north and to the west side.
    fn at(&self, p: Vec2) -> (Vec3, f32, f32) {
        let find = |v: &[f32], x: f32| { let i = (1..v.len() - 1).take_while(|&i| v[i] < x).count(); (i, (x - v[i]) / (v[i + 1] - v[i])) };
        let ((i, u), (j, v)) = (find(&self.xs, p.x), find(&self.zs, p.y)); let q = &self.cells[j * self.w + i];
        let (c, e, f) = (q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v), (q[1] - q[0]).lerp(q[2] - q[3], v), (q[3] - q[0]).lerp(q[2] - q[1], u));
        (v3(c.x, self.y, c.y), (-e.y).atan2(e.x), (-f.y).atan2(f.x))
    }
    /// A point in front of a wall (or behind it, for negative `z`), `u` of the way along.
    fn lay(&self, f: &Front, u: f32, z: f32) -> Vec2 {
        let (i, j) = ((f.cell.0 - self.o.0 as i32) as f32, (f.cell.1 - self.o.1 as i32) as f32);
        let (x, y) = match f.side { 0 => (i + 1.0 - u, j + 1.0), 1 => (i, j + 1.0 - u), 2 => (i + u, j), _ => (i + 1.0, j + u) };
        let map = |v: &[f32], x: f32| { let i = (x.max(0.0) as usize).min(v.len() - 2); v[i] + (v[i + 1] - v[i]) * (x - i as f32) };
        v2(map(&self.xs, x), map(&self.zs, y)) + match f.side { 0 => v2(0.0, -z), 1 => v2(z, 0.0), 2 => v2(0.0, z), _ => v2(-z, 0.0) }
    }
    /// The rectangle between two such points.
    fn strip(&self, f: &Front, u0: f32, u1: f32, z0: f32, z1: f32) -> [f32; 4] { let (p, q) = (self.lay(f, u0, z0), self.lay(f, u1, z1)); [p.x.min(q.x), p.x.max(q.x), p.y.min(q.y), p.y.max(q.y)] }
    /// Is there room for a rectangle, and could one still walk from every gate to every other afterwards?
    fn fits(&self, r: [f32; 4], blocks: bool) -> bool {
        let s = self.size();
        if r[0] < 0.02 || r[2] < 0.02 || r[1] > s.x - 0.02 || r[3] > s.y - 0.02 || self.busy.iter().chain(&self.over).any(|b| meet(&r, b, 0.03)) { return false; }
        if blocks && self.gates.iter().any(|g| meet(&r, &[g.x, g.x, g.y, g.y], self.walk + 0.2)) { return false; }
        if !blocks { return true; }
        // half-metre squares: which are open, and how many of them can one get to
        let (nx, nz) = ((s.x * 2.0).ceil() as usize, (s.y * 2.0).ceil() as usize); let mut open = vec![true; nx * nz]; let to = |v: f32, n: usize| ((v * 2.0 - 0.5).ceil().max(0.0) as usize).min(n);
        for b in self.busy.iter().chain([&r]) {
            for j in to(b[2] - self.walk, nz)..to(b[3] + self.walk, nz) { open[j * nx + to(b[0] - self.walk, nx)..j * nx + to(b[1] + self.walk, nx)].fill(false); }
        }
        let left = open.iter().filter(|&&o| o).count();
        let cell = |g: &Vec2| ((g.y * 2.0).max(0.0) as usize).min(nz - 1) * nx + ((g.x * 2.0).max(0.0) as usize).min(nx - 1);
        let Some(start) = self.gates.first().map(cell).or(open.iter().position(|&o| o)).filter(|&c| open[c]) else { return false };
        let mut q = vec![start]; let mut todo = open.clone(); todo[start] = false; let mut n = 0;
        while let Some(c) = q.pop() {
            n += 1; let (i, j) = (c % nx, c / nx);
            for (a, b) in D4 {
                let (x, z) = (i as i32 + a, j as i32 + b); if x < 0 || z < 0 || x >= nx as i32 || z >= nz as i32 { continue; } let m = z as usize * nx + x as usize;
                if todo[m] { todo[m] = false; q.push(m); }
            }
        }
        n * 10 >= left * 9 && self.gates.iter().all(|g| open[cell(g)] && !todo[cell(g)])
    }
    fn take(&mut self, r: [f32; 4], blocks: bool) -> bool { let ok = self.fits(r, blocks); if ok { if blocks { self.busy.push(r) } else { self.over.push(r) } } ok }
    /// The footprint of something `w` by `d` with its back to a side, `u` along and `gap` away from it; and its middle.
    fn against(&self, side: usize, u: f32, w: f32, d: f32, gap: f32) -> ([f32; 4], Vec2) {
        let (s, v) = (self.size(), gap + d * 0.5); let c = match side { 0 => v2(u, v), 1 => v2(s.x - v, u), 2 => v2(u, s.y - v), _ => v2(v, u) };
        let h = if side % 2 == 0 { v2(w, d) } else { v2(d, w) } * 0.5; ([c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y], c)
    }
    fn facing(&self, side: usize, c: Vec2) -> (Vec3, f32) { let (p, a, b) = self.at(c); (p, [a, b, a + PI, b + PI][side]) }
    /// Somewhere along the edge, or in a corner, for a thing `w` wide and `d` deep that stands with its back to the edge. Returns the middle of its footprint and which way it faces.
    fn edge(&mut self, rng: &mut Rng, w: f32, d: f32, corner: bool, blocks: bool) -> Option<(Vec3, f32)> {
        for _ in 0..7 {
            let side = rng.below(4); let s = self.size(); let len = if side % 2 == 0 { s.x } else { s.y }; if len < w + 0.5 { continue; }
            let (a, b) = (0.24 + w * 0.5, len - 0.24 - w * 0.5); let u = if corner { if rng.chance(0.5) { a } else { b } } else { rng.r(a, b) }; let (r, c) = self.against(side, u, w, d, 0.24);
            if self.take(r, blocks) { return Some(self.facing(side, c)); }
        }
        None
    }
    /// The best place along some of the walls (1 north, 2 east, 4 south, 8 west, added up): in a corner or close beside a neighbour if possible, and tall things not before a window.
    /// In a yard, where the walls are full of doors, it may also stand free, with room to walk behind it.
    fn nook(&mut self, rng: &mut Rng, sides: usize, w: f32, d: f32, tall: bool) -> Option<(Vec3, f32)> {
        let s = self.size();
        for gap in if self.yard { &[0.04, 1.4, 1.9, 2.5][..] } else { &[0.04] } {
            let mut all = Vec::new();
            for side in (0..4).filter(|k| sides >> k & 1 == 1) {
                let len = if side % 2 == 0 { s.x } else { s.y }; let mut u = 0.05 + w * 0.5;
                while u < len - 0.04 - w * 0.5 {
                    let (r, c) = self.against(side, u, w, d, *gap); u += 0.12;
                    if self.busy.iter().chain(&self.over).any(|b| meet(&r, b, 0.03)) || tall && self.panes.iter().any(|b| meet(&r, b, -0.02)) { continue; }
                    let snug = self.busy.iter().filter(|b| meet(&r, b, 0.17)).count() + [r[0] < 0.2, r[1] > s.x - 0.2, r[2] < 0.2, r[3] > s.y - 0.2].iter().filter(|t| **t).count();
                    all.push((snug as f32 + rng.f() * 0.9, r, c, side));
                }
            }
            all.sort_by(|a, b| b.0.total_cmp(&a.0));
            if let Some((_, r, c, side)) = all.into_iter().take(50).find(|c| self.take(c.1, true)) { if tall { self.high.push(r); } return Some(self.facing(side, c)); }
        }
        None
    }
    /// A bare piece of wall `w` wide for something flat to hang on, over the low furniture. The wall is 15 cm behind the point returned.
    fn bare(&mut self, rng: &mut Rng, w: f32) -> Option<(Vec3, f32)> {
        let s = self.size();
        for _ in 0..30 {
            let side = rng.below(4); let u = rng.r(w * 0.5 + 0.1, if side % 2 == 0 { s.x } else { s.y } - w * 0.5 - 0.1); let (r, c) = self.against(side, u, w, 0.3, 0.0);
            if self.high.iter().chain(&self.panes).any(|b| meet(&r, b, 0.06)) || self.gates.iter().any(|g| meet(&r, &[g.x, g.x, g.y, g.y], 0.85)) { continue; }
            self.high.push(r); return Some(self.facing(side, c));
        }
        None
    }
}
fn tops(t: &Town) -> Vec<Top> { t.roofs.iter().filter(|r| r.top).map(|r| { let l = &t.lots[r.lot]; Top { near: l.hi > -1e5, ..Top::new(r.y, (l.i, l.j), l.w, l.d, r.cells.clone()) } }).collect() }
/// Walk outwards from inside a cell until there is a wall at height `y`, `u` of the way along a side: how far inside the edge of the cell is its face?
fn face_of(s: &Site, q: &Quad, k: usize, y: f32, u: f32) -> f32 {
    let (a, b) = (q[k], q[(k + 1) % 4]); let d = (b - a).normalize(); let (n, m) = (v2(d.y, -d.x), a.lerp(b, u)); let open = |x: f32| s.free(m - n * x, 0.01, y, y + 0.05); let mut x = 1.2;
    while open(x) { x -= 0.04; if x < -0.6 { return 0.0; } }
    let (mut wall, mut air) = (x, x + 0.04); for _ in 0..5 { let c = (wall + air) * 0.5; if open(c) { air = c; } else { wall = c; } } air
}
/// A yard or a room of `w` by `d` cells, up to the faces of the walls round it. Its gates are the ways in, and the house doors.
fn plot(s: &Site, i: usize, j: usize, w: usize, d: usize, room: bool) -> Top {
    let y = s.t.cell(i as i32, j as i32).y; let mut cells = Vec::new(); let (mut ways, mut views) = (Vec::new(), Vec::new());
    for cj in j..j + d { for ci in i..i + w {
        // each side as a point on the face of its wall and the way it runs; the corners are where two of them meet
        let q = s.t.quad(ci, cj); let mut line: [(Vec2, Vec2); 4] = std::array::from_fn(|k| (q[k], q[(k + 1) % 4] - q[k]));
        for k in 0..4 {
            let next = (ci as i32 + D4[k].0, cj as i32 + D4[k].1); if next.0 >= i as i32 && next.1 >= j as i32 && next.0 < (i + w) as i32 && next.1 < (j + d) as i32 { continue; }
            let f = |u: f32| face_of(s, &q, k, y + if room { 2.4 } else { 0.6 }, u); let (f0, f1) = if room { (f(0.25), f(0.75)) } else { (f(0.5), f(0.5)) }; let (a, b) = (q[k], q[(k + 1) % 4]);
            let u = (b - a).normalize(); let out = v2(u.y, -u.x); line[k] = (a - out * (f0 * 1.5 - f1 * 0.5), b - a - out * ((f1 - f0) * 2.0)); let f = (f0 + f1) * 0.5;
            let m = (a + b) * 0.5 + out * (0.1 - f); let (low, high) = (s.free(m, 0.05, y + 0.5, y + 0.6), s.free(m, 0.05, y + 1.5, y + 1.6));
            if low && high && (room || s.t.cell(next.0, next.1).kind.walkable()) { ways.push((ci - i, cj - j, k)); } else if room && high { views.push((ci - i, cj - j, k)); }
        }
        cells.push(std::array::from_fn(|k| { let ((p, u), (r, v)) = (line[(k + 3) % 4], line[k]); p + u * ((r - p).perp_dot(v) / u.perp_dot(v)) }));
    } }
    let mut t = Top { walk: if room { 0.62 } else { 0.55 }, yard: !room, ..Top::new(y, (i, j), w, d, cells) };
    let mid = |i: usize, j: usize| v2(t.xs[i] + t.xs[i + 1], t.zs[j] + t.zs[j + 1]) * 0.5; let half = |i: usize, j: usize| v2(t.xs[i + 1] - t.xs[i], t.zs[j + 1] - t.zs[j]) * 0.5;
    let dir = |k: usize| v2(D4[k].0 as f32, D4[k].1 as f32);
    let gates: Vec<Vec2> = ways.iter().flat_map(|&(i, j, k)| {
        let c = mid(i, j) + dir(k) * (half(i, j) - 0.45); let (n, a) = if room { (0..1, 0.0) } else { (-1..2, 0.6) }; n.map(move |v| c + v2(D4[k].1 as f32, D4[k].0 as f32) * v as f32 * a)
    }).collect();
    let panes: Vec<[f32; 4]> = views.iter().map(|&(i, j, k)| {
        let c = mid(i, j) + dir(k) * half(i, j); let h = if k % 2 == 0 { v2(0.85, 0.4) } else { v2(0.4, 0.85) }; [c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y]
    }).collect();
    t.gates = gates; t.panes = panes; t.doors = ways;
    if !room {
        let e = t.size(); t.over.push([e.x * 0.3, e.x * 0.7, e.y * 0.3, e.y * 0.7]);
        for f in &s.t.fronts {
            let (a, b) = (f.cell.0 - i as i32, f.cell.1 - j as i32); if !f.street || a < 0 || b < 0 || a >= w as i32 || b >= d as i32 { continue; }
            for r in &f.busy {
                let u = |x: f32| (x - f.x0) / (f.x1 - f.x0);
                if r[2] < f.g0 + 0.3 { let g = t.lay(f, u((r[0] + r[1]) * 0.5), 0.45); t.gates.push(g); } else { let p = t.strip(f, u(r[0]), u(r[1]), 0.0, 0.4); t.panes.push(p); }
            }
        }
    }
    t
}

// ───────────────────────── a second town above the first ─────────────────────────
/// The most a bear is asked to hop up in one go.
const HEAP: f32 = 1.4;
/// Planks across the alleys, and things to climb on, chosen so that as many roofs as possible hang together and the ways up are spread over the town.
fn ways(s: &mut Site, tops: &mut [Top]) {
    // which roofs are no more than a hop apart, and which of them one can get onto as it is
    let n = tops.len(); let mut of: Vec<usize> = (0..n).collect(); fn root(of: &mut [usize], mut a: usize) -> usize { while of[a] != a { of[a] = of[of[a]]; a = of[a]; } a }
    let lot = |t: &Town, i: i32, j: i32| { let c = t.cell(i, j); (c.lot != u16::MAX).then_some(c.lot as usize) };
    let mut next: Vec<(usize, usize, i32, i32, usize)> = Vec::new(); let mut low = vec![false; n];
    for j in 0..N as i32 { for i in 0..N as i32 { let Some(a) = lot(s.t, i, j) else { continue }; for k in 0..4 {
        let (x, z) = (i + D4[k].0, j + D4[k].1); let c = s.t.cell(x, z);
        if let Some(b) = lot(s.t, x, z) { if a != b { next.push((a, b, x, z, k)); if (tops[a].y - tops[b].y).abs() < 1.6 { let (p, q) = (root(&mut of, a), root(&mut of, b)); of[p] = q; } } }
        if c.kind.walkable() && !matches!(c.kind, Kind::Room(_)) { let h = Town::slope(c); low[a] |= tops[a].y - h[(k + 2) % 4].max(h[(k + 3) % 4]) < 1.6; }
    } } }
    let of: Vec<usize> = (0..n).map(|a| root(&mut of, a)).collect(); let mut size = vec![0; n]; let mut got = vec![false; n];
    for a in 0..n { size[of[a]] += tops[a].w * tops[a].d; if low[a] { got[of[a]] = true; } }
    // everything one could build: (kind, wall, other wall, where)
    let mut can: Vec<(u8, usize, usize, Vec2, f32)> = Vec::new(); let mut facing = vec![Vec::new(); N * N];
    for (n, f) in s.t.fronts.iter().enumerate() { if f.top && f.open { facing[f.cell.1 as usize * N + f.cell.0 as usize].push(n); } }
    for (a, f) in s.t.fronts.iter().enumerate() {
        if !f.top { continue; } let rise = f.y1 - f.g0; let m = f.at((f.x0 + f.x1) * 0.5, 0.0, 0.0); let m = v2(m.x, m.z); if m.y > 60.0 { continue; }
        if f.g0 == f.g1 && f.y0 < f.g0 + 0.3 && rise > 1.6 && rise < 3.75 {
            if f.open {
                if s.t.cell(f.cell.0, f.cell.1).kind == Kind::Open { can.push((1, a, a, m, 0.0)); }
            } else if lot(s.t, f.cell.0, f.cell.1).is_some_and(|b| (tops[b].y - f.g0).abs() < 0.01) { can.push((2, a, a, m, 0.0)); }
        }
        if f.open && f.side < 2 {
            for &b in &facing[f.cell.1 as usize * N + f.cell.0 as usize] {
                let h = &s.t.fronts[b]; if h.side == f.side + 2 && (h.y1 - f.y1).abs() < 0.75 && h.y1.min(f.y1) - f.g0.max(f.g1) > 2.5 { can.push((0, a, b, m, 0.0)); }
            }
        }
    }
    let mut count = [0; 3]; let most = [20, 34, 16];
    while !can.is_empty() {
        let score = |c: &(u8, usize, usize, Vec2, f32)| {
            let (a, b) = (of[s.t.fronts[c.1].lot], of[s.t.fronts[c.2].lot]); if count[c.0 as usize] >= most[c.0 as usize] { return -99.0; }
            let gain = match c.0 {
                0 => match (got[a], got[b]) { (true, false) => size[b], (false, true) => size[a], (true, true) => if a == b { 0 } else { 3 }, _ => return -99.0 },
                1 => if got[a] { 0 } else { size[a] },
                _ => { let f = &s.t.fronts[c.1]; let g = lot(s.t, f.cell.0, f.cell.1).map_or(false, |l| got[of[l]]); if !g { return -99.0; } if got[a] { 0 } else { size[a] } }
            };
            [6.0, 5.0, 1.0][c.0 as usize] + gain.min(18) as f32 * 0.7 - c.4 - c.3.distance(v2(0.0, -5.0)) * 0.05
        };
        let (at, best) = can.iter().map(score).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap(); if best < 0.0 { break; }
        let (kind, a, b, m, _) = can.swap_remove(at);
        if if kind == 0 { plank(s, tops, a, b) } else { climb(s, tops, a) } {
            for c in &mut can { let r = if c.0 == kind { 11.0 } else { 4.0 }; c.4 += (1.0 - m.distance(c.3) / r).max(0.0) * 14.0; }
            count[kind as usize] += 1; for f in [a, b] { got[of[s.t.fronts[f].lot]] = true; }
        }
    }
    // where a neighbour must be able to step across
    let mut seen = HashSet::new();
    for &(a, b, x, z, k) in &next {
        if (tops[a].y - tops[b].y).abs() < 1.7 && seen.insert((a, b)) {
            let t = &mut tops[a]; let (i, j) = ((x - D4[k].0) as usize - t.o.0, (z - D4[k].1) as usize - t.o.1); let m = v2(t.xs[i] + t.xs[i + 1], t.zs[j] + t.zs[j + 1]) * 0.5;
            let h = v2(t.xs[i + 1] - m.x, t.zs[j + 1] - m.y) - 0.7; t.gates.push(m + v2(D4[k].0 as f32, D4[k].1 as f32) * h);
        }
    }
}
/// A few boards from one roof to another across the alley.
fn plank(s: &mut Site, tops: &mut [Top], a: usize, b: usize) -> bool {
    for u in [0.5, 0.3, 0.7] {
        let (f, h) = (&s.t.fronts[a], &s.t.fronts[b]); let x = f.x0 + (f.x1 - f.x0) * u; let p = f.at(x, f.y1, 0.0); let xh = h.xf.inverse().transform_point3(p).x;
        if xh < h.x0 + 0.7 || xh > h.x1 - 0.7 { continue; } let q = h.at(xh, h.y1, 0.0);
        let d = v2(q.x - p.x, q.z - p.z); let l = d.length(); if !(0.9..4.4).contains(&l) || f.y1.min(h.y1) - f.ground(x - 0.7).max(f.ground(x + 0.7)) < 2.5 { continue; } let d = d / l;
        if (0..=8).any(|n| { let c = p.lerp(q, n as f32 / 8.0); !s.free(v2(c.x, c.z), 0.62, c.y + 0.12, c.y + 2.0) }) { continue; }
        let (fl, hl, uh) = (f.lot, h.lot, (xh - h.x0) / (h.x1 - h.x0)); let (ga, gb) = (tops[fl].lay(f, u, -0.75), tops[hl].lay(h, uh, -0.75)); tops[fl].gates.push(ga); tops[hl].gates.push(gb);
        let (y, z) = (f.y1, h.y1); s.t.fronts[a].busy.push([x - 0.8, x + 0.8, y - 0.4, y + 0.5]); s.t.fronts[b].busy.push([xh - 0.8, xh + 0.8, z - 0.4, z + 0.5]);
        // it rests well inside the lower roof, and just on the edge of the higher one
        let lap = |mine: f32, other: f32| if mine > other + 0.08 { 0.1 } else { 0.38 }; let (la, lb) = (lap(p.y, q.y), lap(q.y, p.y));
        let (a, b) = (p - v3(d.x, 0.0, d.y) * la, q + v3(d.x, 0.0, d.y) * lb);
        let m = Mat4::from_cols(v3(d.x, 0.0, d.y).extend(0.0), Vec3::Y.extend(0.0), v3(-d.y, 0.0, d.x).extend(0.0), a.extend(1.0)); let (len, up) = (l + la + lb, b.y - a.y);
        let style = s.rng.below(4);
        let n = (up.abs() / 0.12).ceil().max(1.0) as usize; let side = v2(d.y, -d.x) * 0.63; let at = |t: f32| v2(a.x, a.z).lerp(v2(b.x, b.z), t);
        for i in 0..n {
            let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32); let (c, e) = (at(t0), at(t1)); let y = a.y + up * t0;
            s.solid(Solid::quad([c - side, c + side, e + side, e - side], y + (up / n as f32).min(0.0) - 0.05, y + 0.06, up / n as f32, true));
        }
        s.frame(m, |s| {
            let y = |x: f32| up * x / len; let c = s.sweet(); let wood = |s: &mut Site| BOARD.shade(s.rng.r(0.72, 1.06));
            match style {
                0 => {
                    for z in [-0.42, 0.42] { beam(s.k, GREY, v3(0.0, 0.0, z), v3(len, up, z), 0.07, 0.05); } let n = (len / 0.27) as usize;
                    for i in 0..n {
                        let x = (i as f32 + 0.5) * len / n as f32; let (m, z) = (wood(s), s.rng.r(-0.05, 0.05));
                        s.k.bxr(m, len / n as f32 - 0.03, 0.035, 1.24, x, y(x) + 0.043, z, 0.0, s.rng.r(-0.03, 0.03), (up / len).atan());
                    }
                }
                1 => {
                    for z in [-0.31, 0.31] { let m = mat(L_CORR, 0xffffff, 0.0, 0.5).shade(s.rng.r(0.75, 1.0)); beam(s.k, m, v3(0.0, 0.03, z), v3(len, up + 0.03, z), 0.64, 0.05); }
                    for x in [0.18, 0.5, 0.82] { beam(s.k, WOODP, v3(len * x, y(len * x) - 0.03, -0.66), v3(len * x, y(len * x) - 0.03, 0.66), 0.09, 0.06); }
                }
                _ => {
                    for i in 0..4 {
                        let z = (i as f32 - 1.5) * 0.312; let (m, e, r) = (wood(s), s.rng.r(-0.1, 0.12), s.rng.r(-0.012, 0.012));
                        beam(s.k, m, v3(-e, 0.035 - e * up / len, z - r), v3(len + e, up + 0.035 + e * up / len, z + r), 0.295, 0.05);
                    }
                    for x in [0.12, 0.88] { beam(s.k, WOODP, v3(len * x, y(len * x) + 0.065, -0.6), v3(len * x, y(len * x) + 0.065, 0.6), 0.07, 0.02); }
                }
            }
            if style != 1 { // a rail of odd bits of pipe and rope
                let m = plastic(c).shade(0.9);
                for z in if style == 2 { &[-0.62, 0.62][..] } else { &[0.62][..] } {
                    let (e, f) = (v3(0.12, 0.0, *z), v3(len - 0.12, up, *z)); for p in [e, f] { rod(s.k, m, 0.022, p, p + Vec3::Y * 0.95); } let mid = (e + f) * 0.5 + Vec3::Y * 0.86;
                    rod(s.k, m, 0.016, e + Vec3::Y * 0.93, mid); rod(s.k, m, 0.016, mid, f + Vec3::Y * 0.93);
                }
            }
        });
        paws(s, a + v3(d.x, 0.0, d.y) * 0.3 + Vec3::Y * 0.066, b + Vec3::Y * 0.066);
        return true;
    }
    false
}
/// Somebody with sticky paws came this way: two lines of prints.
fn paws(s: &mut Site, a: Vec3, b: Vec3) {
    let (l, d) = ((b - a).length(), (b - a).normalize_or_zero()); let c = s.rng.pick(&[0xf0588cu32, 0x59c76f, 0xf59b33, 0xe8455a]); let r = s.at.splat; let side = v3(d.z, 0.0, -d.x); let mut t = 0.15;
    let mut foot = 0.13;
    while t < l - 0.1 {
        let p = a + d * t + side * foot;
        for (x, z, w) in [(0.0, 0.0, 0.15), (-0.075, 0.1, 0.055), (-0.025, 0.125, 0.06), (0.03, 0.125, 0.06), (0.08, 0.1, 0.055)] {
            let q = p + side * x + d * z; let (u, v) = (side * w * 0.5, d * w * 0.5);
            let m = Mat { layer: 0, color: [(c >> 16) as u8, (c >> 8) as u8, c as u8, 215], rough: 90, metal: 0, emissive: 0, tile: 1.0 };
            s.dk.quad4(m, [q - u - v, q + u - v, q + u + v, q - u + v], [v2(r.u0, r.v1), v2(r.u1, r.v1), v2(r.u1, r.v0), v2(r.u0, r.v0)]);
        }
        t += 0.42; foot = -foot;
    }
}
/// The spots of the bears' grid (see nav.rs) inside a rectangle of somebody's frame.
fn spots(m: &Mat4, x0: f32, x1: f32, z0: f32, z1: f32) -> Vec<(i32, i32)> {
    let inv = m.inverse(); let c = m.transform_point3(v3((x0 + x1) * 0.5, 0.0, (z0 + z1) * 0.5)); let r = ((x1 - x0).hypot(z1 - z0) * 0.5 / 0.6).ceil() as i32;
    let (i, j) = ((c.x / 0.6).floor() as i32, (c.z / 0.6).floor() as i32);
    (-r..=r).flat_map(|a| (-r..=r).map(move |b| (i + a, j + b))).filter(|&(a, b)| {
        let p = inv.transform_point3(v3(a as f32 * 0.6 + 0.3, 0.0, b as f32 * 0.6 + 0.3)); p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1
    }).collect()
}
/// Against a wall, a heap or two, each a hop higher than the last, up to the edge of the roof. If there is a door in the way, the upper step is a concrete canopy over it.
/// They stand in the alley, or on the roof next door.
fn climb(s: &mut Site, tops: &mut [Top], a: usize) -> bool {
    let (xf, mine, g, y1, x0, x1, open) = { let f = &s.t.fronts[a]; (f.xf, f.lot, f.g0, f.y1, f.x0, f.x1, f.open) }; let (w, d) = (1.0, 1.04); let rise = y1 - g;
    let n = if rise <= 2.0 * HEAP { 1 } else { 2 };
    let base = xf * Mat4::from_translation(v3(0.0, g, 0.0)); let below = (!open).then(|| { let c = s.t.fronts[a].cell; s.t.cell(c.0, c.1).lot as usize });
    let slack = x1 - x0 - 0.1 - w * n as f32; if slack < 0.0 { return false; } let (tries, first) = ((slack / 0.1) as usize + 1, s.rng.below(64));
    for t in 0..tries * 4 {
        let (x, up, roofed) = (x0 + 0.05 + slack * (((t / 2 + first) % tries) as f32 + 0.5) / tries as f32, if (t + first) % 2 == 0 { 1.0 } else { -1.0 }, t >= tries * 2);
        if roofed && n == 1 { return false; }
        // step number i takes up x..x + w, its top at a height of its own
        let step = |i: usize| {
            let h = if !roofed { rise * (i + 1) as f32 / (n + 1) as f32 } else if i == 0 { 1.06 } else { (rise - 1.3).max(2.3) };
            (if up > 0.0 { x + w * i as f32 } else { x + w * (n - 1 - i) as f32 }, h)
        };
        let taken = |i: usize| { let (x, h) = step(i); s.t.fronts[a].busy.iter().any(|b| x + w > b[0] && x < b[1] && g + h > b[2] + 0.12 && (i == 0 || !roofed || b[3] > g + h - 0.1)) };
        let (all, at) = (x..x + w * n as f32, |x: f32, z: f32| { let p = xf.transform_point3(v3(x, 0.0, z)); v2(p.x, p.z) });
        if (0..n).any(taken) || (0..n).any(|i| { let (x, h) = step(i); !s.free(at(x + 0.5, 0.56), 0.42, g + 0.1, g + h + 1.95) }) { continue; }
        let mut z = d + 0.1; let mut wide = true;
        while z < d + if open { 1.5 } else { 0.7 } { let mut x = all.start - 0.2; while x < all.end + 0.3 { wide &= s.free(at(x, z), 0.05, g + 0.45, g + 1.9); x += 0.4; } z += 0.2; }
        if !wide { continue; }
        // a bear needs a spot to land on every step, in line with the next
        let land: Vec<Vec<(i32, i32)>> = (0..=n).map(|i| if i == n { let x = step(n - 1).0; spots(&base, x, x + w, -1.2, -0.05) } else {
            let x = step(i).0; let (l, r) = if i + 1 == n { (0.03, 0.03) } else if up > 0.0 { (0.03, 0.42) } else { (0.42, 0.03) }; spots(&base, x + l, x + w - r, 0.42, d - 0.03)
        }).collect();
        if !land.windows(2).all(|v| v[0].iter().any(|p| v[1].iter().any(|q| p.0 == q.0 && (p.1 - q.1).abs() <= 3 || p.1 == q.1 && (p.0 - q.0).abs() <= 3))) { continue; }
        let (f, u) = (&mut s.t.fronts[a], |x: f32| (x - x0) / (x1 - x0));
        if let Some(b) = below { let (r, e) = (tops[b].strip(f, u(all.start), u(all.end), 0.0, d), tops[b].lay(f, u(step(0).0 + 0.5), d + 0.7)); tops[b].busy.push(r); tops[b].gates.push(e); }
        let e = tops[mine].lay(f, u(step(n - 1).0 + 0.5), -0.75); tops[mine].gates.push(e); f.busy.push([all.start - 0.1, all.end + 0.1, g - 0.3, y1]);
        let style = s.rng.below(4); let c = s.sweet();
        for i in 0..n {
            let (x, h) = step(i);
            s.frame(base * Mat4::from_translation(v3(x + 0.5, 0.0, d * 0.5 + 0.01)), |s| {
                if roofed && i == 1 { s.k.bx(CONC, w, 0.13, d, 0.0, h - 0.065, 0.0).bx(paint(c), w + 0.03, 0.05, d + 0.02, 0.0, h - 0.1, 0.0); s.block(0.0, 0.0, w, d, h - 0.13, h, true); }
                else { heap(s, if style == 3 && i == 0 { 1 } else { style }, w, h, d); s.block(0.0, 0.0, w, d, -0.3, h, true); }
            });
            let (p, e) = (base.transform_point3(v3(x + 0.5, h + 0.006, d * 0.5)), base.transform_vector3(v3(0.0, 0.0, 0.34))); paws(s, p + e, p - e);
        }
        return true;
    }
    false
}
/// A heap `w` by `d` and exactly `h` high: crates, bricks on a pallet, crates of pop bottles, or a little lean-to.
fn heap(s: &mut Site, style: usize, w: f32, h: f32, d: f32) {
    let layers = (h / 1.15).ceil().max(1.0); let lh = h / layers;
    match style {
        0 => for i in 0..layers as usize {
            let (m, r) = (BOARD.shade(s.rng.r(0.85, 1.1)), if i > 0 { s.rng.r(-0.05, 0.05) } else { 0.0 }); let at = s.at.crate_label;
            s.put(v3(0.0, i as f32 * lh, 0.0), r, |s| {
                on(s.k, m, w - 0.06, lh, d - 0.06, 0.0, 0.0, 0.0); let e = m.shade(0.82); for x in [-0.5, 0.5] { let x = x * (w - 0.09); on(s.k, e, 0.1, lh - 0.012, 0.03, x, 0.0, d * 0.5 - 0.02); }
                for y in [0.0, lh - 0.1] { on(s.k, e, w - 0.02, 0.088, 0.035, 0.0, y, d * 0.5 - 0.018); }
                for sx in [-1.0, 1.0] { for y in [0.0, lh - 0.1] { on(s.k, e, 0.03, 0.088, d - 0.02, sx * (w * 0.5 - 0.016), y, 0.0); } }
                decal(s.dk, at, 0.0, lh * 0.5, d * 0.5 - 0.024, 0.66, 0.33, 0xffffff, 0.85, 0.0, 0.8);
            });
        },
        1 => {
            for x in [-0.36, 0.0, 0.36] { on(s.k, WOODP, 0.1, 0.09, d - 0.04, x, 0.0, 0.0); } on(s.k, WOODP, w - 0.02, 0.03, d - 0.02, 0.0, 0.09, 0.0);
            let n = ((h - 0.12) / 0.2).round().max(1.0); let t = (h - 0.12) / n;
            for i in 0..n as usize {
                let m = BRICK.shade(s.rng.r(0.8, 1.08)); let (x, z, r) = (s.rng.r(-0.02, 0.02), s.rng.r(-0.02, 0.02), s.rng.r(-0.025, 0.025));
                s.put(v3(x, 0.12 + i as f32 * t, z), r, |s| on(s.k, m, w - 0.1, t - 0.006, d - 0.1, 0.0, 0.0, 0.0));
            }
        }
        2 => {
            let n = (h / 0.34).round(); let t = h / n;
            for i in 0..n as usize {
                for (x, z) in [(-0.25, -0.26), (0.25, -0.26), (-0.25, 0.26), (0.25, 0.26)] {
                    let c = s.sweet(); let m = plastic(c).shade(0.9); let (j, r) = (s.rng.r(-0.012, 0.012), s.rng.r(-0.03, 0.03));
                    s.put(v3(x + j, i as f32 * t, z), r, |s| {
                        on(s.k, m, 0.48, t - 0.01, 0.5, 0.0, 0.0, 0.0); if z > 0.0 { for y in [0.26, 0.62] { s.k.rect_xy(DARK, -0.17, 0.17, t * y, t * (y + 0.17), 0.254); } }
                    });
                }
            }
        }
        _ => {
            let c = s.sweet(); on(s.k, paint(c), w - 0.12, h - 0.06, d - 0.12, 0.0, 0.0, -0.02); s.k.bx(CORR, w, 0.05, d, 0.0, h - 0.025, 0.0);
            on(s.k, mat(L_WOOD, 0x8a5a3a, 0.0, 0.0), 0.5, (h - 0.2).min(1.5), 0.03, 0.05, 0.05, d * 0.5 - 0.07); on(s.k, GREY, 0.05, 0.05, 0.05, 0.22, (h - 0.2).min(1.5) * 0.5, d * 0.5 - 0.055);
        }
    }
}
const DARK: Mat = mat(L_FLAT, 0x17151a, 0.7, 0.0);
const BOARD: Mat = mat(L_WOOD, 0xc9a06a, 0.0, 0.0);

// ───────────────────────── what people keep up there ─────────────────────────
/// Furnish one roof: tanks first, then the edges, then whatever else fits, always with a way left open between the gates.
/// There is hardly a roof you cannot get onto, so all of it is solid. The ones behind, with no alley beside them, have little more than what one sees from afar.
fn furnish(s: &mut Site, top: &mut Top, n: usize, walls: &[usize]) {
    let seed = s.t.lots[n].seed; s.rng = Rng(seed ^ 0x5a1e); let (area, fine) = (top.w * top.d, top.near);
    if top.o.1 == PITCH[3] + 1 && top.o.0 + top.w > PITCH[0] && top.o.0 <= PITCH[2] { // the best seats in town: nothing stands between them and the match
        let c = plastic(s.sweet()); for _ in 0..2 { s.set(top, 4, 0.5, 0.5, false, |s| seat(s, c)); } return;
    }
    let tanks = if s.rng.chance(if fine { 0.15 } else { 0.4 }) { 0 } else if area >= 4 && s.rng.chance(0.2) { 2 } else { 1 };
    for _ in 0..tanks {
        let r = s.rng.r(0.64, 0.8); let h = if s.rng.chance(0.3) { s.rng.r(0.8, 1.4) } else { s.rng.r(0.16, 0.42) };
        if let Some((p, yaw)) = top.edge(&mut s.rng, r * 2.1, r * 2.1, true, true) { if s.free(v2(p.x, p.z), r, p.y + 0.1, p.y + h + r) { s.put(p, yaw, |s| cistern(s, r, h, fine)); } }
    }
    let building = area >= 2 && s.rng.chance(if fine { 0.14 } else { 0.12 }); if building { next_floor(s, top, walls, fine); } else { rim(s, top, walls); }
    if area >= 2 && s.rng.chance(if fine { 0.25 } else { 0.12 }) {
        let (w, d) = (s.rng.r(2.3, 2.8), s.rng.r(2.0, 2.5)); if let Some((p, yaw)) = top.edge(&mut s.rng, w, d, true, false) { s.put(p, yaw, |s| lean_to(s, w, d, fine)); }
    } else if area >= 3 && s.rng.chance(0.2) { if let Some((p, yaw)) = top.edge(&mut s.rng, 1.5, 1.5, true, true) { s.put(p, yaw, hatch); } }
    let want = if fine { (area as f32 * s.rng.r(0.25, 0.7) + 0.55) as usize } else { (area as f32 * 0.4 * s.rng.f() + 0.3) as usize };
    let kinds: &[u8] = if !fine { &[0, 0, 1] } else if building { &[0, 0, 1, 2, 5, 5, 6, 7, 7] } else { &[0, 0, 0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13] };
    for _ in 0..want {
        let kind = s.rng.pick(kinds);
        let (w, d, blocks) = match kind {
            0 => (if s.rng.chance(0.5) { 2.5 } else { 4.2 }, 0.5, false), 1 => (0.3, 0.3, false), 2 => (s.rng.r(0.8, 1.3), 0.3, true), 3 => (0.8, 0.8, true), 4 => (0.5, 0.5, true),
            5 => (1.05, 0.7, true), 6 => (1.6, 1.3, true), 7 => (0.95, 0.6, true), 8 => (1.0, 1.0, true), 9 => (1.9, 1.7, true), 10 => (2.1, 2.1, true), 11 => (0.9, 0.6, true),
            12 => (1.3, 0.55, true), _ => (1.7, 1.7, true)
        };
        let Some((p, yaw)) = top.edge(&mut s.rng, w, d, false, blocks) else { continue };
        s.put(p, yaw, |s| match kind {
            0 => washing(s, v3(-w * 0.5, 1.8, 0.0), v3(w * 0.5, 1.8, 0.0), true), 1 => s.frame(Mat4::from_rotation_y(-yaw), aerial), 2 => tins(s, w), 3 => tyre(s), 4 => football(s.k, 0.0, 0.11, 0.0),
            5 => { let h = s.rng.r(0.4, 0.9); heap(s, 1, w, h, d); s.block(0.0, 0.0, w, d, 0.0, h, true); } 6 => sand(s), 7 => bags(s), 8 => s.frame(Mat4::from_rotation_y(-yaw), dish_big),
            9 => table_set(s), 10 => pool(s), 11 => grill(s), 12 => speakers(s), _ => sunbath(s)
        });
    }
}
/// A parapet, a railing or only a kerb along some of the edges. On the roofs behind it is always a kerb: low enough to step over, so it need not be solid.
fn rim(s: &mut Site, top: &mut Top, walls: &[usize]) {
    let style = s.rng.below(10); if style > 3 { return; } let c = s.sweet();
    let (style, h) = if !top.near || style == 3 { (style % 2, 0.25) } else if style == 2 { (2, 0.95) } else { (style, s.rng.r(0.5, 0.85)) };
    let on_sides: [bool; 4] = std::array::from_fn(|_| s.rng.chance(if top.near { 0.5 } else { 0.6 }));
    // one stretch always stays open, the one with the shortest way down
    let way_out = walls.iter().copied().min_by(|&a, &b| { let d = |f: usize| s.t.fronts[f].y1 - s.t.fronts[f].g0.max(s.t.fronts[f].g1); d(a).total_cmp(&d(b)) });
    let mut runs: Vec<(usize, f32, [Vec2; 2], [Vec2; 2])> = Vec::new(); // what is in line makes one solid: its side, where it ends, and the corners at both ends
    for &w in walls {
        let f = &s.t.fronts[w]; let (xf, x0, x1) = (f.xf * Mat4::from_translation(v3(0.0, f.y1, 0.0)), f.x0, f.x1);
        if !on_sides[f.side] || Some(w) == way_out || f.y1 - f.g0.max(f.g1) < 1.7 { continue; }
        let r = top.strip(f, 0.0, 1.0, -0.16, 0.0); if top.gates.iter().any(|g| meet(&r, &[g.x, g.x, g.y, g.y], 0.75)) || top.busy.iter().any(|b| meet(&r, b, 0.0)) { continue; }
        top.busy.push(r); let mid = (x0 + x1) * 0.5; let end = |x: f32| [0.0, -0.14].map(|z| { let p = f.at(x, 0.0, z); v2(p.x, p.z) }); let (a, b) = (end(x0), end(x1));
        match runs.last_mut() {
            Some(e) if e.0 == f.side && (e.1 - x0).abs() < 0.01 && (b[0] - e.2[0]).normalize().perp_dot(a[0] - e.2[0]).abs() < 0.06 => { e.1 = x1; e.3 = b; }
            _ => runs.push((f.side, x1, a, b)),
        }
        s.frame(xf, |s| {
            match style {
                2 => {
                    let m = plastic(c).shade(0.85); for y in [0.1, 0.92] { s.k.cyl(m, 0.02, 0.02, v3(x0, y, -0.07), v3(x1, y, -0.07), 4, false); } let n = ((x1 - x0) / 0.32) as usize;
                    for i in 0..=n { let x = x0 + (x1 - x0) * i as f32 / n as f32; s.k.cyl(m, 0.011, 0.011, v3(x, 0.0, -0.07), v3(x, 0.92, -0.07), 3, false); }
                }
                1 => { on(s.k, paint(c), x1 - x0, h, 0.13, mid, 0.0, -0.07); on(s.k, SLAB, x1 - x0, 0.05, 0.2, mid, h, -0.07); }
                _ => on(s.k, BRICK, x1 - x0, h, 0.13, mid, 0.0, -0.07),
            }
        });
    }
    if h > 0.3 { for (.., a, b) in runs { s.solid(Solid::quad([a[0], a[1], b[1], b[0]], top.y - 0.06, top.y + h, 0.0, true)); if style == 2 { s.gaps(); } } }
}
/// The floor that will be built one day: columns with the iron still sticking out, and brick walls that stop halfway.
fn next_floor(s: &mut Site, top: &mut Top, walls: &[usize], fine: bool) {
    let tall = s.rng.r(1.1, 2.5); let mut posts: Vec<Vec2> = Vec::new();
    for &w in walls {
        let f = &s.t.fronts[w]; let (xf, x0, x1) = (f.xf * Mat4::from_translation(v3(0.0, f.y1, 0.0)), f.x0, f.x1); if f.y1 - f.g0.max(f.g1) < 1.7 { continue; }
        for c in [x0 + 0.12, x1 - 0.12].map(|x| { let c = f.at(x, 0.0, -0.13); v2(c.x, c.z) }) {
            if posts.iter().all(|p| p.distance(c) > 0.5) {
                posts.push(c); let h = tall + s.rng.r(-0.25, 0.2); let y = top.y;
                s.put(v3(c.x, y, c.y), 0.0, |s| {
                    on(s.k, CONC, 0.2, h, 0.2, 0.0, 0.0, 0.0);
                    for (x, z) in [(-0.06, -0.06), (0.06, -0.05), (0.0, 0.06)] {
                        let e = s.rng.r(0.35, 0.8); let (a, b) = (s.rng.r(-0.05, 0.05), s.rng.r(-0.05, 0.05)); s.k.cyl(RUST, 0.013, 0.013, v3(x, h, z), v3(x + a, h + e, z + b), 3, false);
                    }
                });
            }
        }
        if !fine || s.rng.chance(0.4) { continue; }
        let r = top.strip(&s.t.fronts[w], 0.0, 1.0, -0.2, 0.0); if top.gates.iter().any(|g| meet(&r, &[g.x, g.x, g.y, g.y], 0.75)) || top.busy.iter().any(|b| meet(&r, b, 0.0)) { continue; }
        top.busy.push(r); let (a, b) = (x0 + 0.22, x1 - 0.22); let kind = s.rng.pick(&[0, 1, 1, 2]); let h = tall * s.rng.r(0.55, 1.0); let mid = (a + b) * 0.5;
        s.frame(xf, |s| {
            let z = -0.13; let sill = h.min(0.9); on(s.k, BRICK, b - a, sill, 0.13, mid, 0.0, z);
            if h < 1.2 { s.block(mid, z, b - a, 0.14, 0.0, sill, true); return; }
            // piers either side of a window, open or boarded up, or a wall that comes down in steps
            if kind == 0 || kind == 1 && h > 1.6 {
                let g = s.rng.r(0.45, 0.65); s.block(mid, z, b - a, 0.14, 0.0, if kind == 0 { sill } else { h }, true);
                for (x, w) in [((a + mid - g) * 0.5, mid - g - a), ((b + mid + g) * 0.5, b - mid - g)] {
                    on(s.k, BRICK, w, h - sill, 0.13, x, sill, z); if kind == 0 { s.block(x, z, w, 0.14, sill, h, true); }
                }
                if h > 1.6 { on(s.k, CONC, b - a, 0.16, 0.15, mid, h - 0.02, z); }
                if kind == 0 { return; }
                for y in row(h - sill, 0.2) {
                    let (m, t) = (BOARD.shade(s.rng.r(0.7, 1.0)), s.rng.r(-0.04, 0.04)); s.k.bxr(m, g * 2.0 + 0.2, 0.17, 0.03, mid, (h + sill) * 0.5 + y, z + 0.08, 0.0, 0.0, t);
                }
            } else {
                let n = 4; let left = s.rng.chance(0.5);
                for i in 0..n {
                    let w = (b - a) / n as f32; let e = (h - sill) * (n - i) as f32 / n as f32; let x = if left { a + w * (i as f32 + 0.5) } else { b - w * (i as f32 + 0.5) };
                    on(s.k, BRICK, w, e, 0.13, x, sill, z);
                }
                // for the feet it is a slope
                let (m, low) = (s.k.base, sill + (h - sill) * 0.2); let p = |x: f32, z: f32| { let q = m.transform_point3(v3(x, 0.0, z)); v2(q.x, q.z) };
                let (l, r) = if left { (h, low) } else { (low, h) };
                s.solid(Solid::quad([p(a, z + 0.07), p(a, z - 0.07), p(b, z - 0.07), p(b, z + 0.07)], m.w_axis.y - 0.06, m.w_axis.y + l, r - l, true));
            }
        });
    }
}
/// The blue tank that stands on every roof in town, on its little brick plinth.
fn cistern(s: &mut Site, r: f32, h: f32, fine: bool) {
    let m = if s.rng.chance(0.8) { TUB.shade(s.rng.r(0.85, 1.1)) } else { TUB.tint(s.rng.pick(&[0x4f8fd6, 0x3b7cc4, 0x9fb3bf])) }; let b = if s.rng.chance(0.75) { BRICK } else { CONC };
    s.round(0.0, 0.0, r * 0.96, 0.0, h + r, false);
    if !fine { on(s.k, b, r * 1.64, h, r * 1.64, 0.0, 0.0, 0.0); turn(s.k, m, v3(0.0, h, 0.0), &[(0.8 * r, 0.0), (r, 0.86 * r), (0.0, 1.1 * r)], 8); return; }
    if h < 0.6 { on(s.k, b, r * 1.64, h - 0.06, r * 1.64, 0.0, 0.0, 0.0); } else { for x in [-1.0, 1.0] { on(s.k, b, 0.24, h - 0.06, r * 1.6, x * (r * 0.82 - 0.12), 0.0, 0.0); } }
    on(s.k, SLAB, r * 1.76, 0.06, r * 1.76, 0.0, h - 0.06, 0.0); s.k.cyl(PVC, 0.03, 0.03, v3(r * 0.5, h + 0.1, r * 0.75), v3(r * 0.5, 0.05, r * 0.95), 3, false);
    turn(s.k, m, v3(0.0, h, 0.0), &[(0.8 * r, 0.0), (0.93 * r, 0.77 * r), (r, 0.79 * r), (r, 0.89 * r), (0.0, 1.09 * r)], 10);
}
/// A sheet of something with an upper and a lower side: corners left to right along the front, then the back.
fn sheet(k: &mut Kit, m: Mat, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
    let t = Vec3::Y * 0.035; k.quad(m, a, b, c, d); k.quad(m.shade(0.8), d - t, c - t, b - t, a - t); for (p, q) in [(a, b), (b, c), (c, d), (d, a)] { k.quad(m.shade(0.7), p - t, q - t, q, p); }
}
/// Corrugated iron on four posts, with something under it.
fn lean_to(s: &mut Site, w: f32, d: f32, fine: bool) {
    let (x, z) = (w * 0.5, d * 0.5); let (hi, lo) = (2.62, 2.24);
    let m = match s.rng.below(5) { 0 | 1 => CORR, 2 => CORR.shade(0.75), 3 => RUST.shade(1.2), _ => mat(L_CORR, s.rng.pick(&[0x9fd6c4, 0xf2b8a0, 0xa9c8ea]), 0.0, 0.3) };
    let p = if s.rng.chance(0.5) { WOODP } else { GREY };
    sheet(s.k, m, v3(-x - 0.15, lo - 0.02, z + 0.2), v3(x + 0.15, lo - 0.02, z + 0.2), v3(x + 0.15, hi + 0.03, -z), v3(-x - 0.15, hi + 0.03, -z));
    for (a, b, h) in [(-x, z, lo), (x, z, lo), (-x, -z + 0.05, hi), (x, -z + 0.05, hi)] { s.k.cyl(p, 0.035, 0.035, v3(a, 0.0, b), v3(a, h - 0.03, b), 4, false); }
    for (b, h) in [(z, lo), (-z + 0.05, hi)] { beam(s.k, p, v3(-x, h - 0.07, b), v3(x, h - 0.07, b), 0.05, 0.07); } if !fine { return; }
    match s.rng.below(5) {
        0 | 1 => { let c = cloth(s.sweet()); hammock(s.k, c, v3(-x, 1.5, -0.1), v3(x, 1.5, -0.1)); }
        2 => {
            let c = s.sweet();
            s.put(v3(-x + 0.5, 0.0, -z + 0.45), 0.0, |s| {
                on(s.k, WHITE, 0.62, 0.86, 0.6, 0.0, 0.0, 0.0); s.k.bx(DARK, 0.42, 0.02, 0.42, 0.0, 0.87, 0.0); s.block(0.0, 0.0, 0.62, 0.6, 0.0, 0.86, true);
            });
            on(s.k, plastic(c), 0.4, 0.3, 0.55, 0.2, 0.0, -z + 0.4);
        }
        3 => {
            let (c, r) = (plastic(if s.rng.chance(0.6) { 0xf2efe8 } else { s.rng.pick(&SWEET) }), s.rng.r(-0.4, 0.4)); s.put(v3(-0.25, 0.0, -z + 0.5), r, |s| seat(s, c));
            let c = s.sweet(); on(s.k, plastic(c), 0.32, 0.27, 0.32, 0.35, 0.0, -z + 0.5); bottle(s.k, 0x3f7a3a, 0.35, 0.27, -z + 0.5, 0.24);
        }
        _ => { let (h, y) = (s.rng.r(0.4, 0.8), -z + 0.42); s.put(v3(0.1, 0.0, y), 0.0, |s| { heap(s, 2, 1.0, h, 1.0); s.block(0.0, 0.0, 1.0, 1.0, 0.0, h, true); }); }
    }
    if s.rng.chance(0.4) { bulbs(s, v3(-x, lo - 0.05, z + 0.06), v3(x, lo - 0.05, z + 0.06)); }
}
/// The little house at the top of the stairs, with the door to the roof in it.
fn hatch(s: &mut Site) {
    let c = s.sweet(); on(s.k, if s.rng.chance(0.5) { BRICK } else { paint(c) }, 1.44, 2.12, 1.44, 0.0, 0.0, 0.0); let m = Mat { tile: 1.0, ..mat(L_DOOR, s.rng.pick(&DOORS), 0.0, 0.0) };
    s.k.quad4(m, [v3(-0.4, 0.02, 0.73), v3(0.4, 0.02, 0.73), v3(0.4, 1.94, 0.73), v3(-0.4, 1.94, 0.73)], [v2(0.0, 0.0), v2(1.0, 0.0), v2(1.0, 1.0), v2(0.0, 1.0)]);
    sheet(s.k, CORR, v3(-0.9, 2.12, 0.98), v3(0.9, 2.12, 0.98), v3(0.9, 2.36, -0.85), v3(-0.9, 2.36, -0.85));
    for x in [-0.72, 0.72] { s.k.quad(BRICK, v3(x, 2.1, 0.72), v3(x, 2.1, -0.72), v3(x, 2.33, -0.72), v3(x, 2.14, 0.72)); } s.block(0.0, 0.0, 1.44, 1.44, 0.0, 2.2, true);
}
const WHITE: Mat = mat(L_FLAT, 0xf2efe8, 0.45, 0.0);
/// The white plastic chair the whole world sits on.
fn chair(k: &mut Kit, m: Mat) {
    k.bx(m, 0.44, 0.03, 0.42, 0.0, 0.43, 0.0); on(k, m, 0.44, 0.1, 0.025, 0.0, 0.78, -0.235);
    for x in [-0.15, 0.0, 0.15] { k.quad(m, v3(x - 0.045, 0.43, -0.2), v3(x + 0.045, 0.43, -0.2), v3(x + 0.045, 0.8, -0.235), v3(x - 0.045, 0.8, -0.235)); }
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] { k.cyl(m, 0.024, 0.03, v3(x * 0.25, 0.0, z * 0.23), v3(x * 0.2, 0.43, z * 0.18), 3, false); } on(k, m, 0.05, 0.022, 0.42, x * 0.235, 0.63, -0.02);
        k.cyl(m, 0.02, 0.02, v3(x * 0.215, 0.43, 0.17), v3(x * 0.235, 0.64, 0.17), 3, false);
    }
}
fn seat(s: &mut Site, m: Mat) { chair(s.k, m); s.block(0.0, 0.0, 0.44, 0.44, 0.0, 0.44, true); s.gaps(); }
fn table(k: &mut Kit, m: Mat) {
    k.bx(m, 0.74, 0.05, 0.74, 0.0, 0.715, 0.0); for (x, z) in [(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3)] { k.cyl(m, 0.026, 0.026, v3(x * 1.08, 0.0, z * 1.08), v3(x, 0.69, z), 4, false); }
}
/// A table with chairs, a sunshade over it more often than not, and bottles left from last night.
fn table_set(s: &mut Site) {
    let m = plastic(s.rng.pick(&[0xf2efe8, 0xf2efe8, 0xe5485d, 0xf6cd45])); table(s.k, m); let r = s.rng.r(0.0, TAU);
    for i in 0..s.rng.below(3) + 1 { let a = r + i as f32 * 2.1; let turn = a + PI + s.rng.r(-0.4, 0.4); s.put(v3(a.sin() * 0.68, 0.0, a.cos() * 0.62), turn, |s| seat(s, m)); }
    if s.rng.chance(0.6) { parasol(s, 1.15, 2.3); }
    for _ in 0..3 { let (x, z, c) = (s.rng.r(-0.28, 0.28), s.rng.r(-0.28, 0.28), s.rng.pick(&[0x3f7a3a, 0x7a4a22, 0xe5485d])); bottle(s.k, c, x, 0.737, z, 0.24); }
    s.block(0.0, 0.0, 0.8, 0.8, 0.0, 0.74, true);
}
fn bottle(k: &mut Kit, c: u32, x: f32, y: f32, z: f32, h: f32) { turn(k, mat(L_FLAT, c, 0.12, 0.0), v3(x, y, z), &[(h * 0.13, 0.0), (h * 0.13, h * 0.58), (h * 0.045, h * 0.76), (h * 0.045, h)], 6); }
/// A sunshade in two colours, `r` wide and `h` high.
fn parasol(s: &mut Site, r: f32, h: f32) {
    let (a, b) = (cloth(s.sweet()), cloth(s.rng.pick(&[0xf7f1e4, 0xf7f1e4, 0xf6cd45]))); s.k.cyl(GREY, 0.02, 0.02, v3(0.0, 0.0, 0.0), v3(0.0, h, 0.0), 5, false);
    let e = |i: usize, r: f32, y: f32| { let t = i as f32 / 8.0 * TAU; v3(t.sin() * r, y, t.cos() * r) };
    for i in 0..8 {
        let m = if i % 2 == 0 { a } else { b }; s.k.quad(m, e(i, r, h - 0.42), e(i + 1, r, h - 0.42), e(i + 1, 0.04, h), e(i, 0.04, h));
        s.k.quad(m.shade(0.94), e(i, r * 1.01, h - 0.56), e(i + 1, r * 1.01, h - 0.56), e(i + 1, r, h - 0.42), e(i, r, h - 0.42));
    }
}
/// A heap of sand with the shovel still in it.
fn sand(s: &mut Site) {
    let r = s.rng.r(0.55, 0.68); turn(s.k, SAND, Vec3::ZERO, &[(r, 0.0), (r * 0.86, r * 0.22), (r * 0.42, r * 0.58), (r * 0.12, r * 0.72), (0.0, r * 0.74)], 10);
    s.round(0.0, 0.0, r * 0.7, 0.0, r * 0.42, true);
    s.k.cyl(WOODP, 0.018, 0.018, v3(0.2, 0.3, 0.1), v3(0.48, 1.3, 0.2), 4, false); s.k.bxr(GREY, 0.2, 0.26, 0.02, 0.17, 0.28, 0.09, 0.0, 0.0, -0.27);
}
/// Bags of cement for the next floor, or of flour for the bakery.
fn bags(s: &mut Site) {
    let c = s.sweet(); let mut n = 0;
    for (y, m) in [(0.0, 3), (0.15, 3), (0.3, 2)] {
        for i in 0..m {
            n += 1; let (x, z, r) = ((i as f32 - (m - 1) as f32 * 0.5) * 0.3, s.rng.r(-0.03, 0.03), s.rng.r(-0.1, 0.1));
            s.put(v3(x, y, z), r, |s| {
                on(s.k, SACK.shade(0.9 + 0.1 * (n % 2) as f32), 0.29, 0.145, 0.52, 0.0, 0.0, 0.0); let m = cloth(c);
                s.k.quad(m, v3(-0.1, 0.147, 0.16), v3(0.1, 0.147, 0.16), v3(0.1, 0.147, -0.16), v3(-0.1, 0.147, -0.16)); s.k.rect_xy(m, -0.1, 0.1, 0.03, 0.12, 0.262);
            });
        }
    }
    s.block(0.0, 0.0, 0.92, 0.54, 0.0, 0.42, true);
}
/// Paint tins and the things that grow in them.
fn tins(s: &mut Site, w: f32) {
    let n = (w / 0.33) as usize; for i in 0..n { let (x, z) = (((i as f32 + 0.5) / n as f32 - 0.5) * w, s.rng.r(-0.04, 0.04)); if s.rng.chance(0.88) { s.put(v3(x, 0.0, z), 0.0, pot); } }
}
fn pot(s: &mut Site) {
    let (r, h, c) = (s.rng.r(0.1, 0.145), s.rng.r(0.18, 0.28), s.sweet()); turn(s.k, plastic(c), Vec3::ZERO, &[(r * 0.9, 0.0), (r, h)], 7);
    turn(s.k, SOIL, v3(0.0, h - 0.025, 0.0), &[(r * 0.98, 0.0), (0.0, 0.03)], 6);
    let g = LEAF.tint(s.rng.pick(&GREENS)); let (l, up) = (s.rng.r(0.18, 0.42), s.rng.r(0.5, 1.6));
    let f = if s.rng.chance(0.45) { Some(s.rng.pick(&[0xf0508c, 0xf6cd45, 0xffffff, 0xe5485d, 0xb07be0])) } else { None };
    for i in 0..6 {
        let a = i as f32 * 2.4 + s.rng.r(-0.4, 0.4); let d = v3(a.sin(), up * s.rng.r(0.6, 1.4), a.cos()).normalize(); let e = l * s.rng.r(0.7, 1.2);
        blade(s.k, g.shade(s.rng.r(0.75, 1.15)), v3(0.0, h - 0.01, 0.0), d, e, 0.09, e * 0.35, 2);
        if let (Some(c), true) = (f, i % 2 == 0) { let q = v3(0.0, h + 0.04, 0.0) + d * e * 0.9; s.k.cyl(g, 0.009, 0.006, v3(0.0, h - 0.02, 0.0), q, 3, false); bloom(s.k, plastic(c), q, 0.05); }
    }
}
const SOIL: Mat = mat(L_SAND, 0x6b4a34, 1.0, 0.0);
const GREENS: [u32; 5] = [0x3f7a2c, 0x5a9636, 0x2f6b3a, 0x7fae3f, 0x4a8a4a];
/// A flower: two little crossed squares.
fn bloom(k: &mut Kit, m: Mat, c: Vec3, r: f32) {
    for (u, v) in [(v3(r, 0.0, 0.0), v3(0.0, r * 0.5, r)), (v3(0.0, r * 0.6, r * 0.5), v3(r * 0.7, r * 0.5, -r * 0.6))] { face(k, m, [c - u - v, c + u - v, c + u + v, c - u + v], Vec3::Y); }
}
/// A painted tyre full of lettuce.
fn tyre(s: &mut Site) {
    let m = if s.rng.chance(0.7) { plastic(s.rng.pick(&SWEET)) } else { TIRE }; turn(s.k, m, Vec3::ZERO, &[(0.31, 0.0), (0.36, 0.06), (0.36, 0.15), (0.31, 0.2), (0.21, 0.2)], 11);
    turn(s.k, SOIL, v3(0.0, 0.17, 0.0), &[(0.25, 0.0), (0.0, 0.03)], 6);
    for i in 0..3 { let a = i as f32 * 2.1 + 0.4; s.put(v3(a.sin() * 0.12, 0.17, a.cos() * 0.12), a, lettuce); }
}
fn lettuce(s: &mut Site) {
    let g = LEAF.tint(s.rng.pick(&[0x86b83e, 0x9cc94e, 0x6ea53a, 0x7d3f5a]));
    for i in 0..6 { let a = i as f32 * 2.4; let up = 0.5 + i as f32 * 0.22; blade(s.k, g.shade(s.rng.r(0.85, 1.15)), Vec3::ZERO, v3(a.sin(), up, a.cos()).normalize(), 0.18, 0.16, 0.03, 2); }
}
/// A big dish. Every one in town looks at the same satellite.
fn dish_big(s: &mut Site) {
    let r = s.rng.r(0.5, 0.72); let c = if s.rng.chance(0.7) { 0xc9ccce } else { s.rng.pick(&[0xf08ab6, 0x7dcfa6, 0xf6cd45]) }; let m = mat(L_FLAT, c, 0.5, 0.0);
    s.k.cyl(GREY, 0.035, 0.035, Vec3::ZERO, v3(0.0, 0.8, 0.0), 5, false);
    s.frame(Mat4::from_translation(v3(0.0, 0.86, 0.0)) * Mat4::from_rotation_x(-0.72), |s| {
        turn(s.k, m, Vec3::ZERO, &[(0.0, 0.0), (r * 0.6, r * 0.09), (r, r * 0.29)], 12); let f = v3(0.0, r * 0.95, 0.0);
        for i in 0..3 { let a = i as f32 * TAU / 3.0; s.k.cyl(GREY, 0.01, 0.01, v3(a.sin() * r * 0.9, r * 0.22, a.cos() * r * 0.9), f, 3, false); }
        s.k.cyl(WHITE, 0.035, 0.035, f - Vec3::Y * 0.09, f + Vec3::Y * 0.02, 5, true);
    });
    s.round(0.0, 0.0, 0.3, 0.0, 1.2, false);
}
/// A television aerial, a little bent.
fn aerial(s: &mut Site) {
    let (h, t) = (s.rng.r(1.7, 3.1), s.rng.r(-0.06, 0.06)); let top = v3(t * h, h, 0.0); s.k.cyl(GREY, 0.018, 0.014, Vec3::ZERO, top, 3, false); let d = v3(-0.62, 0.02, -0.78);
    let e = v3(0.78, t, -0.62); s.k.cyl(GREY, 0.012, 0.012, top - d * 0.45, top + d * 0.75, 3, false);
    for i in 0..7 { let c = top + d * (-0.42 + 0.18 * i as f32); let (e, w) = (e * (0.46 - 0.035 * i as f32), d * 0.012); s.k.quad(GREY, c - e - w, c + e - w, c + e + w, c - e + w); }
}
/// An inflatable paddling pool with somebody's ball in it.
fn pool(s: &mut Site) {
    let r = 0.88; let (a, b) = (s.sweet(), s.sweet());
    for i in 0..3 { let y = i as f32 * 0.12; turn(s.k, plastic(if i % 2 == 0 { a } else { b }), v3(0.0, y, 0.0), &[(r, 0.0), (r + 0.08, 0.06), (r, 0.12)], 14); }
    turn(s.k, plastic(a), v3(0.0, 0.24, 0.0), &[(r, 0.12), (r - 0.08, 0.05)], 14); turn(s.k, mat(L_FLAT, 0x5fc4dc, 0.04, 0.0), v3(0.0, 0.29, 0.0), &[(r - 0.05, 0.0), (0.0, 0.001)], 14);
    beach_ball(s.k, 0.25, 0.42, 0.2); s.round(0.0, 0.0, r + 0.05, 0.0, 0.32, true);
}
fn beach_ball(k: &mut Kit, x: f32, y: f32, z: f32) {
    let c = [0xe5485d, 0xf7f1e4, 0x4c9fdd, 0xf7f1e4, 0xf6cd45, 0xf7f1e4];
    for i in 0..6 {
        let p = |a: f32, e: f32| { let t = (i as f32 + a) / 6.0 * TAU; v3(t.sin() * e.cos(), e.sin(), t.cos() * e.cos()) };
        for j in 0..4 {
            let (e, f) = ((j as f32 / 4.0 - 0.5) * PI, ((j + 1) as f32 / 4.0 - 0.5) * PI); let q = [p(0.0, e), p(1.0, e), p(1.0, f), p(0.0, f)];
            face(k, plastic(c[i]), q.map(|d| v3(x, y, z) + d * 0.18), p(0.5, (e + f) * 0.5));
        }
    }
}
/// Football: the other thing every roof has. White, with dark patches.
fn football(k: &mut Kit, x: f32, y: f32, z: f32) {
    k.ellipsoid(WHITE, Vec3::splat(0.11), v3(x, y, z), 8, false);
    for d in [v3(0.0, 1.0, 0.0), v3(0.9, 0.3, 0.3), v3(-0.3, 0.3, 0.9), v3(-0.8, 0.35, -0.4), v3(0.35, 0.3, -0.9), v3(0.3, -0.4, 0.85)] {
        let d = d.normalize(); let u = d.cross(v3(0.31, 0.2, 0.93)).normalize() * 0.036; let v = d.cross(u); let c = v3(x, y, z) + d * 0.107;
        face(k, DARK, [c - u - v, c + u - v, c + u + v, c - u + v], d);
    }
}
/// A brick barbecue, lit, with the first sausages on it.
fn grill(s: &mut Site) {
    on(s.k, BRICK, 0.8, 0.8, 0.52, 0.0, 0.0, 0.0); s.k.bx(DARK, 0.5, 0.3, 0.01, 0.0, 0.42, 0.262); s.k.bx(EMBER, 0.66, 0.03, 0.4, 0.0, 0.81, 0.0);
    for x in row(0.67, 0.112) { s.k.cyl(GREY, 0.009, 0.009, v3(x, 0.9, -0.25), v3(x, 0.9, 0.25), 3, false); } for x in [-0.37, 0.37] { on(s.k, BRICK, 0.06, 0.14, 0.52, x, 0.8, 0.0); }
    for (i, x) in row(0.6, 0.15).enumerate() { let m = plastic(if i % 2 == 0 { 0xc9543a } else { 0xf08ab6 }); s.k.cyl(m, 0.026, 0.026, v3(x, 0.93, -0.1), v3(x + 0.02, 0.93, 0.08), 5, false); }
    s.block(0.0, 0.0, 0.8, 0.52, 0.0, 0.9, true);
}
/// Loudspeakers, stacked for the weekend.
fn speakers(s: &mut Site) {
    for (x, h) in [(-0.33, 1.15), (0.33, 1.15)] {
        let c = s.sweet(); on(s.k, DARK, 0.6, h, 0.5, x, 0.0, 0.0);
        for (y, r) in [(0.33, 0.22), (0.8, 0.22)] {
            s.frame(Mat4::from_translation(v3(x, y, 0.255)) * Mat4::from_rotation_x(PI / 2.0), |s| {
                turn(s.k, plastic(c), Vec3::ZERO, &[(r + 0.03, 0.0), (r, 0.015)], 10); turn(s.k, GREY.shade(0.4), Vec3::ZERO, &[(r, 0.012), (0.0, -0.09)], 10);
            });
        }
    }
    s.block(0.0, 0.0, 1.26, 0.5, 0.0, 1.15, true);
}
/// Two striped deck chairs, facing the sun.
fn sunbath(s: &mut Site) {
    let c = s.sweet();
    for x in [-0.42, 0.42] {
        let r = s.rng.r(-0.15, 0.15);
        s.put(v3(x, 0.0, 0.0), r, |s| {
            for z in [-0.24, 0.24] { rod(s.k, WOODP, 0.018, v3(z, 0.0, 0.5), v3(z, 0.85, -0.45)); rod(s.k, WOODP, 0.018, v3(z, 0.0, -0.35), v3(z, 0.42, 0.42)); }
            for i in 0..6 {
                let p = |t: f32| v3(0.0, 0.34 - 0.12 * (t * PI).sin() + 0.48 * t, 0.42 - 0.84 * t); let (a, b) = (p(i as f32 / 6.0), p((i + 1) as f32 / 6.0));
                s.k.quad(cloth(if i % 2 == 0 { c } else { 0xf7f1e4 }), a - Vec3::X * 0.23, a + Vec3::X * 0.23, b + Vec3::X * 0.23, b - Vec3::X * 0.23);
            }
        });
    }
    s.block(0.0, 0.0, 1.3, 0.8, 0.0, 0.44, true); if s.rng.chance(0.4) { s.put(v3(0.0, 0.0, -0.5), 0.0, |s| parasol(s, 1.0, 2.2)); }
}
/// A cloth slung between two points.
fn hammock(k: &mut Kit, m: Mat, a: Vec3, b: Vec3) {
    let d = b - a; let s = d.cross(Vec3::Y).normalize(); let at = |t: f32| a + d * t - Vec3::Y * (0.85 * 4.0 * t * (1.0 - t));
    for (p, q) in [(a, at(0.14)), (b, at(0.86))] { for e in [-0.25, 0.25] { k.cyl(WIRE.shade(8.0), 0.007, 0.007, p, q + s * e, 3, false); } }
    for i in 0..8 {
        let (t, u) = (0.14 + 0.09 * i as f32, 0.23 + 0.09 * i as f32); let w = |t: f32| 0.28 + 0.2 * ((t - 0.14) / 0.72 * PI).sin(); let (p, q) = (at(t), at(u));
        let c = if i % 2 == 0 { m } else { m.shade(0.82) }; for e in [-1.0, 1.0] { let o = |t: f32| s * w(t) * e + Vec3::Y * 0.17; k.quad(c, p, q, q + o(u), p + o(t)); }
    }
}
/// A string of coloured bulbs, sagging.
fn bulbs(s: &mut Site, a: Vec3, b: Vec3) {
    let l = a.distance(b); let at = |t: f32| a.lerp(b, t) - Vec3::Y * 0.09 * l * 4.0 * t * (1.0 - t) * 0.6; let n = (l / 0.45) as usize + 1;
    for i in 0..4 { s.k.cyl(WIRE, 0.007, 0.007, at(i as f32 / 4.0), at((i + 1) as f32 / 4.0), 3, false); }
    for i in 1..n { let c = s.sweet(); turn(s.k, plastic(c).glow(0.22), at(i as f32 / n as f32) - Vec3::Y * 0.12, &[(0.0, 0.0), (0.045, 0.05), (0.02, 0.12)], 4); }
}
/// The week's washing on a line, all of it leaning with the breeze.
fn washing(s: &mut Site, a: Vec3, b: Vec3, posts: bool) {
    let (l, d) = (a.distance(b), (b - a).normalize()); let at = |x: f32| a + d * x - Vec3::Y * 0.12 * l * (x / l) * (1.0 - x / l);
    if posts { for p in [a, b] { s.k.cyl(GREY, 0.025, 0.025, v3(p.x, 0.0, p.z), p + Vec3::Y * 0.05, 5, false); } }
    for i in 0..4 { s.k.cyl(WIRE, 0.007, 0.007, at(l * i as f32 / 4.0), at(l * (i + 1) as f32 / 4.0), 3, false); } let wind = s.k.base.inverse().transform_vector3(BREEZE); let mut x = 0.25;
    while x < l - 0.45 {
        let kind = s.rng.below(7); let c = s.sweet(); let m = cloth(c); let gust = wind * s.rng.r(0.35, 1.0);
        let (w, h) = match kind { 0..=2 => (0.46, 0.6), 3 => (0.4, 0.5), 4 | 5 => (s.rng.r(0.6, 1.3), s.rng.r(0.8, 1.15)), _ => (0.42, 0.24) }; let w = w.min(l - x - 0.1);
        // a cloth hanging from u0..u1 along the line, from `y0` down to `y1`
        let hang = |k: &mut Kit, m: Mat, u0: f32, u1: f32, y0: f32, y1: f32| {
            let p = |u: f32, y: f32| at(x + u) - Vec3::Y * y + gust * y * (0.45 + 0.5 * y); let n = if y1 - y0 > 0.4 { 2 } else { 1 };
            for i in 0..n { let (e, f) = (y0 + (y1 - y0) * i as f32 / n as f32, y0 + (y1 - y0) * (i + 1) as f32 / n as f32); k.quad(m, p(u0, f), p(u1, f), p(u1, e), p(u0, e)); }
        };
        match kind {
            0..=2 => {
                hang(s.k, m, 0.08, w - 0.08, 0.0, h); for (u, v) in [(-0.06, 0.08), (w - 0.08, w + 0.06)] { hang(s.k, m.shade(0.9), u, v, 0.02, 0.2); }
                if kind == 0 { let c = cloth(s.rng.pick(&[0xf7f1e4, 0xf6cd45, 0x2f5fa8])); hang(s.k, c, w * 0.5 - 0.05, w * 0.5 + 0.05, -0.002, h * 0.98); }
            }
            3 => { hang(s.k, m, 0.0, w, 0.0, 0.2); hang(s.k, m, 0.0, w * 0.46, 0.2, h); hang(s.k, m, w * 0.54, w, 0.2, h); }
            4 | 5 => { hang(s.k, m, 0.0, w, 0.0, h); if kind == 5 { let c = s.sweet(); for i in 0..3 { let y = h * (0.62 + 0.13 * i as f32); hang(s.k, cloth(c), 0.0, w, y, y + h * 0.06); } } }
            _ => for i in 0..3 { let c = s.sweet(); hang(s.k, cloth(c), i as f32 * 0.15, i as f32 * 0.15 + 0.09, 0.0, h); }
        }
        x += w + s.rng.r(0.08, 0.3);
    }
}

// ───────────────────────── yards ─────────────────────────
/// A wooden bench with a back.
fn bench(s: &mut Site, c: u32, w: f32) {
    let k = &mut *s.k; let m = mat(L_WOOD, c, 0.0, 0.0);
    for x in [-1.0, 1.0] { on(k, CONC, 0.12, 0.42, 0.42, x * (w * 0.5 - 0.2), 0.0, 0.0); beam(k, GREY, v3(x * (w * 0.5 - 0.2), 0.4, -0.18), v3(x * (w * 0.5 - 0.2), 0.88, -0.27), 0.05, 0.04); }
    for z in [-0.13, 0.02, 0.17] { k.bx(m, w, 0.035, 0.13, 0.0, 0.44, z); } for (y, z) in [(0.62, -0.2), (0.8, -0.235)] { k.bxr(m, w, 0.13, 0.03, 0.0, y, z, -0.18, 0.0, 0.0); }
    s.block(0.0, 0.0, w, 0.5, 0.0, 0.44, true);
}
/// A lamp on a post `h` high that comes on at dusk.
fn lamp_post(s: &mut Site, h: f32) {
    let k = &mut *s.k; turn(k, CONC, Vec3::ZERO, &[(0.16, 0.0), (0.13, 0.3), (0.06, 0.36)], 8);
    k.cyl(GREY, 0.045, 0.035, v3(0.0, 0.3, 0.0), v3(0.0, h, 0.0), 6, false).cyl(GREY, 0.025, 0.025, v3(0.0, h, 0.0), v3(0.0, h + 0.15, 0.6), 5, false);
    turn(k, plastic(0x2f6f5a), v3(0.0, h + 0.05, 0.66), &[(0.24, 0.0), (0.15, 0.1), (0.04, 0.15)], 10); turn(k, LAMP, v3(0.0, h - 0.02, 0.66), &[(0.0, 0.0), (0.09, 0.06), (0.05, 0.12)], 8);
    s.round(0.0, 0.0, 0.12, 0.0, h, false); let p = s.k.base.transform_point3(v3(0.0, h - 0.12, 0.68)); s.lamps.push(Lamp::new(p));
}
/// Two points on the faces of opposite walls at height `h`, somewhere along the yard, for a string between them.
fn across(s: &mut Site, t: &Top, h: f32, east: bool, u: f32) -> Option<(Vec3, Vec3)> {
    let e = t.size();
    let hold = |v: f32| {
        let (a, b) = if east { (v2(0.0, v), v2(e.x, v)) } else { (v2(v, 0.0), v2(v, e.y)) }; let (p, q) = (t.at(a).0, t.at(b).0); let d = (q - p).normalize();
        let wall = |p: Vec3, d: Vec3| (0..5).map(|i| i as f32 * 0.12).find(|x| { let c = p + d * *x; !s.free(v2(c.x, c.z), 0.02, p.y + h, p.y + h + 0.1) }).map(|x| p + d * x);
        let clear = (1..20).all(|i| { let c = p.lerp(q, i as f32 / 20.0); s.free(v2(c.x, c.z), 0.05, p.y + h - 0.6, p.y + h + 0.1) }); if clear { wall(p, -d).zip(wall(q, d)) } else { None }
    };
    let l = if east { e.y } else { e.x };
    (0..12).find_map(|i| hold(l * (u + 0.07 * (i / 2) as f32 * if i % 2 == 0 { 1.0 } else { -1.0 }).clamp(0.06, 0.94))).map(|(p, q)| (p + Vec3::Y * h, q + Vec3::Y * h))
}
fn yards(s: &mut Site) {
    let any = 15; let mut n = 0; let mut yard = |s: &mut Site, i: usize, j: usize, w: usize, d: usize| { n += 1; s.rng = Rng(0x9a7d + n); plot(s, i, j, w, d, false) };
    // the barber works outside when it is hot, and it is always hot
    let mut t = yard(s, 15, 43, 4, 3); s.set(&mut t, any, 2.7, 1.7, false, open_air_barber);
    s.set(&mut t, any, 1.9, 0.6, false, |s| for x in [-0.62, 0.0, 0.62] {
        let (c, r) = (plastic(s.sweet()), s.rng.r(-0.3, 0.3)); s.put(v3(x, 0.0, 0.0), r, |s| seat(s, c));
    });
    s.set(&mut t, any, 1.8, 1.7, false, table_set); s.set(&mut t, any, 1.5, 0.3, false, |s| tins(s, 1.5)); s.set(&mut t, any, 1.2, 0.3, false, |s| tins(s, 1.2));
    s.set(&mut t, any, 0.4, 0.4, true, |s| lamp_post(s, 3.6)); for u in [0.3, 0.68] { if let Some((a, b)) = across(s, &t, 3.9, true, u) { bulbs(s, a, b); } }
    let (p, yaw, _) = t.at(t.size() * v2(0.4, 0.58)); s.put(p, yaw + 1.2, hopscotch);
    // the laundry: basins, baskets, and all the sheets of the lower town
    let mut t = yard(s, 30, 43, 4, 3); s.set(&mut t, any, 2.6, 0.75, true, basins);
    s.set(&mut t, any, 1.2, 0.7, false, |s| for (x, z) in [(-0.32, 0.0), (0.3, 0.06)] {
        let c = s.sweet(); turn(s.k, plastic(c), v3(x, 0.0, z), &[(0.2, 0.0), (0.28, 0.3), (0.25, 0.3), (0.0, 0.25)], 10);
        for _ in 0..4 { let c = cloth(s.sweet()); let (a, b) = (s.rng.r(-0.1, 0.1), s.rng.r(-0.1, 0.1)); lump(s.k, c, 0.3, 0.16, 0.24, x + a, 0.24, z + b); } s.round(x, z, 0.26, 0.0, 0.36, true);
    });
    s.set(&mut t, any, 1.4, 0.5, false, |s| {
        let c = cloth(s.sweet()); s.k.bx(c, 1.25, 0.04, 0.36, 0.0, 0.88, 0.0); for e in [-1.0, 1.0] { rod(s.k, GREY, 0.014, v3(-0.4 * e, 0.0, 0.14 * e), v3(0.4 * e, 0.86, 0.14 * e)); }
        lump(s.k, plastic(0x4c9fdd), 0.13, 0.12, 0.24, 0.32, 0.9, 0.0); s.block(0.0, 0.0, 1.25, 0.36, 0.0, 0.9, true);
    });
    s.set(&mut t, any, 1.6, 1.6, true, |s| cistern(s, 0.76, 1.3, true)); s.set(&mut t, any, 0.4, 0.4, true, |s| lamp_post(s, 3.5));
    for (h, east, u) in [(3.35, true, 0.3), (3.6, true, 0.52), (3.4, true, 0.75), (3.9, false, 0.4), (4.2, false, 0.7)] { if let Some((a, b)) = across(s, &t, h, east, u) { washing(s, a, b, false); } }
    // the hammock yard: nothing whatever happens here, on purpose
    let mut t = yard(s, 9, 9, 4, 3);
    for c in [0xf08ab6, 0x4c9fdd] {
        s.set(&mut t, any, 3.0, 1.0, false, |s| {
            for x in [-1.4, 1.4] { s.k.cyl(BARK, 0.075, 0.06, v3(x, 0.0, 0.0), v3(x, 1.75, 0.0), 6, true); s.round(x, 0.0, 0.1, 0.0, 1.75, false); }
            hammock(s.k, cloth(c), v3(-1.38, 1.6, 0.0), v3(1.38, 1.6, 0.0));
        });
    }
    for h in [7.2, 5.8, 6.6] { s.set(&mut t, any, 0.8, 0.8, true, |s| palm(s, h)); }
    s.set(&mut t, any, 1.6, 1.5, false, |s| {
        table(s.k, plastic(0xf6cd45));
        for (x, z) in [(-0.16, 0.1), (0.18, -0.08)] {
            ball(s.k, plastic(0x7a9a3a), x, 0.74, z, 0.1); s.k.bx(plastic(CREAM), 0.1, 0.02, 0.1, x, 0.93, z); rod(s.k, plastic(0xe5485d), 0.008, v3(x, 0.9, z), v3(x + 0.05, 1.1, z + 0.02));
        }
        let c = plastic(0xf2efe8); s.put(v3(-0.1, 0.0, 0.62), PI, |s| seat(s, c)); s.put(v3(0.66, 0.0, 0.0), -1.4, |s| { seat(s, c); guitar(s); });
        s.block(0.0, 0.0, 0.78, 0.78, 0.0, 0.74, true);
    });
    s.set(&mut t, any, 0.4, 0.4, true, |s| lamp_post(s, 3.6)); for u in [0.25, 0.6] { if let Some((a, b)) = across(s, &t, 3.8, false, u) { bulbs(s, a, b); } }
    // the fountain court, paved for dancing
    let mut t = yard(s, 43, 15, 5, 4); let c = t.at(t.size() * 0.5).0; let old = s.k.push(Mat4::from_translation(v3(c.x, 0.0, c.z))); fan(s.k, MOSAIC, 0.0, 3.6, 0.0, TAU, 36, c.y + 0.012);
    fan(s.k, TILES.tint(0x4f8fca), 3.6, 3.8, 0.0, TAU, 36, c.y + 0.012); fan(s.k, TILES.tint(0xf2b53f), 0.0, 0.5, 0.0, TAU, 16, c.y + 0.016); s.k.pop(old);
    s.set(&mut t, any, 3.3, 1.75, true, fountain);
    s.set(&mut t, any, 1.9, 1.9, false, |s| {
        turn(s.k, CONC, Vec3::ZERO, &[(0.98, 0.0), (0.98, 0.42), (0.78, 0.42), (0.78, 0.3)], 12); turn(s.k, SOIL, v3(0.0, 0.32, 0.0), &[(0.8, 0.0), (0.0, 0.06)], 10);
        s.round(0.0, 0.0, 0.98, 0.0, 0.42, true); s.frame(Mat4::from_translation(v3(0.0, 0.3, 0.0)), |s| flamboyant(s, 6.4, 3.5));
    });
    for _ in 0..3 { s.set(&mut t, any, 1.8, 0.55, false, |s| { let c = s.rng.pick(&[0xb5653a, 0x3f7f8a, 0xc99a4a]); bench(s, c, 1.7) }); }
    for _ in 0..2 { s.set(&mut t, any, 0.4, 0.4, true, |s| lamp_post(s, 3.6)); } s.set(&mut t, any, 1.6, 0.3, false, |s| tins(s, 1.6));
    // the kitchen garden, and whoever keeps the birds off it
    let mut t = yard(s, 52, 32, 3, 4); s.set(&mut t, any, 1.9, 1.9, true, bananas); s.set(&mut t, any, 1.7, 1.7, true, bananas); for _ in 0..2 { s.set(&mut t, any, 2.4, 0.95, false, vegetable_bed); }
    for _ in 0..5 { s.set(&mut t, any, 0.76, 0.76, false, tyre); } s.set(&mut t, any, 0.9, 0.5, true, scarebear); s.set(&mut t, any, 0.7, 1.3, false, barrow);
    s.set(&mut t, any, 1.4, 0.3, false, |s| tins(s, 1.4)); s.set(&mut t, any, 0.4, 0.4, true, |s| lamp_post(s, 3.5));
    let t = yard(s, 27, 2, 10, 4); lookout(s, t); let t = yard(s, 5, 19, 8, 10); pitch(s, t);
}
/// The barber's summer branch: a chair, a mirror on the wall, an awning, and the pole that turns in everybody's head.
fn open_air_barber(s: &mut Site) {
    for i in 0..9 {
        let x = -1.35 + 0.3 * i as f32; sheet(s.k, cloth(if i % 2 == 0 { 0xe5485d } else { 0xf7f1e4 }), v3(x, 2.3, 0.75), v3(x + 0.3, 2.3, 0.75), v3(x + 0.3, 2.75, -0.82), v3(x, 2.75, -0.82));
    }
    for x in [-1.3, 1.3] { rod(s.k, GREY, 0.02, v3(x, 2.3, 0.72), v3(x, 2.05, -0.82)); }
    s.k.bx(plastic(0x4c9fdd), 1.1, 0.9, 0.04, 0.0, 1.5, -0.82).rect_xy(MIRROR, -0.5, 0.5, 1.1, 1.9, -0.795); s.k.bx(BOARD, 1.3, 0.04, 0.26, 0.0, 0.96, -0.7);
    for i in 0..5 { let c = s.sweet(); bottle(s.k, c, -0.5 + 0.2 * i as f32, 0.98, -0.7, 0.2); } s.put(v3(0.0, 0.0, 0.1), PI + 0.4, barber_chair);
    let (x, z) = (1.15, -0.6); turn(s.k, CHROME, v3(x, 0.0, z), &[(0.16, 0.0), (0.05, 0.06), (0.05, 0.7), (0.13, 0.72), (0.13, 0.8)], 8);
    for i in 0..8 {
        let (y, h) = (0.8 + i as f32 * 0.1, 0.1);
        for j in 0..6 {
            let p = |a: i32, b: f32| { let t = (j + a) as f32 / 6.0 * TAU; v3(x + t.sin() * 0.1, y + h * b, z + t.cos() * 0.1) };
            s.k.quad(plastic([0xe5485d, 0xf7f1e4, 0x2f5fa8][(i + j as usize) % 3]).glow(0.03), p(0, 0.0), p(1, 0.0), p(1, 1.0), p(0, 1.0));
        }
    }
    turn(s.k, CHROME, v3(x, 1.6, z), &[(0.13, 0.0), (0.13, 0.07), (0.0, 0.17)], 8); s.round(x, z, 0.14, 0.0, 1.7, false);
}
/// Two concrete basins with a ribbed end for scrubbing, a tap each, and suds.
fn basins(s: &mut Site) {
    let rims = [(0.0, 0.31, 1.2, 0.06), (0.0, -0.31, 1.2, 0.06), (-0.57, 0.0, 0.06, 0.62), (0.57, 0.0, 0.06, 0.62), (0.1, 0.0, 0.05, 0.6)];
    for x in [-0.65, 0.65] {
        on(s.k, CONC, 0.3, 0.55, 0.5, x, 0.0, 0.0); on(s.k, CONC, 1.2, 0.05, 0.68, x, 0.55, 0.0); for (a, b, w, d) in rims { on(s.k, CONC.shade(1.05), w, 0.3, d, x + a, 0.58, b); }
        s.k.rect_xy(TILES.tint(0xf7f1e4), x - 0.6, x + 0.6, 0.9, 1.5, -0.35);
        let w = mat(L_FLAT, 0x8fd3e0, 0.06, 0.0); s.k.quad(w, v3(x - 0.55, 0.8, 0.28), v3(x + 0.08, 0.8, 0.28), v3(x + 0.08, 0.8, -0.28), v3(x - 0.55, 0.8, -0.28));
        for i in 0..5 { on(s.k, CONC, 0.03, 0.03 + 0.004 * i as f32, 0.54, x + 0.18 + i as f32 * 0.08, 0.76 + 0.016 * i as f32, 0.0); }
        s.k.cyl(CHROME, 0.016, 0.016, v3(x - 0.25, 1.15, -0.34), v3(x - 0.25, 1.12, -0.12), 5, false);
        for i in 0..5 {
            let (a, b, r) = (s.rng.r(-0.5, 0.0), s.rng.r(-0.2, 0.2), s.rng.r(0.05, 0.1)); lump(s.k, plastic(0xffffff), r * 2.0, r, r * 2.0, x + a, 0.8, b);
            if i < 2 { lump(s.k, plastic(0xffffff), r * 1.4, r, r * 1.4, x + a * 0.8, 0.8 + r * 0.6, b); }
        }
    }
    s.block(0.0, 0.0, 2.5, 0.68, 0.0, 0.88, true); let c = s.sweet(); turn(s.k, plastic(c), v3(0.0, 0.0, 0.2), &[(0.11, 0.0), (0.15, 0.27), (0.13, 0.27), (0.0, 0.2)], 8);
}
/// A small guitar leaning on whatever is there.
fn guitar(s: &mut Site) {
    s.frame(Mat4::from_translation(v3(0.36, 0.02, 0.1)) * Mat4::from_rotation_z(0.16) * Mat4::from_rotation_y(0.5) * Mat4::from_rotation_x(-0.12), |s| {
        let m = mat(L_FLAT, 0xd98a3f, 0.25, 0.0); for (y, r) in [(0.17, 0.17), (0.38, 0.12)] { s.k.cyl(m, r, r, v3(0.0, y, -0.035), v3(0.0, y, 0.035), 12, true); }
        s.k.cyl(DARK, 0.045, 0.045, v3(0.0, 0.3, 0.0), v3(0.0, 0.3, 0.037), 8, true).bx(DARK, 0.04, 0.42, 0.02, 0.0, 0.66, 0.035).bx(m.shade(0.6), 0.07, 0.12, 0.02, 0.0, 0.92, 0.03)
            .bx(DARK, 0.1, 0.015, 0.012, 0.0, 0.13, 0.04);
    });
}
/// The fountain on the wall: a red bear's head that has been spouting into its basin since before anybody can remember.
fn fountain(s: &mut Site) {
    let z = -0.78; let k = &mut *s.k; let white = TILES.tint(0xf7f1e4); k.bx(CONC, 3.2, 2.7, 0.14, 0.0, 1.35, z).rect_xy(white, -1.48, 1.48, 0.1, 2.55, z + 0.075);
    k.bx(SLAB, 3.4, 0.12, 0.24, 0.0, 2.74, z + 0.03); let blue = TILES.tint(0x2f6fb5);
    for i in 0..11 {
        for j in 0..9 {
            if (i + j) % 2 != 0 { continue; } let (x, y, r) = (-1.35 + i as f32 * 0.27, 0.24 + j as f32 * 0.27, 0.125); let q = z + 0.08;
            k.quad(if (i / 2 + j / 2) % 3 == 0 { TILES.tint(0xf2b53f) } else { blue }, v3(x, y - r, q), v3(x + r, y, q), v3(x, y + r, q), v3(x - r, y, q));
        }
    }
    for (x0, x1, y0, y1) in [(-1.5, 1.5, 2.45, 2.56), (-1.5, -1.42, 0.1, 2.5), (1.42, 1.5, 0.1, 2.5)] { k.rect_xy(blue, x0, x1, y0, y1, z + 0.084); }
    sweep(k, CONC, v3(0.0, 0.0, z), &[(1.42, 0.0), (1.42, 0.5), (1.5, 0.5), (1.5, 0.6), (1.24, 0.6), (1.24, 0.3)], 16, PI, TAU);
    sweep(k, blue, v3(0.0, 0.0, z), &[(1.426, 0.18), (1.426, 0.4)], 16, PI, TAU); let water = mat(L_FLAT, 0x7fd0de, 0.05, 0.0);
    sweep(k, water, v3(0.0, 0.0, z), &[(1.25, 0.48), (0.0, 0.485)], 16, PI, TAU);
    let red = mat(L_FLAT, 0xe0344c, 0.12, 0.0); let (y, f) = (1.72, z + 0.2); k.ellipsoid(red, v3(0.38, 0.36, 0.26), v3(0.0, y, f), 14, false);
    for x in [-0.28, 0.28] { k.ellipsoid(red, v3(0.13, 0.13, 0.09), v3(x, y + 0.31, f - 0.04), 9, false).ellipsoid(DARK, v3(0.035, 0.045, 0.02), v3(x * 0.52, y + 0.09, f + 0.235), 6, false); }
    k.ellipsoid(red.shade(1.12), v3(0.17, 0.13, 0.12), v3(0.0, y - 0.08, f + 0.22), 10, false).ellipsoid(DARK, v3(0.045, 0.03, 0.03), v3(0.0, y - 0.01, f + 0.33), 6, false);
    turn(k, GOLD, v3(0.0, y + 0.33, f), &[(0.17, 0.0), (0.2, 0.12)], 10);
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0; let p = |a: f32, r: f32, h: f32| v3(a.sin() * r, y + h, f + a.cos() * r);
        spike(k, GOLD, p(a - 0.5, 0.19, 0.44), p(a + 0.5, 0.19, 0.44), p(a, 0.23, 0.6), v3(a.sin(), 0.2, a.cos()));
    }
    let jet = |t: f32| v3(0.0, y - 0.13 + 0.12 * t - 1.24 * t * t, f + 0.32 + 0.5 * t); let foam = mat(L_FLAT, 0xd8f2f6, 0.08, 0.0).glow(0.03);
    for i in 0..7 { k.cyl(foam, 0.03 + 0.003 * i as f32, 0.033 + 0.003 * i as f32, jet(i as f32 / 7.0), jet((i + 1) as f32 / 7.0), 6, false); } let e = jet(1.0);
    for r in [0.12, 0.26, 0.44] { turn(k, foam, v3(e.x, 0.488, e.z), &[(r, 0.0), (r - 0.035, 0.006)], 12); }
    for i in 0..6 { let a = i as f32 * 1.05; lump(k, foam, 0.07, 0.06, 0.07, e.x + a.sin() * 0.1, 0.485, e.z + a.cos() * 0.1); }
    s.block(0.0, z + 0.65, 2.6, 1.3, 0.0, 0.6, true); s.block(0.0, z, 3.2, 0.16, 0.0, 2.8, false);
}
/// A bed in a wooden frame: lettuces, carrots, and tomatoes on canes.
fn vegetable_bed(s: &mut Site) {
    for z in [-0.45, 0.45] { s.k.bx(WOODP, 2.4, 0.3, 0.05, 0.0, 0.15, z); } for x in [-1.18, 1.18] { s.k.bx(WOODP, 0.05, 0.3, 0.86, x, 0.15, 0.0); }
    s.k.quad(SOIL, v3(-1.17, 0.25, 0.43), v3(1.17, 0.25, 0.43), v3(1.17, 0.25, -0.43), v3(-1.17, 0.25, -0.43)); s.block(0.0, 0.0, 2.4, 0.95, 0.0, 0.3, true);
    for x in row(2.2, 0.3) {
        s.put(v3(x, 0.25, 0.25), x * 3.0, lettuce);
        for i in 0..5 { let a = i as f32 * 1.3; blade(s.k, green(0x7fb23f), v3(x, 0.25, 0.0), v3(a.sin() * 0.5, 1.0, a.cos() * 0.5).normalize(), 0.22, 0.05, 0.05, 2); }
        turn(s.k, plastic(0xf58c3f), v3(x, 0.22, 0.0), &[(0.03, 0.0), (0.0, 0.06)], 5);
    }
    for x in row(2.2, 0.44) {
        rod(s.k, BOARD, 0.012, v3(x, 0.25, -0.28), v3(x, 1.35, -0.28));
        for i in 0..9 {
            let (a, y) = (i as f32 * 2.4, 0.35 + i as f32 * 0.1); let d = v3(a.sin(), 0.4, a.cos()).normalize(); blade(s.k, green(GREENS[i % 3]), v3(x, y, -0.28), d, 0.2, 0.12, 0.08, 1);
            if i % 2 == 0 { let c = s.rng.pick(&[0xe5382f, 0xe5382f, 0xf58c3f]); ball(s.k, plastic(c), x + d.x * 0.1, y - 0.06, -0.28 + d.z * 0.1, 0.034); }
        }
    }
}
/// A scarecrow with round ears. It has never scared anybody.
fn scarebear(s: &mut Site) {
    let sack = mat(L_FABRIC, 0xc9a060, 0.0, 0.0); let k = &mut *s.k;
    k.cyl(WOODP, 0.03, 0.03, Vec3::ZERO, v3(0.0, 1.5, 0.0), 5, false).cyl(WOODP, 0.024, 0.024, v3(-0.72, 1.22, 0.0), v3(0.72, 1.26, 0.0), 5, true);
    turn(k, cloth(0xd8503f), Vec3::ZERO, &[(0.24, 0.72), (0.28, 0.95), (0.2, 1.3), (0.06, 1.36)], 9);
    for e in [-1.0, 1.0] {
        k.cyl(cloth(0xd8503f), 0.1, 0.085, v3(0.16 * e, 1.24, 0.0), v3(0.56 * e, 1.24, 0.0), 7, false);
        for i in 0..4 { let a = i as f32 * 1.6; blade(k, plastic(0xe6c45a), v3(0.56 * e, 1.24, 0.0), v3(e, a.sin() * 0.5, a.cos() * 0.5).normalize(), 0.18, 0.05, 0.03, 1); }
        k.ellipsoid(sack, v3(0.085, 0.085, 0.05), v3(0.17 * e, 1.79, 0.0), 7, false); k.ellipsoid(DARK, v3(0.022, 0.026, 0.012), v3(0.075 * e, 1.63, 0.195), 5, false);
    }
    k.ellipsoid(sack, v3(0.22, 0.21, 0.2), v3(0.0, 1.58, 0.0), 10, false).ellipsoid(sack.shade(1.15), v3(0.09, 0.07, 0.06), v3(0.0, 1.53, 0.18), 7, false);
    k.ellipsoid(DARK, v3(0.028, 0.02, 0.02), v3(0.0, 1.56, 0.235), 5, false);
    let straw = mat(L_FABRIC, 0xe9cf7a, 0.0, 0.0);
    s.frame(Mat4::from_translation(v3(0.03, 1.74, -0.02)) * Mat4::from_rotation_z(-0.16), |s| {
        turn(s.k, straw, Vec3::ZERO, &[(0.38, -0.02), (0.17, 0.02), (0.15, 0.16), (0.0, 0.18)], 12); turn(s.k, plastic(0x4c9fdd), Vec3::ZERO, &[(0.175, 0.02), (0.168, 0.07)], 12);
    });
    s.round(0.0, 0.0, 0.26, 0.0, 1.8, false);
}
/// Hopscotch, chalked on the ground: one, two side by side, one, and so on up to the sky.
fn hopscotch(s: &mut Site) {
    let r = |k: &mut Kit, m: Mat, x0: f32, x1: f32, z0: f32, z1: f32, y: f32| k.quad(m, v3(x0, y, z1), v3(x1, y, z1), v3(x1, y, z0), v3(x0, y, z0));
    let chalk = mat(L_SAND, 0xf7f2e6, 0.0, 0.0); let (a, b) = (0.21, 0.02); let mut z = 1.6;
    for i in 0..7 {
        for x in if i % 2 == 1 { &[-0.23, 0.23][..] } else { &[0.0][..] } {
            r(s.k, mat(L_SAND, [0xf08ab6, 0x7dcfa6, 0xf6cd45, 0x4c9fdd][i % 4], 0.0, 0.0), x - a, x + a, z - a, z + a, 0.012);
            for (x0, x1, z0, z1) in [(-a, a, -a, -a + b), (-a, a, a - b, a), (-a, -a + b, -a, a), (a - b, a, -a, a)] { r(s.k, chalk, x + x0, x + x1, z + z0, z + z1, 0.015); }
        }
        z -= 0.45;
    }
}
fn barrow(s: &mut Site) {
    let c = s.sweet(); let k = &mut *s.k; let m = plastic(c); let p = |x: f32, y: f32, z: f32| v3(x, y, z);
    for e in [-1.0f32, 1.0] {
        k.quad(m, p(0.2 * e, 0.3, 0.3), p(0.2 * e, 0.3, -0.25), p(0.3 * e, 0.58, -0.35), p(0.3 * e, 0.58, 0.45)); rod(k, WOODP, 0.018, p(0.16 * e, 0.27, 0.45), p(0.27 * e, 0.55, -0.62));
        rod(k, GREY, 0.014, p(0.2 * e, 0.28, -0.2), p(0.24 * e, 0.0, -0.26));
    }
    k.quad(m, p(-0.2, 0.3, 0.3), p(0.2, 0.3, 0.3), p(0.3, 0.58, 0.45), p(-0.3, 0.58, 0.45)); k.quad(m, p(-0.3, 0.58, -0.35), p(0.3, 0.58, -0.35), p(0.2, 0.3, -0.25), p(-0.2, 0.3, -0.25));
    k.quad(m, p(-0.2, 0.3, 0.3), p(0.2, 0.3, 0.3), p(0.2, 0.3, -0.25), p(-0.2, 0.3, -0.25)); lump(k, SOIL, 0.52, 0.2, 0.66, 0.0, 0.45, 0.04);
    k.cyl(TIRE, 0.17, 0.17, p(-0.035, 0.17, 0.5), p(0.035, 0.17, 0.5), 10, true); s.block(0.0, 0.05, 0.55, 0.95, 0.0, 0.55, true);
}
/// The lookout: the old mango tree, benches that face the bay, a telescope that costs one boiled sweet, and popcorn.
fn lookout(s: &mut Site, mut t: Top) {
    let any = 15; let e = t.size();
    for (u, v, w) in [(0.2, 0.5, 2.5), (0.83, 0.42, 1.1)] {
        let c = e * v2(u, v);
        if t.take([c.x - w * 0.5, c.x + w * 0.5, c.y - w * 0.5, c.y + w * 0.5], true) { let (p, yaw, _) = t.at(c); s.put(p, yaw, |s| if w > 2.0 { mango(s, 7.6, 3.7) } else { palm(s, 7.4) }); }
    }
    s.set(&mut t, 4, 1.0, 1.0, false, telescope); for _ in 0..4 { s.set(&mut t, any, 2.0, 0.6, false, |s| bench(s, 0x3f8f86, 1.9)); } s.set(&mut t, any, 1.9, 1.1, false, popcorn);
    for _ in 0..2 { s.set(&mut t, any, 1.8, 1.7, false, table_set); } for _ in 0..3 { s.set(&mut t, any, 0.4, 0.4, true, |s| lamp_post(s, 3.7)); }
    for w in [1.6, 1.3] { s.set(&mut t, any, w, 0.3, false, |s| tins(s, w)); } for u in [0.42, 0.7] { if let Some((a, b)) = across(s, &t, 3.9, false, u) { bulbs(s, a, b); } }
}
fn telescope(s: &mut Site) {
    let k = &mut *s.k; let m = mat(L_FLAT, 0x2f8f86, 0.25, 0.2); turn(k, m, Vec3::ZERO, &[(0.24, 0.0), (0.2, 0.06), (0.07, 0.12), (0.055, 1.05), (0.11, 1.1), (0.11, 1.18)], 10);
    s.frame(Mat4::from_translation(v3(0.0, 1.36, 0.0)) * Mat4::from_rotation_y(PI) * Mat4::from_rotation_x(0.12), |s| {
        for x in [-0.085, 0.085] {
            s.k.cyl(m, 0.075, 0.09, v3(x, 0.0, -0.24), v3(x, 0.0, 0.3), 10, true).cyl(GLASS, 0.07, 0.07, v3(x, 0.0, 0.3), v3(x, 0.0, 0.306), 10, true);
            s.k.cyl(DARK, 0.045, 0.04, v3(x, 0.0, -0.33), v3(x, 0.0, -0.24), 8, true);
        }
        s.k.bx(m, 0.34, 0.2, 0.16, 0.0, -0.05, 0.02).bx(GOLD, 0.06, 0.03, 0.02, 0.0, 0.02, -0.07);
    });
    on(s.k, CONC, 0.7, 0.14, 0.5, 0.0, 0.0, -0.05); s.round(0.0, 0.0, 0.26, 0.0, 1.5, false);
}
/// The popcorn cart, with the pan still going.
fn popcorn(s: &mut Site) {
    let red = mat(L_FLAT, 0xd8323f, 0.3, 0.0); let k = &mut *s.k; k.bx(red, 1.2, 0.5, 0.66, 0.0, 0.66, 0.0).bx(plastic(0xf6cd45), 1.24, 0.05, 0.7, 0.0, 0.93, 0.0);
    for (x, z) in [(-0.56, -0.29), (0.56, -0.29), (0.56, 0.29), (-0.56, 0.29)] { k.cyl(plastic(0xf6cd45), 0.02, 0.02, v3(x, 0.95, z), v3(x, 1.62, z), 5, false); }
    for e in [-1.0, 1.0] {
        let old = k.push(Mat4::from_translation(v3(0.1, 0.34, e * 0.38)) * Mat4::from_rotation_x(PI / 2.0)); turn(k, plastic(0xf6cd45), Vec3::ZERO, &[(0.28, -0.02), (0.34, 0.0), (0.28, 0.02)], 14);
        k.pop(old);
        for i in 0..4 {
            let a = i as f32 * PI / 4.0; rod(k, plastic(0xf6cd45), 0.014, v3(0.1 + a.cos() * 0.3, 0.34 + a.sin() * 0.3, e * 0.38), v3(0.1 - a.cos() * 0.3, 0.34 - a.sin() * 0.3, e * 0.38));
        }
    }
    lump(s.k, plastic(0xf3d98a), 1.02, 0.26, 0.54, 0.0, 0.95, 0.0);
    for i in 0..34 {
        let (x, z) = (s.rng.r(-0.44, 0.44), s.rng.r(-0.2, 0.2)); let y = 0.93 + 0.25 * (1.0 - (x * 1.6).powi(2) - (z * 2.6).powi(2)).max(0.0);
        lump(s.k, plastic(if i % 3 == 0 { 0xf6dc8a } else { 0xfff6e0 }), 0.1, 0.07, 0.09, x, y, z);
    }
    for i in 0..8 {
        let x = -0.8 + i as f32 * 0.2;
        for (z, e) in [(0.0, 0.5), (0.0, -0.5)] {
            let c = cloth(if i % 2 == 0 { 0xe5485d } else { 0xf7f1e4 }); s.k.quad(c, v3(x, 1.62, e), v3(x + 0.2, 1.62, e), v3(x + 0.2, 1.86, z), v3(x, 1.86, z));
            s.k.quad(c, v3(x, 1.5, e * 1.02), v3(x + 0.2, 1.5, e * 1.02), v3(x + 0.2, 1.62, e), v3(x, 1.62, e));
        }
    }
    for z in [-0.26, 0.26] { rod(s.k, GREY, 0.018, v3(-0.58, 0.85, z), v3(-1.0, 0.95, z)); rod(s.k, GREY, 0.02, v3(-0.52, 0.42, z), v3(-0.52, 0.0, z)); }
    rod(s.k, GREY, 0.018, v3(-1.0, 0.95, -0.26), v3(-1.0, 0.95, 0.26)); s.block(0.0, 0.0, 1.24, 0.72, 0.0, 0.95, true);
}
/// The pitch: lines, two goals, steps to sit on, a scoreboard nobody has the heart to reset, and lights for the late match.
fn pitch(s: &mut Site, mut t: Top) {
    let any = 15; let e = t.size(); let chalk = mat(L_SAND, 0xf7f2e6, 0.0, 0.0); let (x0, x1, z0, z1) = (3.1, e.x - 3.1, 2.7, e.y - 2.9); let (cx, cz) = (e.x * 0.5, (z0 + z1) * 0.5);
    let line = |s: &mut Site, a: Vec2, b: Vec2| {
        let n = (a.distance(b) / 2.6).ceil() as usize;
        for i in 0..n {
            let (p, q) = (t.at(a.lerp(b, i as f32 / n as f32)).0, t.at(a.lerp(b, (i + 1) as f32 / n as f32)).0); let d = (q - p).normalize() * 0.055; let w = v3(-d.z, 0.0, d.x);
            let y = Vec3::Y * 0.014; s.k.quad(chalk, p - d + w + y, q + d + w + y, q + d - w + y, p - d - w + y);
        }
    };
    let area = |s: &mut Site, z: f32, d: f32, w: f32| { line(s, v2(cx - w, z), v2(cx - w, z + d)); line(s, v2(cx + w, z), v2(cx + w, z + d)); line(s, v2(cx - w, z + d), v2(cx + w, z + d)); };
    for (a, b) in [(v2(x0, z0), v2(x1, z0)), (v2(x0, z1), v2(x1, z1)), (v2(x0, z0), v2(x0, z1)), (v2(x1, z0), v2(x1, z1)), (v2(x0, cz), v2(x1, cz))] { line(s, a, b); }
    for (z, d) in [(z0, 1.0), (z1, -1.0)] { area(s, z, 3.6 * d, 5.0); area(s, z, 1.5 * d, 2.9); } let ring = |a: f32, r: f32| v2(cx + a.sin() * r, cz + a.cos() * r);
    for i in 0..24 { line(s, ring(i as f32 / 24.0 * TAU, 2.6), ring((i + 1) as f32 / 24.0 * TAU, 2.6)); } line(s, v2(cx - 0.06, cz), v2(cx + 0.06, cz));
    for (z, back) in [(z0, PI), (z1, 0.0)] {
        let (p, yaw, _) = t.at(v2(cx, z)); s.put(p, yaw + back, goal); let d = if z < cz { -1.0 } else { 1.0 }; let r = [cx - 2.1, cx + 2.1, (z + d * 1.1).min(z), (z + d * 1.1).max(z)];
        t.busy.push(r);
    }
    for (u, v) in [(x0, z0), (x1, z0), (x1, z1), (x0, z1)] {
        let c = v2(u + (u - cx).signum() * 0.9, v + (v - cz).signum() * 0.5);
        if t.take([c.x - 0.2, c.x + 0.2, c.y - 0.2, c.y + 0.2], true) { let (p, yaw, _) = t.at(c); let a = (cx - c.x).atan2(cz - c.y); s.put(p, yaw + a, floodlight); }
        let (p, c) = (t.at(v2(u, v)).0, s.sweet());
        s.put(p, 0.0, |s| { rod(s.k, WHITE, 0.012, Vec3::ZERO, v3(0.0, 1.1, 0.0)); s.k.quad(cloth(c), v3(0.0, 0.85, 0.0), v3(0.28, 0.92, -0.18), v3(0.28, 0.94, -0.18), v3(0.0, 1.1, 0.0)); });
    }
    // seats on both sides, a roofed bench, and painted walls along the touchline wherever nothing else stands
    for side in [8, 2] { s.set(&mut t, side, 4.4, 1.5, true, stand); } s.set(&mut t, 10, 2.8, 1.0, true, dugout);
    for u in 0..9 {
        for x in [x0 - 0.75, x1 + 0.75] {
            let v = 4.0 + u as f32 * 2.62; let r = [x - 0.11, x + 0.11, v - 1.2, v + 1.2];
            if v < e.y - 4.0 && t.take(r, true) {
                let (p, _, yaw) = t.at(v2(x, v)); let (c, g) = (SWEET[(u * 3 + (x > cx) as usize) % 7], [s.at.bear, s.at.tags[u % 9], s.at.king][u % 3]);
                s.put(p, yaw, |s| {
                    on(s.k, paint(c), 2.36, 0.62, 0.18, 0.0, 0.0, 0.0); on(s.k, plastic(CREAM), 2.38, 0.05, 0.22, 0.0, 0.62, 0.0); let w = if u % 3 == 1 { 0.5 * g.aspect } else { 0.46 };
                    for f in [0.0, PI] { s.put(Vec3::ZERO, f, |s| decal(s.dk, g, 0.0, 0.31, 0.1, f32::min(w, 1.9), 0.48, 0xffffff, 0.95, 0.0, 0.9)); } s.block(0.0, 0.0, 2.36, 0.2, 0.0, 0.67, true);
                });
            }
        }
    }
    for (x, z) in [(cx + 1.7, cz + 0.8), (cx - 3.4, z0 + 4.1), (x1 - 0.9, z1 - 5.0)] { let p = t.at(v2(x, z)).0; football(s.k, p.x, p.y + 0.11, p.z); }
    // the scoreboard and the mural take the two best walls
    let mut walls: Vec<usize> = (0..s.t.fronts.len()).filter(|&n| {
        let f = &s.t.fronts[n]; let (a, b) = (f.cell.0 - t.o.0 as i32, f.cell.1 - t.o.1 as i32); f.open && a >= 0 && b >= 0 && a < t.w as i32 && b < t.d as i32 && f.x1 - f.x0 > 2.7
    }).collect();
    walls.sort_by_key(|&n| s.t.fronts[n].side); let mut left = [true, true];
    for n in walls {
        let f = &mut s.t.fronts[n]; let (m, g, xf) = ((f.x0 + f.x1) * 0.5, f.g0, f.xf);
        if left[0] && f.claim(m - 1.3, m + 1.3, g + 2.6, g + 3.9) {
            left[0] = false; s.frame(xf * Mat4::from_translation(v3(m, g + 3.25, 0.0)), scoreboard);
        } else if left[1] && f.claim(m - 1.3, m + 1.3, g + 0.5, g + 1.8) {
            left[1] = false; let r = s.at.mural; s.frame(xf, |s| decal(s.dk, r, m, g + 1.15, 0.012, 2.6, 1.3, 0xffffff, 1.0, 0.0, 0.9));
        }
    }
    s.set(&mut t, any, 1.0, 0.7, false, |s| for i in 0..4 { let c = s.sweet(); lump(s.k, cloth(c), 0.46, 0.3, 0.3, -0.24 + 0.46 * (i % 2) as f32, 0.0, -0.15 + 0.32 * (i / 2) as f32); });
}
/// A goal, its line along X, the net behind it (+Z).
fn goal(s: &mut Site) {
    let (w, h, d) = (2.0, 2.05, 1.05);
    for x in [-w, w] {
        let knee = v3(x, h, d * 0.45); s.k.cyl(WHITE, 0.055, 0.055, v3(x, 0.0, 0.0), v3(x, h, 0.0), 8, true);
        s.k.cyl(WHITE, 0.03, 0.03, v3(x, h, 0.0), knee, 5, false).cyl(WHITE, 0.03, 0.03, knee, v3(x, 0.0, d), 5, false);
        s.round(x, 0.0, 0.07, 0.0, h, false);
    }
    let k = &mut *s.k; k.cyl(WHITE, 0.055, 0.055, v3(-w - 0.05, h, 0.0), v3(w + 0.05, h, 0.0), 8, true).cyl(WHITE, 0.025, 0.025, v3(-w, 0.02, d), v3(w, 0.02, d), 5, false);
    let net = plastic(0xe9e6da); let thread = |k: &mut Kit, a: Vec3, b: Vec3| { let u = (b - a).cross(v3(0.3, 0.5, 1.0)).normalize() * 0.01; k.quad(net, a - u, b - u, b + u, a + u); };
    let edge = |t: f32| if t < 0.18 { v3(0.0, h, d * 0.45 * t / 0.18) } else { let u = (t - 0.18) / 0.82; v3(0.0, h * (1.0 - u), d * (0.45 + 0.55 * u) + 0.1 * (u * PI).sin()) };
    for i in 1..20 { let x = Vec3::X * (-w + 2.0 * w * i as f32 / 20.0); for j in 0..4 { thread(k, edge(j as f32 / 4.0) + x, edge((j + 1) as f32 / 4.0) + x); } }
    for j in 1..13 { let p = edge(j as f32 / 13.0); thread(k, p - Vec3::X * w, p + Vec3::X * w); }
    for x in [-w, w] {
        for j in 1..9 { let y = h * j as f32 / 9.0; let z = d * (1.0 - 0.55 * j as f32 / 9.0); thread(k, v3(x, y, 0.0), v3(x, y, z)); }
        for j in 1..5 { let z = d * j as f32 / 5.0; thread(k, v3(x, 0.0, z), v3(x, h * f32::min(1.0, (1.0 - j as f32 / 5.0) / 0.55), z)); }
    }
    s.block(0.0, d, 4.0, 0.14, 0.0, 1.2, false); s.gaps();
}
/// A steel mast with four lamps, looking down at the middle of the pitch.
fn floodlight(s: &mut Site) {
    let k = &mut *s.k; turn(k, CONC, Vec3::ZERO, &[(0.24, 0.0), (0.2, 0.4), (0.0, 0.42)], 8);
    k.cyl(GREY, 0.075, 0.055, v3(0.0, 0.3, 0.0), v3(0.0, 7.0, 0.0), 7, false).bx(GREY, 1.1, 0.06, 0.06, 0.0, 6.75, 0.05).bx(GREY, 1.1, 0.06, 0.06, 0.0, 7.2, 0.05);
    for (x, y) in [(-0.38, 6.75), (0.38, 6.75), (-0.38, 7.2), (0.38, 7.2)] {
        let old = k.push(Mat4::from_translation(v3(x, y, 0.14)) * Mat4::from_rotation_x(0.6));
        k.bx(DARK, 0.44, 0.34, 0.14, 0.0, 0.0, 0.0).rect_xy(mat(L_FLAT, 0xf4f8ff, 0.3, 0.0).night(1.0), -0.19, 0.19, -0.14, 0.14, 0.075); k.pop(old);
    }
    for i in 0..6 { let y = 1.0 + i as f32 * 0.8; k.bx(GREY, 0.3, 0.025, 0.025, 0.0, y, 0.07); } s.round(0.0, 0.0, 0.2, 0.0, 6.0, false); let p = s.k.base.transform_point3(v3(0.0, 6.7, 0.5));
    s.lamps.push(Lamp { color: Vec3::new(9.0, 8.6, 7.6), ..Lamp::new(p) });
}
/// Three steps to sit on, painted by both teams.
fn stand(s: &mut Site) {
    for i in 0..3 {
        let (h, z) = (0.4 * (i + 1) as f32, 0.5 - 0.5 * i as f32); on(s.k, CONC, 4.3, h, 0.5, 0.0, 0.0, z);
        for j in 0..6 {
            let c = SWEET[(i * 2 + j) % 6]; let x = -1.79 + j as f32 * 0.716;
            s.k.quad(paint(c), v3(x - 0.34, h + 0.006, z + 0.24), v3(x + 0.34, h + 0.006, z + 0.24), v3(x + 0.34, h + 0.006, z - 0.24), v3(x - 0.34, h + 0.006, z - 0.24));
            s.k.rect_xy(paint(c).shade(0.8), x - 0.34, x + 0.34, h - 0.3, h - 0.02, z + 0.256);
        }
        s.block(0.0, z, 4.3, 0.5, 0.0, h, true);
    }
    let c = s.sweet(); lump(s.k, cloth(c), 0.4, 0.2, 0.3, 1.4, 0.4, 0.5); bottle(s.k, 0x7dcfa6, -0.9, 0.8, 0.05, 0.24);
}
/// The bench for whoever is next, under a tin roof.
fn dugout(s: &mut Site) {
    sheet(s.k, CORR, v3(-1.4, 1.95, 0.5), v3(1.4, 1.95, 0.5), v3(1.4, 2.15, -0.48), v3(-1.4, 2.15, -0.48));
    for x in [-1.3, 1.3] { s.k.cyl(GREY, 0.03, 0.03, v3(x, 0.0, 0.42), v3(x, 1.95, 0.42), 5, false).cyl(GREY, 0.03, 0.03, v3(x, 0.0, -0.42), v3(x, 2.13, -0.42), 5, false); }
    s.k.rect_xy(paint(0x2f5fa8), -1.3, 1.3, 0.2, 1.7, -0.42); let r = s.at.king; decal(s.dk, r, 0.0, 1.1, -0.405, 0.9, 0.9, 0xffffff, 0.9, 0.0, 0.8);
    s.frame(Mat4::from_translation(v3(0.0, 0.0, -0.1)), |s| bench(s, 0xb5653a, 2.2)); for x in [-0.6, 0.7] { let c = s.sweet(); bottle(s.k, c, x, 0.46, 0.0, 0.24); }
}
/// Home 3, visitors 2, painted digits and all.
fn scoreboard(s: &mut Site) {
    let k = &mut *s.k; k.bx(DARK, 2.6, 1.3, 0.1, 0.0, 0.0, 0.05).rect_xy(plastic(0x1f5a3f), -1.23, 1.23, -0.58, 0.58, 0.104); let on = [[1, 1, 1, 1, 0, 0, 1], [1, 1, 0, 1, 1, 0, 1]];
    for (n, x) in [(0, -0.3), (1, 0.3)] {
        let (w, h, b) = (0.13, 0.2, 0.05);
        for (i, (cx, cy, a, c)) in [(0.0, h * 2.0, w, b), (w, h, b, h), (w, -h, b, h), (0.0, -h * 2.0, w, b), (-w, -h, b, h), (-w, h, b, h), (0.0, 0.0, w, b)].into_iter().enumerate() {
            let m = if on[n][i] == 1 { plastic(0xfff2b0).glow(0.12) } else { plastic(0x184a34) }; let (a, c) = (if a == w { w } else { b * 0.5 }, if c == h { h * 0.92 } else { b * 0.5 });
            k.rect_xy(m, x + cx - a, x + cx + a, cy - c, cy + c, 0.108);
        }
    }
    for y in [-0.12, 0.12] { k.rect_xy(plastic(0xfff2b0).glow(0.12), -0.03, 0.03, y - 0.03, y + 0.03, 0.108); }
    for (r, x, c) in [(s.at.bear, -0.86, 0xe5485d), (s.at.king, 0.86, 0x4c9fdd)] {
        s.k.rect_xy(plastic(c), x - 0.3, x + 0.3, -0.34, 0.34, 0.107); decal(s.dk, r, x, 0.0, 0.118, 0.52, 0.56, 0xffffff, 1.0, 0.0, 0.5);
    }
}

// ───────────────────────── twelve rooms ─────────────────────────
const CREAM: u32 = 0xf4ead6;
const GOLD: Mat = mat(L_METAL, 0xe8b13c, 0.22, 1.0);
const CHROME: Mat = mat(L_METAL, 0xd8dde2, 0.2, 1.0);
const MIRROR: Mat = mat(L_METAL, 0xe6eef2, 0.03, 1.0);
const DOUGH: Mat = mat(L_SAND, 0xe0a45a, 0.0, 0.0);
/// A soft heap: a loaf, a cushion, a sack, `w` by `h` by `d`.
fn lump(k: &mut Kit, m: Mat, w: f32, h: f32, d: f32, x: f32, y: f32, z: f32) {
    let old = k.push(Mat4::from_translation(v3(x, y, z)) * Mat4::from_scale(v3(w * 0.5, h, d * 0.5))); turn(k, m, Vec3::ZERO, &[(0.94, 0.0), (0.9, 0.55), (0.0, 1.0)], 7); k.pop(old);
}
/// Boards between two uprights with something on every one of them: `fill` gets the number of the board and its height.
fn shelves(s: &mut Site, m: Mat, w: f32, h: f32, d: f32, n: usize, mut fill: impl FnMut(&mut Site, usize, f32)) {
    for x in [-1.0, 1.0] { on(s.k, m, 0.04, h, d, x * (w * 0.5 - 0.02), 0.0, 0.0); } s.k.rect_xy(m.shade(0.62), -w * 0.5, w * 0.5, 0.0, h, -d * 0.5 + 0.012);
    for i in 0..=n { let y = 0.1 + (h - 0.12) * i as f32 / n as f32; s.k.bx(m, w - 0.06, 0.03, d, 0.0, y, 0.0); if i < n { fill(s, i, y + 0.015); } } s.block(0.0, 0.0, w, d, 0.0, h, true);
}
/// A row of things `gap` apart on a board `w` long.
fn row(w: f32, gap: f32) -> impl Iterator<Item = f32> { let n = (w / gap) as usize; (0..n).map(move |i| (i as f32 + 0.5 - n as f32 * 0.5) * gap) }
fn jar(k: &mut Kit, c: u32, lid: u32, x: f32, y: f32, z: f32, r: f32, h: f32) {
    turn(k, mat(L_FLAT, c, 0.14, 0.0), v3(x, y, z), &[(r * 0.92, 0.0), (r, h * 0.8), (r * 0.75, h * 0.86)], 7);
    turn(k, plastic(lid), v3(x, y + h * 0.84, z), &[(r * 0.86, 0.0), (r * 0.86, h * 0.13), (0.0, h * 0.17)], 7);
}
fn glass(k: &mut Kit, c: u32, x: f32, y: f32, z: f32) {
    turn(k, mat(L_FLAT, c, 0.1, 0.0), v3(x, y, z), &[(0.026, 0.0), (0.033, 0.1), (0.0, 0.1)], 6); turn(k, plastic(CREAM), v3(x, y + 0.1, z), &[(0.035, 0.0), (0.0, 0.025)], 6);
}
/// A golden cup, `h` high.
fn cup(k: &mut Kit, x: f32, y: f32, z: f32, h: f32) {
    on(k, DARK, h * 0.4, h * 0.14, h * 0.4, x, y, z);
    turn(k, GOLD, v3(x, y + h * 0.14, z), &[(h * 0.15, 0.0), (h * 0.035, h * 0.1), (h * 0.05, h * 0.3), (h * 0.24, h * 0.5), (h * 0.26, h * 0.86), (h * 0.18, h * 0.8)], 9);
    for e in [-1.0, 1.0] {
        let p = |a: f32, b: f32| v3(x + e * h * a, y + h * b, z);
        for (a, b) in [(p(0.25, 0.94), p(0.42, 0.88)), (p(0.42, 0.88), p(0.38, 0.62)), (p(0.38, 0.62), p(0.2, 0.62))] { k.cyl(GOLD, h * 0.022, h * 0.022, a, b, 3, false); }
    }
}
/// A picture in a frame, on the wall at `z`.
fn picture(s: &mut Site, r: Rect, back: u32, x: f32, y: f32, z: f32, w: f32, h: f32) {
    let c = s.sweet(); s.k.bx(plastic(c), w + 0.09, h + 0.09, 0.03, x, y, z + 0.015); s.k.rect_xy(plastic(back), x - w * 0.5, x + w * 0.5, y - h * 0.5, y + h * 0.5, z + 0.033);
    decal(s.dk, r, x, y, z + 0.043, w * 0.92, h * 0.92, 0xffffff, 1.0, 0.0, 0.6);
}
fn stool(s: &mut Site, c: u32, x: f32, z: f32, h: f32) {
    let k = &mut *s.k; turn(k, CHROME, v3(x, 0.0, z), &[(0.17, 0.0), (0.03, 0.05), (0.03, h - 0.07)], 7);
    turn(k, plastic(c), v3(x, h - 0.08, z), &[(0.16, 0.0), (0.175, 0.05), (0.13, 0.09), (0.0, 0.09)], 9); s.round(x, z, 0.17, 0.0, h, true);
}
fn sofa(s: &mut Site, c: u32, w: f32) {
    let m = cloth(c); let k = &mut *s.k; on(k, m, w, 0.4, 0.8, 0.0, 0.05, 0.0); on(k, m.shade(0.94), w, 0.42, 0.2, 0.0, 0.44, -0.3);
    for x in [-1.0, 1.0] { on(k, m.shade(0.88), 0.2, 0.58, 0.82, x * (w * 0.5 - 0.1), 0.05, 0.0); } let n = (w / 0.75) as usize;
    for i in 0..n { let u = (w - 0.42) / n as f32; k.bx(m.shade(1.08), u - 0.02, 0.12, 0.56, -w * 0.5 + 0.21 + u * (i as f32 + 0.5), 0.5, 0.1); }
    for x in [-0.32, 0.3] { let c = s.sweet(); s.k.bxr(cloth(c), 0.38, 0.36, 0.12, x * w, 0.72, -0.12, -0.3, 0.0, x * 0.4); } s.block(0.0, 0.0, w, 0.82, 0.0, 0.5, true);
}
/// A present with a ribbon round it and a bow on top.
fn present(s: &mut Site, w: f32, h: f32, d: f32) {
    let (a, b) = (s.sweet(), s.sweet()); let r = plastic(if a == b { CREAM } else { b }); on(s.k, plastic(a), w, h, d, 0.0, 0.0, 0.0); on(s.k, r, w * 0.16, h + 0.006, d + 0.012, 0.0, 0.0, 0.0);
    on(s.k, r, w + 0.012, h + 0.008, d * 0.16, 0.0, 0.0, 0.0); for a in [0.5f32, 2.1, 3.7, 5.2] { blade(s.k, r, v3(0.0, h, 0.0), v3(a.sin(), 1.1, a.cos()).normalize(), 0.13, 0.09, 0.09, 2); }
}
/// An old television with a match on, and its two ears.
fn telly(s: &mut Site) {
    let k = &mut *s.k; on(k, mat(L_WOOD, 0x8a5a3a, 0.0, 0.0), 0.78, 0.56, 0.42, 0.0, 0.0, 0.0); k.rect_xy(mat(L_FLAT, 0x3fae52, 0.3, 0.0).glow(0.16), -0.33, 0.2, 0.07, 0.49, 0.216);
    let w = WHITE.glow(0.16); k.rect_xy(w, -0.075, -0.06, 0.07, 0.49, 0.219); k.rect_xy(w, -0.33, 0.2, 0.42, 0.43, 0.219);
    for (x, y, c) in [(-0.22, 0.2, 0xe5485d), (-0.15, 0.32, 0x4c9fdd), (0.02, 0.17, 0xe5485d), (0.1, 0.3, 0x4c9fdd), (-0.02, 0.36, 0xe5485d)] {
        k.rect_xy(plastic(c).glow(0.16), x - 0.012, x + 0.012, y, y + 0.05, 0.22);
    }
    for y in [0.4, 0.28] { k.bx(GREY, 0.07, 0.07, 0.03, 0.3, y, 0.22); } for x in [-0.28, 0.25] { rod(k, CHROME, 0.006, v3(0.0, 0.56, -0.05), v3(x, 1.0, -0.1)); }
}
/// A bicycle, standing along X, front wheel to the right.
fn bicycle(s: &mut Site, c: u32) {
    let k = &mut *s.k; let m = plastic(c); let r = 0.32; let (back, front, crank, seat, head) = (v3(-0.5, r, 0.0), v3(0.52, r, 0.0), v3(-0.08, 0.28, 0.0), v3(-0.2, 0.82, 0.0), v3(0.36, 0.84, 0.0));
    for c in [back, front] {
        let old = k.push(Mat4::from_translation(c) * Mat4::from_rotation_x(PI / 2.0));
        turn(k, TIRE.tint(0x2a2a2c), Vec3::ZERO, &[(r - 0.04, 0.0), (r - 0.01, -0.022), (r, 0.0), (r - 0.01, 0.022), (r - 0.04, 0.0)], 14); k.pop(old);
        for i in 0..5 {
            let a = i as f32 * TAU / 10.0; let d = v3(a.cos(), a.sin(), 0.0) * (r - 0.03); let e = v3(-a.sin(), a.cos(), 0.0) * 0.004; k.quad(CHROME, c - d - e, c + d - e, c + d + e, c - d + e);
        }
    }
    for (a, b) in [(crank, seat), (seat, head), (crank, head), (back, crank), (back, seat), (front, head)] { k.cyl(m, 0.016, 0.016, a, b, 4, false); } let bar = v3(0.3, 1.0, 0.0);
    k.cyl(CHROME, 0.013, 0.013, head, bar, 4, false).cyl(CHROME, 0.012, 0.012, bar - Vec3::Z * 0.26, bar + Vec3::Z * 0.26, 4, false);
    for z in [-0.26, 0.26] { k.cyl(plastic(CREAM), 0.018, 0.018, bar + Vec3::Z * z, bar + v3(-0.12, -0.02, z), 5, true); } lump(k, DARK, 0.26, 0.07, 0.13, -0.24, 0.84, 0.0);
    k.cyl(CHROME, 0.075, 0.075, crank - Vec3::Z * 0.01, crank + Vec3::Z * 0.01, 9, true);
    for e in [-1.0, 1.0] { let p = crank + v3(0.12 * e, -0.1 * e, 0.09 * e); rod(k, CHROME, 0.01, crank, p); k.bx(DARK, 0.09, 0.02, 0.07, p.x, p.y, p.z); }
}
/// A machine with a game in it, glowing in its corner.
fn arcade(s: &mut Site) {
    let (a, b) = (s.sweet(), s.sweet()); let k = &mut *s.k; let m = plastic(a); on(k, m, 0.7, 0.86, 0.68, 0.0, 0.0, -0.02);
    for x in [-0.34, 0.34] { k.bx(m.shade(0.85), 0.035, 1.0, 0.66, x, 1.32, -0.05); } k.bx(m, 0.7, 0.05, 0.66, 0.0, 1.8, -0.05).bx(plastic(b).glow(0.2), 0.64, 0.2, 0.05, 0.0, 1.68, 0.25);
    k.quad(DARK, v3(-0.33, 0.86, 0.32), v3(0.33, 0.86, 0.32), v3(0.33, 0.98, -0.02), v3(-0.33, 0.98, -0.02)); let (p, q) = (v3(0.0, 1.0, -0.03), v3(0.0, 1.52, -0.18));
    let screen = |k: &mut Kit, m: Mat, x0: f32, x1: f32, t0: f32, t1: f32, z: f32| { let e = |x: f32, t: f32| p.lerp(q, t) + v3(x, 0.0, z); k.quad(m, e(x0, t0), e(x1, t0), e(x1, t1), e(x0, t1)); };
    screen(k, mat(L_FLAT, 0x15204a, 0.2, 0.0).glow(0.2), -0.3, 0.3, 0.0, 1.0, 0.0);
    for i in 0..9 {
        let c = s.rng.pick(&SWEET); let (x, y) = (s.rng.below(9) as f32 * 0.06 - 0.27, s.rng.below(12) as f32 * 0.075 + 0.05);
        screen(s.k, plastic(c).glow(0.3), x, x + 0.05, y, y + 0.06 + 0.02 * (i % 2) as f32, 0.005);
    }
    let k = &mut *s.k; rod(k, CHROME, 0.01, v3(-0.17, 0.92, 0.18), v3(-0.17, 1.02, 0.2)); lump(k, plastic(b), 0.05, 0.05, 0.05, -0.17, 1.01, 0.2);
    for i in 0..4 { let c = SWEET[i * 2]; let x = i as f32 * 0.075; on(s.k, plastic(c).glow(0.12), 0.045, 0.02, 0.045, x, 0.915, 0.18); } s.block(0.0, 0.0, 0.7, 0.72, 0.0, 1.8, true);
}
/// A sphere made of a hundred little faces, each its own colour: gum balls behind glass, a disco ball, a bunch of whatever.
fn patchwork(s: &mut Site, c: Vec3, r: f32, m: impl Fn(u32) -> Mat) {
    let (n, h) = (10, 6);
    for j in 0..h {
        for i in 0..n {
            let p = |a: i32, b: i32| { let (t, e) = ((i + a) as f32 / n as f32 * TAU, ((j + b) as f32 / h as f32 - 0.5) * PI * 0.96); v3(t.sin() * e.cos(), e.sin(), t.cos() * e.cos()) };
            let q = [p(0, 0), p(1, 0), p(1, 1), p(0, 1)]; let d = (q[0] + q[2]).normalize(); let hue = s.sweet(); face(s.k, m(hue), q.map(|e| c + e * 0.96 * r), d);
        }
    }
}
fn gum(s: &mut Site, x: f32, z: f32) {
    let c = s.rng.pick(&[0xe5485d, 0x4c9fdd]); let m = mat(L_FLAT, c, 0.25, 0.0); turn(s.k, DARK, v3(x, 0.0, z), &[(0.2, 0.0), (0.04, 0.05), (0.04, 0.62)], 8);
    turn(s.k, m, v3(x, 0.6, z), &[(0.12, 0.0), (0.16, 0.04), (0.13, 0.26)], 10); s.k.bx(CHROME, 0.07, 0.07, 0.04, x, 0.74, z + 0.14); patchwork(s, v3(x, 1.02, z), 0.2, |c| mat(L_FLAT, c, 0.12, 0.0));
    turn(s.k, m, v3(x, 1.18, z), &[(0.13, 0.0), (0.1, 0.05), (0.0, 0.07)], 10); s.round(x, z, 0.18, 0.0, 1.2, true);
}
/// A lollipop as big as a wheel, on a stick `h` high.
fn lolly(k: &mut Kit, a: Mat, b: Mat, x: f32, y: f32, z: f32, h: f32, r: f32) {
    k.cyl(plastic(CREAM), r * 0.07, r * 0.07, v3(x, y, z), v3(x, y + h, z), 5, false); let c = v3(x, y + h + r * 0.85, z);
    for side in [-1.0f32, 1.0] {
        for i in 0..12 {
            for j in 0..3 {
                let p = |a: i32, b: i32| {
                    let e = (j + b) as f32 / 3.0; let t = (i as f32 + a as f32 + e * 2.4) / 12.0 * TAU; c + v3(t.cos() * e * r, t.sin() * e * r, side * (0.16 * r + 0.07 * r * (1.0 - e * e)))
                };
                k.quad(if i % 4 < 2 { a } else { b }, p(0, 1), p(1, 1), p(1, 0), p(0, 0));
            }
        }
    }
    let old = k.push(Mat4::from_translation(c) * Mat4::from_rotation_x(PI / 2.0)); turn(k, a, Vec3::ZERO, &[(r, -0.16 * r), (r * 1.03, 0.0), (r, 0.16 * r)], 16); k.pop(old);
}
/// A cake with two tiers. Half of it has its icing; a cloth hides the rest from whoever is not supposed to know.
fn cake(k: &mut Kit) {
    let sponge = mat(L_SAND, 0x9a5a30, 0.0, 0.0); let ice = mat(L_FLAT, 0xf6a9c6, 0.4, 0.0); turn(k, CHROME, Vec3::ZERO, &[(0.12, 0.0), (0.05, 0.05), (0.34, 0.08), (0.0, 0.085)], 12); let y = 0.085;
    turn(k, sponge, v3(0.0, y, 0.0), &[(0.26, 0.0), (0.26, 0.15), (0.165, 0.15), (0.165, 0.3), (0.0, 0.3)], 14);
    sweep(k, ice, v3(0.0, y, 0.0), &[(0.262, 0.03), (0.275, 0.05), (0.272, 0.163), (0.17, 0.165), (0.18, 0.2), (0.176, 0.312), (0.0, 0.316)], 9, -0.9, 2.3);
    for i in 0..8 {
        let a = -0.8 + i as f32 * 0.42;
        for (r, h) in [(0.25, 0.16), (0.155, 0.31)] { lump(k, plastic(if i % 2 == 0 { CREAM } else { 0xe5485d }), 0.05, 0.045, 0.05, a.cos() * r, y + h, -a.sin() * r); }
    }
    let c = cloth(0xf2efe8); sweep(k, c, v3(0.0, y - 0.085, 0.0), &[(0.42, 0.005), (0.37, 0.05), (0.31, 0.22), (0.21, 0.4), (0.0, 0.43)], 8, 2.2, 5.5);
    sweep(k, cloth(0x4c9fdd), v3(0.0, y - 0.085, 0.0), &[(0.427, 0.008), (0.377, 0.053)], 8, 2.2, 5.5);
}
/// A pointed paper hat with a pompom.
fn party_hat(k: &mut Kit, a: u32, b: u32, m: Mat4) {
    let old = k.push(m); turn(k, plastic(a), Vec3::ZERO, &[(0.085, 0.0), (0.057, 0.075)], 8); turn(k, plastic(b), Vec3::ZERO, &[(0.057, 0.075), (0.028, 0.15)], 8);
    turn(k, plastic(a), Vec3::ZERO, &[(0.028, 0.15), (0.0, 0.225)], 8); lump(k, plastic(b), 0.05, 0.05, 0.05, 0.0, 0.2, 0.0); k.pop(old);
}
/// Little flags on a string from `a` to `b`, the last `blank` of them still plain paper.
fn bunting(k: &mut Kit, rng: &mut Rng, a: Vec3, b: Vec3, sag: f32, size: f32, blank: usize) {
    let n = (a.distance(b) / (size * 1.25)) as usize; let at = |t: f32| a.lerp(b, t) - Vec3::Y * sag * 4.0 * t * (1.0 - t); let first = rng.below(7);
    for i in 0..n {
        let (p, q) = (at(i as f32 / n as f32), at((i as f32 + 0.8) / n as f32)); let m = (p + q) * 0.5 - Vec3::Y * size * 1.2;
        k.quad(cloth(if i + blank >= n { 0xf7f4ee } else { SWEET[(first + i * 3) % 8] }), m, q, p, m);
    }
    for i in 0..4 { k.cyl(plastic(CREAM), 0.005, 0.005, at(i as f32 / 4.0), at((i + 1) as f32 / 4.0), 3, false); }
}
/// A football shirt on a hanger, facing +Z: two colours and a number's worth of white.
fn shirt(k: &mut Kit, a: u32, b: u32, x: f32, y: f32, z: f32) {
    let r = |k: &mut Kit, c: u32, x0: f32, x1: f32, y0: f32, y1: f32, d: f32| k.rect_xy(cloth(c), x + x0, x + x1, y + y0, y + y1, z + d); r(k, a, -0.2, 0.2, -0.62, 0.0, 0.0);
    for e in [-1.0f32, 1.0] { k.quad(cloth(b), v3(x + e * 0.2, y - 0.2, z), v3(x + e * 0.34, y - 0.24, z + 0.01), v3(x + e * 0.3, y - 0.06, z + 0.01), v3(x + e * 0.17, y, z)); }
    r(k, b, -0.2, 0.2, -0.3, -0.24, 0.004); r(k, 0xf7f4ee, -0.05, 0.05, -0.22, -0.07, 0.006);
}
const PLANKS: Mat = mat(L_WOOD, 0xd8a878, 0.0, 0.0);
/// What is known about every room: its floor, the colour of the lower half of its walls, its light, and the sign over its doors.
const ROOMS: [(Mat, u32, [f32; 3], Option<usize>); 12] = [
    (PLANKS, 0x7fb8a4, [1.0, 0.72, 0.45], None), (SLAB, 0x4c9fdd, [1.0, 0.85, 0.62], None), (SLAB, 0xd9843c, [1.0, 0.9, 0.72], Some(7)), (TILES, 0xe8a25c, [1.0, 0.68, 0.38], Some(6)),
    (SLAB, 0x4a3a7a, [0.72, 0.55, 1.0], Some(5)), (TILES, 0xf08ab6, [1.0, 0.82, 0.78], Some(2)), (TILES, 0x4f8fca, [0.95, 0.95, 0.95], Some(4)), (PLANKS, 0xc98ab8, [1.0, 0.84, 0.62], None),
    (PLANKS, 0x9a4a32, [1.0, 0.62, 0.32], Some(0)), (SLAB, 0x8a9a6a, [1.0, 0.85, 0.65], Some(1)), (PLANKS, 0x5a4a8a, [0.95, 0.6, 0.72], None), (TILES, 0xf6cd45, [1.0, 0.85, 0.6], None),
];
/// Floors, dado, lamp and signs, and then whatever makes the place what it is.
fn rooms(s: &mut Site) {
    for n in 0..12 {
        let Some(c) = (0..N * N).find(|c| s.t.cell((c % N) as i32, (c / N) as i32).kind == Kind::Room(n as u8)) else { continue }; let (i, j) = (c % N, c / N);
        let run = |a: i32, b: i32| (1..4).take_while(|e| s.t.cell(i as i32 + a * e, j as i32 + b * e).kind == Kind::Room(n as u8)).count() + 1;
        let mut top = plot(s, i, j, run(1, 0), run(0, 1), true); let (floor_m, dado, light, sign) = ROOMS[n]; s.rng = Rng(0x700 + n as u32);
        let chequer = [3, 5, 6, 11].contains(&n);
        for q in &top.cells {
            let at = |u: f32, v: f32| q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v); floor(s.k, if chequer { TILES.tint(CREAM) } else { floor_m }, q, top.y + 0.012);
            if chequer {
                for a in 0..4 {
                    for b in 0..4 {
                        if (a + b) % 2 == 0 {
                            let (u, v) = (a as f32 / 4.0, b as f32 / 4.0); floor(s.k, TILES.tint(dado), &[at(u, v), at(u + 0.25, v), at(u + 0.25, v + 0.25), at(u, v + 0.25)], top.y + 0.016);
                        }
                    }
                }
            }
        }
        for (n, q) in top.cells.iter().enumerate() { let (a, b) = (n % top.w, n / top.w); let edge = [b == 0, a == top.w - 1, b == top.d - 1, a == 0]; for k in (0..4).filter(|&k| edge[k]) {
            let door = top.doors.iter().any(|d| d.0 == a && d.1 == b && d.2 == k);
            let (len, xf) = frame(q[k], q[(k + 1) % 4]); let xf = Mat4::from_translation(v3(0.0, top.y, 0.0)) * xf; let old = s.k.push(xf * Mat4::from_translation(v3(0.0, 0.0, 0.006)));
            for (x0, x1) in if door { vec![(-len * 0.5, -0.76), (0.76, len * 0.5)] } else { vec![(-len * 0.5, len * 0.5)] } {
                s.k.rect_xy(paint(dado), x0, x1, 0.0, 0.94, 0.0); s.k.rect_xy(plastic(CREAM), x0, x1, 0.94, 0.985, 0.002);
            }
            s.k.pop(old);
            if let (true, Some(g)) = (door, sign) {
                let r = s.at.signs[g];
                s.frame(xf * Mat4::from_rotation_y(PI) * Mat4::from_translation(v3(0.0, 2.46, 0.22)), |s| {
                    s.k.bx(plastic(CREAM), 2.0, 0.5, 0.05, 0.0, 0.0, 0.025); decal(s.dk, r, 0.0, 0.0, 0.06, 1.94, 0.46, 0xffffff, 1.0, 0.0, 0.5);
                });
            }
        } }
        let z = top.size() * 0.5; let m = top.at(z).0;
        if let Some(l) = s.lamps.iter_mut().filter(|l| l.day).min_by(|a, b| a.pos.distance(m).total_cmp(&b.pos.distance(m))) {
            l.color = Vec3::from(light) * 4.6; let p = l.pos;
            s.put(p, 0.0, |s| {
                let c = s.sweet(); s.k.cyl(WIRE, 0.008, 0.008, v3(0.0, 0.12, 0.0), v3(0.0, 0.35, 0.0), 3, false); turn(s.k, plastic(c), Vec3::ZERO, &[(0.26, 0.0), (0.2, 0.07), (0.05, 0.13)], 12);
                turn(s.k, plastic(CREAM).glow(0.5), v3(0.0, -0.06, 0.0), &[(0.0, 0.0), (0.06, 0.05), (0.03, 0.1)], 8);
            });
        }
        room(s, &mut top, n);
        // whatever was on last weekend, pasted up where there is wall to spare
        for i in 0..[2, 1, 2, 1, 4, 0, 1, 1, 3, 3, 2, 1][n] {
            let r = s.at.posters[(n + i * 2) % s.at.posters.len()];
            if let Some((p, yaw)) = top.bare(&mut s.rng, 0.62) { let a = s.rng.r(-0.04, 0.04); s.put(p, yaw, |s| decal(s.dk, r, 0.0, 1.6, -0.138, 0.56, 0.84, 0xffffff, 0.95, a, 0.8)); }
        }
    }
}
fn room(s: &mut Site, t: &mut Top, n: usize) {
    let (no, ea, so, we) = (1, 2, 4, 8); let any = 15; let wood = mat(L_WOOD, 0xa8744a, 0.0, 0.0);
    match n {
        // a living room, and a sofa that somebody has pulled away from the wall
        0 => {
            s.set(t, we, 2.1, 1.55, false, |s| {
                s.frame(Mat4::from_translation(v3(0.0, 0.0, 0.36)), |s| sofa(s, 0xd9643c, 2.1));
                for (x, w, h) in [(-0.8, 0.4, 0.34), (-0.34, 0.34, 0.46), (0.1, 0.46, 0.28), (0.58, 0.36, 0.4), (0.92, 0.22, 0.24)] {
                    let r = s.rng.r(-0.25, 0.25); s.put(v3(x, 0.0, -0.42), r, |s| present(s, w, h, 0.34));
                }
                s.put(v3(0.12, 0.28, -0.42), 0.4, |s| present(s, 0.26, 0.2, 0.22)); s.block(0.0, -0.42, 2.0, 0.36, 0.0, 0.4, true);
            });
            s.set(t, ea, 1.4, 0.5, false, |s| {
                on(s.k, WOODP, 1.4, 0.5, 0.46, 0.0, 0.0, 0.0);
                for x in [-0.35, 0.35] { s.k.rect_xy(WOODP.shade(1.25), x - 0.32, x + 0.32, 0.06, 0.44, 0.235); s.k.bx(GOLD, 0.03, 0.03, 0.03, x * 0.3, 0.26, 0.24); }
                s.put(v3(-0.15, 0.5, 0.0), 0.0, telly); bottle(s.k, 0xf08ab6, 0.5, 0.5, 0.05, 0.3);
                for a in [0.3f32, 2.4, 4.4] { blade(s.k, plastic(0xe5485d), v3(0.5, 0.78, 0.05), v3(a.sin(), 2.0, a.cos()).normalize(), 0.22, 0.1, 0.04, 2); }
                s.block(0.0, 0.0, 1.4, 0.48, 0.0, 1.0, true);
            });
            s.set(t, no, 1.5, 0.36, true, |s| {
                shelves(s, wood, 1.5, 1.75, 0.34, 4, |s, i, y| for x in row(1.36, if i == 1 { 0.34 } else { 0.075 }) {
                    if i == 1 {
                        let r = s.at.bear; let c = s.sweet();
                        s.put(v3(x, y + 0.15, -0.02), 0.0, |s| {
                            s.k.bx(plastic(c), 0.24, 0.28, 0.02, 0.0, 0.0, 0.0); s.k.rect_xy(plastic(CREAM), -0.1, 0.1, -0.12, 0.12, 0.012);
                            decal(s.dk, r, 0.0, 0.0, 0.022, 0.18, 0.2, 0xffffff, 1.0, 0.0, 0.6);
                        });
                    } else if s.rng.chance(0.85) { let (c, h) = (s.sweet(), s.rng.r(0.18, 0.3)); on(s.k, plastic(c).shade(0.8), 0.06, h, 0.22, x, y, 0.0); }
                });
            });
            s.set(t, no + ea, 1.0, 0.95, true, |s| sofa(s, 0x4f8a7a, 1.0));
            s.set(t, any, 0.5, 0.5, false, |s| {
                s.k.cyl(CHROME, 0.014, 0.014, Vec3::ZERO, v3(0.0, 1.5, 0.0), 4, false); turn(s.k, CHROME, Vec3::ZERO, &[(0.17, 0.0), (0.0, 0.05)], 8);
                turn(s.k, mat(L_FABRIC, 0xf6cd45, 0.0, 0.0).glow(0.2), v3(0.0, 1.32, 0.0), &[(0.25, 0.0), (0.15, 0.3)], 10); s.round(0.0, 0.0, 0.16, 0.0, 1.6, false);
            });
            s.set(t, so + ea, 1.5, 1.4, true, |s| {
                let r = s.at.king; table(s.k, WHITE); s.block(0.0, 0.0, 0.76, 0.76, 0.0, 0.74, true);
                for (x, z, a) in [(-0.62, 0.0, 1.5), (0.0, 0.62, 3.2), (0.6, 0.1, -1.7)] { let c = plastic(s.sweet()); s.put(v3(x * 0.9, 0.0, z * 0.9), a, |s| seat(s, c)); }
                turn(s.k, plastic(0xf6cd45), v3(0.0, 0.74, 0.0), &[(0.08, 0.0), (0.17, 0.08), (0.14, 0.06), (0.0, 0.04)], 9);
                for (x, z, c) in [(-0.05, 0.03, 0xe5485d), (0.06, 0.05, 0xf58c3f), (0.0, -0.07, 0x7dcfa6)] { lump(s.k, plastic(c), 0.09, 0.085, 0.09, x, 0.79, z); }
                picture(s, r, 0x7fd0d8, 0.0, 1.55, -0.72, 0.6, 0.6);
            });
            let c = t.size() * v2(0.5, 0.2); let (p, yaw, _) = t.at(c);
            s.put(p, yaw, |s| {
                let m = [cloth(0xb5493a), cloth(0xf0dcae), cloth(0x3f6f6a)];
                for (i, k) in [1.0f32, 0.86, 0.6].into_iter().enumerate() {
                    let (w, d, y) = (1.25 * k, 0.85 * k, 0.02 + 0.003 * i as f32); s.k.quad(m[i], v3(-w, y, d), v3(w, y, d), v3(w, y, -d), v3(-w, y, -d));
                }
            });
        }
        // the football club: cups, colours, and a net full of balloons under the ceiling
        1 => {
            s.set(t, we, 2.6, 0.45, true, |s| shelves(s, wood, 2.6, 2.05, 0.42, 4, |s, i, y| for x in row(2.4, [0.5, 0.34, 0.42, 0.3][i]) {
                if s.rng.chance(0.86) { let h = s.rng.r(0.7, 1.0) * [0.42, 0.4, 0.36, 0.3][i]; if s.rng.chance(0.2) { football(s.k, x, y + 0.11, 0.0); } else { cup(s.k, x, y, 0.0, h); } }
            }));
            s.set(t, ea, 2.8, 0.5, true, |s| {
                on(s.k, wood, 2.7, 0.06, 0.38, 0.0, 0.4, 0.0); for x in [-1.2, 0.0, 1.2] { on(s.k, WOODP, 0.08, 0.4, 0.34, x, 0.0, 0.0); } on(s.k, WOODP, 2.7, 0.09, 0.04, 0.0, 1.78, -0.22);
                for (i, x) in row(2.6, 0.72).enumerate() { shirt(s.k, if i == 3 { 0xf6cd45 } else { 0xe5485d }, if i == 3 { 0x3f7a4a } else { 0x2f5fa8 }, x, 1.74, -0.17); }
                for x in [-0.9, 0.3] { let c = s.sweet(); lump(s.k, cloth(c), 0.5, 0.26, 0.28, x, 0.46, 0.02); } s.block(0.0, 0.0, 2.7, 0.4, 0.0, 0.44, true);
            });
            s.set(t, no, 1.7, 0.6, true, |s| {
                for x in [-0.7, 0.7] { rod(s.k, WOODP, 0.025, v3(x, 0.0, 0.15), v3(x * 0.9, 1.9, -0.2)); }
                s.frame(Mat4::from_translation(v3(0.0, 1.3, -0.08)) * Mat4::from_rotation_x(-0.18), |s| {
                    s.k.bx(WOODP, 1.6, 1.0, 0.03, 0.0, 0.0, 0.0).rect_xy(mat(L_FLAT, 0x2f7a4a, 0.8, 0.0), -0.75, 0.75, -0.45, 0.45, 0.017);
                    let l = |k: &mut Kit, x0: f32, x1: f32, y0: f32, y1: f32| k.rect_xy(WHITE, x0, x1, y0, y1, 0.02);
                    for (a, b, c, d) in [(-0.7, 0.7, 0.39, 0.4), (-0.7, 0.7, -0.4, -0.39), (-0.7, -0.69, -0.4, 0.4), (0.69, 0.7, -0.4, 0.4), (-0.005, 0.005, -0.4, 0.4), (-0.7, -0.5, 0.2, 0.21),
                        (-0.7, -0.5, -0.21, -0.2), (-0.51, -0.5, -0.2, 0.2), (0.5, 0.7, 0.2, 0.21), (0.5, 0.7, -0.21, -0.2), (0.5, 0.51, -0.2, 0.2)] {
                        l(s.k, a, b, c, d);
                    }
                    for (i, (x, y)) in [(-0.6, 0.0), (-0.38, 0.22), (-0.36, -0.2), (-0.12, 0.05), (0.2, 0.26), (0.24, -0.12), (0.42, 0.1)].into_iter().enumerate() {
                        let c = plastic(if i % 2 == 0 { 0xe5485d } else { 0xf6cd45 }); s.k.rect_xy(c, x - 0.03, x + 0.03, y - 0.03, y + 0.03, 0.024);
                    }
                    s.k.quad(WHITE, v3(-0.12, 0.03, 0.022), v3(0.18, 0.23, 0.022), v3(0.17, 0.245, 0.022), v3(-0.13, 0.045, 0.022));
                });
                s.block(0.0, 0.0, 1.6, 0.5, 0.0, 1.8, false);
            });
            s.set(t, so + no, 1.6, 1.4, false, |s| {
                let m = plastic(0xe5485d); table(s.k, m); s.block(0.0, 0.0, 0.76, 0.76, 0.0, 0.74, true);
                for (x, z, a) in [(-0.62, 0.1, 1.4), (0.62, 0.0, -1.5), (0.05, 0.6, 3.0)] { s.put(v3(x * 0.95, 0.0, z * 0.9), a, |s| seat(s, m)); } football(s.k, 0.1, 0.84, 0.05);
            });
            let e = t.size(); let (p, yaw, _) = t.at(v2(e.x * 0.46, e.y * 0.42));
            s.put(p, yaw, |s| {
                for i in 0..19 {
                    let (a, r) = (i as f32 * 2.4, 0.125 * (i as f32).sqrt()); let (c, y) = (s.sweet(), 2.22 + (i % 3) as f32 * 0.16 - 0.1 * (1.0 - r));
                    s.k.ellipsoid(mat(L_FLAT, c, 0.12, 0.0), v3(0.135, 0.165, 0.135), v3(a.sin() * r, y, a.cos() * r), 12, false);
                }
                let hoop = [(0.2, 2.74), (0.6, 2.58), (0.72, 2.32), (0.55, 2.08), (0.25, 1.99)];
                let p = |i: usize, j: usize| { let (a, (r, y)) = (i as f32 / 12.0 * TAU, hoop[j]); v3(a.sin() * r, y, a.cos() * r) };
                for i in 0..12 {
                    for j in 0..5 { s.k.cyl(plastic(CREAM), 0.005, 0.005, p(i, j), p(i + 1, j), 3, false); if j < 4 { s.k.cyl(plastic(CREAM), 0.005, 0.005, p(i, j), p(i, j + 1), 3, false); } }
                }
            });
            for (a, b) in [(v2(0.1, 0.15), v2(e.x - 0.1, e.y - 0.2)), (v2(0.1, e.y - 0.2), v2(e.x - 0.1, 0.15))] {
                let (a, b) = (t.at(a).0, t.at(b).0); bunting(s.k, &mut s.rng, a + Vec3::Y * 2.68, b + Vec3::Y * 2.68, 0.16, 0.2, 0);
            }
        }
        // bicycles: one on the stand, some waiting, and a good deal of oil
        2 => {
            s.set(t, no, 2.8, 0.7, true, |s| {
                on(s.k, wood, 2.8, 0.07, 0.68, 0.0, 0.82, 0.0); for x in [-1.3, 0.0, 1.3] { on(s.k, WOODP, 0.09, 0.82, 0.6, x, 0.0, 0.0); } on(s.k, WOODP, 2.6, 0.04, 0.55, 0.0, 0.25, 0.0);
                s.k.rect_xy(mat(L_WOOD, 0xd8b98a, 0.0, 0.0), -1.35, 1.35, 1.05, 2.0, -0.33);
                for (i, x) in row(2.5, 0.2).enumerate() {
                    let h = 0.18 + 0.12 * ((i * 5) % 4) as f32 / 3.0; let c = SWEET[i % 8];
                    s.k.bx(GREY, 0.028, h, 0.012, x, 1.82 - h * 0.5, -0.32).bx(plastic(c), 0.04, 0.11, 0.02, x, 1.78 - h, -0.32); if i % 3 == 0 { s.k.bx(GREY, 0.08, 0.05, 0.012, x, 1.83, -0.318); }
                }
                for x in [-1.1, -0.85, 0.9] { let c = s.sweet(); turn(s.k, plastic(c), v3(x, 0.89, -0.1), &[(0.06, 0.0), (0.06, 0.15), (0.0, 0.15)], 7); }
                s.k.bx(GREY, 0.2, 0.14, 0.16, 0.45, 0.95, 0.2).cyl(GREY, 0.012, 0.012, v3(0.3, 0.97, 0.3), v3(0.6, 0.97, 0.3), 4, false);
                for x in [-0.6, -0.2, 0.7] { let c = s.sweet(); on(s.k, plastic(c), 0.32, 0.2, 0.36, x, 0.29, 0.0); } s.block(0.0, 0.0, 2.8, 0.7, 0.0, 0.89, true);
            });
            s.set(t, we, 1.9, 1.0, false, |s| {
                s.k.cyl(GREY, 0.03, 0.03, v3(-0.1, 0.0, -0.25), v3(-0.1, 1.25, -0.25), 6, false).cyl(GREY, 0.025, 0.025, v3(-0.1, 1.2, -0.25), v3(-0.1, 1.2, 0.1), 5, false);
                turn(s.k, GREY, v3(-0.1, 0.0, -0.25), &[(0.28, 0.0), (0.0, 0.05)], 8); s.frame(Mat4::from_translation(v3(0.05, 0.42, 0.12)) * Mat4::from_rotation_z(0.06), |s| bicycle(s, 0xf08ab6));
                s.block(0.0, 0.0, 1.7, 0.6, 0.0, 1.4, false); s.gaps();
            });
            for (side, c) in [(ea, 0x4c9fdd), (ea + we, 0x7dcfa6), (so + ea, 0xf6cd45)] {
                s.set(t, side, 1.75, 0.42, false, |s| {
                    s.frame(Mat4::from_translation(v3(0.0, 0.0, 0.02)) * Mat4::from_rotation_x(-0.13), |s| bicycle(s, c)); s.block(0.0, 0.0, 1.6, 0.3, 0.0, 0.85, false); s.gaps();
                });
            }
            s.set(t, so + ea, 0.8, 0.8, true, |s| {
                for i in 0..6 {
                    let (c, x, z) = (if i == 3 { s.sweet() } else { 0x26262a }, s.rng.r(-0.03, 0.03), s.rng.r(-0.03, 0.03));
                    turn(s.k, plastic(c), v3(x, i as f32 * 0.115, z), &[(0.24, 0.0), (0.34, 0.025), (0.34, 0.085), (0.24, 0.112), (0.22, 0.06)], 12);
                }
                s.round(0.0, 0.0, 0.34, 0.0, 0.69, true);
                for (x, y) in [(-0.1, 1.35), (0.15, 1.75)] {
                    let old = s.k.push(Mat4::from_translation(v3(x, y, -0.36)) * Mat4::from_rotation_x(PI / 2.0)); turn(s.k, CHROME, Vec3::ZERO, &[(0.27, 0.0), (0.29, 0.03), (0.31, 0.0)], 14);
                    s.k.pop(old);
                }
            });
            s.set(t, any, 0.4, 0.4, false, tins_oil);
        }
        // the bakery, up since four. Under the cloth: not for sale
        3 => {
            s.set(t, no, 2.1, 1.35, true, oven);
            s.set(t, ea, 1.3, 0.55, true, |s| {
                for x in [-0.6, 0.6] { for z in [-0.22, 0.22] { on(s.k, GREY, 0.035, 1.9, 0.035, x, 0.0, z); } }
                for i in 0..6 {
                    let y = 0.25 + i as f32 * 0.29; s.k.bx(GREY.shade(1.2), 1.2, 0.02, 0.5, 0.0, y, 0.0);
                    for x in row(1.15, 0.19) {
                        for z in [-0.12, 0.12] { if s.rng.chance(0.85) { let (m, r) = (DOUGH.shade(s.rng.r(0.75, 1.15)), s.rng.r(0.9, 1.1)); lump(s.k, m, 0.16 * r, 0.09 * r, 0.2, x, y + 0.01, z); } }
                    }
                }
                s.block(0.0, 0.0, 1.25, 0.5, 0.0, 1.9, true);
            });
            s.set(t, so, 2.4, 0.7, false, |s| {
                on(s.k, TILES.tint(0xe8a25c), 2.4, 0.62, 0.66, 0.0, 0.0, 0.0); s.k.bx(CREAM_TOP, 2.44, 0.05, 0.7, 0.0, 0.64, 0.0).bx(CREAM_TOP, 2.4, 0.03, 0.4, 0.0, 1.03, -0.12);
                for x in [-1.18, -0.4, 0.4, 1.18] { on(s.k, CHROME, 0.025, 0.37, 0.025, x, 0.66, 0.29); }
                for (j, z) in [(0, 0.18), (1, -0.06)] {
                    for x in row(2.25, 0.22) {
                        let c = s.sweet(); let k = &mut *s.k;
                        if j == 0 {
                            turn(k, DOUGH.shade(0.8), v3(x, 0.665, z), &[(0.05, 0.0), (0.065, 0.055)], 7); lump(k, plastic(c), 0.15, 0.08, 0.15, x, 0.72, z);
                            lump(k, plastic(0xe5485d), 0.03, 0.03, 0.03, x, 0.79, z);
                        } else { lump(k, DOUGH, 0.2, 0.1, 0.16, x, 0.665, z); }
                    }
                }
                s.block(0.0, 0.0, 2.4, 0.68, 0.0, 1.04, true);
            });
            s.set(t, so + we, 1.5, 0.85, false, |s| {
                on(s.k, wood, 1.5, 0.06, 0.8, 0.0, 0.74, 0.0); for (x, z) in [(-0.68, -0.33), (0.68, -0.33), (0.68, 0.33), (-0.68, 0.33)] { on(s.k, WOODP, 0.07, 0.74, 0.07, x, 0.0, z); }
                let r = s.k.push(Mat4::from_translation(v3(0.36, 0.8, 0.0)) * Mat4::from_rotation_y(-0.7)); cake(s.k); s.k.pop(r); lump(s.k, plastic(0xf3e3c4), 0.34, 0.1, 0.28, -0.45, 0.8, 0.05);
                s.k.cyl(WOODP, 0.03, 0.03, v3(-0.65, 0.83, 0.26), v3(-0.3, 0.83, 0.3), 6, true); lump(s.k, plastic(0xf6a9c6), 0.16, 0.1, 0.16, -0.05, 0.8, 0.22);
                s.block(0.0, 0.0, 1.5, 0.8, 0.0, 0.8, true);
            });
            s.set(t, any, 1.0, 0.6, false, bags); s.set(t, any, 0.95, 0.6, false, bags);
        }
        // the games room: no window, and nobody has missed one
        4 => {
            for _ in 0..3 { s.set(t, so, 0.76, 0.8, true, arcade); }
            for i in 0..3 {
                s.set(t, we + no, 0.95, 1.25, true, |s| {
                    s.frame(Mat4::from_translation(v3(0.0, 0.0, -0.32)), |s| {
                        on(s.k, wood, 0.92, 0.04, 0.58, 0.0, 0.7, 0.0); for x in [-0.44, 0.44] { on(s.k, wood, 0.04, 0.7, 0.55, x, 0.0, 0.0); }
                        s.k.bx(DARK, 0.52, 0.34, 0.03, 0.0, 1.0, -0.12).bx(DARK, 0.05, 0.12, 0.05, 0.0, 0.8, -0.13);
                        s.k.rect_xy(plastic([0x4c9fdd, 0xf08ab6, 0x7dcfa6][i]).glow(0.22), -0.24, 0.24, 0.85, 1.15, -0.1);
                        for j in 0..3 { let c = plastic(SWEET[(i * 3 + j) % 8]).glow(0.3); s.k.rect_xy(c, -0.2 + j as f32 * 0.14, -0.12 + j as f32 * 0.14, 0.9, 0.96 + 0.07 * j as f32, -0.096); }
                        on(s.k, DARK, 0.4, 0.025, 0.14, 0.0, 0.74, 0.13); on(s.k, DARK, 0.18, 0.42, 0.42, -0.3, 0.0, 0.0); s.block(0.0, 0.0, 0.92, 0.58, 0.0, 0.74, true);
                    });
                    let (c, r) = (plastic(s.sweet()), s.rng.r(-0.3, 0.3)); s.put(v3(0.05, 0.0, 0.3), PI + r, |s| seat(s, c));
                });
            }
            let (p, yaw, _) = t.at(t.size() * 0.5);
            s.put(p, yaw, |s| {
                let m = cloth(0x2f2a66); s.k.quad(m, v3(-2.1, 0.02, 1.5), v3(2.1, 0.02, 1.5), v3(2.1, 0.02, -1.5), v3(-2.1, 0.02, -1.5));
                for i in 0..22 {
                    let (x, z, r) = (((i * 7) % 11) as f32 * 0.38 - 1.9, ((i * 5) % 9) as f32 * 0.33 - 1.32, 0.05 + 0.03 * (i % 3) as f32); let c = cloth(SWEET[i % 7]);
                    s.k.quad(c, v3(x - r, 0.023, z), v3(x, 0.023, z + r), v3(x + r, 0.023, z), v3(x, 0.023, z - r));
                }
            });
            let e = t.size();
            for (u, v, w, d) in [(0.56, 0.42, 2.2, 1.2), (0.24, 0.5, 1.4, 0.9)] {
                let c = v2(e.x * u, e.y * v);
                if t.take([c.x - w * 0.5, c.x + w * 0.5, c.y - d * 0.5, c.y + d * 0.5], true) { let (p, yaw, _) = t.at(c); s.put(p, yaw, |s| if w > 2.0 { billiards(s) } else { table_football(s) }); }
            }
        }
        // the sweet shop: this is what they are fighting over
        5 => {
            for i in 0..3 {
                s.set(t, so, 1.9, 0.42, true, |s| shelves(s, plastic(0xf7f1e4), 1.9, 2.1, 0.38, 5, |s, j, y| for (n, x) in row(1.8, 0.225).enumerate() {
                    let c = SWEET[(n + j * 2 + i * 3) % 7]; jar(s.k, c, if j % 2 == 0 { 0xe5485d } else { CREAM }, x, y, 0.02, 0.092, if j == 0 { 0.32 } else { 0.27 });
                }));
            }
            let e = t.size(); let c = v2(e.x * 0.5, e.y - 2.42); for x in [-1.0, 1.0] { t.gates.push(v2(c.x + x, e.y - 1.24)); }
            if t.take([c.x - 1.4, c.x + 1.4, c.y - 0.35, c.y + 0.35], true) {
                let (p, yaw, _) = t.at(c);
                s.put(p, yaw + PI, |s| {
                    for i in 0..8 { let x = -1.225 + i as f32 * 0.35; on(s.k, plastic(if i % 2 == 0 { 0xf08ab6 } else { CREAM }), 0.35, 0.92, 0.62, x, 0.0, 0.0); }
                    s.k.bx(CREAM_TOP, 2.9, 0.05, 0.72, 0.0, 0.945, 0.0); s.block(0.0, 0.0, 2.8, 0.66, 0.0, 0.97, true);
                    for (i, x) in [-1.25, -0.95, -0.65, 0.75, 1.0, 1.25].into_iter().enumerate() { jar(s.k, SWEET[i], 0xe5485d, x, 0.97, 0.05, 0.13, 0.34); }
                    turn(s.k, plastic(0x7dcfa6), v3(-0.2, 0.97, 0.05), &[(0.1, 0.0), (0.13, 0.12), (0.0, 0.12)], 9);
                    for i in 0..7 {
                        let (a, r) = (i as f32 * 0.9, if i == 0 { 0.0 } else { 0.08 }); let c = plastic(SWEET[i]);
                        lolly(s.k, c, plastic(CREAM), -0.2 + a.sin() * r, 1.05, 0.05 + a.cos() * r, 0.14 + 0.05 * (i % 3) as f32, 0.055);
                    }
                    on(s.k, plastic(0x4c9fdd), 0.3, 0.2, 0.28, 0.35, 0.97, 0.0); turn(s.k, CHROME, v3(0.35, 1.17, 0.0), &[(0.04, 0.0), (0.18, 0.05), (0.16, 0.05), (0.0, 0.03)], 10);
                    lump(s.k, plastic(0xe5485d), 0.2, 0.07, 0.2, 0.35, 1.2, 0.0);
                });
            }
            s.set(t, we + ea, 1.1, 0.5, false, |s| { gum(s, -0.27, 0.0); gum(s, 0.27, 0.0); });
            s.set(t, we + ea, 1.5, 0.75, false, |s| {
                let r = s.at.king; on(s.k, plastic(0x4c9fdd), 1.45, 0.84, 0.68, 0.0, 0.03, 0.0); s.k.bx(CHROME, 1.47, 0.04, 0.7, 0.0, 0.88, 0.0);
                for x in [-0.35, 0.35] { s.k.bx(mat(L_FLAT, 0xbfe6ef, 0.05, 0.0), 0.64, 0.02, 0.56, x, 0.905, 0.0); } s.k.rect_xy(plastic(CREAM), -0.6, 0.6, 0.16, 0.76, 0.343);
                decal(s.dk, r, 0.0, 0.46, 0.353, 0.55, 0.55, 0xffffff, 1.0, 0.0, 0.4); s.block(0.0, 0.0, 1.45, 0.7, 0.0, 0.91, true);
            });
            for side in [no, no] {
                s.set(t, side, 0.75, 0.5, true, |s| {
                    let c = s.sweet(); turn(s.k, plastic(c), Vec3::ZERO, &[(0.2, 0.0), (0.24, 0.3), (0.21, 0.3), (0.0, 0.26)], 10); let c = plastic(s.rng.pick(&[0xe5485d, 0xf08ab6, 0x9673cf]));
                    lolly(s.k, c, plastic(CREAM), 0.0, 0.2, 0.0, 0.95, 0.4); s.round(0.0, 0.0, 0.22, 0.0, 1.7, false);
                });
            }
            let (a, b) = (t.at(v2(0.1, 2.9)).0, t.at(v2(e.x - 0.1, 2.9)).0); bunting(s.k, &mut s.rng, a + Vec3::Y * 2.6, b + Vec3::Y * 2.6, 0.2, 0.22, 0);
        }
        // the barber's, for bears who want to look their best
        6 => {
            s.set(t, no, 3.4, 1.55, true, |s| {
                on(s.k, plastic(0xf7f1e4), 3.3, 0.06, 0.36, 0.0, 0.84, -0.58); on(s.k, plastic(0x4f8fca), 3.2, 0.5, 0.3, 0.0, 0.34, -0.6);
                for x in [-0.85, 0.85] {
                    s.k.bx(plastic(0xe5485d), 1.16, 1.0, 0.03, x, 1.52, -0.75).rect_xy(MIRROR, x - 0.52, x + 0.52, 1.08, 1.96, -0.73);
                    for i in 0..5 { turn(s.k, plastic(CREAM).glow(0.4), v3(x - 0.48 + i as f32 * 0.24, 2.0, -0.72), &[(0.0, 0.0), (0.035, 0.035), (0.0, 0.07)], 6); }
                    s.put(v3(x, 0.0, 0.18), PI + x * 0.4, barber_chair); for i in 0..5 { let c = s.sweet(); bottle(s.k, c, x - 0.4 + i as f32 * 0.1, 0.9, -0.6, 0.2 + 0.03 * (i % 3) as f32); }
                }
                s.block(0.0, -0.58, 3.3, 0.36, 0.0, 0.9, true);
            });
            s.set(t, no + ea + we, 1.6, 0.5, true, |s| {
                for x in [-0.52, 0.0, 0.52] { let c = plastic(0xf6cd45); s.put(v3(x, 0.0, 0.0), 0.0, |s| chair(s.k, c)); } let r = [s.at.bear, s.at.king];
                for (i, x) in [-0.4, 0.4].into_iter().enumerate() { picture(s, r[i], [0xf6cd45, 0x7fd0d8][i], x, 1.62, -0.25, 0.5, 0.6); } s.block(0.0, 0.0, 1.5, 0.45, 0.0, 0.44, true);
            });
            s.set(t, any, 0.5, 0.3, true, |s| {
                on(s.k, plastic(0xf7f1e4), 0.44, 0.9, 0.26, 0.0, 0.0, 0.0);
                for i in 0..3 { let c = cloth(s.sweet()); for j in 0..2 { s.k.bx(c.shade(1.0 - 0.1 * j as f32), 0.3, 0.05, 0.2, 0.0, 0.925 + 0.1 * i as f32 + 0.05 * j as f32, 0.0); } }
                s.block(0.0, 0.0, 0.44, 0.26, 0.0, 0.9, true);
            });
        }
        // the sewing room, where the flags come from
        7 => {
            s.set(t, we, 2.0, 0.6, true, |s| {
                for x in [-0.95, 0.95] { on(s.k, WOODP, 0.07, 2.0, 0.5, x, 0.0, 0.0); }
                for j in 0..5 {
                    for z in [-0.12, 0.13] {
                        let (c, y) = (cloth(s.sweet()), 0.2 + j as f32 * 0.4 + if z > 0.0 { -0.06 } else { 0.06 }); s.k.cyl(c, 0.095, 0.095, v3(-0.9, y, z), v3(0.9, y, z), 8, true);
                        if z > 0.0 { s.k.quad(c.shade(0.92), v3(-0.75, y - 0.26, z + 0.1), v3(0.3, y - 0.3, z + 0.11), v3(0.3, y, z + 0.093), v3(-0.75, y, z + 0.093)); }
                    }
                }
                s.block(0.0, 0.0, 2.0, 0.5, 0.0, 2.0, true);
            });
            for c in [0x24262b, 0x9a2f3a] {
                s.set(t, so + ea, 1.2, 1.15, false, |s| {
                    s.frame(Mat4::from_translation(v3(0.0, 0.0, -0.3)), |s| sewing_machine(s, c)); let m = plastic(s.sweet()); s.put(v3(0.0, 0.0, 0.32), PI, |s| seat(s, m));
                });
            }
            let e = t.size(); let c = e * v2(0.47, 0.42);
            if t.take([c.x - 1.15, c.x + 1.15, c.y - 0.55, c.y + 0.55], true) {
                let (p, yaw, _) = t.at(c);
                s.put(p, yaw, |s| {
                    on(s.k, wood, 2.3, 0.06, 1.1, 0.0, 0.8, 0.0); for (x, z) in [(-1.05, -0.45), (1.05, -0.45), (1.05, 0.45), (-1.05, 0.45)] { on(s.k, WOODP, 0.08, 0.8, 0.08, x, 0.0, z); }
                    s.block(0.0, 0.0, 2.3, 1.1, 0.0, 0.86, true); flags_in_progress(s);
                });
            }
            s.set(t, no, 1.6, 0.45, true, |s| shelves(s, plastic(CREAM), 1.6, 1.9, 0.42, 5, |s, _, y| for x in row(1.5, 0.37) {
                let c = cloth(s.sweet()); let n = s.rng.below(4) + 1; for i in 0..n { s.k.bx(if i % 2 == 0 { c } else { c.shade(0.85) }, 0.32, 0.055, 0.32, x, y + 0.03 + i as f32 * 0.058, 0.0); }
            }));
            for c in [0xf08ab6, 0x7dcfa6] { s.set(t, no + ea, 0.6, 0.6, true, |s| dummy(s, c)); }
        }
        // the bar on the square
        8 => {
            s.set(t, no, 3.9, 2.15, true, |s| {
                for x in [-0.98, 0.98] {
                    s.put(v3(x, 0.95, -0.9), 0.0, |s| {
                        shelves(s, wood, 1.9, 1.35, 0.28, 3, |s, j, y| for x in row(1.8, 0.15) {
                            if !s.rng.chance(0.9) { continue; }
                            let c = s.rng.pick(&[0x3f7a3a, 0x7a4a22, 0xe5485d, 0xf6cd45, 0x4c9fdd, 0xf08ab6, 0xd8e8ea]); let h = s.rng.r(0.24, 0.34) - 0.02 * j as f32; bottle(s.k, c, x, y, 0.0, h);
                        });
                    });
                }
                on(s.k, WOODP, 3.85, 0.92, 0.36, 0.0, 0.0, -0.87); s.block(0.0, -0.87, 3.85, 0.36, 0.0, 2.3, true);
                s.frame(Mat4::from_translation(v3(0.0, 0.0, -0.1)), |s| {
                    on(s.k, TILES.tint(0x4f9a8a), 3.6, 1.0, 0.44, 0.0, 0.0, 0.42);
                    s.k.bx(mat(L_WOOD, 0x6a4026, 0.0, 0.0), 3.8, 0.06, 0.62, 0.0, 1.03, 0.42).cyl(CHROME, 0.022, 0.022, v3(-1.75, 0.2, 0.74), v3(1.75, 0.2, 0.74), 6, false);
                    s.block(0.0, 0.42, 3.7, 0.52, 0.0, 1.06, true); for x in [-1.5, -0.95, 0.95, 1.5] { let c = s.rng.pick(&[0xe5485d, 0xf6cd45]); stool(s, c, x, 0.98, 0.76); }
                    turn(s.k, GOLD, v3(0.9, 1.06, 0.36), &[(0.06, 0.0), (0.03, 0.05), (0.03, 0.34), (0.05, 0.38), (0.0, 0.42)], 8);
                    s.k.cyl(GOLD, 0.014, 0.014, v3(0.9, 1.32, 0.38), v3(0.9, 1.3, 0.52), 5, false).bx(plastic(0xe5485d), 0.03, 0.16, 0.03, 0.9, 1.5, 0.42);
                    for x in [-1.5, -0.62, -0.44, 0.35, 1.45] { let c = s.rng.pick(&[0xf0a03a, 0xe5485d, 0x7dcfa6]); glass(s.k, c, x, 1.06, 0.5); }
                });
            });
            s.set(t, ea + we, 0.8, 0.6, true, jukebox);
            s.set(t, any, 0.75, 0.7, true, |s| {
                on(s.k, plastic(0xe5485d), 0.7, 1.75, 0.62, 0.0, 0.03, 0.0); s.k.rect_xy(mat(L_FLAT, 0xbfe9f5, 0.1, 0.0).glow(0.12), -0.29, 0.29, 0.22, 1.5, 0.315);
                for j in 0..4 {
                    let y = 0.26 + j as f32 * 0.32; s.k.rect_xy(CHROME, -0.29, 0.29, y - 0.025, y - 0.01, 0.32);
                    for x in row(0.56, 0.093) {
                        let c = s.sweet(); s.k.rect_xy(plastic(c).glow(0.06), x - 0.03, x + 0.03, y - 0.01, y + 0.15, 0.322);
                        s.k.rect_xy(plastic(c).glow(0.06), x - 0.012, x + 0.012, y + 0.15, y + 0.21, 0.322);
                    }
                }
                s.block(0.0, 0.0, 0.7, 0.64, 0.0, 1.78, true);
            });
            let e = t.size(); let (a, b) = (t.at(v2(0.1, 3.0)).0, t.at(v2(e.x - 0.1, 3.0)).0); bulbs(s, a + Vec3::Y * 2.6, b + Vec3::Y * 2.6);
        }
        // the store room, and one crate that is not for the shop
        9 => {
            for i in 0..2 {
                s.set(t, we, 2.3, 0.55, true, |s| shelves(s, wood, 2.3, 2.1, 0.52, 4, |s, j, y| for x in row(2.2, [0.44, 0.31, 0.36, 0.44][(i + j) % 4]) {
                    if s.rng.chance(0.1) { continue; } let c = s.sweet();
                    match (i + j) % 4 {
                        0 => {
                            let (r, m) = (s.at.crate_label, BOARD.shade(s.rng.r(0.85, 1.1)));
                            s.put(v3(x, y, 0.0), 0.0, |s| { on(s.k, m, 0.4, 0.3, 0.44, 0.0, 0.0, 0.0); decal(s.dk, r, 0.0, 0.15, 0.232, 0.3, 0.15, 0xffffff, 0.9, 0.0, 0.8); });
                        }
                        1 => jar(s.k, c, 0xf7f1e4, x, y, 0.05, 0.12, 0.34), 2 => lump(s.k, SACK.shade(s.rng.r(0.85, 1.05)), 0.34, 0.3, 0.4, x, y, 0.0),
                        _ => { let h = s.rng.r(0.2, 0.36); on(s.k, plastic(c), 0.38, h, 0.4, x, y, 0.0); s.k.rect_xy(plastic(CREAM), x - 0.12, x + 0.12, y + h * 0.3, y + h * 0.7, 0.206); }
                    }
                }));
            }
            s.set(t, so + no, 1.0, 0.75, false, |s| {
                let m = BOARD;
                for (x, z, w, d) in [(0.0, 0.33, 0.96, 0.03), (0.0, -0.33, 0.96, 0.03), (-0.47, 0.0, 0.03, 0.66), (0.47, 0.0, 0.03, 0.66)] {
                    for y in [0.0, 0.2] { on(s.k, m.shade(1.0 - y), w, 0.17, d, x, y, z); }
                }
                s.k.quad(WOODP.shade(0.5), v3(-0.46, 0.14, 0.32), v3(0.46, 0.14, 0.32), v3(0.46, 0.14, -0.32), v3(-0.46, 0.14, -0.32));
                for i in 0..11 {
                    let (x, z) = ((i % 4) as f32 * 0.24 - 0.36, (i / 4) as f32 * 0.22 - 0.2);
                    let m = Mat4::from_translation(v3(x, 0.24 + 0.05 * (i % 3) as f32, z)) * Mat4::from_rotation_z(s.rng.r(-0.7, 0.7)) * Mat4::from_rotation_x(s.rng.r(-0.6, 0.6));
                    party_hat(s.k, SWEET[i % 8], SWEET[(i * 3 + 5) % 8], m);
                }
                let r = s.at.crate_label; decal(s.dk, r, 0.0, 0.2, 0.352, 0.6, 0.3, 0xffffff, 0.9, 0.0, 0.8); s.block(0.0, 0.0, 0.98, 0.7, 0.0, 0.38, true);
            });
            s.set(t, ea, 1.1, 0.7, false, bags); s.set(t, ea + so, 1.0, 1.0, false, |s| { heap(s, 2, 1.0, 1.02, 1.0); s.block(0.0, 0.0, 1.0, 1.0, 0.0, 1.02, true); });
            s.set(t, no + ea + so, 1.0, 1.0, false, |s| { heap(s, 0, 1.0, 0.92, 1.0); s.block(0.0, 0.0, 1.0, 1.0, 0.0, 0.92, true); });
            s.set(t, any, 0.7, 0.3, true, |s| {
                for x in [-0.2, 0.2] { beam(s.k, plastic(0xf6cd45), v3(x, 0.0, 0.12), v3(x * 0.8, 2.3, -0.1), 0.05, 0.03); }
                for i in 0..7 { let u = (i as f32 + 0.6) / 7.5; let (y, z, w) = (2.3 * u, 0.12 - 0.22 * u, 0.2 - 0.04 * u); beam(s.k, plastic(0xf6cd45), v3(-w, y, z), v3(w, y, z), 0.05, 0.03); }
            });
        }
        // Radio Gummy: records, a microphone, a banner that is not up yet
        10 => {
            s.set(t, so, 3.0, 1.5, true, studio);
            s.set(t, we + ea, 1.3, 0.42, true, |s| {
                shelves(s, wood, 1.3, 1.5, 0.38, 3, |s, _, y| for x in row(1.2, 0.03) {
                    let c = s.sweet(); if s.rng.chance(0.93) { s.k.bx(plastic(c).shade(0.85), 0.02, 0.33, 0.32, x, y + 0.165, 0.0); }
                });
            });
            s.set(t, any, 0.5, 0.35, true, |s| {
                let (a, b) = (v3(-0.12, 0.02, 0.06), v3(0.1, 2.25, -0.1)); s.k.cyl(cloth(0xf7f1e4), 0.11, 0.11, a, b, 9, true);
                for (t, c) in [(0.2, 0xe5485d), (0.5, 0xf6cd45), (0.8, 0x4c9fdd)] { let d = b - a; s.k.cyl(plastic(c), 0.116, 0.116, a + d * (t - 0.012), a + d * (t + 0.012), 9, false); }
                s.k.quad(cloth(0xf7f1e4), a + v3(0.1, 0.12, 0.05), a + v3(0.34, 0.2, 0.1), b + v3(0.22, -0.12, 0.14), b + v3(0.1, -0.05, 0.05));
                for (i, t) in [0.12, 0.3, 0.47, 0.64, 0.82].into_iter().enumerate() {
                    let (p, d) = (a.lerp(b, t) + v3(0.17, 0.03, 0.085), (b - a) * 0.055); let u = v3(0.07, 0.01, 0.03); s.k.quad(plastic(SWEET[i]), p - u - d, p + u - d, p + u + d, p - u + d);
                }
                s.round(0.0, 0.0, 0.16, 0.0, 2.2, false);
            });
            s.set(t, any, 1.7, 0.95, false, |s| sofa(s, 0x9673cf, 1.7));
            s.set(t, any, 0.6, 0.6, true, |s| s.put(Vec3::ZERO, 0.0, |s| {
                turn(s.k, plastic(0xf58c3f), Vec3::ZERO, &[(0.2, 0.0), (0.25, 0.34), (0.2, 0.34), (0.0, 0.3)], 9);
                for i in 0..9 { let a = i as f32 * 2.4; blade(s.k, plastic(GREENS[i % 5]), v3(0.0, 0.32, 0.0), v3(a.sin() * 0.7, 1.4, a.cos() * 0.7).normalize(), s.rng.r(0.6, 1.0), 0.15, 0.25, 3); }
                s.round(0.0, 0.0, 0.24, 0.0, 0.5, false);
            }));
        }
        // a kitchen no wider than a corridor, with something on the stove
        _ => {
            s.set(t, no, 2.5, 0.65, true, |s| {
                on(s.k, plastic(0x7dcfa6), 1.6, 0.82, 0.58, -0.44, 0.0, 0.0); s.k.bx(CREAM_TOP, 1.64, 0.05, 0.64, -0.43, 0.845, 0.0);
                s.k.bx(CHROME, 0.5, 0.02, 0.4, -0.8, 0.872, 0.02).bx(DARK, 0.4, 0.01, 0.3, -0.8, 0.884, 0.02);
                for x in [-0.95, -0.42, 0.1] { s.k.rect_xy(plastic(0x5fb58c), x - 0.22, x + 0.22, 0.1, 0.74, 0.295); s.k.bx(CHROME, 0.1, 0.02, 0.02, x, 0.66, 0.3); }
                s.k.cyl(CHROME, 0.014, 0.014, v3(-0.8, 0.87, -0.2), v3(-0.8, 1.12, -0.2), 5, false).cyl(CHROME, 0.014, 0.014, v3(-0.8, 1.12, -0.2), v3(-0.8, 1.08, -0.04), 5, false);
                on(s.k, WHITE, 0.62, 0.86, 0.6, 0.86, 0.0, 0.0); s.k.rect_xy(DARK, 0.62, 1.1, 0.25, 0.62, 0.304);
                s.k.bx(CHROME, 0.46, 0.025, 0.03, 0.86, 0.69, 0.32).bx(DARK, 0.56, 0.015, 0.52, 0.86, 0.868, 0.0);
                for (x, z, r, h, c) in [(0.72, -0.1, 0.13, 0.17, 0xe5485d), (1.0, 0.1, 0.1, 0.11, 0x4c9fdd)] {
                    turn(s.k, plastic(c), v3(x, 0.875, z), &[(r, 0.0), (r, h), (r * 0.5, h + 0.03), (0.0, h + 0.04)], 10); s.k.bx(DARK, 0.05, 0.04, 0.05, x, 0.875 + h + 0.055, z);
                }
                s.k.rect_xy(TILES.tint(0xf7f1e4), -1.25, 1.25, 0.86, 1.5, -0.3); s.k.bx(wood, 1.7, 0.03, 0.2, -0.3, 1.56, -0.2);
                for x in row(1.6, 0.17) { let c = s.sweet(); turn(s.k, plastic(c), v3(x - 0.3, 1.575, -0.2), &[(0.045, 0.0), (0.05, 0.1), (0.0, 0.09)], 7); }
                for (i, x) in [-0.9, -0.55, -0.2, 0.15].into_iter().enumerate() {
                    let r = 0.09 + 0.02 * (i % 2) as f32; let old = s.k.push(Mat4::from_translation(v3(x, 1.33, -0.27)) * Mat4::from_rotation_x(PI / 2.0));
                    turn(s.k, if i % 2 == 0 { DARK } else { GOLD }, Vec3::ZERO, &[(r, 0.0), (r * 0.9, 0.04), (0.0, 0.04)], 10); s.k.pop(old); s.k.bx(DARK, 0.02, 0.13, 0.015, x, 1.47, -0.27);
                }
                s.block(0.0, 0.0, 2.45, 0.62, 0.0, 0.87, true);
            });
            s.set(t, we + ea, 0.72, 0.7, true, |s| {
                let m = mat(L_FLAT, 0xf6a9c6, 0.25, 0.0); on(s.k, m, 0.68, 1.7, 0.62, 0.0, 0.05, 0.0);
                s.k.bx(DARK, 0.68, 0.012, 0.01, 0.0, 1.22, 0.311).bx(CHROME, 0.03, 0.26, 0.04, -0.26, 1.0, 0.33).bx(CHROME, 0.03, 0.16, 0.04, -0.26, 1.42, 0.33);
                for i in 0..6 { let (c, x, y) = (s.sweet(), s.rng.r(-0.15, 0.25), s.rng.r(0.9, 1.65)); s.k.rect_xy(plastic(c), x - 0.03, x + 0.03, y - 0.025, y + 0.03, 0.316 + 0.001 * i as f32); }
                for x in [-0.15, 0.12] { let c = s.sweet(); on(s.k, plastic(c), 0.2, 0.16, 0.25, x, 1.75, 0.0); } s.block(0.0, 0.0, 0.68, 0.64, 0.0, 1.75, true);
            });
            s.set(t, we + ea, 0.8, 0.5, false, |s| {
                on(s.k, wood, 0.8, 0.04, 0.48, 0.0, 0.72, 0.0); for x in [-0.35, 0.35] { on(s.k, WOODP, 0.05, 0.72, 0.4, x, 0.0, 0.0); }
                turn(s.k, plastic(0x4c9fdd), v3(-0.12, 0.76, 0.0), &[(0.07, 0.0), (0.16, 0.08), (0.0, 0.05)], 9);
                for (x, z, c) in [(-0.16, 0.04, 0xf58c3f), (-0.06, -0.03, 0xf6cd45), (-0.14, -0.06, 0xe5485d)] { lump(s.k, plastic(c), 0.09, 0.085, 0.09, x, 0.8, z); }
                glass(s.k, 0xf0a03a, 0.2, 0.76, 0.08); s.block(0.0, 0.0, 0.8, 0.48, 0.0, 0.76, true);
            });
        }
    }
}
const CREAM_TOP: Mat = mat(L_FLAT, 0xf4efe4, 0.3, 0.0);
/// The two chairs never point exactly the same way.
fn barber_chair(s: &mut Site) {
    let m = mat(L_FLAT, 0xc23a48, 0.35, 0.0); let k = &mut *s.k; turn(k, CHROME, Vec3::ZERO, &[(0.3, 0.0), (0.28, 0.05), (0.06, 0.08), (0.06, 0.42)], 10);
    k.bx(m, 0.56, 0.14, 0.52, 0.0, 0.5, 0.0).bxr(m, 0.52, 0.62, 0.12, 0.0, 0.88, -0.27, -0.12, 0.0, 0.0).bxr(m, 0.28, 0.16, 0.1, 0.0, 1.27, -0.33, -0.12, 0.0, 0.0);
    for x in [-0.31, 0.31] { k.bx(CHROME, 0.05, 0.2, 0.36, x, 0.64, -0.02).bx(m, 0.09, 0.05, 0.42, x, 0.76, -0.02); } k.bxr(CHROME, 0.4, 0.03, 0.22, 0.0, 0.2, 0.4, 0.3, 0.0, 0.0);
    for x in [-0.15, 0.15] { rod(k, CHROME, 0.014, v3(x, 0.46, 0.22), v3(x, 0.2, 0.36)); } s.round(0.0, 0.0, 0.36, 0.0, 0.9, false);
}
/// A brick oven with a whitewashed dome and a fire in it.
fn oven(s: &mut Site) {
    let k = &mut *s.k; on(k, BRICK, 2.0, 0.9, 1.25, 0.0, 0.0, 0.0); k.bx(SLAB, 2.1, 0.07, 1.33, 0.0, 0.935, 0.0);
    let old = k.push(Mat4::from_translation(v3(0.0, 0.97, -0.08)) * Mat4::from_scale(v3(0.92, 0.86, 0.56)));
    turn(k, paint(0xf3ead8), Vec3::ZERO, &[(1.0, 0.0), (0.97, 0.35), (0.8, 0.68), (0.45, 0.93), (0.0, 1.0)], 16); k.pop(old);
    // the mouth is an arch: brick outside, embers inside
    on(k, BRICK, 0.96, 0.62, 0.2, 0.0, 0.97, 0.44);
    let arch = |k: &mut Kit, m: Mat, r: f32, z: f32| for i in 0..6 {
        let p = |i: i32| { let a = i as f32 / 6.0 * PI; v3(a.cos() * r, 0.98 + 0.16 + a.sin() * r * 0.8, z) }; k.quad(m, v3(p(i + 1).x, 0.98, z), v3(p(i).x, 0.98, z), p(i), p(i + 1));
    };
    arch(k, SLAB, 0.36, 0.545); arch(k, DARK, 0.3, 0.55); arch(k, EMBER, 0.2, 0.555);
    k.cyl(GREY, 0.13, 0.13, v3(0.35, 1.6, -0.3), v3(0.35, 2.76, -0.3), 9, false); k.rect_xy(DARK, -0.7, 0.7, 0.12, 0.7, 0.627);
    for i in 0..9 {
        let (x, y) = (-0.56 + (i % 5) as f32 * 0.28 + if i > 4 { 0.14 } else { 0.0 }, 0.24 + if i > 4 { 0.23 } else { 0.0 }); k.cyl(BARK, 0.11, 0.11, v3(x, y, 0.5), v3(x, y, 0.66), 7, true);
    }
    k.cyl(WOODP, 0.018, 0.018, v3(0.85, 0.0, 0.72), v3(0.8, 1.9, 0.6), 4, false).bx(WOODP, 0.26, 0.34, 0.02, 0.8, 1.98, 0.6); s.block(0.0, 0.0, 2.05, 1.3, 0.0, 1.0, true);
    s.block(0.0, -0.08, 1.7, 1.0, 1.0, 1.8, false);
}
fn billiards(s: &mut Site) {
    let wood = mat(L_WOOD, 0x7a4a2c, 0.0, 0.0); let k = &mut *s.k; on(k, wood, 2.1, 0.22, 1.1, 0.0, 0.58, 0.0);
    k.quad(cloth(0x2f8a58), v3(-0.95, 0.83, 0.45), v3(0.95, 0.83, 0.45), v3(0.95, 0.83, -0.45), v3(-0.95, 0.83, -0.45)); for z in [-0.5, 0.5] { on(k, wood.shade(1.2), 2.1, 0.09, 0.1, 0.0, 0.78, z); }
    for x in [-1.0, 1.0] { on(k, wood.shade(1.2), 0.1, 0.09, 1.0, x, 0.78, 0.0); } for (x, z) in [(-0.9, -0.42), (0.9, -0.42), (0.9, 0.42), (-0.9, 0.42)] { on(k, wood, 0.13, 0.58, 0.13, x, 0.0, z); }
    for (x, z) in [(-0.93, -0.43), (0.0, -0.44), (0.93, -0.43), (-0.93, 0.43), (0.0, 0.44), (0.93, 0.43)] { on(k, DARK, 0.11, 0.004, 0.08, x, 0.832, z); } let mut n = 0;
    for i in 0..4 { for j in 0..=i { n += 1; let c = SWEET[n % 7]; ball(k, plastic(c), 0.3 + i as f32 * 0.075, 0.83, (j as f32 - i as f32 * 0.5) * 0.085, 0.042); } }
    ball(k, WHITE, -0.5, 0.83, 0.08, 0.042); k.cyl(BOARD, 0.007, 0.012, v3(-0.62, 0.92, 0.1), v3(-1.3, 0.99, 0.32), 4, false); s.block(0.0, 0.0, 2.1, 1.1, 0.0, 0.87, true);
}
fn ball(k: &mut Kit, m: Mat, x: f32, y: f32, z: f32, r: f32) { turn(k, Mat { rough: 30, ..m }, v3(x, y, z), &[(0.0, 0.0), (r * 0.87, r * 0.5), (r * 0.87, r * 1.5), (0.0, r * 2.0)], 6); }
fn table_football(s: &mut Site) {
    let k = &mut *s.k; let m = plastic(0x2f5fa8); for z in [-0.36, 0.36] { on(k, m, 1.3, 0.3, 0.03, 0.0, 0.6, z); }
    for x in [-0.64, 0.64] { on(k, m, 0.03, 0.3, 0.72, x, 0.6, 0.0); k.bx(DARK, 0.034, 0.09, 0.2, x, 0.76, 0.0); }
    k.quad(plastic(0x3fae52), v3(-0.63, 0.72, 0.35), v3(0.63, 0.72, 0.35), v3(0.63, 0.72, -0.35), v3(-0.63, 0.72, -0.35)); on(k, WHITE, 0.012, 0.002, 0.7, 0.0, 0.72, 0.0);
    for (x, z) in [(-0.58, -0.3), (0.58, -0.3), (0.58, 0.3), (-0.58, 0.3)] { on(k, m.shade(0.7), 0.07, 0.6, 0.07, x, 0.0, z); }
    for i in 0..6 {
        let x = -0.5 + i as f32 * 0.2; let (team, e) = if [0, 1, 3].contains(&i) { (plastic(0xe5485d), 1.0) } else { (plastic(0xf6cd45), -1.0) }; let n = [1, 2, 3, 3, 2, 1][i];
        k.cyl(CHROME, 0.008, 0.008, v3(x, 0.86, -0.52), v3(x, 0.86, 0.52), 4, false).cyl(team, 0.02, 0.02, v3(x, 0.86, 0.5 * e), v3(x, 0.86, 0.64 * e), 5, true);
        for j in 0..n { let z = (j as f32 + 0.5 - n as f32 * 0.5) * 0.24; k.bx(team, 0.035, 0.11, 0.05, x, 0.82, z).bx(plastic(0xf7f1e4), 0.035, 0.035, 0.035, x, 0.895, z); }
    }
    ball(k, WHITE, 0.07, 0.72, 0.1, 0.018); s.block(0.0, 0.0, 1.32, 0.76, 0.0, 0.9, true);
}
fn sewing_machine(s: &mut Site, c: u32) {
    let k = &mut *s.k; let m = mat(L_FLAT, c, 0.18, 0.0); on(k, mat(L_WOOD, 0xa8744a, 0.0, 0.0), 1.1, 0.05, 0.5, 0.0, 0.7, 0.0);
    for x in [-0.45, 0.45] { for e in [-0.18, 0.18] { rod(k, DARK, 0.016, v3(x, 0.0, e), v3(x, 0.7, -e)); } k.bx(DARK, 0.04, 0.03, 0.44, x, 0.03, 0.0); } k.bx(DARK, 0.5, 0.02, 0.28, 0.0, 0.1, 0.05);
    let old = k.push(Mat4::from_translation(v3(0.38, 0.38, 0.0)) * Mat4::from_rotation_z(PI / 2.0)); turn(k, DARK, Vec3::ZERO, &[(0.17, -0.01), (0.19, 0.0), (0.17, 0.01)], 12); k.pop(old);
    k.bx(m, 0.46, 0.05, 0.2, 0.0, 0.775, 0.0).bx(m, 0.09, 0.26, 0.1, 0.16, 0.92, 0.0).bx(m, 0.4, 0.09, 0.09, 0.0, 1.04, 0.0).bx(m, 0.08, 0.17, 0.09, -0.17, 1.0, 0.0);
    k.bx(CHROME, 0.012, 0.12, 0.012, -0.17, 0.86, 0.0).bx(GOLD, 0.2, 0.02, 0.092, 0.02, 1.04, 0.0);
    k.cyl(CHROME, 0.06, 0.06, v3(0.21, 1.04, 0.0), v3(0.235, 1.04, 0.0), 9, true); turn(k, plastic(0xe5485d), v3(0.08, 1.085, 0.0), &[(0.022, 0.0), (0.022, 0.05), (0.0, 0.05)], 6);
    let c = cloth(s.sweet()); let k = &mut *s.k; k.quad(c, v3(-0.42, 0.753, 0.2), v3(-0.02, 0.753, 0.24), v3(-0.02, 0.805, -0.02), v3(-0.42, 0.805, -0.05));
    k.quad(c, v3(-0.42, 0.45, 0.3), v3(-0.05, 0.38, 0.3), v3(-0.02, 0.753, 0.252), v3(-0.42, 0.753, 0.252)); s.block(0.0, 0.0, 1.1, 0.5, 0.0, 0.75, true);
}
/// A dressmaker's dummy, in something nearly finished.
fn dummy(s: &mut Site, c: u32) {
    let k = &mut *s.k; k.cyl(WOODP, 0.018, 0.018, v3(0.0, 0.05, 0.0), v3(0.0, 0.95, 0.0), 5, false);
    for a in [0.0f32, 2.1, 4.2] { rod(k, WOODP, 0.016, v3(a.sin() * 0.24, 0.0, a.cos() * 0.24), v3(0.0, 0.16, 0.0)); } let old = k.push(Mat4::from_scale(v3(1.0, 1.0, 0.75)));
    turn(k, cloth(0xe8d8b8), Vec3::ZERO, &[(0.13, 1.3), (0.17, 1.42), (0.15, 1.5), (0.05, 1.54), (0.045, 1.62), (0.0, 1.63)], 10);
    turn(k, cloth(c), Vec3::ZERO, &[(0.36, 0.5), (0.2, 0.92), (0.125, 1.08), (0.165, 1.3), (0.13, 1.34)], 12); turn(k, cloth(CREAM), Vec3::ZERO, &[(0.365, 0.48), (0.35, 0.56)], 12);
    turn(k, cloth(0xf6cd45), Vec3::ZERO, &[(0.13, 1.05), (0.13, 1.11)], 12); k.pop(old); s.round(0.0, 0.0, 0.26, 0.0, 1.6, false);
}
/// The cutting table: flags cut, flags sewn on, and flags that are still only paper.
fn flags_in_progress(s: &mut Site) {
    let (y, mut p) = (0.868, v3(-1.0, 0.868, -0.25)); let flag = |k: &mut Kit, m: Mat, a: Vec3, b: Vec3, d: Vec3| k.quad(m, a, b, (a + b) * 0.5 + d, a);
    for i in 0..11 {
        let q = v3(-1.0 + i as f32 * 0.19, y, -0.25 + 0.14 * (i as f32 * 0.9).sin()); flag(s.k, cloth(if i < 8 { SWEET[(i * 3 + 1) % 8] } else { 0xfbf8f0 }), p, q, v3(0.02, 0.0, 0.2));
        beam(s.k, plastic(CREAM), p, q + Vec3::Y * 0.002, 0.012, 0.004); p = q;
    }
    // the finished end hangs over the edge and down to the floor
    let mut p = v3(-1.0, y, -0.25);
    for (i, q) in [v3(-1.17, 0.87, -0.2), v3(-1.19, 0.68, -0.12), v3(-1.2, 0.48, 0.0), v3(-1.22, 0.28, 0.08), v3(-1.28, 0.06, 0.16)].into_iter().enumerate() {
        flag(s.k, cloth(SWEET[(i * 5 + 2) % 8]), p, q, v3(-0.03, -0.08, 0.17)); beam(s.k, plastic(CREAM), p, q, 0.012, 0.004); p = q;
    }
    for i in 0..5 {
        let c = cloth(SWEET[(i * 3) % 7]); let x = 0.35 + i as f32 * 0.14;
        for j in 0..2 { let h = y + 0.004 + 0.006 * j as f32; flag(s.k, c.shade(1.0 - 0.12 * j as f32), v3(x, h, 0.2), v3(x + 0.15, h, 0.22), v3(0.01, 0.0, 0.2)); }
    }
    for e in [-1.0, 1.0] {
        s.k.bxr(CHROME, 0.2, 0.008, 0.02, -0.5, y + 0.008, 0.28, 0.0, e * 0.25, 0.0); let old = s.k.push(Mat4::from_translation(v3(-0.63, y + 0.004, 0.28 + e * 0.045)));
        turn(s.k, plastic(0xe5485d), Vec3::ZERO, &[(0.02, 0.0), (0.04, 0.0), (0.04, 0.012), (0.02, 0.012)], 8); s.k.pop(old);
    }
    for (x, c) in [(-0.2, 0xe5485d), (-0.1, 0x4c9fdd), (0.0, 0xf6cd45), (0.1, 0x7dcfa6)] {
        turn(s.k, plastic(c), v3(x, y, 0.42), &[(0.032, 0.0), (0.022, 0.01), (0.022, 0.06), (0.032, 0.07), (0.0, 0.072)], 7);
    }
}
fn jukebox(s: &mut Site) {
    let k = &mut *s.k; on(k, mat(L_WOOD, 0x7a3a2a, 0.0, 0.0), 0.76, 1.05, 0.5, 0.0, 0.0, 0.0);
    let arch = |k: &mut Kit, m: Mat, r0: f32, r1: f32, z: f32| for i in 0..8 {
        let p = |i: i32, r: f32| { let a = i as f32 / 8.0 * PI; v3(a.cos() * r, 1.05 + a.sin() * r, z) }; k.quad(m, p(i, r0), p(i, r1), p(i + 1, r1), p(i + 1, r0));
    };
    for (i, c) in [0xe5485d, 0xf6cd45, 0x7dcfa6].into_iter().enumerate() { arch(k, plastic(c).glow(0.3), 0.33 - 0.05 * i as f32, 0.38 - 0.05 * i as f32, 0.25); }
    arch(k, mat(L_FLAT, 0x2a3f6a, 0.1, 0.0).glow(0.05), 0.0, 0.23, 0.25);
    for i in 0..8 {
        let p = |i: i32, z: f32| { let a = i as f32 / 8.0 * PI; v3(a.cos() * 0.38, 1.05 + a.sin() * 0.38, z) };
        k.quad(mat(L_WOOD, 0x7a3a2a, 0.0, 0.0), p(i, 0.25), p(i, -0.25), p(i + 1, -0.25), p(i + 1, 0.25));
    }
    for x in [-0.34, 0.34] { k.rect_xy(plastic(0xf58c3f).glow(0.3), x - 0.03, x + 0.03, 0.1, 1.05, 0.256); }
    for j in 0..4 { let y = 0.72 + j as f32 * 0.07; k.rect_xy(plastic(CREAM).glow(0.1), -0.26, 0.26, y, y + 0.05, 0.255); } k.rect_xy(GOLD, -0.26, 0.26, 0.14, 0.62, 0.255);
    for x in row(0.5, 0.1) { k.rect_xy(DARK, x - 0.02, x + 0.02, 0.18, 0.58, 0.259); } s.block(0.0, 0.0, 0.76, 0.5, 0.0, 1.4, true);
}
/// The desk of Radio Gummy: mixer, microphone, two turntables, and walls that swallow the echo.
fn studio(s: &mut Site) {
    for i in 0..10 {
        for j in 0..4 {
            let (x, y) = (-1.35 + i as f32 * 0.3, 1.0 + j as f32 * 0.3); let c = if (i + j) % 2 == 0 { 0x3a3148 } else { 0x8a6fc0 }; let q = v3(x, y, -0.68); let m = plastic(c);
            for (a, b) in [((-1.0, -1.0), (1.0, -1.0)), ((1.0, -1.0), (1.0, 1.0)), ((1.0, 1.0), (-1.0, 1.0)), ((-1.0, 1.0), (-1.0, -1.0))] {
                let e = |p: (f32, f32)| q + v3(p.0 * 0.148, p.1 * 0.148, -0.05); s.k.quad(m, e(a), e(b), q, q);
            }
        }
    }
    let k = &mut *s.k; on(k, mat(L_WOOD, 0xa8744a, 0.0, 0.0), 2.8, 0.06, 0.8, 0.0, 0.72, -0.25); for x in [-1.3, 1.3] { on(k, WOODP, 0.08, 0.72, 0.7, x, 0.0, -0.25); }
    k.quad(DARK, v3(-0.55, 0.8, 0.08), v3(0.55, 0.8, 0.08), v3(0.55, 0.92, -0.42), v3(-0.55, 0.92, -0.42));
    k.quad(DARK, v3(-0.55, 0.78, 0.08), v3(0.55, 0.78, 0.08), v3(0.55, 0.8, 0.08), v3(-0.55, 0.8, 0.08)); let at = |x: f32, t: f32| v3(x, 0.803 + 0.12 * t, 0.08 - 0.5 * t);
    for i in 0..10 {
        let x = -0.47 + i as f32 * 0.104;
        for (j, t) in [0.62, 0.76, 0.9].into_iter().enumerate() {
            let c = plastic(SWEET[(i + j * 3) % 7]).glow(0.16); let p = at(x, t);
            k.quad(c, p + v3(-0.022, 0.0, 0.02), p + v3(0.022, 0.0, 0.02), p + v3(0.022, 0.01, -0.02), p + v3(-0.022, 0.01, -0.02));
        }
        let t = 0.12 + 0.3 * ((i * 7) % 10) as f32 / 10.0; let p = at(x, t); k.bx(plastic(CREAM), 0.035, 0.03, 0.05, p.x, p.y + 0.012, p.z);
    }
    for x in [-1.0, 1.0] {
        on(k, plastic(0x5b5f68), 0.5, 0.09, 0.42, x, 0.78, -0.25); turn(k, DARK, v3(x - 0.04, 0.87, -0.25), &[(0.17, 0.0), (0.17, 0.012), (0.055, 0.013)], 14);
        turn(k, plastic(if x > 0.0 { 0xf58c3f } else { 0x7dcfa6 }), v3(x - 0.04, 0.883, -0.25), &[(0.056, 0.0), (0.0, 0.001)], 9);
        rod(k, CHROME, 0.007, v3(x + 0.19, 0.9, -0.38), v3(x + 0.06, 0.895, -0.2));
    }
    for (a, b) in [(v3(0.62, 0.78, -0.5), v3(0.62, 1.2, -0.5)), (v3(0.62, 1.2, -0.5), v3(0.2, 1.32, -0.1)), (v3(0.2, 1.32, -0.1), v3(0.08, 1.2, 0.05))] { k.cyl(DARK, 0.013, 0.013, a, b, 5, false); }
    turn(k, CHROME, v3(0.08, 1.05, 0.05), &[(0.0, 0.0), (0.04, 0.03), (0.045, 0.1), (0.03, 0.16)], 8); k.bx(plastic(0xe5485d).glow(0.4), 0.42, 0.14, 0.06, 0.0, 2.36, -0.68);
    s.block(0.0, -0.25, 2.8, 0.8, 0.0, 0.8, true); let c = plastic(0xe5485d); s.put(v3(-0.1, 0.0, 0.42), PI + 0.3, |s| seat(s, c));
}
/// Oil, grease, and something green nobody has opened in years.
fn tins_oil(s: &mut Site) {
    for (x, z, c) in [(-0.09, 0.0, 0xf6cd45), (0.1, 0.05, 0xe5485d), (0.02, -0.12, 0x4c9fdd)] { turn(s.k, plastic(c), v3(x, 0.0, z), &[(0.075, 0.0), (0.075, 0.24), (0.02, 0.28), (0.02, 0.33)], 7); }
}

// ───────────────────────── green things ─────────────────────────
fn green(hex: u32) -> Mat { mat(L_FLAT, hex, 0.6, 0.0) }
/// One pointed leaf from the edge `a` to `b` out to `tip`.
fn spike(k: &mut Kit, m: Mat, a: Vec3, b: Vec3, tip: Vec3, n: Vec3) {
    let (at, n) = (k.m.v.len() as u32, k.base.transform_vector3(n).normalize_or_zero().to_array());
    for (q, uv) in [(a, [0.0, 0.0]), (b, [0.1, 0.0]), (tip, [0.05, 0.6])] {
        k.m.v.push(Vertex { pos: k.base.transform_point3(q).to_array(), nrm: n, uv, color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive] });
    }
    k.m.i.extend([at, at + 1, at + 2]);
}
/// A sprig: a diamond of small leaves round `c`, `r` from the middle to its point and `w` times as broad, tilted any old way but lit as part of the whole (`n`).
fn sprig(k: &mut Kit, rng: &mut Rng, m: Mat, c: Vec3, r: f32, w: f32, n: Vec3) {
    let d = v3(rng.r(-1.0, 1.0), rng.r(-0.8, 0.5), rng.r(-1.0, 1.0)).normalize_or(Vec3::X); let s = d.cross(n + v3(rng.r(-0.5, 0.5), 0.01, rng.r(-0.5, 0.5))).normalize_or(Vec3::Z) * r * w;
    face(k, m.shade(rng.r(0.78, 1.14)), [c - d * r, c + s + n * r * 0.18, c + d * r, c - s + n * r * 0.18], n);
}
/// A crown of leaves: sprigs on and just under the surface of a flattened ball, and big dark ones inside, so that hardly any sky shows through the middle.
fn crown(k: &mut Kit, rng: &mut Rng, c: Vec3, r: Vec3, count: usize, size: f32, colors: &[u32], under: u32) {
    let any = |rng: &mut Rng| v3(rng.r(-1.0, 1.0), rng.r(-1.0, 1.0), rng.r(-1.0, 1.0)).normalize_or(Vec3::Y);
    for _ in 0..13 {
        let (o, d) = (any(rng) * 0.24, any(rng) * 0.62); let e = d.cross(any(rng)).normalize_or(Vec3::X) * 0.5; let m = LEAF.tint(under).shade(rng.r(0.4, 0.6));
        face(k, m, [o - d, o + e, o + d, o - e].map(|q| c + q * r), o.normalize() + Vec3::Y * 0.5);
    }
    for i in 0..count {
        let (y, a) = (1.0 - 1.92 * (i as f32 + 0.5) / count as f32, i as f32 * 2.39996); let e = (1.0 - y * y).max(0.0).sqrt(); let d = v3(a.cos() * e, y, a.sin() * e);
        let deep = rng.r(0.72, 1.08) * (1.0 + 0.1 * (a * 3.0).sin() * e); let m = LEAF.tint(if y < -0.25 || rng.chance(0.1) { under } else { rng.pick(colors) }); let l = size * rng.r(0.8, 1.35);
        sprig(k, rng, m, c + d * r * deep, l, 0.4, (d / r).normalize() + Vec3::Y * 0.35);
    }
}
/// A bent trunk or bough through some points, thinner toward its end.
fn bough(k: &mut Kit, r0: f32, r1: f32, pts: &[Vec3], seg: u32) {
    let n = pts.len() - 1; for i in 0..n { let r = |i: usize| r0 + (r1 - r0) * i as f32 / n as f32; k.cyl(BARK, r(i), r(i + 1), pts[i], pts[i + 1], seg, false); }
}
/// A coconut palm `h` high, leaning with the years.
fn palm(s: &mut Site, h: f32) {
    let (a, lean) = (s.rng.r(0.0, TAU), s.rng.r(0.5, 1.1)); let at = |t: f32| v3(a.sin() * lean * t * t, h * t, a.cos() * lean * t * t);
    let pts: Vec<Vec3> = (0..=6).map(|i| at(i as f32 / 6.0)).collect(); turn(s.k, BARK, Vec3::ZERO, &[(0.27, 0.0), (0.18, 0.35)], 8); bough(s.k, 0.17, 0.1, &pts, 7); let top = at(1.0);
    for i in 0..6 { let b = i as f32 * 1.05; ball(s.k, plastic(if i % 2 == 0 { 0x7a9a3a } else { 0x9a7a3a }), top.x + b.sin() * 0.2, top.y - 0.42, top.z + b.cos() * 0.2, 0.12); }
    for i in 0..13 {
        let (b, up, l) = (i as f32 * 2.4 + s.rng.r(-0.15, 0.15), 1.25 - 1.25 * i as f32 / 12.0 + s.rng.r(-0.1, 0.1), s.rng.r(2.3, 2.9)); let out = v3(b.sin(), 0.0, b.cos());
        let side = v3(out.z, 0.0, -out.x); let m = green(s.rng.pick(&[0x4f8a35, 0x5f9a3c, 0x3f7a35, 0x7aa545]));
        let p = |t: f32| top + out * l * (t - 0.18 * t * t) + Vec3::Y * l * (up * t - (up * 0.55 + 0.75) * t * t);
        for j in 0..5 { s.k.cyl(green(0x9aa552), 0.022 - 0.004 * j as f32, 0.018 - 0.004 * j as f32, p(j as f32 / 5.0), p((j + 1) as f32 / 5.0), 3, false); }
        for j in 1..19 {
            let t = j as f32 / 19.0; let (q, w) = (p(t), p(t + 0.034)); let f = (w - q).normalize(); let e = l * 0.36 * (PI * (0.12 + 0.8 * t)).sin();
            let n = side.cross(f) * if side.cross(f).y < 0.0 { -1.0 } else { 1.0 };
            for z in [-1.0, 1.0] {
                spike(s.k, m.shade(0.85 + 0.3 * ((j * 7 + i) % 5) as f32 / 5.0), q, w, q + side * z * e * 0.86 + f * e * 0.55 - Vec3::Y * e * (0.28 + 0.4 * t), n + side * z * 0.35);
            }
        }
    }
    s.round(0.0, 0.0, 0.24, 0.0, h * 0.6, false);
}
/// A clump of banana plants, one of them with bananas.
fn bananas(s: &mut Site) {
    for i in 0..4 {
        let (a, r, h) = (i as f32 * 1.7, if i == 0 { 0.0 } else { 0.55 }, s.rng.r(1.5, 2.3)); let foot = v3(a.sin() * r, 0.0, a.cos() * r); let top = foot + v3(a.sin() * 0.15, h, a.cos() * 0.15);
        s.k.cyl(green(0x9aa85a), 0.13, 0.085, foot, top, 7, false); s.round(foot.x, foot.z, 0.14, 0.0, h, false);
        for j in 0..7 {
            let (b, l, up) = (j as f32 * 2.4 + a, s.rng.r(1.3, 1.9), s.rng.r(0.7, 1.5) - 0.08 * j as f32); let out = v3(b.sin(), 0.0, b.cos()); let side = v3(out.z, 0.0, -out.x);
            let m = green(s.rng.pick(&[0x6fae3c, 0x5a9a35, 0x86bb48])); let p = |t: f32| top + out * l * (t - 0.15 * t * t) + Vec3::Y * l * (up * t - (up * 0.6 + 0.5) * t * t);
            let wide = |t: f32| 0.27 * (PI * (0.1 + 0.84 * t)).sin();
            for n in 0..5 {
                let (t, u) = (0.12 + 0.88 * n as f32 / 5.0, 0.12 + 0.88 * (n + 1) as f32 / 5.0);
                for z in [-1.0, 1.0] {
                    let e = |t: f32, k: f32| p(t) + side * z * wide(t) * k - Vec3::Y * wide(t) * 0.35; let torn = 1.0 - 0.3 * ((n * 3 + j) % 4 / 3) as f32; let c = [p(t), e(t, 1.0), e(u, torn), p(u)];
                    face(s.k, m.shade(if z > 0.0 { 1.0 } else { 0.86 }), c, Vec3::Y + side * z * 0.5);
                }
            }
            s.k.cyl(green(0xc3cf7a), 0.016, 0.008, p(0.0), p(0.75), 3, false);
        }
        if i == 0 {
            let c = top + v3(0.28, -0.25, 0.1); rod(s.k, green(0x9aa85a), 0.02, top, c);
            for y in 0..4 {
                for j in 0..6 {
                    let b = j as f32 * TAU / 6.0; let d = v3(b.sin(), 0.0, b.cos()); let q = c - Vec3::Y * y as f32 * 0.13;
                    blade(s.k, plastic(if y < 3 { 0xf0c93a } else { 0xb8c24a }), q + d * 0.03, (d + Vec3::Y * 0.7).normalize(), 0.17, 0.07, -0.03, 2);
                }
            }
        }
    }
}
/// A flamboyant in flower: a wide umbrella, red and orange on top, green below, and petals on the ground all round.
fn flamboyant(s: &mut Site, h: f32, r: f32) {
    turn(s.k, BARK, Vec3::ZERO, &[(0.42, 0.0), (0.24, 0.5)], 8); let fork = v3(0.1, h * 0.42, 0.0); bough(s.k, 0.24, 0.2, &[Vec3::ZERO, v3(0.12, h * 0.22, 0.05), fork], 8); let mut tips = Vec::new();
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0 + s.rng.r(-0.25, 0.25); let e = r * s.rng.r(0.5, 0.72); let d = v3(a.sin(), 0.0, a.cos()); let mid = fork + d * e * 0.45 + Vec3::Y * h * 0.24;
        let end = fork + d * e + Vec3::Y * h * 0.4; bough(s.k, 0.13, 0.05, &[fork, mid, end], 5); let twig = mid + d.cross(Vec3::Y) * e * 0.45 + Vec3::Y * h * 0.18;
        bough(s.k, 0.07, 0.03, &[mid, twig], 4); tips.push(end);
    }
    for (i, c) in tips.into_iter().enumerate() {
        let e = r * s.rng.r(0.4, 0.5); crown(s.k, &mut s.rng, c, v3(e, e * 0.42, e), 125, 0.34, if i % 2 == 0 { &[0xf2452b, 0xf56a2a, 0xe23326] } else { &[0xf56a2a, 0xf98a35, 0xe8402a] }, 0x5f9a3c);
    }
    crown(s.k, &mut s.rng, fork + Vec3::Y * h * 0.47, v3(r * 0.55, r * 0.26, r * 0.55), 160, 0.36, &[0xf2452b, 0xf56a2a, 0xf98a35], 0x5f9a3c);
    for _ in 0..110 {
        let (a, e) = (s.rng.r(0.0, TAU), r * s.rng.f().powf(0.7) * 1.15); let c = s.rng.pick(&[0xf2452b, 0xf56a2a, 0xe23326]); let (p, q) = (v3(a.sin() * e, 0.014, a.cos() * e), s.rng.r(0.0, TAU));
        let (u, v) = (v3(q.sin(), 0.0, q.cos()) * 0.034, v3(q.cos(), 0.0, -q.sin()) * 0.022); face(s.k, plastic(c), [p - u - v, p + u - v, p + u + v, p - u + v], Vec3::Y);
    }
    s.round(0.0, 0.0, 0.3, 0.0, h * 0.5, false);
}
/// The old mango tree at the lookout, with a bench round its foot.
fn mango(s: &mut Site, h: f32, r: f32) {
    turn(s.k, BARK, Vec3::ZERO, &[(0.62, 0.0), (0.4, 0.35), (0.33, 1.0)], 10); let fork = v3(0.0, h * 0.36, 0.0); bough(s.k, 0.34, 0.27, &[v3(0.0, 0.9, 0.0), fork], 9);
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0 + 0.4; let d = v3(a.sin(), 0.0, a.cos()); bough(s.k, 0.17, 0.07, &[fork, fork + d * r * 0.3 + Vec3::Y * h * 0.14, fork + d * r * 0.62 + Vec3::Y * h * 0.24], 6);
    }
    let dark = [0x3f7a35, 0x4f8a3a, 0x357035, 0x5f9540];
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0 + 0.2; let e = r * s.rng.r(0.46, 0.56);
        crown(s.k, &mut s.rng, v3(a.sin() * r * 0.55, h * (0.6 + 0.05 * (i % 2) as f32), a.cos() * r * 0.55), v3(e, e * 0.72, e), 145, 0.4, &dark, 0x2f5f30);
    }
    crown(s.k, &mut s.rng, v3(0.0, h * 0.78, 0.0), v3(r * 0.62, r * 0.42, r * 0.62), 230, 0.42, &dark, 0x2f5f30);
    for i in 0..18 {
        let a = i as f32 * 2.4; let e = r * s.rng.r(0.35, 0.95); let y = h * 0.46 - 0.3 * (e / r) + s.rng.r(0.0, 0.25); let p = v3(a.sin() * e, y, a.cos() * e);
        rod(s.k, green(0x6f7f3a), 0.006, p + Vec3::Y * 0.4, p); lump(s.k, plastic(s.rng.pick(&[0xf6a53a, 0xf2c23f, 0xe5703a])), 0.14, 0.17, 0.12, p.x, p.y - 0.15, p.z);
    }
    let c = s.sweet();
    for i in 0..8 {
        let (a, b) = (i as f32 * TAU / 8.0, (i + 1) as f32 * TAU / 8.0);
        for (e, f) in [(0.82, 1.0), (1.03, 1.22)] {
            let p = |a: f32, r: f32, y: f32| v3(a.sin() * r, y, a.cos() * r); s.k.quad(BOARD, p(a, f, 0.46), p(b, f, 0.46), p(b, e, 0.46), p(a, e, 0.46));
            s.k.quad(BOARD.shade(0.8), p(a, f, 0.42), p(b, f, 0.42), p(b, f, 0.46), p(a, f, 0.46));
        }
        let d = v3(a.sin(), 0.0, a.cos()); s.put(d * 1.0, a, |s| on(s.k, plastic(c), 0.09, 0.42, 0.34, 0.0, 0.0, 0.0));
    }
    s.round(0.0, 0.0, 0.42, 0.0, h * 0.4, false); s.round(0.0, 0.0, 1.2, 0.0, 0.44, true);
}
/// Bougainvillea that has grown up over the edge of a roof and hangs down the wall: a mass of leaves and flowers in strands, each given as where it hangs and how far down.
fn cascade(k: &mut Kit, rng: &mut Rng, strands: &[(f32, f32)], y: f32, colors: &[u32]) {
    for &(x, l) in strands {
        let (swing, puff) = (rng.r(-0.12, 0.12), rng.r(0.8, 1.2)); let (hump, all) = (0.62, l + 0.62);
        let at = |t: f32| {
            let d = t * all;
            if d < hump { let a = PI * d / hump; return v3(x, y + 0.04 + 0.26 * a.sin() * puff, -0.12 - 0.32 * a.cos()); }
            let u = (d - hump) / l.max(0.01); v3(x + swing * u, y + 0.04 - l * u, 0.2 - 0.1 * u + 0.1 * (u * PI).sin() * puff)
        };
        let n = (all / 0.36).ceil() as usize;
        for i in 0..n {
            let (p, q) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32)); let w = |i: usize| Vec3::X * if i == n { 0.08 } else { 0.21 }; let c = if i % 3 == 1 { 0x3f7a35 } else { colors[2] };
            face(k, LEAF.tint(c).shade(0.72), [p - w(i), p + w(i), q + w(i + 1), q - w(i + 1)], v3(0.0, 0.6, 1.0));
        }
        let m = (all / 0.19).ceil() as usize;
        for i in 0..m {
            let t = (i as f32 + rng.f()) / m as f32; let c = if rng.chance(0.8) { rng.pick(colors) } else { rng.pick(&[0x4a8a3a, 0x6aa045]) };
            let p = at(t) + v3(rng.r(-0.2, 0.2), rng.r(-0.06, 0.06), rng.r(0.0, 0.1)); let (e, n) = (rng.r(0.17, 0.29) * (1.15 - 0.4 * t), v3(rng.r(-0.35, 0.35), 0.7, 1.0).normalize());
            sprig(k, rng, LEAF.tint(c), p, e, 0.62, n);
        }
    }
}
/// Ivy, up from the ground: a few stems that wander on the way, thick with leaves.
fn ivy(k: &mut Kit, rng: &mut Rng, x: f32, y: f32, w: f32, h: f32) {
    for i in 0..5 {
        let i = i as f32 - 2.0; let (mut p, mut a, top) = (v3(x + i * w * 0.13, y, 0.05), i * 0.24, y + h * rng.r(0.55, 1.0));
        while p.y < top && (p.x - x).abs() < w * 0.5 {
            a = (a + rng.r(-0.45, 0.45)).clamp(-0.8, 0.8); let q = p + v3(a.sin(), a.cos(), 0.0) * 0.32; let s = v3(a.cos(), -a.sin(), 0.0) * 0.15;
            face(k, LEAF.tint(0x3f7a35).shade(0.6), [p - s, p + s, q + s, q - s], v3(0.0, 0.4, 1.0));
            for _ in 0..3 {
                let c = p.lerp(q, rng.f()) + v3(rng.r(-0.2, 0.2), rng.r(-0.1, 0.1), rng.r(0.02, 0.09)); let g = LEAF.tint(rng.pick(&[0x3f7a35, 0x4f8a3a, 0x67994a, 0x7aa545]));
                let (e, n) = (rng.r(0.12, 0.2), v3(rng.r(-0.3, 0.3), 0.5, 1.0).normalize()); sprig(k, rng, g, c, e, 0.62, n);
            }
            p = q;
        }
    }
}
/// Flowers over the edges of the roofs and green up the walls. Most of them go where there is much open ground to see them from.
fn climbers(s: &mut Site) {
    s.rng = Rng(0xb0b); let hues: [&[u32]; 4] = [&[0xd81f7a, 0xe8408f, 0xb8186a], &[0xe8408f, 0xf26ab0, 0xc82a86], &[0xf58a35, 0xfaa94a, 0xee6a2c], &[0xf6e9ee, 0xffffff, 0xe6b8cc]];
    let mut put: Vec<Vec2> = Vec::new(); let (mut n, mut m) = (0, 0);
    let seen = |t: &Town, f: &Front| {
        let d = D4[f.side]; (-3..=3).flat_map(|b| (-3..=3).map(move |a| (a, b))).filter(|&(a, b)| a * d.0 + b * d.1 >= 0 && t.cell(f.cell.0 + a, f.cell.1 + b).kind.walkable()).count() as f32 / 28.0
    };
    let mut order: Vec<(f32, usize)> = s.t.fronts.iter().enumerate().filter(|(_, f)| f.open && f.g0.max(f.g1) < f.y1 - 2.3).map(|(n, f)| (s.rng.f() + 0.9 * seen(s.t, f), n)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, id) in order {
        let f = &mut s.t.fronts[id]; let p = f.at((f.x0 + f.x1) * 0.5, 0.0, 0.0); let p = v2(p.x, p.z); if put.iter().any(|q| q.distance(p) < 6.5) { continue; }
        if f.cell.1 == PITCH[3] as i32 && D4[f.side].1 < 0 && (PITCH[0]..=PITCH[2]).contains(&(f.cell.0 as usize)) { continue; } // no hedge in front of the best seats
        let (xf, y1, g) = (f.xf, f.y1, f.g0.max(f.g1));
        if f.top && n < 70 {
            // each strand stops short of whatever window or sign is under it
            let (w, a) = (f.x1 - f.x0 - 0.3, s.rng.r(0.0, TAU)); let c = (w / 0.27) as usize; let most = (y1 - g - 0.8).min(2.6);
            let strands: Vec<(f32, f32)> = (0..=c).map(|i| {
                let x = f.x0 + 0.15 + w * i as f32 / c as f32; let free = f.busy.iter().filter(|b| x > b[0] - 0.12 && x < b[1] + 0.12).fold(most, |l, b| l.min(y1 - b[3]));
                (x, free.min(most * (0.42 + 0.58 * (a + i as f32 * 0.42).sin().abs()) * s.rng.r(0.8, 1.0)))
            }).filter(|q| q.1 > 0.25).collect();
            if strands.len() * 10 < c * 8 || strands.iter().map(|q| q.1).sum::<f32>() < c as f32 * 0.7 { continue; }
            for q in &strands { f.busy.push([q.0 - 0.14, q.0 + 0.14, y1 - q.1, y1]); }
            let hue = hues[s.rng.pick(&[0, 0, 0, 1, 1, 1, 2, 3])]; let old = s.k.push(xf); cascade(s.k, &mut s.rng, &strands, y1, hue); s.k.pop(old); put.push(p); n += 1;
        } else if f.street && m < 22 {
            let x = f.x0 + (f.x1 - f.x0) * s.rng.r(0.3, 0.7); if !f.claim(x - 0.6, x + 0.6, g, (g + 2.6).min(y1)) { continue; }
            let y0 = f.g0.min(f.g1); let old = s.k.push(xf); ivy(s.k, &mut s.rng, x, y0, 1.5, (y1 - g).min(3.4)); s.k.pop(old); put.push(p); m += 1;
        }
    }
}

// ───────────────────────── kites ─────────────────────────
/// A dozen of them, high over the roofs, each on a string that somebody is holding.
fn kites(s: &mut Site, tops: &[Top]) {
    s.rng = Rng(0x417e); let mut from: Vec<Vec3> = Vec::new(); let wind = BREEZE.normalize();
    for _ in 0..4000 {
        if from.len() == 12 { break; } let t = &tops[s.rng.below(tops.len())]; if !t.near { continue; } let p = t.at(t.size() * 0.5).0;
        if p.z > 50.0 || p.z < -70.0 || from.iter().any(|q| q.distance(p) < 26.0) { continue; } from.push(p);
    }
    for p in from {
        let (l, up, turned) = (s.rng.r(30.0, 50.0), s.rng.r(0.72, 1.0), s.rng.r(-0.35, 0.35)); let d = Mat4::from_rotation_y(turned).transform_vector3(wind); let hand = p + Vec3::Y * 1.2;
        let c = hand + (d * up.cos() + Vec3::Y * up.sin()) * l; let at = |t: f32| hand.lerp(c, t) - Vec3::Y * l * 0.4 * t * (1.0 - t); let line = plastic(0xf4f0e6);
        for i in 0..9 { s.k.cyl(line, 0.012, 0.012, at(i as f32 / 9.0), at((i + 1) as f32 / 9.0), 3, false); }
        let i = s.rng.below(6); let bold = [0xd8203a, 0x1f6fd0, 0xf2b400, 0x189a58, 0x7a34b8, 0xe0287e]; let (m, w) = (cloth(bold[i]), cloth(bold[(i + 1 + s.rng.below(5)) % 6]));
        let r = s.rng.r(1.4, 1.8); let x = d.cross(Vec3::Y).normalize() * r; let y = (Vec3::Y + d * 0.75).normalize() * r; let n = v3(0.25, 0.7, 0.6);
        let tilt = s.rng.r(-0.4, 0.4); let (x, y) = (x * tilt.cos() + y * tilt.sin(), y * tilt.cos() - x * tilt.sin());
        for (q, e) in [([c, c + x * 0.8 + y * 0.15, c + y, c], m), ([c, c + y, c - x * 0.8 + y * 0.15, c], w), ([c, c - x * 0.8 + y * 0.15, c - y * 0.85, c], m),
            ([c, c - y * 0.85, c + x * 0.8 + y * 0.15, c], w)] {
            face(s.k, e, q, n);
        }
        let stick = plastic(0xb58a55); rod(s.k, stick, 0.015, c - y * 0.85, c + y); rod(s.k, stick, 0.015, c - x * 0.8 + y * 0.15, c + x * 0.8 + y * 0.15);
        // the tail: strips of paper on a thread
        let mut q = c - y * 0.85;
        for i in 0..16 {
            let t = i as f32 * 0.55; let e = q + (d * 0.62 - Vec3::Y * 0.55 + x.normalize() * 0.5 * (t + r * 5.0).sin()).normalize() * 0.5; s.k.cyl(line, 0.01, 0.01, q, e, 3, false);
            let v = (e - q).normalize(); let u = v.cross(n).normalize() * 0.24; face(s.k, if i % 2 == 0 { m } else { w }, [e - u - v * 0.1, e + u - v * 0.1, e + u + v * 0.1, e - u + v * 0.1], n);
            q = e;
        }
    }
}
