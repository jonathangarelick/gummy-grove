//! The town. It is drawn below, north at the top, one character for every three metres:
//!   `.`  open ground                      `^ > v <`  steps climbing 1.5 m that way
//!   `=`  an alley under a house           `n e s w`  a street climbing 0.75 m that way
//!   `#`  houses                           letters    a ground floor you can run through (one letter per house)
//!   `~`  the bay
//! No height is written down anywhere: they all follow from the drawing, starting at sea level on the quay. `level` checks that they add up.
//! The straight lattice then goes through `warp`, houses are fitted into the `#`, and every wall starts at whatever ground lies in front of it.
use crate::house::*;
use crate::mesh::{mat, Kit, Mat};
use crate::tex::*;
use crate::world::{Lamp, Rng, Solid, SEABED};
use glam::{Mat4, Vec2, Vec3};

pub const N: usize = 60;
pub const CELL: f32 = 3.0;
const PLAN: [&str; N] = [
    "############################################################",
    "############################################################",
    "###########################..........#######################",
    "###########################..........#######################",
    "##################.=.....=>..........<....##################",
    "#################..#####^##..........#^#^^##################",
    "#################^######^##^#^##^^^#^#.#..=<.###############",
    "###############...<...=..>>.#^##^^^#^#^##^##..##############",
    "###############^#^###^#######^##^^^#^#^##^###^##############",
    "#########....>>.#^###^#######^##^^^L^#^##^###^##############",
    "#########....###..###.#######^##...L.<.=........############",
    "#########....>=..####^#######^##^^^###^##^#^#^#....#########",
    "########..^#.#####....=...<.#^##^^^###^##^#^#=#^##^#########",
    "########^#^#.#####^########...##^^^###.<.^#^#^#^##=#########",
    "########^#^#.<<.#..#########.......<=>.<....#^#^##^#########",
    "########^#^####^#^##########.......########.....>....#######",
    "#####.>>.#^####^#^##########^^^############.....##^#^#######",
    "#####^####^#.>>....<...=..##^^^#####....=>>.....##^#^#######",
    "#####^####^#^####^##^#^##^##^^^#####^^#####.....<......#####",
    "#####........>>...##=#^##.=>...<=.....#####^##^##^#^##^#####",
    "#####........#######^#..####^^^###^##.<.>>>.##^##^#^##^#####",
    "#####........######..KK^####^^^###^##^#^######^##^#=##...###",
    "#####........>=<.##^#KK.####^^^###.##^#=######^##.#^####^###",
    "#####........###^##^###^####^^^###^II^#^######^##^#.<.##^###",
    "#####........###..<...#.####...###.II...######^##.###.AA.###",
    "#####........##BBB###..............####.######.##=###.AA..##",
    "##...........##BBB#######................=..##.##.###.AA#=##",
    "##.##..........<..<.#####..........##=##.##....>.......##.##",
    "##.##........###=##...=............##.##.#####.>.#.###.##.##",
    "##=##.##=#JJ.###.##.#####..........##.##.#####=###.###=##.##",
    "##.##.##.#JJ.=.<.##=#####..........##.FF.#####.###...#.##.##",
    "##.CC.##..JJ.######.#####..........##.FF.#####.>...#v#v##.##",
    "##.CC.=...##.###..<.#####..........##.FF.#######.#.>...<..##",
    "##.CC.###.....##.##.#####.............##....=..>.###...#####",
    "##..#.###=###.##.##....##............###.#####EEE###...#####",
    "###=#..##.###.=<.HHH##.=..##=######..=...#####EEE.>>...<.###",
    "###^#^^##^###^##^HHH##^##^##^######..############^####^#=###",
    "###^#..=..###.##..<..#.##.##.######..############^####^#^###",
    "###..#^##^###^######^#^##^GG^####.>.........wwww..##.....###",
    "####...##.DDD.<.##........GG.####^#.........wwww..##^##^####",
    "######^##^DDD##^##=##^######^####^######^#######..>.....####",
    "######^##....##^##^##.#####....##=######^#######nn##^#######",
    "######^###^#^##^##^##^#####^##^##^##.=>>.<<.####nn##^#######",
    "######^###^#.<<.........=...##.......######^####nn##=#######",
    "######.<.#^####....########^##....#########^####nn##^#######",
    "########^#^##.>.....<..####^##.....####.=<..eeee..##^#######",
    "########^#^##^##^##^##^####=##^###^####^##..eeee..<..#######",
    "########..^##^##^##^##^####^##^###^####^##nn#####^##########",
    "#########..=...>.##^##=####.##^###^####.##nn#####^##########",
    "#############^#####^##^####^##^###^####^##nn###.>.##########",
    "#############.#####.##.####.##.###.####.##nn###^############",
    "############....................................############",
    "#########~~......................................~~#########",
    "#########~~~~..................................~~~~#########",
    "########~~~~~~................................~~~~~~########",
    "#######~~~~~~~~~............................~~~~~~~~~#######",
    "######~~~~~~~~~~~~........................~~~~~~~~~~~~######",
    "#####~~~~~~~~~~~~~~~....................~~~~~~~~~~~~~~~#####",
    "####~~~~~~~~~~~~~~~~~~~~............~~~~~~~~~~~~~~~~~~~~####",
    "###~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~###",
];
/// Places the missions know by name, as (first column, first row, last column, last row).
pub const SQUARE: [usize; 4] = [25, 25, 34, 34];
pub const PITCH: [usize; 4] = [5, 19, 12, 28];
pub const LOOKOUT: [usize; 4] = [27, 2, 36, 5];
pub const STAIRWAY: [usize; 4] = [28, 6, 34, 23];
/// First row of the quay, which is drawn in one piece by the world.
pub const QUAY: usize = 51;

pub const D4: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const CORNERS: [(usize, usize); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];
const FAR: f32 = 1e6;
/// Headroom under houses that stand over an alley or a room.
pub const ROOM_H: f32 = 2.75;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { House, Open, Stairs(usize), Street(usize), Under, Room(u8), Sea, Land }
impl Kind { pub fn walkable(self) -> bool { !matches!(self, Kind::House | Kind::Sea | Kind::Land) } }
/// `y` is the ground (the low end of anything that climbs); `lot` the house standing here or overhead.
#[derive(Clone, Copy, Debug)]
pub struct Cell { pub kind: Kind, pub y: f32, pub lot: u16 }

/// One storey of a house, and how far each of its sides leans out over (or back from) the plot.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Storey { pub y0: f32, pub y1: f32, pub off: [f32; 4] }
/// A house: a rectangle of cells, filled from the ground (or from `under`) to the roof.
#[derive(Clone, Debug)]
pub struct Lot {
    pub i: usize, pub j: usize, pub w: usize, pub d: usize,
    pub under: Option<f32>, pub roof: f32, pub storeys: Vec<Storey>,
    /// Which cells along each side have open ground in front of them, one bit per cell; and the highest and lowest of that ground.
    face: [u8; 4], pub hi: f32, pub lo: f32, pub seed: u32,
}
/// A stretch of outside wall, one cell wide and one storey high, for whoever hangs things on it.
/// `xf` runs X along the wall, Y up from sea level and Z out into the open; the wall goes from `x0` to `x1` and from `y0` to `y1`.
pub struct Front {
    pub xf: Mat4, pub x0: f32, pub x1: f32, pub y0: f32, pub y1: f32,
    /// What lies below it, at its left and right end: the alley, or the neighbours' roof.
    pub g0: f32, pub g1: f32,
    /// The cell it looks out on; `open` if that is an alley or a street, and `street` if this is the storey you walk past.
    pub cell: (i32, i32), pub open: bool, pub street: bool,
    pub side: usize, pub lot: usize, pub storey: usize, pub top: bool,
    /// Doors, windows and whatever has been hung there: rectangles of x0, x1, y0, y1.
    pub busy: Vec<[f32; 4]>, pub doors: Vec<Opening>,
}
impl Front {
    /// Is a rectangle of wall free of doors, windows and anything hung there before? If so, claim it.
    pub fn claim(&mut self, x0: f32, x1: f32, y0: f32, y1: f32) -> bool {
        if x0 < self.x0 + 0.02 || x1 > self.x1 - 0.02 || y1 > self.y1 || y0 < self.y0 - 0.3 || self.busy.iter().any(|b| x1 > b[0] && x0 < b[1] && y1 > b[2] && y0 < b[3]) { return false; }
        self.busy.push([x0, x1, y0, y1]); true
    }
    /// Height of the ground right below a point of the wall.
    pub fn ground(&self, x: f32) -> f32 { self.g0 + (self.g1 - self.g0) * ((x - self.x0) / (self.x1 - self.x0)).clamp(0.0, 1.0) }
    pub fn at(&self, x: f32, y: f32, z: f32) -> Vec3 { self.xf.transform_point3(v3(x, y, z)) }
}
/// A flat roof or terrace: one footprint per cell of the house, and which of its sides look down on something at least a metre lower.
pub struct Roof { pub lot: usize, pub y: f32, pub cells: Vec<Quad>, pub edge: [bool; 4], pub top: bool }

pub struct Town { pub cells: Vec<Cell>, corner: Vec<Vec2>, pub lots: Vec<Lot>, pub fronts: Vec<Front>, pub roofs: Vec<Roof> }

fn sstep(a: f32, b: f32, x: f32) -> f32 { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Nothing in a town like this was laid out with a ruler: bend the lattice. The square and the quay stay straight.
fn warp(p: Vec2) -> Vec2 {
    let k = sstep(15.0, 36.0, p.x.abs().max(p.y.abs())) * sstep(62.0, 44.0, p.y);
    p + v2((p.y * 0.112 + 0.7).sin() * 1.7 + (p.x * 0.07 + p.y * 0.05).sin(), (p.x * 0.106 - 0.4).sin() * 1.7 + (p.y * 0.08 - p.x * 0.06 + 2.0).sin()) * k
}
/// The hills round the town: where each one stands, how far its foot reaches, and how much it adds to the land there. The great bear stands on the first.
pub const HILLS: [[f32; 4]; 8] = [
    [4.0, -290.0, 215.0, 112.0], [-325.0, -75.0, 205.0, 52.0], [-160.0, -295.0, 170.0, 60.0], [215.0, -255.0, 165.0, 72.0],
    [285.0, 45.0, 190.0, 96.0], [280.0, 215.0, 120.0, 60.0], [-296.0, 195.0, 105.0, 24.0], [-150.0, 305.0, 88.0, 20.0],
];
/// How far inland a point lies; out in the bay that is less than nothing.
pub fn inland(x: f32, z: f32) -> f32 {
    let from = |a: f32, b: f32| (x - a).hypot(z - b); let head = |a: f32, z0: f32, z1: f32, r: f32| r - from(a, z.clamp(z0, z1));
    let ragged = ((x * 0.051 + 0.6).sin() * (z * 0.047).cos() * 5.0 + (x * 0.13 + z * 0.11).sin() * 2.0) * sstep(92.0, 112.0, z);
    let coast = (96.0 + (x.abs() - 90.0).max(0.0) * 0.3 - z).max(head(-300.0, 100.0, 235.0, 62.0)).max(head(275.0, 100.0, 250.0, 64.0));
    let bay = if z > 63.0 { x.abs() - 63.0 - (z - 72.0).max(0.0) } else { FAR };
    coast.min(bay).min(from(-170.0, 215.0) - 95.0).min(from(165.0, 185.0) - 60.0).max(66.0 - from(-150.0, 305.0)).max(26.0 - from(66.0, 352.0)).max(17.0 - from(20.0, 425.0)) + ragged
}
/// How high the land lies, in town and all around it.
pub fn land(x: f32, z: f32) -> f32 {
    let s = inland(x, z); if s <= 0.0 { return (s * 0.22).max(SEABED); }
    let up = if z > 0.0 { 12.0 * (1.0 - z / 63.0).max(0.0) } else { 12.0 - z * 0.27 };
    let town = up + (x.abs() - 80.0).max(0.0) * 0.16 * sstep(70.0, -10.0, z);
    let out = (x.abs() - 90.0).max(0.0).hypot((z.abs() - 90.0).max(0.0)); if out == 0.0 { return town; }
    // past the last houses: a shelf that climbs from the shore, and the hills standing on it
    let (a, b) = (x + (z * 0.023 + 1.0).sin() * 14.0 + (z * 0.061).sin() * 5.0, z + (x * 0.019).sin() * 14.0 + (x * 0.067 + 2.0).sin() * 5.0);
    let hills: f32 = HILLS.iter().map(|h| { let d = ((a - h[0]).powi(2) + (b - h[1]).powi(2)) / (h[2] * h[2]); if d < 1.0 { h[3] * (1.0 - d) * (1.0 - d) } else { 0.0 } }).sum();
    let wild = (40.0 * sstep(95.0, -60.0, z) + hills) * sstep(6.0, 70.0, s) + (s * 0.09).min(1.8);
    town + (wild - town) * sstep(0.0, 60.0, out)
}

impl Town {
    pub fn new() -> Town {
        let rows: Vec<&[u8]> = PLAN.iter().map(|r| r.as_bytes()).collect();
        let cells = (0..N * N).map(|c| {
            let kind = match rows[c / N][c % N] {
                b'.' => Kind::Open, b'=' => Kind::Under, b'~' => Kind::Sea, b'#' => Kind::House,
                b'^' => Kind::Stairs(0), b'>' => Kind::Stairs(1), b'v' => Kind::Stairs(2), b'<' => Kind::Stairs(3),
                b'n' => Kind::Street(0), b'e' => Kind::Street(1), b's' => Kind::Street(2), b'w' => Kind::Street(3),
                l => Kind::Room(l - b'A'),
            };
            Cell { kind, y: if kind == Kind::Sea { SEABED } else { f32::NAN }, lot: u16::MAX }
        }).collect();
        let corner = (0..(N + 1) * (N + 1)).map(|c| warp(v2((c % (N + 1)) as f32 - 30.0, (c / (N + 1)) as f32 - 30.0) * CELL)).collect();
        let mut t = Town { cells, corner, lots: Vec::new(), fronts: Vec::new(), roofs: Vec::new() };
        t.level(); t.divide();
        t
    }
    pub fn p(&self, i: usize, j: usize) -> Vec2 { self.corner[j * (N + 1) + i] }
    pub fn quad(&self, i: usize, j: usize) -> Quad { CORNERS.map(|(a, b)| self.p(i + a, j + b)) }
    pub fn centre(&self, i: usize, j: usize) -> Vec2 { middle(&self.quad(i, j)) }
    pub fn cell(&self, i: i32, j: i32) -> Cell {
        if i < 0 || j < 0 || i >= N as i32 || j >= N as i32 { return Cell { kind: Kind::Land, y: land((i as f32 - 29.5) * CELL, (j as f32 - 29.5) * CELL), lot: u16::MAX }; }
        self.cells[j as usize * N + i as usize]
    }
    /// The cell a point lies in.
    pub fn find(&self, x: f32, z: f32) -> Option<(usize, usize)> {
        let (i0, j0) = ((x / CELL + 30.0).floor() as i32, (z / CELL + 30.0).floor() as i32);
        for r in 0..3i32 { for dj in -r..=r { for di in -r..=r {
            let (i, j) = (i0 + di, j0 + dj);
            if di.abs().max(dj.abs()) != r || i < 0 || j < 0 || i >= N as i32 || j >= N as i32 { continue; }
            let q = self.quad(i as usize, j as usize);
            if (0..4).all(|k| (q[(k + 1) % 4] - q[k]).perp_dot(v2(x, z) - q[k]) >= -1e-3) { return Some((i as usize, j as usize)); }
        } } }
        None
    }
    /// Ground height at each corner of an open cell.
    pub fn slope(c: Cell) -> [f32; 4] {
        let (d, up) = match c.kind { Kind::Stairs(d) => (d, 1.5), Kind::Street(d) => (d, 0.75), _ => return [c.y; 4] };
        std::array::from_fn(|n| c.y + if n == d || n == (d + 1) % 4 { up } else { 0.0 })
    }
    /// Walk the plan from the quay and give every open cell its height. Panics if the drawing contradicts itself.
    fn level(&mut self) {
        let start = 56 * N + 29; self.cells[start].y = 0.0;
        let mut q = vec![start]; let mut at = 0;
        while at < q.len() {
            let (i, j) = ((q[at] % N) as i32, (q[at] / N) as i32); at += 1;
            let h = Self::slope(self.cell(i, j));
            for k in 0..4 {
                let n = (i + D4[k].0, j + D4[k].1); let c = self.cell(n.0, n.1);
                if !c.kind.walkable() || matches!(c.kind, Kind::Room(_)) || (h[k] - h[(k + 1) % 4]).abs() > 0.01 { continue; }
                let m = Self::slope(Cell { y: 0.0, ..c }); let (a, b) = (m[(k + 2) % 4], m[(k + 3) % 4]);
                if (a - b).abs() > 0.01 { continue; } // the flank of a stairway, not one of its ends
                let y = h[k] - a; let id = n.1 as usize * N + n.0 as usize;
                if c.y.is_nan() { self.cells[id].y = y; q.push(id); } else { assert!((c.y - y).abs() < 0.01, "the plan does not add up at column {}, row {}: {} or {}", n.0, n.1, c.y, y); }
            }
        }
        for r in 0..26u8 { // a room lies level with the alleys on most of its sides, the upper ones if it is a tie
            let ids: Vec<usize> = (0..N * N).filter(|&c| self.cells[c].kind == Kind::Room(r)).collect();
            let mut seen: Vec<(f32, u8)> = Vec::new();
            for &id in &ids { for k in 0..4 { let c = self.cell((id % N) as i32 + D4[k].0, (id / N) as i32 + D4[k].1); if matches!(c.kind, Kind::Open | Kind::Under) { match seen.iter_mut().find(|s| s.0 == c.y) { Some(s) => s.1 |= 1 << k, None => seen.push((c.y, 1 << k)) } } } }
            if let Some(b) = seen.iter().max_by(|a, b| a.1.count_ones().cmp(&b.1.count_ones()).then(a.0.total_cmp(&b.0))) { for &id in &ids { self.cells[id].y = b.0; } }
        }
        for c in 0..N * N { assert!(!self.cells[c].kind.walkable() || !self.cells[c].y.is_nan(), "nobody can get to column {}, row {}", c % N, c / N); }
    }

    /// Fit houses into everything that is not open ground, and decide how tall they are.
    fn divide(&mut self) {
        let mut rng = Rng(4711);
        let add = |t: &mut Town, i: usize, j: usize, w: usize, d: usize, under: Option<f32>, seed: u32| {
            let id = t.lots.len() as u16; for b in j..j + d { for a in i..i + w { t.cells[b * N + a].lot = id; } }
            t.lots.push(Lot { i, j, w, d, under, roof: 0.0, storeys: Vec::new(), face: [0; 4], hi: -FAR, lo: FAR, seed });
        };
        for j in 0..N { for i in 0..N {
            let c = self.cells[j * N + i]; if c.lot != u16::MAX { continue; }
            match c.kind {
                Kind::Under => add(self, i, j, 1, 1, Some(c.y + ROOM_H), (rng.f() * 1e6) as u32),
                Kind::Room(_) => {
                    let w = (i..N).take_while(|&a| self.cells[j * N + a].kind == c.kind).count(); let d = (j..N).take_while(|&b| self.cells[b * N + i].kind == c.kind).count();
                    add(self, i, j, w, d, Some(c.y + ROOM_H), (rng.f() * 1e6) as u32);
                }
                Kind::House => {
                    let mut best = (1, 1);
                    for _ in 0..5 {
                        let s = rng.pick(&[(2, 2), (2, 2), (2, 2), (2, 1), (1, 2), (1, 2), (2, 1), (3, 2), (2, 3), (1, 3), (1, 1)]);
                        if i + s.0 <= N && j + s.1 <= N && (0..s.1).all(|b| (0..s.0).all(|a| { let c = self.cells[(j + b) * N + i + a]; c.kind == Kind::House && c.lot == u16::MAX })) { best = s; break; }
                    }
                    add(self, i, j, best.0, best.1, None, (rng.f() * 1e6) as u32);
                }
                _ => {}
            }
        } }
        // the lie of the land underneath the houses: spread the known heights into the blocks
        let mut field: Vec<f32> = (0..N * N).map(|c| { let y = self.cells[c].y; if y.is_nan() { land(((c % N) as f32 - 29.5) * CELL, ((c / N) as f32 - 29.5) * CELL) } else { y.max(0.0) } }).collect();
        for _ in 0..60 { for c in 0..N * N { if self.cells[c].kind != Kind::House { continue; } let (i, j) = ((c % N) as i32, (c / N) as i32); let mut s = 0.0; for (a, b) in D4 { let (x, y) = (i + a, j + b); s += if x < 0 || y < 0 || x >= N as i32 || y >= N as i32 { field[c] } else { field[(y as usize) * N + x as usize] }; } field[c] = s * 0.25; } }

        for li in 0..self.lots.len() {
            let mut l = self.lots[li].clone(); let mut ground = [(-FAR, FAR); 4]; let (mut least, mut wide) = (-FAR, false);
            for k in 0..4 { for (n, (i, j, _, _)) in Self::edges(&l, k).into_iter().enumerate() {
                let c = self.cell(i as i32 + D4[k].0, j as i32 + D4[k].1); let _ = n;
                if !c.kind.walkable() || matches!(c.kind, Kind::Room(_)) { if matches!(c.kind, Kind::Sea | Kind::Land) { ground[k].1 = ground[k].1.min(c.y); } continue; }
                let h = Self::slope(c); let (a, b) = (h.iter().fold(-FAR, |m, v| m.max(*v)), h.iter().fold(FAR, |m, v| m.min(*v)));
                ground[k] = (ground[k].0.max(a), ground[k].1.min(b)); if c.kind == Kind::Under { least = f32::max(least, c.y + 3.0); }
                let c2 = self.cell(i as i32 + D4[k].0 * 3, j as i32 + D4[k].1 * 3); wide |= c.kind == Kind::Open && c2.kind == Kind::Open && j + 3 < N;
            } }
            l.hi = ground.iter().fold(-FAR, |m, g| m.max(g.0)); l.lo = ground.iter().fold(FAR, |m, g| m.min(g.1));
            let mean = (0..l.w * l.d).map(|n| field[(l.j + n / l.w) * N + l.i + n % l.w]).sum::<f32>() / (l.w * l.d) as f32;
            let r = rng.f();
            l.roof = if let Some(u) = l.under { u + ROOM_H - ROOM_H + 0.25 + if r < 0.3 { 0.0 } else if r < 0.8 { 3.0 } else { 6.0 } }
                else if l.hi > -FAR { let n = if l.hi - l.lo >= 2.9 && r < 0.3 && !wide { 0.0 } else if r < 0.58 && !wide { 1.0 } else if r < 0.92 { 2.0 } else { 3.0 }; l.hi + 3.0 * n + if n > 0.0 { rng.r(-0.25, 0.3) } else { 0.0 } }
                else { (mean / 0.75).round() * 0.75 + rng.r(3.0, 9.5) };
            l.roof = l.roof.max(least);
            if l.under.is_none() { l.lo = l.lo.min(mean).min(l.roof - 1.0); }
            for k in 0..4 { let e = Self::edges(&l, k); let n = e.len(); for (m, (i, j, _, _)) in e.into_iter().enumerate() {
                let c = self.cell(i as i32 + D4[k].0, j as i32 + D4[k].1); if !c.kind.walkable() || matches!(c.kind, Kind::Room(_)) { continue; }
                if l.roof > Self::slope(c).iter().fold(-FAR, |m, v| m.max(*v)) + 0.5 { let bit = if k == 0 || k == 1 { n - 1 - m } else { m }; l.face[k] |= 1 << bit; }
            } }
            // lean out over the alley from the first floor up, or pull the top floor back for a terrace
            let jut: [f32; 4] = std::array::from_fn(|_| rng.r(if l.roof < l.hi + 0.4 { 0.02 } else { -0.12 }, 0.34)); let over = if rng.chance(0.5) { rng.r(0.3, 0.75) } else { 0.0 };
            let back = if rng.chance(0.25) { Some((rng.below(4), rng.r(1.0, 1.5))) } else { None };
            let floor = l.under.unwrap_or(l.lo - 1.0); let mut y1 = l.roof; let mut st = Vec::new();
            while y1 > floor + 0.01 {
                let mut y0 = (y1 - 3.0).max(floor); if y0 - floor < 0.4 { y0 = floor; }
                let mut off = jut; for k in 0..4 { if y0 >= ground[k].0 + 2.5 { off[k] += over; } }
                if let (Some((k, b)), true, true) = (back, st.is_empty() && l.under.is_none(), y0 >= l.hi + 2.5) { off[k] = -b; }
                if l.under.is_some() { off = if l.w * l.d == 1 { [0.45; 4] } else { jut.map(|v| v.min(0.2)) }; }
                for k in 0..4 { if l.face[k] == 0 && l.under.is_none() { off[k] = 0.0; } }
                st.push(Storey { y0, y1, off }); y1 = y0;
            }
            st.reverse(); l.storeys = st;
            if l.under.is_some() && l.w * l.d == 1 { l.face = [1; 4]; for k in 0..4 { let c = self.cell(l.i as i32 + D4[k].0, l.j as i32 + D4[k].1); if c.kind.walkable() { for s in l.storeys.iter_mut() { s.off[k] = 0.12; } } } }
            self.lots[li] = l;
        }
    }

    /// The cells along side `k` of a lot, left to right as seen from outside, each with its left and right corner of the lattice.
    fn edges(l: &Lot, k: usize) -> Vec<(usize, usize, (usize, usize), (usize, usize))> {
        let (i0, j0, i1, j1) = (l.i, l.j, l.i + l.w, l.j + l.d);
        match k {
            0 => (i0..i1).rev().map(|i| (i, j0, (i + 1, j0), (i, j0))).collect(),
            1 => (j0..j1).rev().map(|j| (i1 - 1, j, (i1, j + 1), (i1, j))).collect(),
            2 => (i0..i1).map(|i| (i, j1 - 1, (i, j1), (i + 1, j1))).collect(),
            _ => (j0..j1).map(|j| (i0, j, (i0, j), (i0, j + 1))).collect(),
        }
    }
    /// Where a corner of the lattice ends up on a storey that leans out by `off`.
    fn lean(&self, l: &Lot, off: &[f32; 4], ci: usize, cj: usize) -> Vec2 {
        let p = self.p(ci, cj); let mut d = Vec2::ZERO;
        for k in 0..4 {
            if !match k { 0 => cj == l.j, 1 => ci == l.i + l.w, 2 => cj == l.j + l.d, _ => ci == l.i } { continue; }
            let (t, n) = if k % 2 == 0 { (ci - l.i, l.w) } else { (cj - l.j, l.d) };
            let (mut s, mut c) = (0.0, 0.0);
            for e in [t.wrapping_sub(1), t] { if e < n { c += 1.0; if l.face[k] >> e & 1 == 1 { s += off[k]; } } }
            let along = if k % 2 == 0 { self.p((ci + 1).min(N), cj) - self.p(ci.max(1) - 1, cj) } else { self.p(ci, (cj + 1).min(N)) - self.p(ci, cj.max(1) - 1) }.normalize_or_zero();
            let out = v2(along.y, -along.x) * if k == 0 || k == 1 { 1.0 } else { -1.0 };
            d += out * (s / c);
        }
        p + d
    }
    /// The open air in front of side `k` of a cell: the ground at the left and right end as seen from out there, and where it stops.
    fn air(&self, i: usize, j: usize, k: usize) -> Vec<(f32, f32, f32)> {
        let c = self.cell(i as i32 + D4[k].0, j as i32 + D4[k].1);
        let lot = self.lots.get(c.lot as usize);
        match c.kind {
            Kind::House | Kind::Room(_) => { let r = lot.unwrap().roof; vec![(r, r, FAR)] }
            Kind::Under => { let l = lot.unwrap(); vec![(c.y, c.y, l.under.unwrap()), (l.roof, l.roof, FAR)] }
            _ => { let h = Self::slope(c); vec![(h[(k + 2) % 4], h[(k + 3) % 4], FAR)] }
        }
    }

    // ───────────────────────── building it ─────────────────────────
    pub fn build(&mut self, at: &Atlas, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>) {
        self.pave(k, solids);
        let mut fronts = Vec::new(); let mut roofs = Vec::new();
        for li in 0..self.lots.len() { let mut rng = Rng(self.lots[li].seed); self.raise(li, at, &mut rng, k, dk, solids, &mut fronts, &mut roofs); }
        for r in 0..26 { self.hollow(r, k, solids, lamps); }
        self.fronts = fronts; self.roofs = roofs;
    }
    /// What the ground is made of.
    fn paving(&self, i: usize, j: usize) -> Mat {
        let within = |p: [usize; 4]| i >= p[0] && j >= p[1] && i <= p[2] && j <= p[3];
        match self.cells[j * N + i].kind {
            _ if within(PITCH) => mat(L_SAND, 0xd9a778, 0.0, 0.0).tile(0.3),
            _ if within(SQUARE) || within(LOOKOUT) => GROUND,
            Kind::Street(_) => GROUND,
            Kind::Room(_) => mat(L_CONC, 0xc98a6a, 0.55, 0.0),
            _ => { let v = 0.86 + 0.14 * ((i as f32 * 0.7).sin() * (j as f32 * 0.9).cos()); SLAB.shade(v) }
        }
    }
    /// Is the wall on side `k` of an open cell taller than its ground? Then the paving runs in under it.
    fn walled(&self, i: usize, j: usize, k: usize) -> bool { let c = self.cell(i as i32 + D4[k].0, j as i32 + D4[k].1); let h = Self::slope(self.cells[j * N + i]); c.kind == Kind::House && self.lots[c.lot as usize].roof > h[k].max(h[(k + 1) % 4]) + 0.3 || matches!(c.kind, Kind::Room(_)) }
    fn pave(&self, k: &mut Kit, solids: &mut Vec<Solid>) {
        for j in 0..N { for i in 0..N {
            let c = self.cells[j * N + i]; let q = self.quad(i, j);
            if !c.kind.walkable() { if c.kind == Kind::House { floor(k, mat(L_FLAT, 0x17120f, 1.0, 0.0), &q, self.lots[c.lot as usize].lo - 0.9); } continue; }
            let m = self.paving(i, j); let h = Self::slope(c); let grow: [f32; 4] = std::array::from_fn(|s| if !self.walled(i, j, s) { 0.0 } else { let c = self.cell(i as i32 + D4[s].0, j as i32 + D4[s].1); if matches!(c.kind, Kind::Room(_)) { (self.lots[c.lot as usize].storeys[0].off[(s + 2) % 4] - 0.1).min(0.0) } else { -0.55 } }); let big = inset(&q, grow);
            match c.kind {
                Kind::Stairs(d) => {
                    let s = (d + 2) % 4; solids.push(Solid::quad(std::array::from_fn(|n| q[(s + n) % 4]), -30.0, c.y, 1.5, true));
                    let (a, b) = (|t: f32| big[s].lerp(big[(d + 1) % 4], t), |t: f32| big[(s + 1) % 4].lerp(big[d], t));
                    let edge = |t: f32| if t <= 0.0 { (q[s], q[(s + 1) % 4], 0.0) } else { (a(t), b(t), 0.0) }; let _ = edge;
                    let mut t0 = 0.0;
                    for n in 0..=8 { // eight steps, their middles lying on the slope that is actually walked
                        let (t1, y) = (if n == 8 { 1.0 } else { (n as f32 + 0.5) / 8.0 }, c.y + n as f32 * 0.1875);
                        let (a0, b0, a1, b1) = (a(t0), b(t0), a(t1), b(t1)); let up = |p: Vec2| v3(p.x, y, p.y);
                        k.quad4(m, [up(b0), up(a0), up(a1), up(b1)], [b0, a0, a1, b1]);
                        if n < 8 { let r = m.shade(0.8); let w = (a1 - b1).length(); k.quad4(r, [up(b1), up(a1), up(a1) + Vec3::Y * 0.1875, up(b1) + Vec3::Y * 0.1875], [v2(0.0, y), v2(w, y), v2(w, y + 0.1875), v2(0.0, y + 0.1875)]); }
                        t0 = t1;
                    }
                }
                Kind::Street(d) => {
                    let s = (d + 2) % 4; solids.push(Solid::quad(std::array::from_fn(|n| q[(s + n) % 4]), -30.0, c.y, 0.75, true));
                    k.quad4(m, [3, 2, 1, 0].map(|n: usize| v3(big[n].x, h[n], big[n].y)), [3, 2, 1, 0].map(|n: usize| big[n]));
                }
                _ => { if j < QUAY { floor(k, m, &big, c.y); solids.push(Solid::quad(q, -30.0, c.y, 0.0, true)); } }
            }
            // where the ground drops away: a retaining wall, and usually something to stop you walking off it
            for s in 0..4 {
                let n = self.cell(i as i32 + D4[s].0, j as i32 + D4[s].1); let (l, r) = (h[(s + 1) % 4], h[s]);
                let o = match n.kind { Kind::House | Kind::Room(_) => { let y = self.lots[n.lot as usize].roof; if matches!(n.kind, Kind::Room(_)) { continue; } (y, y) } _ => { let e = Self::slope(n); (e[(s + 2) % 4], e[(s + 3) % 4]) } };
                if l <= o.0 + 0.02 && r <= o.1 + 0.02 { continue; }
                if j >= QUAY { continue; }
                let (a, b) = (q[(s + 1) % 4], q[s]); let w = a.distance(b); let low = (o.0.min(l), o.1.min(r));
                k.quad4(CONC.shade(0.82), [v3(a.x, low.0 - 0.3, a.y), v3(b.x, low.1 - 0.3, b.y), v3(b.x, r, b.y), v3(a.x, l, a.y)], [v2(0.0, low.0), v2(w, low.1), v2(w, r), v2(0.0, l)]);
                let drop = (l - o.0).max(r - o.1); if drop < 0.45 || matches!(c.kind, Kind::Room(_)) { continue; }
                let tall = if drop < 1.2 { 0.3 } else if (i * 7 + j * 13 + s * 5) % 10 < 7 { 0.95 } else { 0.22 };
                self.kerb(k, solids, &q, s, h, tall, if (i / 3 + j / 3) % 2 == 0 { BRICK } else { CONC });
            }
        } }
    }
    /// A low wall just inside side `s` of a cell, following the ground.
    fn kerb(&self, k: &mut Kit, solids: &mut Vec<Solid>, q: &Quad, s: usize, h: [f32; 4], tall: f32, m: Mat) {
        let mut ins = [0.0; 4]; ins[s] = 0.16; let inner = inset(q, ins);
        let (a, b, bi, ai) = (q[s], q[(s + 1) % 4], inner[(s + 1) % 4], inner[s]); let (ya, yb) = (h[s], h[(s + 1) % 4]); let w = a.distance(b);
        let p = |v: Vec2, y: f32| v3(v.x, y, v.y);
        k.quad4(m, [p(b, yb), p(a, ya), p(a, ya + tall), p(b, yb + tall)], [v2(0.0, yb), v2(w, ya), v2(w, ya + tall), v2(0.0, yb + tall)]);
        k.quad4(m, [p(ai, ya), p(bi, yb), p(bi, yb + tall), p(ai, ya + tall)], [v2(0.0, ya), v2(w, yb), v2(w, yb + tall), v2(0.0, ya + tall)]);
        k.quad4(SLAB, [p(ai, ya + tall), p(bi, yb + tall), p(b, yb + tall), p(a, ya + tall)], [ai, bi, b, a]);
        k.quad4(m, [p(a, ya), p(ai, ya), p(ai, ya + tall), p(a, ya + tall)], [v2(0.0, ya), v2(0.16, ya), v2(0.16, ya + tall), v2(0.0, ya + tall)]);
        k.quad4(m, [p(bi, yb), p(b, yb), p(b, yb + tall), p(bi, yb + tall)], [v2(0.0, yb), v2(0.16, yb), v2(0.16, yb + tall), v2(0.0, yb + tall)]);
        // sloping kerbs lie along the stairs, so their tops slope the other way round the footprint
        if (ya - yb).abs() < 0.01 { solids.push(Solid::quad([a, b, bi, ai], ya.min(yb) - 1.0, ya + tall, 0.0, true)); }
        else { solids.push(Solid::quad([ai, a, b, bi], ya.min(yb) - 1.0, ya + tall, yb - ya, true)); }
    }

    /// Put up one house: every storey, every side, with doors where there is ground in front and windows where there is air.
    fn raise(&self, li: usize, at: &Atlas, rng: &mut Rng, k: &mut Kit, dk: &mut Kit, solids: &mut Vec<Solid>, fronts: &mut Vec<Front>, roofs: &mut Vec<Roof>) {
        let l = &self.lots[li]; let top = l.storeys.len() - 1;
        let _ = (at, &dk);
        let raw = rng.f(); let first = if raw < 0.4 { BRICK } else if raw < 0.55 { RENDER } else { paint(rng.pick(&PL)) }; let rest = if rng.chance(0.5) { first } else if rng.chance(0.65) { BRICK } else { paint(rng.pick(&PL)) };
        let skirt = if raw >= 0.55 && rng.chance(0.4) { Some(paint(rng.pick(&PL)).shade(0.75)) } else { None }; let (bars, want) = (rng.chance(0.6), rng.below(6));
        let mut doors = 0;
        // what you bump into: one block per cell for every run of storeys with the same outline
        let mut n = 0;
        while n <= top {
            let mut m = n; while m < top && l.storeys[m + 1].off == l.storeys[n].off { m += 1; }
            let (y0, y1) = (if n == 0 && l.under.is_none() { -30.0 } else { l.storeys[n].y0 }, l.storeys[m].y1);
            for j in l.j..l.j + l.d { for i in l.i..l.i + l.w { solids.push(Solid::quad(CORNERS.map(|(a, b)| self.lean(l, &l.storeys[n].off, i + a, j + b)), y0, y1, 0.0, true)); } }
            n = m + 1;
        }
        for (n, s) in l.storeys.iter().enumerate() {
            let quads: Vec<Quad> = (0..l.w * l.d).map(|c| { let (i, j) = (l.i + c % l.w, l.j + c / l.w); CORNERS.map(|(a, b)| self.lean(l, &s.off, i + a, j + b)) }).collect();
            let below = if n > 0 { Some(l.storeys[n - 1]) } else { None };
            if (n == 0 && l.under.is_some()) || below.is_some_and(|b| (0..4).any(|e| s.off[e] > b.off[e] + 0.01)) { for q in &quads { ceiling(k, CONC.shade(0.9), q, s.y0); } }
            let above = l.storeys.get(n + 1);
            if above.map_or(true, |a| (0..4).any(|e| a.off[e] < s.off[e] - 0.01)) {
                let m = if n == top && rng.chance(0.16) { CORR.shade(0.9) } else { SLAB.shade(rng.r(0.78, 1.0)) }; for q in &quads { floor(k, m, q, s.y1); }
                roofs.push(Roof { lot: li, y: s.y1, cells: quads.clone(), top: n == top, edge: std::array::from_fn(|e| Self::edges(l, e).iter().any(|c| self.air(c.0, c.1, e)[0].0 < s.y1 - 1.0)) });
            }
            let wall_m = if n == 0 { first } else { rest };
            for side in 0..4 {
                let mut run = 0.0;
                let edge = Self::edges(l, side); let last = edge.len() - 1;
                // where the ground takes a step from one stretch of wall to the next, the damp on them meets halfway
                let damp = |e: usize, g: f32, right: bool| {
                    let next = edge.get(e).map_or(vec![], |c| self.air(c.0, c.1, side)); let near = next.iter().map(|a| if right { a.0 } else { a.1 }).filter(|h| (h - g).abs() < 1.6);
                    near.min_by(|a, b| (a - g).abs().total_cmp(&(b - g).abs())).map_or(g, |h| (g + h) * 0.5)
                };
                for (e, &(i, j, a, b)) in edge.iter().enumerate() {
                    let (a, b) = (self.lean(l, &s.off, a.0, a.1), self.lean(l, &s.off, b.0, b.1)); let (len, xf) = along(a, b, run); let (x0, x1) = (run, run + len); run += len;
                    let pillar = if wall_m.layer == L_BRICK { (e % 2 == 0, e == last) } else { (false, false) };
                    let old = k.push(xf); let mut seen: Vec<(f32, f32)> = Vec::new();
                    for (gl, gr, end) in self.air(i, j, side) {
                        let (lo, hi) = (gl.min(gr), gl.max(gr));
                        // a storey too low to stand in belongs to the one above it
                        let stub = |s: &Storey| hi > s.y0 - 0.01 && hi < s.y1 && s.y1.min(end) - hi < 2.2;
                        if above.is_some_and(|a| a.off == s.off) && stub(s) && end > s.y1 { seen.push((s.y0, s.y1)); continue; }
                        let y0 = if below.is_some_and(|b| b.off == s.off && stub(&b) && end > b.y1) { lo } else { lo.max(s.y0) }; let y1 = s.y1.min(end);
                        if y1 - y0 < 0.02 { continue; }
                        seen.push((y0, y1));
                        let out = self.cell(i as i32 + D4[side].0, j as i32 + D4[side].1); let walk = out.kind.walkable() && !matches!(out.kind, Kind::Room(_)) && gl.min(gr) < out.y + 0.1;
                        let street = walk && end - lo > 2.0 && lo < l.roof - 0.5 && y0 <= lo + 0.01;
                        let mut ops: Vec<Opening> = Vec::new(); let mid = (x0 + x1) * 0.5;
                        let sill = if y0 <= hi { hi } else { y0 }; let room = y1 - sill;
                        let flat = gl == gr; let busy = street && flat && room > 2.5 && self.busy(i as i32 + D4[side].0, j as i32 + D4[side].1);
                        if busy && rng.chance(0.62) { doors += 1; let w = rng.r(2.0, 2.5).min(len - 0.5); ops.push(Opening { x0: mid - w / 2.0, x1: mid + w / 2.0, y0: gl, y1: gl + rng.r(2.2, 2.4), kind: Op::Shop }); }
                        else if street && room > 2.15 { let go = if doors == 0 { rng.chance(0.75) } else { rng.chance(0.22) };
                            if go { doors += 1; let x = mid + rng.sign() * (len * 0.5 - 0.75) * 0.8; let g = if flat { gl } else { let t = ((x + if gr > gl { 0.45 } else { -0.45 }) - x0) / len; gl + (gr - gl) * ((t * 8.0).round() / 8.0).clamp(0.0, 1.0) };
                                ops.push(Opening { x0: x - 0.42, x1: x + 0.42, y0: g, y1: (g + rng.r(1.95, 2.05)).min(y1 - 0.1), kind: Op::Door });
                                if rng.chance(0.55) { let w = mid - (x - mid) * 0.8; ops.push(Opening { x0: w - 0.45, x1: w + 0.45, y0: hi + 1.0, y1: hi + 1.9, kind: Op::Window }); }
                            } else if rng.chance(0.6) { let (w, h) = (rng.r(0.8, 1.3), rng.r(0.8, 1.1)); let x = mid + rng.r(-0.4, 0.4); ops.push(Opening { x0: x - w / 2.0, x1: x + w / 2.0, y0: hi + 1.05, y1: (hi + 1.05 + h).min(y1 - 0.2), kind: Op::Window }); }
                        } else if room > 2.15 && rng.chance(0.72) {
                            let (w, h) = (if want < 2 { 0.75 } else if want < 4 { 1.0 } else { 1.3 }, if want % 2 == 0 { 1.15 } else { 0.95 }); let x = mid + rng.r(-0.35, 0.35);
                            ops.push(Opening { x0: x - w / 2.0, x1: x + w / 2.0, y0: sill + 0.95, y1: sill + 0.95 + h, kind: Op::Window });
                        }
                        let near = street || self.near(i, j);
                        wall(k, rng, wall_m, if street && n <= 1 { skirt.map(|m| (m, hi + 0.95)) } else { None }, x0, x1, y0 - if y0 <= lo { 0.25 } else { 0.0 }, y1, &ops, bars && near, near, Stand { ground: (damp(e.wrapping_sub(1), gl, false), damp(e + 1, gr, true)), roof: n == top && y1 >= s.y1, house: li as u32, pillar });
                        fronts.push(Front { xf, x0, x1, y0: y0.max(lo), y1, g0: gl, g1: gr, cell: (i as i32 + D4[side].0, j as i32 + D4[side].1), open: walk, street, side, lot: li, storey: n, top: n == top, busy: ops.iter().map(|o| { let s = 0.12 + flaps(li as u32, o); [o.x0 - s, o.x1 + s, o.y0 - 0.1, o.y1 + 0.12] }).collect(), doors: ops.iter().filter(|o| matches!(o.kind, Op::Door | Op::Shop)).copied().collect() });
                    }
                    // the parts nobody should ever see, closed off all the same
                    seen.sort_by(|a, b| a.0.total_cmp(&b.0)); let mut y = s.y0;
                    for &(a, b) in &seen { if a > y + 0.02 { k.rect_xy(wall_m, x0, x1, y, a, 0.0); } y = y.max(b); }
                    if y < s.y1 - 0.02 { k.rect_xy(wall_m, x0, x1, y, s.y1, 0.0); }
                    let lowest = self.air(i, j, side).iter().fold(FAR, |m, a| m.min(a.0.max(a.1)));
                    if s.y1 > lowest + if n == top { 0.3 } else { 2.35 } { ledge(k, SLAB, x0, x1, s.y1 - 0.17, s.y1, if n == top { 0.09 } else { 0.045 }); }
                    k.pop(old);
                }
            }
        }
    }
    /// The streets with shops on them: round the square, up from the quay, and along the waterfront.
    pub fn busy(&self, i: i32, j: i32) -> bool { let c = self.cell(i, j); c.kind == Kind::Open && j >= 0 && (j as usize >= QUAY && j as usize <= QUAY || (24..=36).contains(&i) && (24..=39).contains(&j) || (35..=50).contains(&i) && (36..=50).contains(&j) && c.y <= 12.0) }
    /// Close enough to somewhere you can stand to deserve window frames?
    fn near(&self, i: usize, j: usize) -> bool { (-2i32..=2).any(|b| (-2i32..=2).any(|a| self.cell(i as i32 + a, j as i32 + b).kind.walkable())) }

    /// The ground floor of a house you can run through: walls with doors to every alley on its level, windows to the others.
    fn hollow(&self, r: u8, k: &mut Kit, solids: &mut Vec<Solid>, lamps: &mut Vec<Lamp>) {
        let Some(l) = self.lots.iter().find(|l| self.cells[l.j * N + l.i].kind == Kind::Room(r)) else { return };
        let c = self.centre(l.i + l.w / 2, l.j + l.d / 2); let m = if l.w * l.d == 1 { c } else { (self.p(l.i, l.j) + self.p(l.i + l.w, l.j + l.d)) * 0.5 }; lamps.push(Lamp { pos: v3(m.x, l.storeys[0].y0 - 0.35, m.y), color: Lamp::WARM * 0.5, day: true });
        let mut rng = Rng(l.seed ^ 77); let y = self.cells[l.j * N + l.i].y; let off = l.storeys[0].off; let (out, inn) = (paint(rng.pick(&PL)), paint(rng.pick(&[0xf0e6d2, 0xbfe3df, 0xf6d5c0, 0xcfe8b8])));
        for side in 0..4 {
            let mut run = 0.0; let e = Self::edges(l, side); let mut door = false; let start = rng.below(e.len());
            let open: Vec<bool> = e.iter().map(|c| { let n = self.cell(c.0 as i32 + D4[side].0, c.1 as i32 + D4[side].1); matches!(n.kind, Kind::Open | Kind::Under) && n.y == y }).collect();
            let first = (0..e.len()).map(|n| (n + start) % e.len()).find(|&n| open[n]);
            for (n, (i, j, a, b)) in e.into_iter().enumerate() {
                let (a, b) = (self.lean(l, &off, a.0, a.1), self.lean(l, &off, b.0, b.1)); let (len, xf) = along(a, b, run); let (x0, x1) = (run, run + len); run += len;
                let g = self.air(i, j, side)[0]; let outside = g.0.max(g.1) < y + ROOM_H - 0.5; let mid = (x0 + x1) * 0.5; let mut holes = Vec::new();
                if Some(n) == first && !door { door = true; holes.push(Opening { x0: mid - 0.75, x1: mid + 0.75, y0: y, y1: y + 2.2, kind: Op::Hole }); }
                else if outside && g.0.max(g.1) < y + 0.5 { holes.push(Opening { x0: mid - 0.8, x1: mid + 0.8, y0: y + 1.0, y1: y + 2.05, kind: Op::Hole }); }
                let old = k.push(xf);
                if outside { wall(k, &mut rng, out, None, x0, x1, g.0.min(g.1).min(y) - 0.25, y + ROOM_H, &holes, false, true, Stand { ground: (g.0, g.1), ..Default::default() }); }
                k.pop(old);
                // the same wall from inside, and the solid pieces round its holes
                let t = 0.2; let (_, back) = along(b, a, 0.0); let old = k.push(back * Mat4::from_translation(v3(0.0, 0.0, t)));
                let flip: Vec<Opening> = holes.iter().map(|o| Opening { x0: x1 - o.x1, x1: x1 - o.x0, kind: Op::Gap, ..*o }).collect();
                wall(k, &mut rng, inn, None, -0.04, len + 0.04, y, y + ROOM_H, &flip, false, true, Stand { ground: (y, y), ..Default::default() }); k.pop(old);
                let d = (b - a) / len; let inw = v2(d.y, -d.x) * t; let at = |x: f32| a + d * (x - x0);
                let mut part = |xa: f32, xb: f32, ya: f32, yb: f32| { if xb - xa > 0.01 && yb - ya > 0.01 { let (p, q) = (at(xa), at(xb)); solids.push(Solid::quad([q, p, p + inw, q + inw], ya, yb, 0.0, true)); } };
                let mut x = x0; for o in &holes { part(x, o.x0, y - 1.0, y + ROOM_H); part(o.x0, o.x1, y - 1.0, o.y0); part(o.x0, o.x1, o.y1, y + ROOM_H); x = o.x1; } part(x, x1, y - 1.0, y + ROOM_H);
            }
        }
    }
}
