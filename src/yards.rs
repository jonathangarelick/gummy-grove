//! Rooftops, yards, gardens and the rooms you can run through: where people live when they are not in the alley.
use crate::house::*;
use crate::mesh::{mat, Kit, Mat, Vertex};
use crate::tex::*;
use crate::town::{Front, Kind, Town, D4, N};
use crate::world::{Lamp, Rng, Solid};
use glam::{Mat4, Vec2, Vec3};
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
fn turn(k: &mut Kit, m: Mat, c: Vec3, pts: &[(f32, f32)], seg: u32) {
    for w in pts.windows(2) {
        let ((r0, y0), (r1, y1)) = (w[0], w[1]); let at = k.m.v.len() as u32; let around = TAU * r0.max(r1) * m.tile / seg as f32;
        for j in 0..=seg {
            let (s, o) = (j as f32 / seg as f32 * TAU).sin_cos(); let n = k.base.transform_vector3(v3(o * (y1 - y0), r0 - r1, -s * (y1 - y0))).normalize_or_zero().to_array();
            for (r, y) in [(r0, y0), (r1, y1)] { k.m.v.push(Vertex { pos: k.base.transform_point3(c + v3(o * r, y, -s * r)).to_array(), nrm: n, uv: [j as f32 * around, (y + r) * m.tile], color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive] }); }
        }
        for a in (0..seg).map(|j| at + j * 2) { if r0 > 1e-4 { k.m.i.extend([a, a + 2, a + 3]); } if r1 > 1e-4 { k.m.i.extend([a, a + 3, a + 1]); } }
    }
}
/// A leaf-sized face with a normal of our own choosing, so that a tree is lit as one round thing and not as a thousand leaves.
fn face(k: &mut Kit, m: Mat, p: [Vec3; 4], n: Vec3) {
    let (at, n) = (k.m.v.len() as u32, k.base.transform_vector3(n).normalize_or_zero().to_array()); let (u, v, a, b) = (p[0].distance(p[1]), p[0].distance(p[3]), p[0].x * 1.7 + p[0].y, p[0].z * 1.3 - p[0].y);
    for (q, t) in p.into_iter().zip([[a, b], [a + u, b], [a + u, b + v], [a, b + v]]) { k.m.v.push(Vertex { pos: k.base.transform_point3(q).to_array(), nrm: n, uv: t.map(|c| c * m.tile), color: m.color, mat: [m.layer, m.rough, m.metal, m.emissive] }); }
    k.m.i.extend([at, at + 1, at + 2, at, at + 2, at + 3]);
}
/// A leaf: a ribbon in `n` pieces leaving `a` along `d`, `l` long, `w` wide at its broadest, its tip hanging down by `drop`.
fn blade(k: &mut Kit, m: Mat, a: Vec3, d: Vec3, l: f32, w: f32, drop: f32, n: usize) {
    let s = d.cross(Vec3::Y).normalize_or(Vec3::X); let at = |t: f32| (a + d * l * t - Vec3::Y * drop * t * t, s * w * 0.5 * (PI * (0.14 + 0.86 * t)).sin());
    for i in 0..n { let ((p, u), (q, v)) = (at(i as f32 / n as f32), at((i + 1) as f32 / n as f32)); face(k, m, [p - u, p + u, q + v, q - v], (p - q).cross(s) + Vec3::Y * 0.05); }
}

// ───────────────────────── the site ─────────────────────────
/// Where things are being put: the town, the meshes, what is solid (and which solids reach into each three-metre square), the lamps, and dice.
struct Site<'a> { t: &'a mut Town, at: &'a Atlas, k: &'a mut Kit, dk: &'a mut Kit, solids: &'a mut Vec<Solid>, near: Vec<Vec<u16>>, lamps: &'a mut Vec<Lamp>, rng: Rng, hard: bool }
const GN: i32 = 64;
fn gi(v: f32) -> i32 { ((v / 3.0).floor() as i32 + GN / 2).clamp(0, GN - 1) }
impl Site<'_> {
    fn index(&mut self, id: usize) { let c = self.solids[id]; for z in gi(c.z - c.r)..=gi(c.z + c.r) { for x in gi(c.x - c.r)..=gi(c.x + c.r) { self.near[(z * GN + x) as usize].push(id as u16); } } }
    fn solid(&mut self, s: Solid) { self.solids.push(s); self.index(self.solids.len() - 1); }
    /// Is there nothing solid within `rad` of a point between two heights?
    fn free(&self, p: Vec2, rad: f32, y0: f32, y1: f32) -> bool {
        (0..9).all(|n| { let q = if n == 8 { p } else { p + Vec2::from_angle(n as f32 * TAU / 8.0) * rad }; !self.near[(gi(q.y) * GN + gi(q.x)) as usize].iter().any(|&i| { let c = &self.solids[i as usize]; y1 > c.y0 && y0 < c.top_at(q) && c.holds(q) }) })
    }
    /// Model something in a frame of its own.
    fn frame(&mut self, m: Mat4, f: impl FnOnce(&mut Self)) { let old = (self.k.push(m), self.dk.push(m)); f(self); self.k.pop(old.0); self.dk.pop(old.1); }
    /// Model something with its feet at `p` and its front along +Z, turned by `yaw`.
    fn put(&mut self, p: Vec3, yaw: f32, f: impl FnOnce(&mut Self)) { self.frame(Mat4::from_translation(p) * Mat4::from_rotation_y(yaw), f) }
    /// Give what is being modelled some substance: a box round (x, z), or a disc. Where nobody can ever get to, nothing needs any.
    fn block(&mut self, x: f32, z: f32, w: f32, d: f32, y0: f32, y1: f32, top: bool) {
        if !self.hard { return; } let b = self.k.base; let y = b.w_axis.y;
        self.solid(Solid::quad([(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)].map(|(a, c)| { let q = b.transform_point3(v3(x + a * w, 0.0, z + c * d)); v2(q.x, q.z) }), y + y0, y + y1, 0.0, top));
    }
    fn round(&mut self, x: f32, z: f32, r: f32, y0: f32, y1: f32, top: bool) { if self.hard { let q = self.k.base.transform_point3(v3(x, 0.0, z)); self.solid(Solid::disc(q.x, q.z, r, q.y + y0, q.y + y1, top)); } }
    fn sweet(&mut self) -> u32 { self.rng.pick(&SWEET) }
}

pub fn build(t: &mut Town, at: &Atlas, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>) {
    let mut s = Site { t, at, k, dk, solids, near: vec![Vec::new(); (GN * GN) as usize], lamps, rng: Rng(0x1a7e), hard: true };
    for n in 0..s.solids.len() { s.index(n); }
    let mut tops = tops(s.t);
    ways(&mut s, &mut tops);
    let mut walls = vec![Vec::new(); tops.len()]; for (n, f) in s.t.fronts.iter().enumerate() { if f.top { walls[f.lot].push(n); } }
    for n in 0..tops.len() { furnish(&mut s, &mut tops[n], n, &walls[n]); }
}

// ───────────────────────── places ─────────────────────────
/// A roof, a yard or a room, measured in metres from its north-west corner: what stands in the way, what only hangs overhead, where the windows are,
/// and which spots must stay within reach of each other, with how much room to either side of whoever walks there.
#[derive(Default)]
struct Top { y: f32, o: (usize, usize), w: usize, d: usize, cells: Vec<Quad>, xs: Vec<f32>, zs: Vec<f32>, busy: Vec<[f32; 4]>, over: Vec<[f32; 4]>, panes: Vec<[f32; 4]>, gates: Vec<Vec2>, walk: f32, near: bool, live: bool }
/// Do two rectangles x0, x1, z0, z1 come within `m` of each other?
fn meet(a: &[f32; 4], b: &[f32; 4], m: f32) -> bool { a[1] > b[0] - m && a[0] < b[1] + m && a[3] > b[2] - m && a[2] < b[3] + m }
impl Top {
    fn new(y: f32, o: (usize, usize), w: usize, d: usize, cells: Vec<Quad>) -> Top {
        let sum = |n: usize, f: &dyn Fn(usize) -> f32| { let mut v = vec![0.0]; for i in 0..n { v.push(v[i] + f(i)); } v }; let wide = |q: &Quad, a: usize, b: usize| (q[a].distance(q[b]) + q[3 - a].distance(q[3 - b])) * 0.5;
        let xs = sum(w, &|i| (0..d).map(|j| wide(&cells[j * w + i], 0, 1)).sum::<f32>() / d as f32); let zs = sum(d, &|j| (0..w).map(|i| { let q = &cells[j * w + i]; (q[0].distance(q[3]) + q[1].distance(q[2])) * 0.5 }).sum::<f32>() / w as f32);
        Top { y, o, w, d, cells, xs, zs, walk: 0.4, near: true, ..Default::default() }
    }
    fn size(&self) -> Vec2 { v2(self.xs[self.w], self.zs[self.d]) }
    /// Where a spot is in the world, and how far something there has to turn to stand square to the north and to the west side.
    fn at(&self, p: Vec2) -> (Vec3, f32, f32) {
        let find = |v: &[f32], x: f32| { let i = (1..v.len() - 1).take_while(|&i| v[i] < x).count(); (i, (x - v[i]) / (v[i + 1] - v[i])) }; let ((i, u), (j, v)) = (find(&self.xs, p.x), find(&self.zs, p.y)); let q = &self.cells[j * self.w + i];
        let (c, e, f) = (q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v), (q[1] - q[0]).lerp(q[2] - q[3], v), (q[3] - q[0]).lerp(q[2] - q[1], u)); (v3(c.x, self.y, c.y), (-e.y).atan2(e.x), (-f.y).atan2(f.x))
    }
    /// A point in front of a wall (or behind it, for negative `z`), `u` of the way along.
    fn lay(&self, f: &Front, u: f32, z: f32) -> Vec2 {
        let (i, j) = ((f.cell.0 - self.o.0 as i32) as f32, (f.cell.1 - self.o.1 as i32) as f32);
        let (x, y) = match f.side { 0 => (i + 1.0 - u, j + 1.0), 1 => (i, j + 1.0 - u), 2 => (i + u, j), _ => (i + 1.0, j + u) }; let map = |v: &[f32], x: f32| { let i = (x.max(0.0) as usize).min(v.len() - 2); v[i] + (v[i + 1] - v[i]) * (x - i as f32) };
        v2(map(&self.xs, x), map(&self.zs, y)) + match f.side { 0 => v2(0.0, -z), 1 => v2(z, 0.0), 2 => v2(0.0, z), _ => v2(-z, 0.0) }
    }
    /// The rectangle between two such points.
    fn strip(&self, f: &Front, u0: f32, u1: f32, z0: f32, z1: f32) -> [f32; 4] { let (p, q) = (self.lay(f, u0, z0), self.lay(f, u1, z1)); [p.x.min(q.x), p.x.max(q.x), p.y.min(q.y), p.y.max(q.y)] }
    /// Is there room for a rectangle, and could one still walk from every gate to every other afterwards?
    fn fits(&self, r: [f32; 4], blocks: bool) -> bool {
        let s = self.size(); if r[0] < 0.02 || r[2] < 0.02 || r[1] > s.x - 0.02 || r[3] > s.y - 0.02 || self.busy.iter().chain(&self.over).any(|b| meet(&r, b, 0.03)) || blocks && self.gates.iter().any(|g| meet(&r, &[g.x, g.x, g.y, g.y], self.walk + 0.2)) { return false; }
        if !blocks || !self.live { return true; }
        let (nx, nz) = ((s.x * 2.0).ceil() as usize, (s.y * 2.0).ceil() as usize); let mut open = vec![false; nx * nz]; let mut left = 0;
        for j in 0..nz { for i in 0..nx { let (x, z) = (i as f32 * 0.5 + 0.25, j as f32 * 0.5 + 0.25); let c = [x, x, z, z]; if !meet(&c, &r, self.walk) && !self.busy.iter().any(|b| meet(&c, b, self.walk)) { open[j * nx + i] = true; left += 1; } } }
        let cell = |g: &Vec2| ((g.y * 2.0).max(0.0) as usize).min(nz - 1) * nx + ((g.x * 2.0).max(0.0) as usize).min(nx - 1);
        let Some(start) = self.gates.first().map(cell).or(open.iter().position(|&o| o)).filter(|&c| open[c]) else { return false };
        let mut q = vec![start]; let mut todo = open.clone(); todo[start] = false; let mut n = 0;
        while let Some(c) = q.pop() { n += 1; let (i, j) = (c % nx, c / nx); for (a, b) in D4 { let (x, z) = (i as i32 + a, j as i32 + b); if x < 0 || z < 0 || x >= nx as i32 || z >= nz as i32 { continue; } let m = z as usize * nx + x as usize; if todo[m] { todo[m] = false; q.push(m); } } }
        n * 10 >= left * 9 && self.gates.iter().all(|g| open[cell(g)] && !todo[cell(g)])
    }
    fn take(&mut self, r: [f32; 4], blocks: bool) -> bool { let ok = self.fits(r, blocks); if ok { if blocks { self.busy.push(r) } else { self.over.push(r) } } ok }
    /// The footprint of something `w` by `d` with its back to a side, `u` along and `gap` away from it; and its middle.
    fn against(&self, side: usize, u: f32, w: f32, d: f32, gap: f32) -> ([f32; 4], Vec2) {
        let (s, v) = (self.size(), gap + d * 0.5); let c = match side { 0 => v2(u, v), 1 => v2(s.x - v, u), 2 => v2(u, s.y - v), _ => v2(v, u) }; let h = if side % 2 == 0 { v2(w, d) } else { v2(d, w) } * 0.5; ([c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y], c)
    }
    fn facing(&self, side: usize, c: Vec2) -> (Vec3, f32) { let (p, a, b) = self.at(c); (p, [a, b, a + PI, b + PI][side]) }
    /// Somewhere along the edge, or in a corner, for a thing `w` wide and `d` deep that stands with its back to the edge. Returns the middle of its footprint and which way it faces.
    fn edge(&mut self, rng: &mut Rng, w: f32, d: f32, corner: bool, blocks: bool) -> Option<(Vec3, f32)> {
        for _ in 0..7 {
            let side = rng.below(4); let s = self.size(); let len = if side % 2 == 0 { s.x } else { s.y }; if len < w + 0.5 { continue; }
            let (a, b) = (0.24 + w * 0.5, len - 0.24 - w * 0.5); let u = if corner { if rng.chance(0.5) { a } else { b } } else { rng.r(a, b) }; let (r, c) = self.against(side, u, w, d, 0.24); if self.take(r, blocks) { return Some(self.facing(side, c)); }
        }
        None
    }
    /// The best place along some of the walls (1 north, 2 east, 4 south, 8 west, added up): in a corner or close beside a neighbour if possible, and tall things not before a window.
    fn nook(&mut self, rng: &mut Rng, sides: usize, w: f32, d: f32, tall: bool) -> Option<(Vec3, f32)> {
        let mut all = Vec::new(); let s = self.size();
        for side in (0..4).filter(|k| sides >> k & 1 == 1) {
            let len = if side % 2 == 0 { s.x } else { s.y }; let mut u = 0.05 + w * 0.5;
            while u < len - 0.04 - w * 0.5 {
                let (r, c) = self.against(side, u, w, d, 0.04); u += 0.12; if self.busy.iter().any(|b| meet(&r, b, 0.03)) || tall && self.panes.iter().any(|b| meet(&r, b, -0.02)) { continue; }
                let snug = self.busy.iter().filter(|b| meet(&r, b, 0.17)).count() + [r[0] < 0.2, r[1] > s.x - 0.2, r[2] < 0.2, r[3] > s.y - 0.2].iter().filter(|t| **t).count(); all.push((snug as f32 + rng.f() * 0.9, r, c, side));
            }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0)); all.into_iter().take(60).find(|c| self.take(c.1, true)).map(|(_, _, c, side)| self.facing(side, c))
    }
}
fn tops(t: &Town) -> Vec<Top> { t.roofs.iter().filter(|r| r.top).map(|r| { let l = &t.lots[r.lot]; Top { near: l.hi > -1e5, ..Top::new(r.y, (l.i, l.j), l.w, l.d, r.cells.clone()) } }).collect() }
/// Walk outwards from the middle of a cell until there is a wall at height `y`: how far inside the edge of the cell is its face?
fn face_of(s: &Site, q: &Quad, k: usize, y: f32) -> f32 {
    let (a, b) = (q[k], q[(k + 1) % 4]); let d = (b - a).normalize(); let (n, m) = (v2(d.y, -d.x), (a + b) * 0.5); let mut x = 1.2; while x > -0.6 { if !s.free(m - n * x, 0.01, y, y + 0.05) { return x; } x -= 0.02; } 0.0
}
/// A yard or a room of `w` by `d` cells, up to the faces of the walls round it. Its gates are the ways in, and the house doors.
fn plot(s: &Site, i: usize, j: usize, w: usize, d: usize, room: bool) -> Top {
    let y = s.t.cell(i as i32, j as i32).y; let mut cells = Vec::new(); let (mut ways, mut views) = (Vec::new(), Vec::new());
    for cj in j..j + d { for ci in i..i + w {
        let q = s.t.quad(ci, cj); let mut e = q;
        for k in 0..4 {
            let next = (ci as i32 + D4[k].0, cj as i32 + D4[k].1); if next.0 >= i as i32 && next.1 >= j as i32 && next.0 < (i + w) as i32 && next.1 < (j + d) as i32 { continue; }
            let f = face_of(s, &q, k, y + if room { 2.4 } else { 0.6 }); let (a, b) = (q[k], q[(k + 1) % 4]); let u = (b - a).normalize(); let out = v2(u.y, -u.x); e[k] -= out * f; e[(k + 1) % 4] -= out * f;
            let m = (a + b) * 0.5 + out * (0.1 - f); let (low, high) = (s.free(m, 0.05, y + 0.5, y + 0.6), s.free(m, 0.05, y + 1.5, y + 1.6));
            if low && high && (room || s.t.cell(next.0, next.1).kind.walkable()) { ways.push((ci - i, cj - j, k)); } else if room && high { views.push((ci - i, cj - j, k)); }
        }
        cells.push(e);
    } }
    let mut t = Top { walk: 0.62, live: true, ..Top::new(y, (i, j), w, d, cells) }; let mid = |i: usize, j: usize| v2(t.xs[i] + t.xs[i + 1], t.zs[j] + t.zs[j + 1]) * 0.5; let half = |i: usize, j: usize| v2(t.xs[i + 1] - t.xs[i], t.zs[j + 1] - t.zs[j]) * 0.5; let dir = |k: usize| v2(D4[k].0 as f32, D4[k].1 as f32);
    let gates: Vec<Vec2> = ways.iter().flat_map(|&(i, j, k)| { let c = mid(i, j) + dir(k) * (half(i, j) - 0.45); let (n, a) = if room { (0..1, 0.0) } else { (-1..2, 0.9) }; n.map(move |v| c + v2(D4[k].1 as f32, D4[k].0 as f32) * v as f32 * a) }).collect();
    let panes: Vec<[f32; 4]> = views.iter().map(|&(i, j, k)| { let c = mid(i, j) + dir(k) * half(i, j); let h = if k % 2 == 0 { v2(0.85, 0.4) } else { v2(0.4, 0.85) }; [c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y] }).collect(); t.gates = gates; t.panes = panes;
    if !room { for f in &s.t.fronts { let (a, b) = (f.cell.0 - i as i32, f.cell.1 - j as i32); if !f.street || a < 0 || b < 0 || a >= w as i32 || b >= d as i32 { continue; } for r in &f.busy { let u = |x: f32| (x - f.x0) / (f.x1 - f.x0); if r[2] < f.g0 + 0.3 { let g = t.lay(f, u((r[0] + r[1]) * 0.5), 0.45); t.gates.push(g); } else { let p = t.strip(f, u(r[0]), u(r[1]), 0.0, 0.4); t.panes.push(p); } } } }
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
    let mut can: Vec<(u8, usize, usize, Vec2)> = Vec::new();
    for (a, f) in s.t.fronts.iter().enumerate() {
        if !f.top { continue; } let rise = f.y1 - f.g0; let m = f.at((f.x0 + f.x1) * 0.5, 0.0, 0.0); let m = v2(m.x, m.z); if m.y > 60.0 { continue; }
        if f.g0 == f.g1 && f.y0 < f.g0 + 0.3 && rise > 1.6 && rise < 3.75 { if f.open { if s.t.cell(f.cell.0, f.cell.1).kind == Kind::Open { can.push((1, a, a, m)); } } else if lot(s.t, f.cell.0, f.cell.1).is_some_and(|b| (tops[b].y - f.g0).abs() < 0.01) { can.push((2, a, a, m)); } }
        if f.open && f.side < 2 { for (b, h) in s.t.fronts.iter().enumerate() { if h.top && h.open && h.cell == f.cell && h.side == f.side + 2 && (h.y1 - f.y1).abs() < 0.75 && h.y1.min(f.y1) - f.g0.max(f.g1) > 2.5 { can.push((0, a, b, m)); } } }
    }
    let (mut done, mut count): (Vec<(u8, Vec2)>, [usize; 3]) = (Vec::new(), [0; 3]); let most = [20, 34, 16];
    while !can.is_empty() {
        let score = |c: &(u8, usize, usize, Vec2)| {
            let (a, b) = (of[s.t.fronts[c.1].lot], of[s.t.fronts[c.2].lot]); if count[c.0 as usize] >= most[c.0 as usize] { return -99.0; }
            let gain = match c.0 { 0 => match (got[a], got[b]) { (true, false) => size[b], (false, true) => size[a], (true, true) => if a == b { 0 } else { 3 }, _ => return -99.0 }, 1 => if got[a] { 0 } else { size[a] }, _ => { let f = &s.t.fronts[c.1]; let g = lot(s.t, f.cell.0, f.cell.1).map_or(false, |l| got[of[l]]); if !g { return -99.0; } if got[a] { 0 } else { size[a] } } };
            let crowd: f32 = done.iter().map(|d| { let r = if d.0 == c.0 { 11.0 } else { 4.0 }; (1.0 - d.1.distance(c.3) / r).max(0.0) * 14.0 }).sum();
            [6.0, 5.0, 1.0][c.0 as usize] + gain.min(18) as f32 * 0.7 - crowd - c.3.distance(v2(0.0, -5.0)) * 0.05
        };
        let (at, best) = can.iter().map(score).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap(); if best < 0.0 { break; }
        let (kind, a, b, m) = can.swap_remove(at);
        if if kind == 0 { plank(s, tops, a, b) } else { climb(s, tops, a) } {
            done.push((kind, m)); count[kind as usize] += 1; for f in [a, b] { got[of[s.t.fronts[f].lot]] = true; } }
    }
    // who can stand on what (you jump higher than a bear), and where a neighbour must be able to step across
    let mut q: Vec<usize> = (0..n).filter(|&a| got[of[a]]).collect(); for &a in &q { tops[a].live = true; }
    while let Some(a) = q.pop() { for &(x, b, ..) in &next { if x == a && !tops[b].live && tops[b].y - tops[a].y < 3.6 { tops[b].live = true; q.push(b); } } }
    let mut seen: Vec<(usize, usize)> = Vec::new();
    for &(a, b, x, z, k) in &next { if (tops[a].y - tops[b].y).abs() < 1.7 && !seen.contains(&(a, b)) { seen.push((a, b)); let t = &mut tops[a]; let (i, j) = ((x - D4[k].0) as usize - t.o.0, (z - D4[k].1) as usize - t.o.1); let m = v2(t.xs[i] + t.xs[i + 1], t.zs[j] + t.zs[j + 1]) * 0.5; let h = v2(t.xs[i + 1] - m.x, t.zs[j + 1] - m.y) - 0.7; t.gates.push(m + v2(D4[k].0 as f32, D4[k].1 as f32) * h); } }
}
/// A few boards from one roof to another across the alley.
fn plank(s: &mut Site, tops: &mut [Top], a: usize, b: usize) -> bool {
    for u in [0.5, 0.3, 0.7] {
        let (f, h) = (&s.t.fronts[a], &s.t.fronts[b]); let x = f.x0 + (f.x1 - f.x0) * u; let p = f.at(x, f.y1, 0.0); let xh = h.xf.inverse().transform_point3(p).x; if xh < h.x0 + 0.7 || xh > h.x1 - 0.7 { continue; } let q = h.at(xh, h.y1, 0.0);
        let d = v2(q.x - p.x, q.z - p.z); let l = d.length(); if !(0.9..4.4).contains(&l) || f.y1.min(h.y1) - f.ground(x - 0.7).max(f.ground(x + 0.7)) < 2.5 { continue; } let d = d / l;
        if (0..=8).any(|n| { let c = p.lerp(q, n as f32 / 8.0); !s.free(v2(c.x, c.z) , 0.62, c.y + 0.12, c.y + 2.0) }) { continue; }
        let (fl, hl, uh) = (f.lot, h.lot, (xh - h.x0) / (h.x1 - h.x0)); let (ga, gb) = (tops[fl].lay(f, u, -0.75), tops[hl].lay(h, uh, -0.75)); tops[fl].gates.push(ga); tops[hl].gates.push(gb);
        // it rests well inside the lower roof, and just on the edge of the higher one
        let lap = |mine: f32, other: f32| if mine > other + 0.08 { 0.1 } else { 0.38 }; let (la, lb) = (lap(p.y, q.y), lap(q.y, p.y)); let (a, b) = (p - v3(d.x, 0.0, d.y) * la, q + v3(d.x, 0.0, d.y) * lb);
        let m = Mat4::from_cols(v3(d.x, 0.0, d.y).extend(0.0), Vec3::Y.extend(0.0), v3(-d.y, 0.0, d.x).extend(0.0), a.extend(1.0)); let (len, up) = (l + la + lb, b.y - a.y); let style = s.rng.below(4); s.rng.f();
        let n = (up.abs() / 0.12).ceil().max(1.0) as usize; let side = v2(d.y, -d.x) * 0.63; let at = |t: f32| v2(a.x, a.z).lerp(v2(b.x, b.z), t);
        for i in 0..n { let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32); let (c, e) = (at(t0), at(t1)); let y = a.y + up * t0; s.solid(Solid::quad([c - side, c + side, e + side, e - side], y + (up / n as f32).min(0.0) - 0.05, y + 0.06, up / n as f32, true)); }
        s.frame(m, |s| {
            let y = |x: f32| up * x / len; let c = s.sweet(); let wood = |s: &mut Site| BOARD.shade(s.rng.r(0.72, 1.06));
            match style {
                0 => { for z in [-0.42, 0.42] { beam(s.k, GREY, v3(0.0, 0.0, z), v3(len, up, z), 0.07, 0.05); } let n = (len / 0.27) as usize; for i in 0..n { let x = (i as f32 + 0.5) * len / n as f32; let (m, z) = (wood(s), s.rng.r(-0.05, 0.05)); s.k.bxr(m, len / n as f32 - 0.03, 0.035, 1.24, x, y(x) + 0.043, z, 0.0, s.rng.r(-0.03, 0.03), (up / len).atan()); } }
                1 => { for z in [-0.31, 0.31] { let m = mat(L_CORR, 0xffffff, 0.0, 0.5).shade(s.rng.r(0.75, 1.0)); beam(s.k, m, v3(0.0, 0.03, z), v3(len, up + 0.03, z), 0.64, 0.05); } for x in [0.18, 0.5, 0.82] { beam(s.k, WOODP, v3(len * x, y(len * x) - 0.03, -0.66), v3(len * x, y(len * x) - 0.03, 0.66), 0.09, 0.06); } }
                _ => { for i in 0..4 { let z = (i as f32 - 1.5) * 0.312; let (m, e, r) = (wood(s), s.rng.r(-0.1, 0.12), s.rng.r(-0.012, 0.012)); beam(s.k, m, v3(-e, 0.035 - e * up / len, z - r), v3(len + e, up + 0.035 + e * up / len, z + r), 0.295, 0.05); } for x in [0.12, 0.88] { beam(s.k, WOODP, v3(len * x, y(len * x) + 0.065, -0.6), v3(len * x, y(len * x) + 0.065, 0.6), 0.07, 0.02); } }
            }
            if style != 1 { // a rail of odd bits of pipe and rope
                let m = plastic(c).shade(0.9); for z in if style == 2 { &[-0.62, 0.62][..] } else { &[0.62][..] } { let (e, f) = (v3(0.12, 0.0, *z), v3(len - 0.12, up, *z)); for p in [e, f] { rod(s.k, m, 0.022, p, p + Vec3::Y * 0.95); } let mid = (e + f) * 0.5 + Vec3::Y * 0.86; rod(s.k, m, 0.016, e + Vec3::Y * 0.93, mid); rod(s.k, m, 0.016, mid, f + Vec3::Y * 0.93); }
            }
        });
        paws(s, a + v3(d.x, 0.0, d.y) * 0.3 + Vec3::Y * 0.066, b + Vec3::Y * 0.066);
        return true;
    }
    false
}
/// Somebody with sticky paws came this way: two lines of prints.
fn paws(s: &mut Site, a: Vec3, b: Vec3) {
    let (l, d) = ((b - a).length(), (b - a).normalize_or_zero()); let c = s.rng.pick(&[0xf0588cu32, 0x59c76f, 0xf59b33, 0xe8455a]); let r = s.at.splat; let side = v3(d.z, 0.0, -d.x); let mut t = 0.15; let mut foot = 0.13;
    while t < l - 0.1 {
        let p = a + d * t + side * foot;
        for (x, z, w) in [(0.0, 0.0, 0.15), (-0.075, 0.1, 0.055), (-0.025, 0.125, 0.06), (0.03, 0.125, 0.06), (0.08, 0.1, 0.055)] { let q = p + side * x + d * z; let (u, v) = (side * w * 0.5, d * w * 0.5); let m = Mat { layer: 0, color: [(c >> 16) as u8, (c >> 8) as u8, c as u8, 215], rough: 90, metal: 0, emissive: 0, tile: 1.0 }; s.dk.quad4(m, [q - u - v, q + u - v, q + u + v, q - u + v], [v2(r.u0, r.v1), v2(r.u1, r.v1), v2(r.u1, r.v0), v2(r.u0, r.v0)]); }
        t += 0.42; foot = -foot;
    }
}
/// The spots of the bears' grid (see nav.rs) inside a rectangle of somebody's frame.
fn spots(m: &Mat4, x0: f32, x1: f32, z0: f32, z1: f32) -> Vec<(i32, i32)> {
    let inv = m.inverse(); let c = m.transform_point3(v3((x0 + x1) * 0.5, 0.0, (z0 + z1) * 0.5)); let r = ((x1 - x0).hypot(z1 - z0) * 0.5 / 0.6).ceil() as i32; let (i, j) = ((c.x / 0.6).floor() as i32, (c.z / 0.6).floor() as i32);
    (-r..=r).flat_map(|a| (-r..=r).map(move |b| (i + a, j + b))).filter(|&(a, b)| { let p = inv.transform_point3(v3(a as f32 * 0.6 + 0.3, 0.0, b as f32 * 0.6 + 0.3)); p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1 }).collect()
}
/// Against a wall, a heap or two, each a hop higher than the last, up to the edge of the roof. If there is a door in the way, the upper step is a concrete canopy over it.
/// They stand in the alley, or on the roof next door.
fn climb(s: &mut Site, tops: &mut [Top], a: usize) -> bool {
    let (xf, mine, g, y1, x0, x1, open) = { let f = &s.t.fronts[a]; (f.xf, f.lot, f.g0, f.y1, f.x0, f.x1, f.open) }; let (w, d) = (1.0, 1.04); let rise = y1 - g; let n = if rise <= 2.0 * HEAP { 1 } else { 2 };
    let base = xf * Mat4::from_translation(v3(0.0, g, 0.0)); let below = (!open).then(|| { let c = s.t.fronts[a].cell; s.t.cell(c.0, c.1).lot as usize });
    let slack = x1 - x0 - 0.1 - w * n as f32; if slack < 0.0 { return false; } let (tries, first) = ((slack / 0.1) as usize + 1, s.rng.below(64));
    for t in 0..tries * 4 {
        let (x, up, roofed) = (x0 + 0.05 + slack * (((t / 2 + first) % tries) as f32 + 0.5) / tries as f32, if (t + first) % 2 == 0 { 1.0 } else { -1.0 }, t >= tries * 2); if roofed && n == 1 { return false; }
        // step number i takes up x..x + w, its top at a height of its own
        let step = |i: usize| (if up > 0.0 { x + w * i as f32 } else { x + w * (n - 1 - i) as f32 }, if !roofed { rise * (i + 1) as f32 / (n + 1) as f32 } else if i == 0 { 1.06 } else { (rise - 1.3).max(2.3) });
        let taken = |i: usize| { let (x, h) = step(i); s.t.fronts[a].busy.iter().any(|b| x + w > b[0] && x < b[1] && g + h > b[2] + 0.12 && (i == 0 || !roofed || b[3] > g + h - 0.1)) };
        let (all, at) = (x..x + w * n as f32, |x: f32, z: f32| { let p = xf.transform_point3(v3(x, 0.0, z)); v2(p.x, p.z) });
        if (0..n).any(taken) || (0..n).any(|i| { let (x, h) = step(i); !s.free(at(x + 0.5, 0.56), 0.42, g + 0.1, g + h + 1.95) }) { continue; }
        let mut z = d + 0.1; let mut wide = true; while z < d + if open { 1.5 } else { 0.7 } { let mut x = all.start - 0.2; while x < all.end + 0.3 { wide &= s.free(at(x, z), 0.05, g + 0.45, g + 1.9); x += 0.4; } z += 0.2; } if !wide { continue; }
        // a bear needs a spot to land on every step, in line with the next
        let land: Vec<Vec<(i32, i32)>> = (0..=n).map(|i| if i == n { let x = step(n - 1).0; spots(&base, x, x + w, -1.2, -0.05) } else { let x = step(i).0; let (l, r) = if i + 1 == n { (0.03, 0.03) } else if up > 0.0 { (0.03, 0.42) } else { (0.42, 0.03) }; spots(&base, x + l, x + w - r, 0.42, d - 0.03) }).collect();
        if !land.windows(2).all(|v| v[0].iter().any(|p| v[1].iter().any(|q| p.0 == q.0 && (p.1 - q.1).abs() <= 3 || p.1 == q.1 && (p.0 - q.0).abs() <= 3))) { continue; }
        let (f, u) = (&mut s.t.fronts[a], |x: f32| (x - x0) / (x1 - x0));
        if let Some(b) = below { let (r, e) = (tops[b].strip(f, u(all.start), u(all.end), 0.0, d), tops[b].lay(f, u(step(0).0 + 0.5), d + 0.7)); tops[b].busy.push(r); tops[b].gates.push(e); }
        let e = tops[mine].lay(f, u(step(n - 1).0 + 0.5), -0.75); tops[mine].gates.push(e); f.busy.push([all.start - 0.1, all.end + 0.1, g - 0.3, y1]);
        let style = s.rng.below(4); let c = s.sweet();
        for i in 0..n { let (x, h) = step(i); s.frame(base * Mat4::from_translation(v3(x + 0.5, 0.0, d * 0.5 + 0.01)), |s| {
            if roofed && i == 1 { s.k.bx(CONC, w, 0.13, d, 0.0, h - 0.065, 0.0).bx(paint(c), w + 0.03, 0.05, d + 0.02, 0.0, h - 0.1, 0.0); s.block(0.0, 0.0, w, d, h - 0.13, h, true); }
            else { heap(s, if style == 3 && i == 0 { 1 } else { style }, w, h, d); s.block(0.0, 0.0, w, d, -0.3, h, true); }
        }); let (p, e) = (base.transform_point3(v3(x + 0.5, h + 0.006, d * 0.5)), base.transform_vector3(v3(0.0, 0.0, 0.34))); paws(s, p + e, p - e); }
        return true;
    }
    false
}
/// A heap `w` by `d` and exactly `h` high: crates, bricks on a pallet, crates of pop bottles, or a little lean-to.
fn heap(s: &mut Site, style: usize, w: f32, h: f32, d: f32) {
    let layers = (h / 1.15).ceil().max(1.0); let lh = h / layers;
    match style {
        0 => for i in 0..layers as usize { let (m, y, r) = (BOARD.shade(s.rng.r(0.85, 1.1)), i as f32 * lh, if i > 0 { s.rng.r(-0.05, 0.05) } else { 0.0 }); let at = s.at.crate_label; s.put(v3(0.0, y, 0.0), r, |s| {
            on(s.k, m, w - 0.06, lh, d - 0.06, 0.0, 0.0, 0.0); let e = m.shade(0.82); for x in [-0.5, 0.5] { let x = x * (w - 0.09); on(s.k, e, 0.1, lh - 0.012, 0.03, x, 0.0, d * 0.5 - 0.02); } for y in [0.0, lh - 0.1] { on(s.k, e, w - 0.02, 0.088, 0.035, 0.0, y, d * 0.5 - 0.018); }
            for sx in [-1.0, 1.0] { for y in [0.0, lh - 0.1] { on(s.k, e, 0.03, 0.088, d - 0.02, sx * (w * 0.5 - 0.016), y, 0.0); } } decal(s.dk, at, 0.0, lh * 0.5, d * 0.5 - 0.024, 0.66, 0.33, 0xffffff, 0.85, 0.0, 0.8); }); },
        1 => { for x in [-0.36, 0.0, 0.36] { on(s.k, WOODP, 0.1, 0.09, d - 0.04, x, 0.0, 0.0); } let n = ((h - 0.12) / 0.2).round().max(1.0); let t = (h - 0.12) / n; on(s.k, WOODP, w - 0.02, 0.03, d - 0.02, 0.0, 0.09, 0.0);
            for i in 0..n as usize { let m = BRICK.shade(s.rng.r(0.8, 1.08)); let (x, z, r) = (s.rng.r(-0.02, 0.02), s.rng.r(-0.02, 0.02), s.rng.r(-0.025, 0.025)); s.put(v3(x, 0.12 + i as f32 * t, z), r, |s| on(s.k, m, w - 0.1, t - 0.006, d - 0.1, 0.0, 0.0, 0.0)); } }
        2 => { let n = (h / 0.34).round(); let t = h / n; for i in 0..n as usize { for (x, z) in [(-0.25, -0.26), (0.25, -0.26), (-0.25, 0.26), (0.25, 0.26)] { let c = s.sweet(); let m = plastic(c).shade(0.9); let (j, r) = (s.rng.r(-0.012, 0.012), s.rng.r(-0.03, 0.03)); s.put(v3(x + j, i as f32 * t, z), r, |s| { on(s.k, m, 0.48, t - 0.01, 0.5, 0.0, 0.0, 0.0); if z > 0.0 { for y in [0.26, 0.62] { s.k.rect_xy(DARK, -0.17, 0.17, t * y, t * (y + 0.17), 0.254); } } }); } } }
        _ => { let c = s.sweet(); on(s.k, paint(c), w - 0.12, h - 0.06, d - 0.12, 0.0, 0.0, -0.02); s.k.bx(CORR, w, 0.05, d, 0.0, h - 0.025, 0.0); on(s.k, mat(L_WOOD, 0x8a5a3a, 0.0, 0.0), 0.5, (h - 0.2).min(1.5), 0.03, 0.05, 0.05, d * 0.5 - 0.07); on(s.k, GREY, 0.05, 0.05, 0.05, 0.22, (h - 0.2).min(1.5) * 0.5, d * 0.5 - 0.055); }
    }
}
const DARK: Mat = mat(L_FLAT, 0x17151a, 0.7, 0.0);
const BOARD: Mat = mat(L_WOOD, 0xc9a06a, 0.0, 0.0);

// ───────────────────────── what people keep up there ─────────────────────────
/// Furnish one roof: tanks first, then the edges, then whatever else fits, always with a way left open between the gates.
fn furnish(s: &mut Site, top: &mut Top, n: usize, walls: &[usize]) {
    let seed = s.t.lots[n].seed; s.rng = Rng(seed ^ 0x5a1e); s.hard = top.live && top.near; let (area, fine) = (top.w * top.d, top.near);
    let tanks = if s.rng.chance(0.1) { 0 } else if area >= 4 && s.rng.chance(0.3) { 2 } else { 1 };
    for _ in 0..tanks { let r = s.rng.r(0.64, 0.8); let h = if s.rng.chance(0.3) { s.rng.r(0.8, 1.4) } else { s.rng.r(0.16, 0.42) }; if let Some((p, yaw)) = top.edge(&mut s.rng, r * 2.1, r * 2.1, true, true) { s.put(p, yaw, |s| cistern(s, r, h, fine)); } }
    let building = area >= 2 && s.rng.chance(if fine { 0.17 } else { 0.12 }); if building { next_floor(s, top, walls, fine); } else { rim(s, top, walls); }
    if area >= 2 && s.rng.chance(if fine { 0.3 } else { 0.14 }) {
        let (w, d) = (s.rng.r(2.3, 2.8), s.rng.r(2.0, 2.5)); if let Some((p, yaw)) = top.edge(&mut s.rng, w, d, true, false) { s.put(p, yaw, |s| lean_to(s, w, d, fine)); }
    } else if area >= 3 && s.rng.chance(0.2) { if let Some((p, yaw)) = top.edge(&mut s.rng, 1.5, 1.5, true, true) { s.put(p, yaw, hatch); } }
    let want = if fine { (area as f32 * s.rng.r(0.35, 0.85) + 0.7) as usize } else { (area as f32 * 0.3 * s.rng.f() + 0.3) as usize };
    for _ in 0..want {
        let kind = if !fine { s.rng.pick(&[0, 0, 11, 4]) } else if building { s.rng.pick(&[4, 4, 5, 6, 6, 7, 11, 0, 17]) } else { s.rng.below(20) };
        let (w, d, blocks) = match kind { 0..=2 => (if s.rng.chance(0.5) { 2.5 } else { 4.2 }, 0.5, false), 3 => (1.9, 1.7, true), 4 => (1.05, 0.7, true), 5 => (1.6, 1.3, true), 6 => (0.95, 0.6, true), 7 | 8 => (s.rng.r(0.9, 1.6), 0.3, true), 9 => (0.8, 0.8, true), 10 => (1.0, 1.0, true), 11 | 12 => (0.3, 0.3, false), 13 => (2.1, 2.1, true), 14 => (1.7, 0.7, true), 15 => (1.3, 0.55, true), 16 | 17 => (0.5, 0.5, true), _ => (1.7, 1.7, true) };
        let Some((p, yaw)) = top.edge(&mut s.rng, w, d, false, blocks) else { continue };
        let north = -yaw; s.put(p, yaw, |s| match kind {
            0..=2 => washing(s, v3(-w * 0.5, 1.8, 0.0), v3(w * 0.5, 1.8, 0.0), true),
            3 => table_set(s), 4 => { let h = s.rng.r(0.4, 0.9); heap(s, 1, w, h, d); s.block(0.0, 0.0, w, d, 0.0, h, true); } 5 => sand(s), 6 => bags(s), 7 | 8 => tins(s, w), 9 => tyre(s),
            10 => s.frame(Mat4::from_rotation_y(north), dish_big), 11 | 12 => s.frame(Mat4::from_rotation_y(north), aerial), 13 => pool(s), 14 => grill(s), 15 => speakers(s), 16 => football(s.k, 0.0, 0.11, 0.0), 17 => gas(s), _ => sunbath(s)
        });
    }
}
/// A parapet, a railing or a row of herbs along some of the edges.
fn rim(s: &mut Site, top: &mut Top, walls: &[usize]) {
    let style = s.rng.below(9); if style > 3 { return; } let c = s.sweet(); let h = if style == 2 { 0.95 } else { s.rng.r(0.5, 0.85) }; let on_sides: [bool; 4] = std::array::from_fn(|_| s.rng.chance(0.6));
    // one stretch always stays open, the one with the shortest way down
    let way_out = walls.iter().copied().min_by(|&a, &b| { let d = |f: usize| s.t.fronts[f].y1 - s.t.fronts[f].g0.max(s.t.fronts[f].g1); d(a).total_cmp(&d(b)) });
    for &w in walls {
        let f = &s.t.fronts[w]; let (xf, x0, x1) = (f.xf * Mat4::from_translation(v3(0.0, f.y1, 0.0)), f.x0, f.x1); if !on_sides[f.side] || Some(w) == way_out || f.y1 - f.g0.max(f.g1) < 1.7 { continue; }
        let r = top.strip(f, 0.0, 1.0, -0.16, 0.0); if top.gates.iter().any(|g| meet(&r, &[g.x, g.x, g.y, g.y], 0.75)) || top.busy.iter().any(|b| meet(&r, b, 0.0)) { continue; }
        top.busy.push(r); let mid = (x0 + x1) * 0.5;
        s.frame(xf, |s| {
            match style {
                2 => { let m = plastic(c).shade(0.85); for y in [0.1, 0.92] { s.k.cyl(m, 0.02, 0.02, v3(x0, y, -0.07), v3(x1, y, -0.07), 4, false); } let n = ((x1 - x0) / 0.32) as usize; for i in 0..=n { let x = x0 + (x1 - x0) * i as f32 / n as f32; s.k.cyl(m, 0.011, 0.011, v3(x, 0.0, -0.07), v3(x, 0.92, -0.07), 3, false); } }
                1 => { on(s.k, paint(c), x1 - x0, h, 0.13, mid, 0.0, -0.07); on(s.k, SLAB, x1 - x0, 0.05, 0.2, mid, h, -0.07); }
                _ => on(s.k, BRICK, x1 - x0, h, 0.13, mid, 0.0, -0.07),
            }
            s.block(mid, -0.07, x1 - x0, 0.14, 0.0, h, true);
        });
    }
}
/// The floor that will be built one day: columns with the iron still sticking out, and brick walls that stop halfway.
fn next_floor(s: &mut Site, top: &mut Top, walls: &[usize], fine: bool) {
    let tall = s.rng.r(1.1, 2.5); let mut posts: Vec<Vec2> = Vec::new();
    for &w in walls {
        let f = &s.t.fronts[w]; let (xf, x0, x1) = (f.xf * Mat4::from_translation(v3(0.0, f.y1, 0.0)), f.x0, f.x1); if f.y1 - f.g0.max(f.g1) < 1.7 { continue; }
        for c in [x0 + 0.12, x1 - 0.12].map(|x| { let c = f.at(x, 0.0, -0.13); v2(c.x, c.z) }) { if posts.iter().all(|p| p.distance(c) > 0.5) { posts.push(c); let h = tall + s.rng.r(-0.25, 0.2); let y = top.y; s.put(v3(c.x, y, c.y), 0.0, |s| { on(s.k, CONC, 0.2, h, 0.2, 0.0, 0.0, 0.0); for (x, z) in [(-0.06, -0.06), (0.06, -0.06), (0.06, 0.06), (-0.06, 0.06)] { let e = s.rng.r(0.35, 0.8); let (a, b) = (s.rng.r(-0.05, 0.05), s.rng.r(-0.05, 0.05)); s.k.cyl(RUST, 0.013, 0.013, v3(x, h, z), v3(x + a, h + e, z + b), 3, false); } }); } }
        if !s.rng.chance(if fine { 0.6 } else { 0.4 }) { continue; }
        let r = top.strip(&s.t.fronts[w], 0.0, 1.0, -0.2, 0.0); if top.gates.iter().any(|g| meet(&r, &[g.x, g.x, g.y, g.y], 0.75)) || top.busy.iter().any(|b| meet(&r, b, 0.0)) { continue; }
        top.busy.push(r); let (a, b) = (x0 + 0.22, x1 - 0.22); let kind = s.rng.below(3); let h = tall * s.rng.r(0.55, 1.0); let mid = (a + b) * 0.5;
        s.frame(xf, |s| {
            let z = -0.13; let sill = h.min(0.9); on(s.k, BRICK, b - a, sill, 0.13, mid, 0.0, z); s.block(mid, z, b - a, 0.14, 0.0, sill, true); if h < 1.2 { return; }
            // piers either side of a window, or a wall that comes down in steps
            if kind < 2 { let g = s.rng.r(0.45, 0.65); for (x, w) in [((a + mid - g) * 0.5, mid - g - a), ((b + mid + g) * 0.5, b - mid - g)] { on(s.k, BRICK, w, h - sill, 0.13, x, sill, z); s.block(x, z, w, 0.14, sill, h, true); } if h > 2.0 { on(s.k, CONC, b - a, 0.16, 0.15, mid, h - 0.02, z); } }
            else { let n = 4; let left = s.rng.chance(0.5); for i in 0..n { let w = (b - a) / n as f32; let e = (h - sill) * (n - i) as f32 / n as f32; let x = if left { a + w * (i as f32 + 0.5) } else { b - w * (i as f32 + 0.5) }; on(s.k, BRICK, w, e, 0.13, x, sill, z); } s.block(if left { a + (b - a) * 0.25 } else { b - (b - a) * 0.25 }, z, (b - a) * 0.5, 0.14, sill, h * 0.8, true); }
        });
    }
}
/// The blue tank that stands on every roof in town, on its little brick plinth.
fn cistern(s: &mut Site, r: f32, h: f32, fine: bool) {
    let m = if s.rng.chance(0.8) { TUB.shade(s.rng.r(0.85, 1.1)) } else { TUB.tint(s.rng.pick(&[0x4f8fd6, 0x3b7cc4, 0x9fb3bf])) }; let b = if s.rng.chance(0.75) { BRICK } else { CONC };
    if !fine { on(s.k, b, r * 1.64, h, r * 1.64, 0.0, 0.0, 0.0); turn(s.k, m, v3(0.0, h, 0.0), &[(0.8 * r, 0.0), (r, 0.86 * r), (0.0, 1.1 * r)], 8); return; }
    if h < 0.6 { on(s.k, b, r * 1.64, h - 0.06, r * 1.64, 0.0, 0.0, 0.0); } else { for x in [-1.0, 1.0] { on(s.k, b, 0.24, h - 0.06, r * 1.6, x * (r * 0.82 - 0.12), 0.0, 0.0); } }
    on(s.k, SLAB, r * 1.76, 0.06, r * 1.76, 0.0, h - 0.06, 0.0); s.k.cyl(PVC, 0.03, 0.03, v3(r * 0.5, h + 0.1, r * 0.75), v3(r * 0.5, 0.05, r * 0.95), 3, false);
    turn(s.k, m, v3(0.0, h, 0.0), &[(0.8 * r, 0.0), (0.93 * r, 0.77 * r), (r, 0.79 * r), (r, 0.89 * r), (0.0, 1.09 * r)], 11);
    s.round(0.0, 0.0, r * 0.96, 0.0, h + r, false);
}
/// A sheet of something with an upper and a lower side: corners left to right along the front, then the back.
fn sheet(k: &mut Kit, m: Mat, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
    let t = Vec3::Y * 0.035; k.quad(m, a, b, c, d); k.quad(m.shade(0.8), d - t, c - t, b - t, a - t); for (p, q) in [(a, b), (b, c), (c, d), (d, a)] { k.quad(m.shade(0.7), p - t, q - t, q, p); }
}
/// Corrugated iron on four posts, with something under it.
fn lean_to(s: &mut Site, w: f32, d: f32, fine: bool) {
    let (x, z) = (w * 0.5, d * 0.5); let (hi, lo) = (2.62, 2.24); let m = match s.rng.below(5) { 0 | 1 => CORR, 2 => CORR.shade(0.75), 3 => RUST.shade(1.2), _ => mat(L_CORR, s.rng.pick(&[0x9fd6c4, 0xf2b8a0, 0xa9c8ea]), 0.0, 0.3) }; let p = if s.rng.chance(0.5) { WOODP } else { GREY };
    sheet(s.k, m, v3(-x - 0.15, lo - 0.02, z + 0.2), v3(x + 0.15, lo - 0.02, z + 0.2), v3(x + 0.15, hi + 0.03, -z), v3(-x - 0.15, hi + 0.03, -z));
    for (a, b, h) in [(-x, z, lo), (x, z, lo), (-x, -z + 0.05, hi), (x, -z + 0.05, hi)] { s.k.cyl(p, 0.035, 0.035, v3(a, 0.0, b), v3(a, h - 0.03, b), 4, false); }
    for (b, h) in [(z, lo), (-z + 0.05, hi)] { beam(s.k, p, v3(-x, h - 0.07, b), v3(x, h - 0.07, b), 0.05, 0.07); } if !fine { return; }
    match s.rng.below(4) {
        0 => { let c = cloth(s.sweet()); hammock(s.k, c, v3(-x, 1.5, -0.1), v3(x, 1.5, -0.1)); }
        1 => { let c = s.sweet(); s.put(v3(-x + 0.5, 0.0, -z + 0.45), 0.0, |s| { on(s.k, WHITE, 0.62, 0.86, 0.6, 0.0, 0.0, 0.0); s.k.bx(DARK, 0.42, 0.02, 0.42, 0.0, 0.87, 0.0); s.block(0.0, 0.0, 0.62, 0.6, 0.0, 0.86, true); }); on(s.k, plastic(c), 0.4, 0.3, 0.55, 0.2, 0.0, -z + 0.4); }
        2 => { for x in [-0.55, 0.45] { let (c, r) = (plastic(if s.rng.chance(0.6) { 0xf2efe8 } else { s.rng.pick(&SWEET) }), s.rng.r(-0.4, 0.4)); s.put(v3(x, 0.0, -z + 0.5), r, |s| chair(s.k, c)); } }
        _ => { let (h, y) = (s.rng.r(0.4, 0.8), -z + 0.42); s.put(v3(0.1, 0.0, y), 0.0, |s| { heap(s, 2, 1.0, h, 1.0); s.block(0.0, 0.0, 1.0, 1.0, 0.0, h, true); }); }
    }
    if s.rng.chance(0.4) { bulbs(s, v3(-x, lo - 0.05, z + 0.06), v3(x, lo - 0.05, z + 0.06)); }
}
/// The little house at the top of the stairs, with the door to the roof in it.
fn hatch(s: &mut Site) {
    let c = s.sweet(); on(s.k, if s.rng.chance(0.5) { BRICK } else { paint(c) }, 1.44, 2.12, 1.44, 0.0, 0.0, 0.0); let m = Mat { tile: 1.0, ..mat(L_DOOR, s.rng.pick(&DOORS), 0.0, 0.0) };
    s.k.quad4(m, [v3(-0.4, 0.02, 0.73), v3(0.4, 0.02, 0.73), v3(0.4, 1.94, 0.73), v3(-0.4, 1.94, 0.73)], [v2(0.0, 0.0), v2(1.0, 0.0), v2(1.0, 1.0), v2(0.0, 1.0)]);
    sheet(s.k, CORR, v3(-0.9, 2.12, 0.98), v3(0.9, 2.12, 0.98), v3(0.9, 2.36, -0.85), v3(-0.9, 2.36, -0.85)); for x in [-0.72, 0.72] { s.k.quad(BRICK, v3(x, 2.1, 0.72), v3(x, 2.1, -0.72), v3(x, 2.33, -0.72), v3(x, 2.14, 0.72)); } s.block(0.0, 0.0, 1.44, 1.44, 0.0, 2.2, true);
}
const WHITE: Mat = mat(L_FLAT, 0xf2efe8, 0.45, 0.0);
/// The white plastic chair the whole world sits on.
fn chair(k: &mut Kit, m: Mat) {
    k.bx(m, 0.44, 0.03, 0.42, 0.0, 0.43, 0.0); on(k, m, 0.44, 0.1, 0.025, 0.0, 0.78, -0.235); for x in [-0.15, 0.0, 0.15] { k.quad(m, v3(x - 0.045, 0.43, -0.2), v3(x + 0.045, 0.43, -0.2), v3(x + 0.045, 0.8, -0.235), v3(x - 0.045, 0.8, -0.235)); }
    for x in [-1.0, 1.0] { for z in [-1.0, 1.0] { k.cyl(m, 0.024, 0.03, v3(x * 0.25, 0.0, z * 0.23), v3(x * 0.2, 0.43, z * 0.18), 3, false); } on(k, m, 0.05, 0.022, 0.42, x * 0.235, 0.63, -0.02); k.cyl(m, 0.02, 0.02, v3(x * 0.215, 0.43, 0.17), v3(x * 0.235, 0.64, 0.17), 3, false); }
}
fn table(k: &mut Kit, m: Mat) { k.bx(m, 0.74, 0.05, 0.74, 0.0, 0.715, 0.0); for (x, z) in [(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3)] { k.cyl(m, 0.026, 0.026, v3(x * 1.08, 0.0, z * 1.08), v3(x, 0.69, z), 4, false); } }
/// A table with chairs, a sunshade over it more often than not, and bottles left from last night.
fn table_set(s: &mut Site) {
    let m = plastic(s.rng.pick(&[0xf2efe8, 0xf2efe8, 0xe5485d, 0xf6cd45])); table(s.k, m); let r = s.rng.r(0.0, TAU); for i in 0..s.rng.below(3) + 1 { let a = r + i as f32 * 2.1; let turn = a + PI + s.rng.r(-0.4, 0.4); s.put(v3(a.sin() * 0.68, 0.0, a.cos() * 0.62), turn, |s| chair(s.k, m)); }
    if s.rng.chance(0.6) { parasol(s, 1.15, 2.3); } for _ in 0..3 { let (x, z, c) = (s.rng.r(-0.28, 0.28), s.rng.r(-0.28, 0.28), s.rng.pick(&[0x3f7a3a, 0x7a4a22, 0xe5485d])); bottle(s.k, c, x, 0.737, z, 0.24); } s.block(0.0, 0.0, 0.8, 0.8, 0.0, 0.74, true);
}
fn bottle(k: &mut Kit, c: u32, x: f32, y: f32, z: f32, h: f32) { turn(k, mat(L_FLAT, c, 0.12, 0.0), v3(x, y, z), &[(h * 0.13, 0.0), (h * 0.13, h * 0.58), (h * 0.045, h * 0.76), (h * 0.045, h)], 6); }
/// A sunshade in two colours, `r` wide and `h` high.
fn parasol(s: &mut Site, r: f32, h: f32) {
    let (a, b) = (cloth(s.sweet()), cloth(s.rng.pick(&[0xf7f1e4, 0xf7f1e4, 0xf6cd45]))); s.k.cyl(GREY, 0.02, 0.02, v3(0.0, 0.0, 0.0), v3(0.0, h, 0.0), 5, false); let e = |i: usize, r: f32, y: f32| { let t = i as f32 / 8.0 * TAU; v3(t.sin() * r, y, t.cos() * r) };
    for i in 0..8 { let m = if i % 2 == 0 { a } else { b }; s.k.quad(m, e(i, r, h - 0.42), e(i + 1, r, h - 0.42), e(i + 1, 0.04, h), e(i, 0.04, h)); s.k.quad(m.shade(0.94), e(i, r * 1.01, h - 0.56), e(i + 1, r * 1.01, h - 0.56), e(i + 1, r, h - 0.42), e(i, r, h - 0.42)); }
}
/// A heap of sand with the shovel still in it.
fn sand(s: &mut Site) {
    let r = s.rng.r(0.55, 0.68); turn(s.k, SAND, Vec3::ZERO, &[(r, 0.0), (r * 0.86, r * 0.22), (r * 0.42, r * 0.58), (r * 0.12, r * 0.72), (0.0, r * 0.74)], 10); s.round(0.0, 0.0, r * 0.7, 0.0, r * 0.42, true);
    s.k.cyl(WOODP, 0.018, 0.018, v3(0.2, 0.3, 0.1), v3(0.48, 1.3, 0.2), 4, false); s.k.bxr(GREY, 0.2, 0.26, 0.02, 0.17, 0.28, 0.09, 0.0, 0.0, -0.27);
}
/// Bags of cement (or flour: they look the same from here).
fn bags(s: &mut Site) { let c = s.sweet(); let mut n = 0; for (y, m) in [(0.0, 3), (0.15, 3), (0.3, 2)] { for i in 0..m { n += 1; let (x, z, r) = ((i as f32 - (m - 1) as f32 * 0.5) * 0.3, s.rng.r(-0.03, 0.03), s.rng.r(-0.1, 0.1)); s.put(v3(x, y, z), r, |s| { on(s.k, SACK.shade(0.9 + 0.1 * (n % 2) as f32), 0.29, 0.145, 0.52, 0.0, 0.0, 0.0); let m = cloth(c); s.k.quad(m, v3(-0.1, 0.147, 0.16), v3(0.1, 0.147, 0.16), v3(0.1, 0.147, -0.16), v3(-0.1, 0.147, -0.16)); s.k.rect_xy(m, -0.1, 0.1, 0.03, 0.12, 0.262); }); } } s.block(0.0, 0.0, 0.92, 0.54, 0.0, 0.42, true); }
/// Paint tins and the things that grow in them.
fn tins(s: &mut Site, w: f32) { let n = (w / 0.33) as usize; for i in 0..n { let (x, z) = (((i as f32 + 0.5) / n as f32 - 0.5) * w, s.rng.r(-0.04, 0.04)); if s.rng.chance(0.88) { s.put(v3(x, 0.0, z), 0.0, pot); } } }
fn pot(s: &mut Site) {
    let (r, h, c) = (s.rng.r(0.1, 0.145), s.rng.r(0.18, 0.28), s.sweet()); turn(s.k, plastic(c), Vec3::ZERO, &[(r * 0.9, 0.0), (r, h)], 7); turn(s.k, SOIL, v3(0.0, h - 0.025, 0.0), &[(r * 0.98, 0.0), (0.0, 0.03)], 6);
    let g = LEAF.tint(s.rng.pick(&GREENS)); let (l, up) = (s.rng.r(0.18, 0.42), s.rng.r(0.5, 1.6)); let f = if s.rng.chance(0.45) { Some(s.rng.pick(&[0xf0508c, 0xf6cd45, 0xffffff, 0xe5485d, 0xb07be0])) } else { None };
    for i in 0..6 { let a = i as f32 * 2.4 + s.rng.r(-0.4, 0.4); let d = v3(a.sin(), up * s.rng.r(0.6, 1.4), a.cos()).normalize(); let e = l * s.rng.r(0.7, 1.2); blade(s.k, g.shade(s.rng.r(0.75, 1.15)), v3(0.0, h - 0.01, 0.0), d, e, 0.09, e * 0.35, 2); if let (Some(c), true) = (f, i % 2 == 0) { let q = v3(0.0, h + 0.04, 0.0) + d * e * 0.9; bloom(s.k, plastic(c), q, 0.05); } }
}
const SOIL: Mat = mat(L_SAND, 0x6b4a34, 1.0, 0.0);
const GREENS: [u32; 5] = [0x3f7a2c, 0x5a9636, 0x2f6b3a, 0x7fae3f, 0x4a8a4a];
/// A flower: two little crossed squares.
fn bloom(k: &mut Kit, m: Mat, c: Vec3, r: f32) { for (u, v) in [(v3(r, 0.0, 0.0), v3(0.0, r * 0.5, r)), (v3(0.0, r * 0.6, r * 0.5), v3(r * 0.7, r * 0.5, -r * 0.6))] { face(k, m, [c - u - v, c + u - v, c + u + v, c - u + v], Vec3::Y); } }
/// A painted tyre full of lettuce.
fn tyre(s: &mut Site) {
    let m = if s.rng.chance(0.7) { plastic(s.rng.pick(&SWEET)) } else { TIRE }; turn(s.k, m, Vec3::ZERO, &[(0.31, 0.0), (0.36, 0.06), (0.36, 0.15), (0.31, 0.2), (0.21, 0.2)], 11); turn(s.k, SOIL, v3(0.0, 0.17, 0.0), &[(0.25, 0.0), (0.0, 0.03)], 6);
    for i in 0..3 { let a = i as f32 * 2.1 + 0.4; s.put(v3(a.sin() * 0.12, 0.17, a.cos() * 0.12), a, lettuce); } s.round(0.0, 0.0, 0.34, 0.0, 0.2, true);
}
fn lettuce(s: &mut Site) { let g = LEAF.tint(s.rng.pick(&[0x86b83e, 0x9cc94e, 0x6ea53a, 0x7d3f5a])); for i in 0..6 { let a = i as f32 * 2.4; let up = 0.5 + i as f32 * 0.22; blade(s.k, g.shade(s.rng.r(0.85, 1.15)), Vec3::ZERO, v3(a.sin(), up, a.cos()).normalize(), 0.18, 0.16, 0.03, 2); } }
/// A big dish. Every one in town looks at the same satellite.
fn dish_big(s: &mut Site) {
    let r = s.rng.r(0.5, 0.72); let c = if s.rng.chance(0.7) { 0xc9ccce } else { s.rng.pick(&[0xf08ab6, 0x7dcfa6, 0xf6cd45]) }; let m = mat(L_FLAT, c, 0.5, 0.0); s.k.cyl(GREY, 0.035, 0.035, Vec3::ZERO, v3(0.0, 0.8, 0.0), 5, false);
    s.frame(Mat4::from_translation(v3(0.0, 0.86, 0.0)) * Mat4::from_rotation_x(-0.72), |s| { turn(s.k, m, Vec3::ZERO, &[(0.0, 0.0), (r * 0.6, r * 0.09), (r, r * 0.29)], 12); let f = v3(0.0, r * 0.95, 0.0); for i in 0..3 { let a = i as f32 * TAU / 3.0; s.k.cyl(GREY, 0.01, 0.01, v3(a.sin() * r * 0.9, r * 0.22, a.cos() * r * 0.9), f, 3, false); } s.k.cyl(WHITE, 0.035, 0.035, f - Vec3::Y * 0.09, f + Vec3::Y * 0.02, 5, true); }); s.round(0.0, 0.0, 0.3, 0.0, 1.2, false);
}
/// A television aerial, a little bent.
fn aerial(s: &mut Site) { let (h, t) = (s.rng.r(1.7, 3.1), s.rng.r(-0.06, 0.06)); let top = v3(t * h, h, 0.0); s.k.cyl(GREY, 0.018, 0.014, Vec3::ZERO, top, 3, false); let d = v3(-0.62, 0.02, -0.78); let e = v3(0.78, t, -0.62); s.k.cyl(GREY, 0.012, 0.012, top - d * 0.45, top + d * 0.75, 3, false); for i in 0..7 { let c = top + d * (-0.42 + 0.18 * i as f32); let (e, w) = (e * (0.46 - 0.035 * i as f32), d * 0.012); s.k.quad(GREY, c - e - w, c + e - w, c + e + w, c - e + w); } }
/// An inflatable paddling pool with somebody's ball in it.
fn pool(s: &mut Site) {
    let r = 0.88; let (a, b) = (s.sweet(), s.sweet()); for i in 0..3 { let y = i as f32 * 0.12; turn(s.k, plastic(if i % 2 == 0 { a } else { b }), v3(0.0, y, 0.0), &[(r, 0.0), (r + 0.08, 0.06), (r, 0.12)], 14); } turn(s.k, plastic(a), v3(0.0, 0.24, 0.0), &[(r, 0.12), (r - 0.08, 0.05)], 14); turn(s.k, mat(L_FLAT, 0x5fc4dc, 0.04, 0.0), v3(0.0, 0.29, 0.0), &[(r - 0.05, 0.0), (0.0, 0.001)], 14);
    beach_ball(s.k, 0.25, 0.42, 0.2); s.round(0.0, 0.0, r + 0.05, 0.0, 0.32, true);
}
fn beach_ball(k: &mut Kit, x: f32, y: f32, z: f32) { let c = [0xe5485d, 0xf7f1e4, 0x4c9fdd, 0xf7f1e4, 0xf6cd45, 0xf7f1e4]; for i in 0..6 { let p = |a: f32, e: f32| { let t = (i as f32 + a) / 6.0 * TAU; v3(t.sin() * e.cos(), e.sin(), t.cos() * e.cos()) }; for j in 0..4 { let (e, f) = ((j as f32 / 4.0 - 0.5) * PI, ((j + 1) as f32 / 4.0 - 0.5) * PI); let q = [p(0.0, e), p(1.0, e), p(1.0, f), p(0.0, f)]; face(k, plastic(c[i]), q.map(|d| v3(x, y, z) + d * 0.18), p(0.5, (e + f) * 0.5)); } } }
/// Football: the other thing every roof has. White, with dark patches.
fn football(k: &mut Kit, x: f32, y: f32, z: f32) { k.ellipsoid(WHITE, Vec3::splat(0.11), v3(x, y, z), 8, false); for d in [v3(0.0, 1.0, 0.0), v3(0.9, 0.3, 0.3), v3(-0.3, 0.3, 0.9), v3(-0.8, 0.35, -0.4), v3(0.35, 0.3, -0.9), v3(0.3, -0.4, 0.85)] { let d = d.normalize(); let u = d.cross(v3(0.31, 0.2, 0.93)).normalize() * 0.036; let v = d.cross(u); let c = v3(x, y, z) + d * 0.107; face(k, DARK, [c - u - v, c + u - v, c + u + v, c - u + v], d); } }
/// A brick barbecue, lit, with two chairs' worth of friends expected.
fn grill(s: &mut Site) {
    on(s.k, BRICK, 0.8, 0.8, 0.52, -0.4, 0.0, 0.0); s.k.bx(DARK, 0.5, 0.3, 0.01, -0.4, 0.42, 0.262); s.k.bx(EMBER, 0.66, 0.03, 0.4, -0.4, 0.81, 0.0); for i in 0..6 { let x = -0.68 + i as f32 * 0.112; s.k.cyl(GREY, 0.009, 0.009, v3(x, 0.9, -0.25), v3(x, 0.9, 0.25), 3, false); } for x in [-0.78, -0.02] { on(s.k, BRICK, 0.06, 0.14, 0.52, x, 0.8, 0.0); }
    for i in 0..4 { let m = plastic(if i % 2 == 0 { 0xc9543a } else { 0xf08ab6 }); s.k.cyl(m, 0.026, 0.026, v3(-0.62 + i as f32 * 0.15, 0.93, -0.1), v3(-0.6 + i as f32 * 0.15, 0.93, 0.08), 5, false); } s.block(-0.4, 0.0, 0.8, 0.52, 0.0, 0.9, true); let c = plastic(s.sweet()); let r = s.rng.r(-0.7, -0.2); s.put(v3(0.45, 0.0, 0.0), r, |s| chair(s.k, c));
}
/// Loudspeakers, stacked for the weekend.
fn speakers(s: &mut Site) { for (x, h) in [(-0.33, 1.15), (0.33, 1.15)] { let c = s.sweet(); on(s.k, DARK, 0.6, h, 0.5, x, 0.0, 0.0); for (y, r) in [(0.33, 0.22), (0.8, 0.22)] { s.frame(Mat4::from_translation(v3(x, y, 0.255)) * Mat4::from_rotation_x(PI / 2.0), |s| { turn(s.k, plastic(c), Vec3::ZERO, &[(r + 0.03, 0.0), (r, 0.015)], 10); turn(s.k, GREY.shade(0.4), Vec3::ZERO, &[(r, 0.012), (0.0, -0.09)], 10); }); } } s.block(0.0, 0.0, 1.26, 0.5, 0.0, 1.15, true); }
/// Gas bottles, or an old oil drum.
fn gas(s: &mut Site) { if s.rng.chance(0.5) { for x in [-0.18, 0.2] { turn(s.k, plastic(0x3a6ea8), v3(x, 0.0, 0.0), &[(0.15, 0.0), (0.17, 0.08), (0.17, 0.32), (0.08, 0.44), (0.08, 0.5)], 8); } } else { let c = s.sweet(); turn(s.k, plastic(c).shade(0.85), Vec3::ZERO, &[(0.25, 0.0), (0.25, 0.28), (0.267, 0.3), (0.25, 0.32), (0.25, 0.84), (0.0, 0.83)], 10); } s.round(0.0, 0.0, 0.24, 0.0, 0.5, true); }
/// Two striped deck chairs, facing the sun.
fn sunbath(s: &mut Site) { let c = s.sweet(); for x in [-0.42, 0.42] { let r = s.rng.r(-0.15, 0.15); s.put(v3(x, 0.0, 0.0), r, |s| { for z in [-0.24, 0.24] { rod(s.k, WOODP, 0.018, v3(z, 0.0, 0.5), v3(z, 0.85, -0.45)); rod(s.k, WOODP, 0.018, v3(z, 0.0, -0.35), v3(z, 0.42, 0.42)); } for i in 0..6 { let p = |t: f32| v3(0.0, 0.34 - 0.12 * (t * PI).sin() + 0.48 * t, 0.42 - 0.84 * t); let (a, b) = (p(i as f32 / 6.0), p((i + 1) as f32 / 6.0)); s.k.quad(cloth(if i % 2 == 0 { c } else { 0xf7f1e4 }), a - Vec3::X * 0.23, a + Vec3::X * 0.23, b + Vec3::X * 0.23, b - Vec3::X * 0.23); } }); } s.block(0.0, 0.0, 1.3, 0.8, 0.0, 0.45, true); if s.rng.chance(0.4) { s.put(v3(0.0, 0.0, -0.5), 0.0, |s| parasol(s, 1.0, 2.2)); } }
/// A cloth slung between two points.
fn hammock(k: &mut Kit, m: Mat, a: Vec3, b: Vec3) {
    let d = b - a; let s = d.cross(Vec3::Y).normalize(); let at = |t: f32| a + d * t - Vec3::Y * (0.85 * 4.0 * t * (1.0 - t)); for (p, q) in [(a, at(0.14)), (b, at(0.86))] { for e in [-0.25, 0.25] { k.cyl(WIRE.shade(8.0), 0.007, 0.007, p, q + s * e, 3, false); } }
    for i in 0..8 { let (t, u) = (0.14 + 0.09 * i as f32, 0.23 + 0.09 * i as f32); let w = |t: f32| 0.28 + 0.2 * ((t - 0.14) / 0.72 * PI).sin(); let (p, q) = (at(t), at(u)); let c = if i % 2 == 0 { m } else { m.shade(0.82) }; for e in [-1.0, 1.0] { let o = |t: f32| s * w(t) * e + Vec3::Y * 0.17; k.quad(c, p, q, q + o(u), p + o(t)); } }
}
/// A string of coloured bulbs, sagging.
fn bulbs(s: &mut Site, a: Vec3, b: Vec3) { let l = a.distance(b); let at = |t: f32| a.lerp(b, t) - Vec3::Y * 0.09 * l * 4.0 * t * (1.0 - t) * 0.6; let n = (l / 0.45) as usize + 1; for i in 0..4 { s.k.cyl(WIRE, 0.007, 0.007, at(i as f32 / 4.0), at((i + 1) as f32 / 4.0), 3, false); } for i in 1..n { let c = s.sweet(); turn(s.k, plastic(c).glow(0.22), at(i as f32 / n as f32) - Vec3::Y * 0.12, &[(0.0, 0.0), (0.045, 0.05), (0.02, 0.12)], 4); } }
/// The week's washing on a line, all of it leaning with the breeze.
fn washing(s: &mut Site, a: Vec3, b: Vec3, posts: bool) {
    let (l, d) = (a.distance(b), (b - a).normalize()); let at = |x: f32| a + d * x - Vec3::Y * 0.12 * l * (x / l) * (1.0 - x / l); if posts { for p in [a, b] { s.k.cyl(GREY, 0.025, 0.025, v3(p.x, 0.0, p.z), p + Vec3::Y * 0.05, 5, false); } }
    for i in 0..4 { s.k.cyl(WIRE, 0.007, 0.007, at(l * i as f32 / 4.0), at(l * (i + 1) as f32 / 4.0), 3, false); } let wind = s.k.base.inverse().transform_vector3(BREEZE); let mut x = 0.25;
    while x < l - 0.45 {
        let kind = s.rng.below(7); let c = s.sweet(); let m = cloth(c); let gust = wind * s.rng.r(0.35, 1.0); let (w, h) = match kind { 0..=2 => (0.46, 0.6), 3 => (0.4, 0.5), 4 | 5 => (s.rng.r(0.6, 1.3), s.rng.r(0.8, 1.15)), _ => (0.42, 0.24) }; let w = w.min(l - x - 0.1);
        // a cloth hanging from u0..u1 along the line, from `y0` down to `y1`
        let mut hang = |k: &mut Kit, m: Mat, u0: f32, u1: f32, y0: f32, y1: f32| { let p = |u: f32, y: f32| at(x + u) - Vec3::Y * y + gust * y * (0.45 + 0.5 * y); let n = if y1 - y0 > 0.4 { 2 } else { 1 }; for i in 0..n { let (e, f) = (y0 + (y1 - y0) * i as f32 / n as f32, y0 + (y1 - y0) * (i + 1) as f32 / n as f32); k.quad(m, p(u0, f), p(u1, f), p(u1, e), p(u0, e)); } };
        match kind {
            0..=2 => { hang(s.k, m, 0.08, w - 0.08, 0.0, h); for (u, v) in [(-0.06, 0.08), (w - 0.08, w + 0.06)] { hang(s.k, m.shade(0.9), u, v, 0.02, 0.2); } if kind == 0 { let c = cloth(s.rng.pick(&[0xf7f1e4, 0xf6cd45, 0x2f5fa8])); hang(s.k, c, w * 0.5 - 0.05, w * 0.5 + 0.05, -0.002, h * 0.98); } }
            3 => { hang(s.k, m, 0.0, w, 0.0, 0.2); hang(s.k, m, 0.0, w * 0.46, 0.2, h); hang(s.k, m, w * 0.54, w, 0.2, h); }
            4 | 5 => { hang(s.k, m, 0.0, w, 0.0, h); if kind == 5 { let c = s.sweet(); for i in 0..3 { let y = h * (0.62 + 0.13 * i as f32); hang(s.k, cloth(c), 0.0, w, y, y + h * 0.06); } } }
            _ => for i in 0..3 { let c = s.sweet(); hang(s.k, cloth(c), i as f32 * 0.15, i as f32 * 0.15 + 0.09, 0.0, h); }
        }
        x += w + s.rng.r(0.08, 0.3);
    }
}
