//! How bears get about: every spot they can stand on, how the spots connect (walking, dropping, hopping up), and how far each one is from you.
use crate::world::{World, ARENA_R, SPAWN};
use glam::{Vec2, Vec3};

/// Spacing of the spots, in metres.
pub const S: f32 = 0.6;
const W: i32 = 310;
const NONE: u32 = u32::MAX;
const DIRS: [(i32, i32); 8] = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)];
/// What a walking bear needs: half its width, and headroom.
const GIRTH: f32 = 0.4;
const TALL: f32 = 1.9;
/// The most a bear hops up in one go (enough for a roof from the alley above it), and the most it lets itself drop.
pub const HOP: f32 = 3.3;
const DROP: f32 = 4.6;
/// A wall round a roof that is no higher than this gets hopped over on the way.
const LEDGE: f32 = 0.68;
/// What the King needs.
const KING: (f32, f32) = (1.7, 6.2);
const FAR: u16 = u16::MAX;
/// What a climb costs on the way you are shown, in tenths of a metre: only where walking there takes much longer.
const CLIMB: u16 = 250;

/// Walking distance to the goal from every spot, in tenths of a metre, spread out a slice at a time (Dial's algorithm: a ring of buckets, one per distance).
#[derive(Default)]
struct Field { d: Vec<u16>, next: Vec<u16>, ring: Vec<Vec<u32>>, at: u32, left: usize, busy: bool, goal: Vec3, age: f32 }

#[derive(Default)]
pub struct Nav {
    start: Vec<u32>, y: Vec<f32>, col: Vec<u32>, near: Vec<[u32; 8]>, all: Vec<bool>, // the last: can one get there from the quay
    into: (Vec<u32>, Vec<(u32, u16)>), out: (Vec<u32>, Vec<(u32, u16)>), // jumps that end at, and begin at, each spot
    big: Vec<bool>, field: [Field; 3], // for bears, for the King, and for showing you the way
}
/// Where to head next, and whether it takes a jump to get there.
#[derive(Clone, Copy, Debug)]
pub struct Way { pub to: Vec3, pub jump: bool }

fn cx(c: i32) -> f32 { (c as f32 + 0.5 - W as f32 * 0.5) * S }
fn ci(v: f32) -> i32 { (v / S + W as f32 * 0.5).floor() as i32 }
/// Run `f` over rows of the grid on every core and glue the results back together in order.
fn rows<T: Send>(f: impl Fn(i32) -> T + Sync) -> Vec<T> {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 8) as i32;
    std::thread::scope(|s| { let hs: Vec<_> = (0..n).map(|t| { let f = &f; s.spawn(move || (W * t / n..W * (t + 1) / n).map(f).collect::<Vec<T>>()) }).collect(); hs.into_iter().flat_map(|h| h.join().unwrap()).collect() })
}
fn index(n: usize, mut l: Vec<(u32, u32, u16)>) -> (Vec<u32>, Vec<(u32, u16)>) {
    l.sort_unstable_by_key(|e| e.0); let mut start = vec![0u32; n + 1];
    for e in &l { start[e.0 as usize + 1] += 1; } for i in 0..n { start[i + 1] += start[i]; }
    (start, l.into_iter().map(|e| (e.1, e.2)).collect())
}

impl Nav {
    pub fn build(w: &World) -> Nav {
        let mut nav = Nav::default();
        let cols = rows(|j| { let (mut n, mut y, mut t) = (Vec::with_capacity(W as usize), Vec::new(), Vec::new()); for i in 0..W { let (x, z, r) = (cx(i), cx(j), ARENA_R - 1.6); if x.abs() > r || z < -r || z > 58.0 && x.hypot(z) > r { n.push(0); continue; } w.floors(x, z, GIRTH, TALL, &mut t); n.push(t.len() as u32); y.extend_from_slice(&t); } (n, y) });
        nav.start.push(0);
        for (n, y) in cols { for c in n { nav.start.push(nav.start.last().unwrap() + c); } nav.y.extend(y); }
        for c in 0..(W * W) as u32 { for _ in nav.start[c as usize]..nav.start[c as usize + 1] { nav.col.push(c); } }
        let links = rows(|j| { let mut v = Vec::new(); for i in 0..W { for n in nav.at(i, j) { v.push(nav.link(n, i, j)); } } v });
        nav.near = links.into_iter().flatten().collect();
        let both = |near: &mut Vec<[u32; 8]>| for n in 0..near.len() { for d in 0..8 { let m = near[n][d]; if m != NONE && near[m as usize][[2, 3, 0, 1, 6, 7, 4, 5][d]] != n as u32 { near[n][d] = NONE; } } }; // both ways or not at all
        both(&mut nav.near);
        for l in &mut nav.near { for d in 4..8 { let (a, b) = [(0, 1), (1, 2), (2, 3), (3, 0)][d - 4]; if l[a] == NONE || l[b] == NONE { l[d] = NONE; } } } // no cutting corners
        both(&mut nav.near);
        let jumps: Vec<(u32, u32, u16)> = rows(|j| { let mut v = Vec::new(); for i in 0..W { for n in nav.at(i, j) { nav.leaps(w, n, i, j, &mut v); } } v }).into_iter().flatten().collect();
        let n = nav.y.len();
        nav.out = index(n, jumps.clone()); nav.into = index(n, jumps.into_iter().map(|(a, b, c)| (b, a, c)).collect());
        nav.big = rows(|j| { let mut v = Vec::new(); for i in 0..W { for n in nav.at(i, j) { v.push(nav.near[n as usize].iter().all(|&m| m != NONE) && w.clear(cx(i), cx(j), KING.0, nav.y[n as usize] + 0.7, nav.y[n as usize] + KING.1)); } } v }).into_iter().flatten().collect();
        for f in &mut nav.field { f.d = vec![FAR; n]; f.next = vec![FAR; n]; f.ring = vec![Vec::new(); 256]; }
        nav.all = vec![false; n]; let mut go: Vec<u32> = nav.spot(Vec3::new(SPAWN.0, 0.0, SPAWN.1), false).into_iter().collect();
        while let Some(a) = go.pop() { let a = a as usize; if std::mem::replace(&mut nav.all[a], true) { continue; } go.extend(nav.near[a].iter().copied().filter(|&m| m != NONE)); go.extend(nav.out.1[nav.out.0[a] as usize..nav.out.0[a + 1] as usize].iter().map(|e| e.0)); }
        nav
    }
    fn at(&self, i: i32, j: i32) -> std::ops::Range<u32> { if i < 0 || j < 0 || i >= W || j >= W { return 0..0; } let c = (j * W + i) as usize; self.start[c]..self.start[c + 1] }
    fn link(&self, n: u32, i: i32, j: i32) -> [u32; 8] {
        let y = self.y[n as usize];
        std::array::from_fn(|d| self.at(i + DIRS[d].0, j + DIRS[d].1).filter(|&m| (self.y[m as usize] - y).abs() <= if d < 4 { 0.46 } else { 0.62 }).min_by(|&a, &b| (self.y[a as usize] - y).abs().total_cmp(&(self.y[b as usize] - y).abs())).unwrap_or(NONE))
    }
    /// From the edge of something: where can you drop to, and could you hop back up?
    fn leaps(&self, w: &World, n: u32, i: i32, j: i32, v: &mut Vec<(u32, u32, u16)>) {
        let y = self.y[n as usize];
        for d in 0..4 {
            if self.near[n as usize][d] != NONE { continue; }
            for r in 1..=3 {
                let (a, b) = (i + DIRS[d].0 * r, j + DIRS[d].1 * r); let (x, z) = (cx(a), cx(b));
                if !w.clear(x, z, 0.3, y + LEDGE, y + TALL) { break; }
                let Some(m) = self.at(a, b).filter(|&m| self.y[m as usize] < y + 0.4).last() else { continue };
                let fall = y - self.y[m as usize]; if fall < 0.46 { break; } if fall > DROP { continue; }
                if !w.clear(x, z, 0.3, self.y[m as usize] + 0.45, y + 0.5) { continue; }
                v.push((n, m, (r as f32 * 6.0 + 8.0 + fall * 4.0) as u16));
                if fall <= HOP { v.push((m, n, (r as f32 * 6.0 + 20.0 + fall * 14.0) as u16)); }
                break;
            }
        }
    }
    pub fn len(&self) -> usize { self.y.len() }
    pub fn pos(&self, n: u32) -> Vec3 { let c = self.col[n as usize] as i32; Vec3::new(cx(c % W), self.y[n as usize], cx(c / W)) }
    /// The spot nearest to a pair of feet, if they are anywhere near one.
    pub fn spot(&self, p: Vec3, big: bool) -> Option<u32> {
        let (i, j) = (ci(p.x), ci(p.z)); let mut best = (f32::MAX, None);
        for r in 0..=2i32 {
            for b in -r..=r { for a in -r..=r { if a.abs().max(b.abs()) != r { continue; } for n in self.at(i + a, j + b) {
                let dy = p.y - self.y[n as usize]; if !(-0.7..3.0).contains(&dy) || (big && !self.big[n as usize]) { continue; }
                let d = (cx(i + a) - p.x).hypot(cx(j + b) - p.z) + dy.abs() * 1.5; if d < best.0 { best = (d, Some(n)); }
            } } }
            if best.1.is_some() { break; }
        }
        best.1
    }
    /// Keep the map of distances fresh: call every step with where everyone wants to be.
    pub fn seek(&mut self, goal: Vec3, dt: f32, king: bool) { for b in 0..if king { 2 } else { 1 } { self.spread(b, goal, dt, 14000); } }
    /// The distances to where you are supposed to go. You would rather walk round than climb.
    pub fn lead(&mut self, goal: Vec3, dt: f32) { self.spread(2, goal, dt, 14000); }
    /// The same, all at once.
    pub fn seek_now(&mut self, goal: Vec3, king: bool) { for b in 0..if king { 2 } else { 1 } { self.field[b].busy = false; self.field[b].age = 99.0; self.spread(b, goal, 0.0, usize::MAX); } }
    fn spread(&mut self, b: usize, goal: Vec3, dt: f32, budget: usize) {
        let mut f = std::mem::take(&mut self.field[b]); f.age += dt; let big = b == 1;
        if !f.busy && f.age > 0.1 && (f.goal.distance(goal) > 0.5 || (f.age > 2.0 && b < 2)) {
            f.next.fill(FAR); for r in &mut f.ring { r.clear(); } f.at = 0; f.left = 0; f.busy = true; f.goal = goal; f.age = 0.0;
            let mut seeds: Vec<(u32, u16)> = Vec::new();
            if let Some(n) = self.spot(goal, big) { if self.y[n as usize] > goal.y - 1.2 || big { seeds.push((n, 0)); } }
            // somewhere they cannot follow (or in mid-air): get as close as possible instead
            let there = seeds.first().is_some_and(|s| b == 2 || self.all[s.0 as usize]); let reach = if big { 24 } else if there { -1 } else { 9 }; let (i, j) = (ci(goal.x), ci(goal.z));
            for c in -reach..=reach { for a in -reach..=reach { for n in self.at(i + a, j + c) { if big && !self.big[n as usize] { continue; } let h = (a as f32).hypot(c as f32) * 6.0; let dy = (self.y[n as usize] - goal.y).abs(); if h < reach as f32 * 6.0 { seeds.push((n, (h + dy * 25.0 + 60.0).min(250.0) as u16)); } } } }
            for (n, d) in seeds { if d < f.next[n as usize] { f.next[n as usize] = d; f.ring[(d % 256) as usize].push(n); f.left += 1; } }
        }
        let mut left = budget;
        while f.busy {
            if f.left == 0 { std::mem::swap(&mut f.d, &mut f.next); f.busy = false; break; }
            if left == 0 { break; }
            let slot = (f.at % 256) as usize;
            let Some(n) = f.ring[slot].pop() else { f.at += 1; continue };
            f.left -= 1; let d = f.next[n as usize]; if d as u32 != f.at { continue; } // reached some shorter way since
            left -= 1;
            let mut go = |m: u32, c: u16| { let e = d.saturating_add(c); if e < f.next[m as usize] && e < FAR - 300 { f.next[m as usize] = e; f.ring[(e % 256) as usize].push(m); f.left += 1; } };
            for (k, &m) in self.near[n as usize].iter().enumerate() { if m != NONE && (!big || self.big[m as usize]) { go(m, if k < 4 { 6 } else { 9 }); } }
            if !big { for e in &self.into.1[self.into.0[n as usize] as usize..self.into.0[n as usize + 1] as usize] { go(e.0, if b == 2 && self.y[e.0 as usize] < self.y[n as usize] { CLIMB } else { e.1 }); } }
        }
        self.field[b] = f;
    }
    /// Metres to walk from a spot to the goal, or None if there is no way.
    pub fn dist(&self, n: u32, big: bool) -> Option<f32> { let d = self.field[big as usize].d[n as usize]; (d < FAR).then_some(d as f32 * 0.1) }
    /// Can one walk straight from a spot to another without climbing or falling?
    pub fn straight(&self, a: u32, to: Vec3, big: bool) -> bool {
        let p = self.pos(a); let d = Vec2::new(to.x - p.x, to.z - p.z); let l = d.length(); let n = (l / 0.3).ceil().max(1.0) as i32; let mut cur = a;
        for s in 1..=n {
            let q = Vec2::new(p.x, p.z) + d * (s as f32 / n as f32); let (i, j) = (ci(q.x), ci(q.y)); let y = self.y[cur as usize];
            if self.col[cur as usize] == (j * W + i) as u32 { continue; }
            let Some(m) = self.at(i, j).find(|&m| (self.y[m as usize] - y).abs() < 0.47) else { return false };
            if big && !self.big[m as usize] { return false; }
            cur = m;
        }
        true
    }
    /// The way from here towards the goal: the furthest point along it that can be reached in a straight line.
    pub fn way(&self, from: Vec3, big: bool) -> Option<Way> {
        let a = self.spot(from, big)?; let f = &self.field[big as usize].d; if f[a as usize] == FAR { return None; }
        let (mut n, mut best) = (a, None);
        for step in 0..26 {
            let mut to = (f[n as usize], NONE, false);
            for &m in &self.near[n as usize] { if m != NONE && f[m as usize] < to.0 { to = (f[m as usize], m, false); } }
            if !big { for e in &self.out.1[self.out.0[n as usize] as usize..self.out.0[n as usize + 1] as usize] { let d = f[e.0 as usize]; if d != FAR && d + e.1 <= f[n as usize] + 6 && d < to.0 { to = (d, e.0, true); } } }
            if to.1 == NONE { break; }
            if to.2 { if step == 0 { return Some(Way { to: self.pos(to.1), jump: true }); } break; }
            if step > 1 && !self.straight(a, self.pos(to.1), big) { break; }
            n = to.1; best = Some(Way { to: self.pos(n), jump: false });
        }
        best
    }
    /// The next stretch of your way, spot by spot, and how many metres it is altogether.
    pub fn ahead(&self, from: Vec3, reach: f32) -> Option<(Vec<Vec3>, f32)> {
        let f = &self.field[2].d; let mut n = self.spot(from, false)?; if f[n as usize] == FAR { return None; }
        let (mut v, mut far) = (vec![self.pos(n)], 0.0);
        loop { // a jump only where it is part of the cheapest way; a climb is dear, but not far
            let (at, y) = (f[n as usize], self.y[n as usize]);
            let jumps = self.out.1[self.out.0[n as usize] as usize..self.out.0[n as usize + 1] as usize].iter().filter(|e| f[e.0 as usize].saturating_add(if self.y[e.0 as usize] > y { CLIMB } else { e.1 }) <= at).map(|e| e.0);
            let Some(m) = self.near[n as usize].iter().copied().filter(|&m| m != NONE).chain(jumps).min_by_key(|&m| f[m as usize]).filter(|&m| f[m as usize] < at) else { break };
            far += self.pos(m).distance(self.pos(n)); n = m; if far < reach { v.push(self.pos(n)); }
        }
        Some((v, far))
    }
    /// The whole way between two places, for anyone who is not after you.
    pub fn route(&self, from: Vec3, to: Vec3) -> Vec<Way> {
        let (Some(a), Some(b)) = (self.spot(from, false), self.spot(to, false)) else { return Vec::new() };
        let mut d = std::collections::HashMap::from([(a, (0u32, NONE, false))]); let mut ring: Vec<Vec<u32>> = vec![Vec::new(); 256]; ring[0].push(a);
        let (mut at, mut left) = (0u32, 1);
        while left > 0 && !d.get(&b).is_some_and(|e| e.0 <= at) {
            let Some(n) = ring[(at % 256) as usize].pop() else { at += 1; continue }; left -= 1;
            if d[&n].0 != at { continue; }
            let steps = self.near[n as usize].iter().enumerate().map(|(k, &m)| (m, if k < 4 { 6 } else { 9 }, false)).chain(self.out.1[self.out.0[n as usize] as usize..self.out.0[n as usize + 1] as usize].iter().map(|e| (e.0, e.1 as u32, true)));
            for (m, c, jump) in steps { if m == NONE { continue; } let e = at + c; if d.get(&m).map_or(true, |o| e < o.0) { d.insert(m, (e, n, jump)); ring[(e % 256) as usize].push(m); left += 1; } }
        }
        let mut v = Vec::new(); let mut n = b;
        while let Some(&(_, from, jump)) = d.get(&n) { if n == a { break; } v.push(Way { to: self.pos(n), jump }); n = from; }
        v.reverse(); v
    }
    /// A random spot between two walking distances from the goal.
    pub fn random(&self, r: f32, lo: f32, hi: f32, big: bool) -> Option<Vec3> {
        if self.y.is_empty() { return None; }
        let n = ((r * self.y.len() as f32) as usize).min(self.y.len() - 1) as u32; let d = self.dist(n, big)?;
        (d >= lo && d <= hi).then(|| self.pos(n))
    }
}
