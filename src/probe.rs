//! Bounced light, worked out on the CPU in the background. Probes stand in the open air of the town, two metres apart. Each one looks around with a few
//! dozen rays and notes how much light reaches it from six sides: sky, sunlight thrown back by the walls (in their colour), lit windows and lamps.
//! The shaders read the result as one 3D texture. Every lamp also gets a small map of what it can see, so that its light stays in its own alley.
use crate::house::{inset, Quad};
use crate::mesh::Vertex;
use crate::town::{Kind, Town};
use crate::world::{lin, Palette, Rng, Solid, WATER_Y};
use glam::{Mat3, Vec2, Vec3, Vec4, Vec4Swizzles};
use std::f32::consts::{PI, TAU};
use std::ops::Range;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{mpsc, Arc};

/// Probes along x, y and z, and the metres between them. The grid leans with the hillside, so that few of them end up under ground.
pub const N: [usize; 3] = [94, 18, 94];
pub const GAP: Vec3 = Vec3::new(2.0, 1.5, 2.0);
pub const LOW: Vec3 = Vec3::new(-93.0, -8.0, -93.0);
/// Rooms get a little grid of their own each, because their walls are thinner than the distance between the big one's probes.
pub const ROOM: [usize; 3] = [6, 3, 6];
pub const ROOMS: usize = 15;
/// The texture has twelve blocks of slices: light from six sides, then the part of it that comes straight from the lamps. Rooms sit behind the big grid.
pub const BLOCK: usize = N[2] + ROOM[2];
pub const DEPTH: usize = 12 * BLOCK;
/// Lamps that get a map of what they see, the size of one map, and of the sheet they are all on.
pub const LAMPS: usize = 320;
const TILE: usize = 48;
pub const SHEET: [usize; 2] = [16 * TILE, LAMPS / 16 * TILE];
const RAYS: usize = 64;
const SIDES: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
const SKY: u32 = u32::MAX;
const PLANE: usize = N[0] * N[1];
const BIG: usize = PLANE * N[2];
const SMALL: usize = ROOM[0] * ROOM[1] * ROOM[2];
/// Light from six sides. The fourth number is how much of the sky can be seen that way.
pub type Cube = [Vec4; 6];
/// What a probe inside a wall counts for next to one in the open. Its light is only a guess, for places that have no better one.
const GUESS: f32 = 0.02;
const DARK: Cube = [Vec4::ZERO; 6];

/// How high the grid's own ground lies at `z`. The shaders have the same line.
fn lean(z: f32) -> f32 { if z > 0.0 { (12.0 * (1.0 - z / 63.0)).max(0.0) } else { 12.0 - 0.27 * z } }

/// Share `0..n` out among the processor's cores, `step` at a time, and put the pieces back together in order.
fn spread<T: Send>(n: usize, step: usize, f: impl Fn(Range<usize>) -> Vec<T> + Sync) -> Vec<T> {
    let (next, cores) = (AtomicUsize::new(0), std::thread::available_parallelism().map_or(4, |c| c.get() - c.get() / 8).clamp(2, 12)); // leave one for the game
    let mut parts: Vec<(usize, Vec<T>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..cores).map(|_| s.spawn(|| { let mut mine = Vec::new(); loop { let a = next.fetch_add(step, Relaxed); if a >= n { return mine; } mine.push((a, f(a..(a + step).min(n)))); } })).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    parts.sort_by_key(|p| p.0); let mut all = Vec::with_capacity(n); for (_, mut p) in parts { all.append(&mut p); } all
}

// ───────────────────────── a tree of boxes to trace rays through ─────────────────────────
#[derive(Clone, Copy)]
struct Bounds { lo: Vec4, hi: Vec4 }
impl Bounds {
    const NONE: Bounds = Bounds { lo: Vec4::splat(1e30), hi: Vec4::splat(-1e30) };
    fn add(&mut self, o: &Bounds) { self.lo = self.lo.min(o.lo); self.hi = self.hi.max(o.hi); }
    fn area(&self) -> f32 { let d = (self.hi - self.lo).max(Vec4::ZERO); d.x * d.y + d.y * d.z + d.z * d.x }
}
/// Four boxes side by side, and what is inside each: another node, or four triangles.
#[derive(Clone, Copy)]
struct Node { lo: [Vec4; 3], hi: [Vec4; 3], kid: [u32; 4] }
#[derive(Clone, Copy)]
struct Four { p: [Vec4; 3], a: [Vec4; 3], b: [Vec4; 3], tri: [u32; 4] }
const LEAF: u32 = 1 << 31;
#[derive(Default)]
struct Tree { nodes: Vec<Node>, fours: Vec<Four> }

/// Sort a handful of triangles into two heaps that are cheap to tell apart, and say where the second begins.
fn halve(bx: &[Bounds], ids: &mut [u32]) -> usize {
    const B: usize = 12;
    let mut c = Bounds::NONE; for &i in ids.iter() { let m = bx[i as usize].lo + bx[i as usize].hi; c.lo = c.lo.min(m); c.hi = c.hi.max(m); }
    let e = c.hi - c.lo; let ax = if e.x >= e.y && e.x >= e.z { 0 } else if e.y >= e.z { 1 } else { 2 }; if e[ax] < 1e-6 { return ids.len() / 2; }
    let (lo, k) = (c.lo[ax], B as f32 * 0.9999 / e[ax]); let bin = |i: u32| (((bx[i as usize].lo[ax] + bx[i as usize].hi[ax] - lo) * k) as usize).min(B - 1);
    let mut bins = [(Bounds::NONE, 0u32); B]; for &i in ids.iter() { let b = &mut bins[bin(i)]; b.0.add(&bx[i as usize]); b.1 += 1; }
    let (mut r, mut n, mut right) = (Bounds::NONE, 0, [0.0; B]); for i in (1..B).rev() { r.add(&bins[i].0); n += bins[i].1; right[i] = r.area() * n as f32; }
    let (mut l, mut n, mut best, mut cut) = (Bounds::NONE, 0, f32::MAX, 1);
    for i in 1..B { l.add(&bins[i - 1].0); n += bins[i - 1].1; let cost = l.area() * n as f32 + right[i]; if n > 0 && (n as usize) < ids.len() && cost < best { best = cost; cut = i; } }
    let mut m = 0; for i in 0..ids.len() { if bin(ids[i]) < cut { ids.swap(i, m); m += 1; } }
    if m == 0 || m == ids.len() { ids.len() / 2 } else { m }
}
impl Tree {
    /// Build the part of the tree that holds `ids`. Big parts are built by several threads and stitched together.
    fn plant(&mut self, bx: &[Bounds], corner: &[[Vec3; 3]], ids: &mut [u32]) -> u32 {
        if ids.len() <= 4 {
            let mut f = Four { p: [Vec4::ZERO; 3], a: [Vec4::ZERO; 3], b: [Vec4::ZERO; 3], tri: [0; 4] };
            for (k, &i) in ids.iter().enumerate() { let t = &corner[i as usize]; let (a, b) = (t[1] - t[0], t[2] - t[0]); f.tri[k] = i; for c in 0..3 { f.p[c][k] = t[0][c]; f.a[c][k] = a[c]; f.b[c][k] = b[c]; } }
            self.fours.push(f); return LEAF | (self.fours.len() - 1) as u32;
        }
        let (me, wide) = (self.nodes.len(), ids.len() > 40000);
        let mut node = Node { lo: [Vec4::splat(1e30); 3], hi: [Vec4::splat(-1e30); 3], kid: [0; 4] }; self.nodes.push(node);
        let m = halve(bx, ids); let (a, b) = ids.split_at_mut(m);
        let cut = |h: &mut [u32]| if h.len() > 4 { halve(bx, h) } else { h.len() };
        let (ma, mb) = if wide { std::thread::scope(|s| { let t = s.spawn(|| cut(a)); let mb = cut(b); (t.join().unwrap(), mb) }) } else { (cut(a), cut(b)) };
        let ((a0, a1), (b0, b1)) = (a.split_at_mut(ma), b.split_at_mut(mb)); let mut part = [a0, a1, b0, b1];
        for (k, p) in part.iter().enumerate() { let mut b = Bounds::NONE; for &i in p.iter() { b.add(&bx[i as usize]); } for c in 0..3 { node.lo[c][k] = b.lo[c]; node.hi[c][k] = b.hi[c]; } }
        if wide {
            let subs: Vec<(Tree, u32)> = std::thread::scope(|s| { let hs: Vec<_> = part.into_iter().map(|p| s.spawn(move || { let mut t = Tree::default(); let r = if p.is_empty() { 0 } else { t.plant(bx, corner, p) }; (t, r) })).collect(); hs.into_iter().map(|h| h.join().unwrap()).collect() });
            for (k, (t, root)) in subs.into_iter().enumerate() {
                let (dn, df) = (self.nodes.len() as u32, self.fours.len() as u32); let fix = |r: u32| if r & LEAF != 0 { r + df } else { r + dn };
                node.kid[k] = fix(root); self.nodes.extend(t.nodes.iter().map(|n| Node { kid: n.kid.map(fix), ..*n })); self.fours.extend_from_slice(&t.fours);
            }
        } else { for (k, p) in part.iter_mut().enumerate() { if !p.is_empty() { node.kid[k] = self.plant(bx, corner, p); } } }
        self.nodes[me] = node; me as u32
    }
    /// The nearest triangle along a ray (or, if `any`, just one that is in the way) and how far off it is.
    fn trace(&self, o: Vec3, d: Vec3, mut far: f32, any: bool) -> Option<(f32, u32)> {
        let inv = Vec3::from(d.to_array().map(|v| 1.0 / if v.abs() < 1e-9 { 1e-9 } else { v }));
        let (ox, oy, oz, ix, iy, iz) = (Vec4::splat(o.x), Vec4::splat(o.y), Vec4::splat(o.z), Vec4::splat(inv.x), Vec4::splat(inv.y), Vec4::splat(inv.z));
        let (dx, dy, dz) = (Vec4::splat(d.x), Vec4::splat(d.y), Vec4::splat(d.z));
        let (mut stack, mut sp, mut hit) = ([(0u32, 0.0f32); 96], 1, None);
        while sp > 0 {
            sp -= 1; let (r, near) = stack[sp]; if near > far { continue; }
            if r & LEAF != 0 {
                let f = &self.fours[(r & !LEAF) as usize]; let (a, b) = (&f.a, &f.b);
                let (px, py, pz) = (dy * b[2] - dz * b[1], dz * b[0] - dx * b[2], dx * b[1] - dy * b[0]); let det = a[0] * px + a[1] * py + a[2] * pz; let k = det.recip();
                let (sx, sy, sz) = (ox - f.p[0], oy - f.p[1], oz - f.p[2]); let u = (sx * px + sy * py + sz * pz) * k;
                let (qx, qy, qz) = (sy * a[2] - sz * a[1], sz * a[0] - sx * a[2], sx * a[1] - sy * a[0]); let v = (dx * qx + dy * qy + dz * qz) * k; let t = (b[0] * qx + b[1] * qy + b[2] * qz) * k;
                let ok = u.cmpge(Vec4::ZERO) & v.cmpge(Vec4::ZERO) & (u + v).cmple(Vec4::ONE) & t.cmpgt(Vec4::splat(1e-3)) & t.cmplt(Vec4::splat(far)) & det.abs().cmpgt(Vec4::splat(1e-12));
                let mut m = ok.bitmask(); while m != 0 { let k = m.trailing_zeros() as usize; m &= m - 1; if t[k] < far { far = t[k]; hit = Some((t[k], f.tri[k])); if any { return hit; } } }
                continue;
            }
            let n = &self.nodes[r as usize]; let side = |c: usize, neg: bool| if neg { (n.hi[c], n.lo[c]) } else { (n.lo[c], n.hi[c]) };
            let ((x0, x1), (y0, y1), (z0, z1)) = (side(0, d.x < 0.0), side(1, d.y < 0.0), side(2, d.z < 0.0));
            let t0 = ((x0 - ox) * ix).max((y0 - oy) * iy).max((z0 - oz) * iz).max(Vec4::ZERO); let t1 = ((x1 - ox) * ix).min((y1 - oy) * iy).min((z1 - oz) * iz).min(Vec4::splat(far));
            let mut m = t0.cmple(t1).bitmask(); let from = sp;
            while m != 0 { let k = m.trailing_zeros() as usize; m &= m - 1; let e = (n.kid[k], t0[k]); let mut i = sp; while i > from && stack[i - 1].1 < e.1 { stack[i] = stack[i - 1]; i -= 1; } stack[i] = e; sp += 1; }
        }
        hit
    }
}

// ───────────────────────── the world as light sees it ─────────────────────────
struct Tri { n: Vec3, colour: Vec3, room: u8 }
/// Something flat that shines: a window with somebody at home (`dusk`, after dark) or a sign that is always lit (`day`).
struct Pane { p: Vec3, n: Vec3, dusk: Vec3, day: Vec3 }
/// A room one can walk into: a corner, its two walls from there, floor and height.
#[derive(Clone, Copy)]
pub struct Room { p: Vec2, u: Vec2, v: Vec2, y: f32, h: f32 }
impl Room {
    /// Where a point is, from 0 to 1 between opposite walls and between floor and ceiling.
    fn spot(&self, p: Vec3) -> Vec3 { let (d, k) = (Vec2::new(p.x, p.z) - self.p, 1.0 / self.u.perp_dot(self.v)); Vec3::new(d.perp_dot(self.v) * k, (p.y - self.y) / self.h, self.u.perp_dot(d) * k) }
    fn holds(&self, p: Vec3) -> bool { let q = self.spot(p); q.min_element() > 0.0 && q.max_element() < 1.0 }
    /// Probes keep a tenth of the room's width away from its walls.
    fn probe(&self, c: usize) -> Vec3 { let q = Vec3::new((c % ROOM[0]) as f32 / (ROOM[0] - 1) as f32, (c / ROOM[0] % ROOM[1]) as f32 / (ROOM[1] - 1) as f32, (c / ROOM[0] / ROOM[1]) as f32 / (ROOM[2] - 1) as f32) * 0.8 + 0.1; let p = self.p + self.u * q.x + self.v * q.z; Vec3::new(p.x, self.y + self.h * q.y, p.y) }
    /// The same sum for the shaders.
    pub fn pack(&self) -> [Vec4; 2] { let k = 1.0 / self.u.perp_dot(self.v); [Vec4::new(self.p.x, self.p.y, self.y, self.h), Vec4::new(self.v.y, -self.v.x, -self.u.y, self.u.x) * k] }
}
pub fn rooms(t: &Town) -> Vec<Room> {
    let room = |l: &crate::town::Lot| matches!(t.cell(l.i as i32, l.j as i32).kind, Kind::Room(_)).then(|| {
        let q: Quad = inset(&[t.p(l.i, l.j), t.p(l.i + l.w, l.j), t.p(l.i + l.w, l.j + l.d), t.p(l.i, l.j + l.d)], l.storeys[0].off.map(|o| -o)); let y = t.cell(l.i as i32, l.j as i32).y;
        let (u, v) = ((q[1] - q[0] + q[2] - q[3]) * 0.5, (q[3] - q[0] + q[2] - q[1]) * 0.5); Room { p: (q[0] + q[1] + q[2] + q[3]) * 0.25 - (u + v) * 0.5, u, v, y: y - 0.05, h: l.storeys[0].y0 - y + 0.1 }
    });
    t.lots.iter().filter_map(room).take(ROOMS).collect()
}

/// Lists of things by the three-metre square they are in.
struct Map { start: Vec<u32>, item: Vec<u32> }
const GN: i32 = 64;
fn gi(v: f32) -> i32 { ((v / 3.0).floor() as i32 + GN / 2).clamp(0, GN - 1) }
impl Map {
    fn new(spans: &[[i32; 4]]) -> Map {
        let mut start = vec![0u32; (GN * GN + 1) as usize]; for s in spans { for z in s[2]..=s[3] { for x in s[0]..=s[1] { start[(z * GN + x + 1) as usize] += 1; } } } for k in 1..start.len() { start[k] += start[k - 1]; }
        let (mut put, mut item) = (start.clone(), vec![0; *start.last().unwrap() as usize]); for (n, s) in spans.iter().enumerate() { for z in s[2]..=s[3] { for x in s[0]..=s[1] { let k = (z * GN + x) as usize; item[put[k] as usize] = n as u32; put[k] += 1; } } }
        Map { start, item }
    }
    fn at(&self, x: i32, z: i32) -> &[u32] { let k = (z * GN + x) as usize; &self.item[self.start[k] as usize..self.start[k + 1] as usize] }
}
/// What there is to bounce off. Stays the same until the mission's street furniture changes.
pub struct Scene { tree: Tree, tris: Vec<Tri>, corner: Vec<[Vec3; 3]>, panes: Vec<Pane>, pane_at: Map, solids: Vec<Solid>, solid_at: Map, rooms: Vec<Room> }
/// The level as the renderer hands it over, with the average colour of each texture layer.
pub struct Level { pub v: Vec<Vertex>, pub i: Vec<u32>, pub tone: Vec<Vec3>, pub solids: Vec<Solid>, pub rooms: Vec<Room> }
impl Scene {
    pub fn new(l: Level) -> Scene {
        let Level { v, i, tone, solids, rooms } = l; let n = i.len() / 3; let mut parts = spread(n, 16384, |r| r.filter_map(|n| {
            let f = &i[n * 3..n * 3 + 3]; let q = [0, 1, 2].map(|k| &v[f[k] as usize]); let p = q.map(|q| Vec3::from(q.pos)); let c = (p[1] - p[0]).cross(p[2] - p[0]); let area = c.length() * 0.5; if area < 4e-4 { return None; } // nothing smaller than a coin matters
            let hex = q[0].color; let own = lin((hex[0] as u32) << 16 | (hex[1] as u32) << 8 | hex[2] as u32) * tone[(q[0].mat[0] as usize).min(tone.len() - 1)];
            let m = c / (area * 2.0) * if c.dot(Vec3::from(q[0].nrm)) < 0.0 { -1.0 } else { 1.0 }; let mid = (p[0] + p[1] + p[2]) / 3.0 + m * 0.25;
            // a window pane is two triangles that share an edge: one light for both
            let whole = i.get(n * 3 + 3..n * 3 + 6).is_some_and(|g| g[0] == f[0] && g[1] == f[2]); let e = (1.0 - hex[3] as f32 / 255.0, q[0].mat[3] as f32 / 255.0);
            let pane = (whole && area > 0.06 && e.0 + e.1 > 0.02).then(|| Pane { p: (p[0] + p[2]) * 0.5 + m * 0.05, n: m, dusk: Vec3::new(1.0, 0.6, 0.26) * (3.2 * e.0 * area * 2.0), day: own * (6.0 * e.1 * area * 2.0) });
            Some((p, Tri { n: m, colour: own.min(Vec3::splat(0.85)), room: rooms.iter().position(|r| r.holds(mid)).map_or(255, |r| r as u8) }, pane))
        }).collect());
        let panes: Vec<Pane> = parts.iter_mut().filter_map(|p| p.2.take()).collect(); let (corner, tris): (Vec<_>, Vec<_>) = parts.into_iter().map(|p| (p.0, p.1)).unzip();
        let bx: Vec<Bounds> = corner.iter().map(|t| Bounds { lo: t[0].min(t[1]).min(t[2]).extend(0.0), hi: t[0].max(t[1]).max(t[2]).extend(0.0) }).collect();
        let (mut tree, mut ids) = (Tree::default(), (0..corner.len() as u32).collect::<Vec<_>>()); if !ids.is_empty() { tree.plant(&bx, &corner, &mut ids); }
        let span = |x: f32, z: f32, r: f32| [gi(x - r), gi(x + r), gi(z - r), gi(z + r)];
        let solid_at = Map::new(&solids.iter().map(|s| span(s.x, s.z, s.r + 0.4)).collect::<Vec<_>>()); let pane_at = Map::new(&panes.iter().map(|w| span(w.p.x, w.p.z, 0.0)).collect::<Vec<_>>());
        Scene { tree, tris, corner, panes, pane_at, solids, solid_at, rooms }
    }
    /// Is this point inside something solid, or closer to it than `pad`? The big grid keeps out of the rooms as well.
    fn buried(&self, p: Vec3, pad: f32, big: bool) -> bool {
        let q = Vec2::new(p.x, p.z);
        self.solid_at.at(gi(p.x), gi(p.z)).iter().any(|&i| { let s = &self.solids[i as usize]; p.y > s.y0 - pad && p.y < s.high() + pad && p.y < s.top_at(q) + pad && if s.round { q.distance(Vec2::new(s.x, s.z)) < s.r + pad } else { (0..4).all(|k| s.n[k].dot(q - s.p[k]) < pad) } }) || big && self.rooms.iter().any(|r| r.holds(p))
    }
    /// Where the probe that belongs at `p` really stands: there, or at the nearest place in the open.
    fn stand(&self, p: Vec3, steps: &[Vec3]) -> Option<Vec3> {
        if !self.buried(p, 0.3, true) { return Some(p); }
        const REACH: [Vec3; 10] = [Vec3::new(0.95, 0.0, 0.0), Vec3::new(-0.95, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.95), Vec3::new(0.0, 0.0, -0.95), Vec3::new(0.0, 0.7, 0.0), Vec3::new(0.0, -0.7, 0.0), Vec3::new(0.95, 0.0, 0.95), Vec3::new(-0.95, 0.0, 0.95), Vec3::new(0.95, 0.0, -0.95), Vec3::new(-0.95, 0.0, -0.95)];
        if REACH.iter().all(|d| self.buried(p + *d, 0.05, true)) { return None; }
        steps.iter().map(|d| p + *d).find(|q| !self.buried(*q, 0.3, true))
    }
}

/// Everything that shines, for one bake: the sky and sun, and each lamp's place, reach and colour (black if it is off).
pub struct Light { pub pal: Palette, pub lamps: Vec<[Vec4; 2]> }
/// The sky with its clouds smeared evenly over it. Mirrors `softSky` in the shaders.
fn sky(p: &Palette, d: Vec3) -> Vec3 {
    let sun = p.sun_color * p.sun_i; let s = d.dot(p.sun_dir).max(0.0); let flat = |v: Vec3| Vec2::new(v.x, v.z).normalize_or_zero(); let mid = p.far.lerp(p.mid, (0.5 + 0.5 * flat(d).dot(flat(p.sun_dir))).powf(1.5));
    if d.y < 0.0 { return mid.lerp(p.bot, (-d.y * 4.0).min(1.0)); }
    let clear = mid.lerp(p.top, d.y.powf(0.5)) + sun * (p.glow * (s.powi(6) * 0.12 + s.powi(48) * 0.5));
    clear.lerp(p.shade + sun * 0.09, p.clouds * 0.8 * (d.y * 7.0).min(1.0))
}
/// How much of a lamp arrives at a distance (squared). The shaders have the same line.
fn reach(l2: f32, r: f32) -> f32 { let w = (1.0 - (l2 / (r * r)).powi(2)).max(0.0); w * w / (l2 + 1.0) }

/// The town as the sun sees it: how far up toward the sun the first thing in the way is.
struct SunMap { u: Vec3, v: Vec3, d: Vec3, lo: Vec2, w: usize, h: usize, px: Vec<f32> }
impl SunMap {
    const FINE: f32 = 0.25;
    fn new(s: &Scene, d: Vec3) -> SunMap {
        let u = Vec3::Y.cross(d).normalize(); let v = d.cross(u); let (mut lo, mut hi) = (Vec2::splat(1e9), Vec2::splat(-1e9));
        for c in 0..8 { let p = Vec3::new(if c & 1 == 0 { -96.0 } else { 96.0 }, if c & 2 == 0 { -2.0 } else { 56.0 }, if c & 4 == 0 { -96.0 } else { 96.0 }); let q = Vec2::new(p.dot(u), p.dot(v)); lo = lo.min(q); hi = hi.max(q); }
        let (w, h) = (((hi.x - lo.x) / Self::FINE) as usize + 1, ((hi.y - lo.y) / Self::FINE) as usize + 1);
        let flat: Vec<[Vec3; 3]> = spread(s.corner.len(), 16384, |r| s.corner[r].iter().map(|t| t.map(|p| Vec3::new((p.dot(u) - lo.x) / Self::FINE, (p.dot(v) - lo.y) / Self::FINE, p.dot(d)))).collect());
        let px = spread(h, 64, |rows| {
            let (y0, y1) = (rows.start as f32, rows.end as f32); let mut px = vec![-1e9f32; w * rows.len()];
            for t in &flat {
                let (a, b, c) = (t[0], t[1], t[2]); let (ya, yb) = (a.y.min(b.y).min(c.y).max(y0), a.y.max(b.y).max(c.y).min(y1)); if ya >= yb { continue; }
                let (xa, xb) = (a.x.min(b.x).min(c.x).max(0.0), a.x.max(b.x).max(c.x).min(w as f32)); if xa >= xb { continue; }
                let (ab, ac) = (b - a, c - a); let den = ab.x * ac.y - ab.y * ac.x; if den.abs() < 1e-6 { continue; } let k = 1.0 / den;
                for y in ((ya - 0.5).ceil().max(y0) as usize)..((yb - 0.5).ceil() as usize).min(rows.end) { for x in ((xa - 0.5).ceil().max(0.0) as usize)..((xb - 0.5).ceil() as usize).min(w) {
                    let (dx, dy) = (x as f32 + 0.5 - a.x, y as f32 + 0.5 - a.y); let (s, t) = ((dx * ac.y - dy * ac.x) * k, (ab.x * dy - ab.y * dx) * k);
                    if s >= 0.0 && t >= 0.0 && s + t <= 1.0 { let z = a.z + ab.z * s + ac.z * t; let q = &mut px[(y - rows.start) * w + x]; *q = q.max(z); }
                } }
            }
            px
        });
        SunMap { u, v, d, lo, w, h, px }
    }
    fn lit(&self, p: Vec3) -> bool { let (x, y) = ((p.dot(self.u) - self.lo.x) / Self::FINE, (p.dot(self.v) - self.lo.y) / Self::FINE); x < 0.0 || y < 0.0 || x >= self.w as f32 || y >= self.h as f32 || self.px[y as usize * self.w + x as usize] < p.dot(self.d) + 0.35 }
}

// ───────────────────────── reading and mending the grids ─────────────────────────
/// Light arriving from all sides at a surface that faces `n`.
fn facing(c: &Cube, n: Vec3) -> Vec4 { let w = n * n; c[(n.x < 0.0) as usize] * w.x + c[2 + (n.y < 0.0) as usize] * w.y + c[4 + (n.z < 0.0) as usize] * w.z }
/// Mix the eight probes round `q`, which counts in probes from the grid's first corner. The fourth number of each is its weight.
fn between(g: &[Cube], dim: [usize; 3], q: Vec3, n: Vec3) -> Vec3 {
    let q = q.clamp(Vec3::ZERO, Vec3::new(dim[0] as f32 - 1.001, dim[1] as f32 - 1.001, dim[2] as f32 - 1.001)); let (b, f) = (q.floor(), q.fract()); let at = (b.z as usize * dim[1] + b.y as usize) * dim[0] + b.x as usize; let mut s = Vec4::ZERO;
    for k in 0..8 { let w = (if k & 1 == 1 { f.x } else { 1.0 - f.x }) * (if k & 2 == 2 { f.y } else { 1.0 - f.y }) * (if k & 4 == 4 { f.z } else { 1.0 - f.z }); if w > 0.002 { s += facing(&g[at + (k & 1) + (k >> 1 & 1) * dim[0] + (k >> 2) * dim[0] * dim[1]], n) * w; } }
    s.xyz() / s.w.max(1e-6)
}
/// Light on a surface at `p` that faces `n`, read a little way off it, in a room or out of doors (255).
fn on(g: &[Cube], rooms: &[Room], room: u8, p: Vec3, n: Vec3) -> Vec3 {
    match rooms.get(room as usize) {
        Some(r) => { let at = BIG + room as usize * SMALL; between(&g[at..at + SMALL], ROOM, (r.spot(p + n * 0.3) - 0.1) / 0.8 * Vec3::new(ROOM[0] as f32 - 1.0, ROOM[1] as f32 - 1.0, ROOM[2] as f32 - 1.0), n) }
        None => { let p = p + n * 0.9; between(&g[..BIG], N, (p - Vec3::Y * lean(p.z) - LOW) / GAP, n) }
    }
}
/// The probes that ended up inside walls, in the order they can be mended, each with its neighbours in the open.
fn holes(open: &[bool]) -> Vec<(u32, [u32; 6])> {
    let (mut ok, mut list) = (open.to_vec(), Vec::new());
    for _ in 0..3 {
        let new: Vec<(u32, [u32; 6])> = spread(open.len(), PLANE * 4, |r| r.filter(|&c| !ok[c]).filter_map(|c| {
            let (base, dim) = if c < BIG { (0, N) } else { (BIG + (c - BIG) / SMALL * SMALL, ROOM) }; let k = c - base; let (x, y, z) = (k % dim[0], k / dim[0] % dim[1], k / dim[0] / dim[1]);
            let way = [(x + 1 < dim[0], c + 1), (x > 0, c.wrapping_sub(1)), (y + 1 < dim[1], c + dim[0]), (y > 0, c.wrapping_sub(dim[0])), (z + 1 < dim[2], c + dim[0] * dim[1]), (z > 0, c.wrapping_sub(dim[0] * dim[1]))];
            let near = way.map(|(there, n)| if there && ok[n] { n as u32 } else { SKY }); near.iter().any(|&n| n != SKY).then_some((c as u32, near))
        }).collect());
        for h in &new { ok[h.0 as usize] = true; } list.extend(new);
    }
    list
}
/// Give those probes the light of their neighbours: walls take it from in front of them, floors and ceilings from the air beside them.
fn mend(g: &mut [Cube], holes: &[(u32, [u32; 6])]) {
    for (c, near) in holes {
        g[*c as usize] = std::array::from_fn(|f| {
            let level = f == 2 || f == 3; if near[f] != SKY && !(level && [0, 1, 4, 5].iter().any(|&k| near[k] != SKY)) { return g[near[f] as usize][f]; }
            let (mut s, mut n) = (Vec4::ZERO, 0.0); for k in 0..6 { if near[k] != SKY { let w = if level && (k == 2 || k == 3) || k == (f ^ 1) { 0.1 } else { 1.0 }; s += g[near[k] as usize][f] * w; n += w; } } s / n
        });
    }
}

// ───────────────────────── baking ─────────────────────────
/// A finished bake: the time of day it is for, the texture, the sheet of lamp maps, and how bright it is around each probe.
pub struct Baked { pub pal: Palette, pub px: Vec<[u16; 4]>, pub sheet: Vec<[u16; 2]>, glare: Vec<f32>, rooms: Vec<Room> }
impl Baked {
    /// How bright the surroundings are, for the eye to get used to.
    pub fn glare(&self, p: Vec3) -> f32 {
        let one = |at: usize, dim: [usize; 3], q: Vec3| { let q = q.round().clamp(Vec3::ZERO, Vec3::new(dim[0] as f32 - 1.0, dim[1] as f32 - 1.0, dim[2] as f32 - 1.0)); self.glare[at + (q.z as usize * dim[1] + q.y as usize) * dim[0] + q.x as usize] };
        match self.rooms.iter().position(|r| r.holds(p)) { Some(r) => one(BIG + r * SMALL, ROOM, (self.rooms[r].spot(p) - 0.1) / 0.8 * Vec3::new(ROOM[0] as f32 - 1.0, ROOM[1] as f32 - 1.0, ROOM[2] as f32 - 1.0)), None => one(0, N, (p - Vec3::Y * lean(p.z) - LOW) / GAP) }
    }
}
pub fn bright(c: &Cube) -> f32 { c.iter().map(|v| v.xyz().dot(Vec3::new(0.2126, 0.7152, 0.0722))).sum::<f32>() / 6.0 }
pub fn half(v: f32) -> u16 {
    let b = v.clamp(-65000.0, 65000.0).to_bits(); let (s, e, m) = ((b >> 16 & 0x8000) as u16, (b >> 23 & 255) as i32 - 112, b >> 13 & 1023);
    if e <= 0 { s | (v.abs() * 16_777_216.0 + 0.5) as u16 } else { s | (((e as u32) << 10 | m) + (b >> 12 & 1)) as u16 }
}
/// Direction `i` of `n` spread evenly over a ball.
fn ray(i: usize, n: usize) -> Vec3 { let (y, a) = (1.0 - (2 * i + 1) as f32 / n as f32, i as f32 * 2.399_963); let r = (1.0 - y * y).sqrt(); Vec3::new(r * a.cos(), y, r * a.sin()) }
/// What reaches the six sides in an open field: the sky above, sunlit ground below.
pub fn field(p: &Palette) -> Cube {
    let up = (0..1024).map(|i| ray(i, 1024)).filter(|d| d.y > 0.0).map(|d| sky(p, d) * d.y).sum::<Vec3>() / 256.0; let ground = Vec3::new(0.24, 0.21, 0.17) * (p.sun_color * p.sun_i * p.sun_dir.y / PI + up); let mut c = DARK;
    for d in (0..1024).map(|i| ray(i, 1024)) { let e = if d.y > 0.0 { sky(p, d).extend(1.0) } else { ground.extend(0.0) }; for f in 0..6 { c[f] += e * (d.dot(SIDES[f]).max(0.0) / 256.0); } }
    c.map(|e| (e.xyz() * p.fill).extend(e.w))
}
/// Rays to look around with, turned at random, and what it takes to average over each side.
struct Fan { d: [Vec3; RAYS], norm: [f32; 6] }
/// What a probe saw: light from the sky, the sunlit walls and the windows; light from the lamps; and what each ray ran into, how far off.
struct Look { main: Cube, lamp: Cube, hits: Vec<(u32, f32)> }

/// Work out all the light there is. Gives up early, with nothing, once `stop` says so.
pub fn bake(s: &Scene, l: &Light, stop: &(dyn Fn() -> bool + Sync)) -> Option<Baked> {
    let pal = &l.pal; let mut rng = Rng(1877); let sun = SunMap::new(s, pal.sun_dir); let beam = pal.sun_color * pal.sun_i / PI;
    let fans: Vec<Fan> = (0..64).map(|_| {
        let turn = Mat3::from_rotation_z(rng.r(0.0, TAU)) * Mat3::from_rotation_x((rng.f() * 2.0 - 1.0).acos()) * Mat3::from_rotation_z(rng.r(0.0, TAU));
        let d = std::array::from_fn(|i| turn * ray(i, RAYS));
        Fan { d, norm: std::array::from_fn(|f| 1.0 / d.iter().map(|d: &Vec3| d.dot(SIDES[f]).max(0.0)).sum::<f32>()) }
    }).collect();
    let fan = |i: u32| &fans[(i.wrapping_mul(2654435761) >> 26) as usize];
    let mut steps: Vec<Vec3> = (0..125).map(|i| Vec3::new((i % 5) as f32 * 0.45 - 0.9, (i / 25) as f32 * 0.33 - 0.66, (i / 5 % 5) as f32 * 0.45 - 0.9)).collect(); steps.sort_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    // where everybody stands: the big grid first, then the rooms
    let mut spot = spread(BIG, PLANE, |r| r.map(|c| { let p = LOW + GAP * Vec3::new((c % N[0]) as f32, (c / N[0] % N[1]) as f32, (c / PLANE) as f32); s.stand(p + Vec3::Y * lean(p.z), &steps) }).collect());
    for r in &s.rooms { spot.extend((0..SMALL).map(|c| Some(r.probe(c)).filter(|p| !s.buried(*p, 0.02, false)))); }
    let live: Vec<(u32, Vec3)> = spot.iter().enumerate().filter_map(|(i, p)| p.map(|p| (i as u32, p))).collect();
    let sea = sky(pal, Vec3::new(0.6, 0.5, 0.6)) * 0.12 + pal.water * pal.shade;
    let looks: Vec<Look> = spread(live.len(), 256, |r| r.map(|n| {
        let (i, p) = live[n]; let fan = fan(i); let mut k = Look { main: DARK, lamp: DARK, hits: Vec::with_capacity(RAYS) }; let mut behind = 0; if stop() { return k; }
        for d in &fan.d {
            let (seen, hit) = match s.tree.trace(p, *d, 1e4, false) {
                None => (sky(pal, *d).extend(1.0), (SKY, 0.0)),
                Some((t, _)) if p.y + d.y * t < WATER_Y - 0.05 => (sea.extend(0.0), (SKY, 0.0)),
                Some((t, h)) => { let tri = &s.tris[h as usize]; let back = d.dot(tri.n) > 0.0; if back { behind += 1; } let m = if back { -tri.n } else { tri.n }; let nl = m.dot(pal.sun_dir); (if nl > 0.0 && sun.lit(p + *d * t + m * 0.1) { (tri.colour * beam * nl).extend(0.0) } else { Vec4::ZERO }, (h, t)) }
            };
            for f in 0..6 { let w = d.dot(SIDES[f]); if w > 0.0 { k.main[f] += seen * (w * fan.norm[f]); } } k.hits.push(hit);
        }
        if behind * 2 > RAYS { return Look { main: DARK, lamp: DARK, hits: Vec::new() }; } // looking at the inside of a wall
        let shine = |c: &mut Cube, from: Vec3, e: Vec3, short: f32| { let v = from - p; let l = v.length().max(0.01); if s.tree.trace(p, v / l, l - short, true).is_none() { for f in 0..6 { let w = v.dot(SIDES[f]) / l; if w > 0.0 { c[f] += (e * w).extend(0.0); } } } };
        for z in gi(p.z - 7.0)..=gi(p.z + 7.0) { for x in gi(p.x - 7.0)..=gi(p.x + 7.0) { for &w in s.pane_at.at(x, z) {
            let w = &s.panes[w as usize]; let v = p - w.p; let l2 = v.length_squared(); let side = v.dot(w.n) / l2.sqrt().max(0.01); let e = w.dusk * pal.night + w.day; if l2 > 49.0 || side < 0.05 || e.max_element() < 0.01 { continue; }
            shine(&mut k.main, w.p, e * (side * (1.0 - l2 / 49.0) / (PI * (l2 + 0.6))), 0.02);
        } } }
        for q in l.lamps.iter().filter(|q| q[1].x > 0.0) { let l2 = q[0].xyz().distance_squared(p); if l2 < q[0].w * q[0].w { shine(&mut k.lamp, q[0].xyz(), q[1].xyz() * (reach(l2, q[0].w) / PI), 0.35); } }
        k
    }).collect());
    if stop() { return None; }
    let (mut main, mut lamp, mut open) = (vec![DARK; spot.len()], vec![DARK; spot.len()], vec![false; spot.len()]);
    for ((i, _), k) in live.iter().zip(&looks) { if !k.hits.is_empty() { let i = *i as usize; main[i] = k.main; lamp[i] = k.lamp; open[i] = true; } }
    let holes = holes(&open); mend(&mut main, &holes); mend(&mut lamp, &holes);
    // pass it on: what the rays ran into throws back the light that was found there, twice over
    for _ in 0..2 {
        let all: Vec<Cube> = (0..main.len()).map(|c| { let w = if open[c] { 1.0 } else { GUESS }; std::array::from_fn(|f| ((main[c][f] + lamp[c][f]).xyz() * w).extend(w)) }).collect();
        let more: Vec<Cube> = spread(live.len(), 512, |r| r.map(|n| {
            let ((i, p), k) = (live[n], &looks[n]); let (fan, mut c) = (fan(i), k.main); if stop() { return c; }
            for (d, &(h, t)) in fan.d.iter().zip(&k.hits) { if h == SKY { continue; } let tri = &s.tris[h as usize]; let m = if d.dot(tri.n) > 0.0 { -tri.n } else { tri.n };
                let e = (on(&all, &s.rooms, tri.room, p + *d * t, m) * tri.colour).extend(0.0); for f in 0..6 { let w = d.dot(SIDES[f]); if w > 0.0 { c[f] += e * (w * fan.norm[f]); } } }
            c
        }).collect());
        if stop() { return None; }
        for ((i, _), c) in live.iter().zip(&more) { if open[*i as usize] { main[*i as usize] = *c; } } mend(&mut main, &holes);
    }
    // an alley as dark as a real one would be is no fun: by day, whatever has a hundredth of the light of an open field gets ten times as much, and what has half of it a little more
    let (most, kind) = (bright(&field(pal)) / pal.fill, 0.5 - 0.3 * pal.night * pal.night);
    for m in &mut main { let k = (most / bright(m).clamp(most * 0.005, most)).powf(kind) * pal.fill; for e in m.iter_mut() { *e = (e.xyz() * k).extend(e.w); } }
    // lay it out the way the texture wants it: light and weight, then lamps and sky, all times the weight so that the sampler can mix them
    let px = spread(DEPTH, 8, |r| r.flat_map(|z| {
        let (side, z) = (z / BLOCK, z % BLOCK); let (main, lamp, open) = (&main, &lamp, &open); let f = side % 6;
        (0..PLANE).map(move |c| {
            let (x, y) = (c % N[0], c / N[0]); let at = if z < N[2] { z * PLANE + c } else if x < s.rooms.len() * ROOM[0] && y < ROOM[1] { BIG + x / ROOM[0] * SMALL + ((z - N[2]) * ROOM[1] + y) * ROOM[0] + x % ROOM[0] } else { return [0; 4] };
            let (m, w) = (main[at][f], if open[at] { 1.0 } else { GUESS }); (if side < 6 { m.xyz().extend(1.0) } else { lamp[at][f].xyz().extend(m.w) } * w).to_array().map(half)
        })
    }).collect());
    let glare = main.iter().zip(&lamp).map(|(a, b)| bright(a) + bright(b)).collect();
    Some(Baked { pal: *pal, px, sheet: sheet(s, &l.lamps), glare, rooms: s.rooms.clone() })
}

/// The lamps' maps: for every direction, folded out onto a square, how far the light gets, and the square of that. A border repeats what lies across the edge.
fn sheet(s: &Scene, lamps: &[[Vec4; 2]]) -> Vec<[u16; 2]> {
    const IN: i32 = TILE as i32 - 2;
    let maps: Vec<Vec<[u16; 2]>> = spread(lamps.len().min(LAMPS), 2, |r| r.map(|n| {
        let (o, far) = (lamps[n][0].xyz(), lamps[n][0].w);
        let deep: Vec<f32> = (0..IN * IN).map(|c| {
            let q = Vec2::new((c % IN) as f32 + 0.5, (c / IN) as f32 + 0.5) / IN as f32 * 2.0 - 1.0; let y = 1.0 - q.x.abs() - q.y.abs(); let q = if y < 0.0 { Vec2::new((1.0 - q.y.abs()) * q.x.signum(), (1.0 - q.x.abs()) * q.y.signum()) } else { q };
            let d = Vec3::new(q.x, y, q.y).normalize(); s.tree.trace(o + d * 0.3, d, far, false).map_or(far, |h| (h.0 + 0.3).min(far))
        }).collect();
        let at = |mut x: i32, mut y: i32| { if x < 0 { x = -1 - x; y = IN - 1 - y; } if x >= IN { x = 2 * IN - 1 - x; y = IN - 1 - y; } if y < 0 { y = -1 - y; x = IN - 1 - x; } if y >= IN { y = 2 * IN - 1 - y; x = IN - 1 - x; } deep[(y * IN + x) as usize] };
        (0..(TILE * TILE) as i32).map(|c| { let (x, y) = (c % TILE as i32 - 1, c / TILE as i32 - 1); let (mut a, mut b) = (0.0, 0.0); for (k, w) in [0.0625, 0.125, 0.0625, 0.125, 0.25, 0.125, 0.0625, 0.125, 0.0625].into_iter().enumerate() { let d = at(x + k as i32 % 3 - 1, y + k as i32 / 3 - 1); a += d * w; b += d * d * w; } [half(a), half(b)] }).collect()
    }).collect());
    let mut all = vec![[half(100.0), half(10000.0)]; SHEET[0] * SHEET[1]];
    for (n, m) in maps.iter().enumerate() { let (x0, y0) = (n % 16 * TILE, n / 16 * TILE); for y in 0..TILE { all[(y0 + y) * SHEET[0] + x0..][..TILE].copy_from_slice(&m[y * TILE..][..TILE]); } }
    all
}

/// Bakes in the background, one order at a time. A new order makes it drop the one it is working on.
pub struct Baker { tx: mpsc::Sender<(usize, Option<Level>, Light)>, rx: mpsc::Receiver<(usize, Baked)>, latest: Arc<AtomicUsize>, done: usize }
impl Baker {
    pub fn new() -> Baker {
        let (tx, orders) = mpsc::channel::<(usize, Option<Level>, Light)>(); let (out, rx) = mpsc::channel(); let latest = Arc::new(AtomicUsize::new(0)); let now = latest.clone();
        std::thread::spawn(move || { let mut scene = None; while let Ok((mut n, mut level, mut light)) = orders.recv() {
            while let Ok(o) = orders.try_recv() { n = o.0; level = o.1.or(level); light = o.2; }
            if let Some(l) = level { scene = Some(Scene::new(l)); }
            if let Some(b) = scene.as_ref().and_then(|s| bake(s, &light, &|| now.load(Relaxed) != n)) { if out.send((n, b)).is_err() { return; } }
        } });
        Baker { tx, rx, latest, done: 0 }
    }
    /// Ask for new light, in a new level or (without one) in the same as before.
    pub fn order(&mut self, level: Option<Level>, light: Light) { let n = self.latest.fetch_add(1, Relaxed) + 1; let _ = self.tx.send((n, level, light)); }
    /// The answer to the latest order, once. `wait` until it is there, or just have a look.
    pub fn poll(&mut self, wait: bool) -> Option<Baked> {
        let want = self.latest.load(Relaxed);
        while self.done < want { let (n, b) = if wait { self.rx.recv().ok()? } else { self.rx.try_recv().ok()? }; self.done = n; if n == want { return Some(b); } }
        None
    }
}
