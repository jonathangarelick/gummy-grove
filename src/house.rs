//! Building blocks: materials, walls with real openings, windows, doors, shops, balconies, and what people keep on their roofs.
use crate::mesh::{mat, Kit, Mat};
use crate::tex::*;
use crate::world::Rng;
use glam::{Mat4, Vec2, Vec3};

// ───────────────────────── materials ─────────────────────────
pub const SLAB: Mat = mat(L_SLAB, 0xcdc8be, 0.0, 0.0);
pub const CONC: Mat = mat(L_CONC, 0xdcd8d0, 0.0, 0.0);
pub const BRICK: Mat = mat(L_BRICK, 0xffffff, 0.0, 0.0);
/// Cement render nobody has painted yet.
pub const RENDER: Mat = mat(L_RENDER, 0xf2eee6, 0.0, 0.0);
pub const CORR: Mat = mat(L_CORR, 0xffffff, 0.0, 0.5);
pub const CRATE: Mat = mat(L_WOOD, 0xd9b27a, 0.0, 0.0);
pub const WOODP: Mat = mat(L_WOOD, 0x9a7048, 0.0, 0.0);
pub const SAND: Mat = mat(L_SAND, 0xffffff, 0.0, 0.0).tile(0.4);
pub const RUST: Mat = mat(L_RUST, 0xffffff, 0.0, 0.4);
pub const GREY: Mat = mat(L_METAL, 0x8a8d92, 0.5, 0.6);
pub const BLUE: Mat = mat(L_FLAT, 0x1f5fbf, 0.42, 0.0);
pub const POLE: Mat = mat(L_CONC, 0x9a958c, 0.0, 0.0);
pub const WIRE: Mat = mat(L_FLAT, 0x0e0e0e, 0.7, 0.0);
pub const TIRE: Mat = mat(L_FLAT, 0x141414, 0.9, 0.0);
pub const GLASS: Mat = mat(L_FLAT, 0x10161e, 0.05, 0.0);
pub const FRAME: Mat = mat(L_FLAT, 0xd4d0c6, 0.55, 0.0);
pub const BARS: Mat = mat(L_METAL, 0x45484d, 0.5, 0.8);
pub const LAMP: Mat = mat(L_FLAT, 0xfff0d0, 0.4, 0.0).night(1.0);
pub const GROUND: Mat = mat(L_GROUND, 0xffffff, 0.0, 0.0).tile(1.0 / 6.0);
pub const GRASS: Mat = mat(L_GRASS, 0xffffff, 0.0, 0.0).tile(0.04);
/// Glazed wall tiles, to be tinted.
pub const TILES: Mat = mat(L_TILES, 0xffffff, 0.0, 0.0);
/// Portuguese pavement: waves of black and white stones.
pub const MOSAIC: Mat = mat(L_MOSAIC, 0xffffff, 0.0, 0.0);
/// Leaves, to be tinted.
pub const LEAF: Mat = mat(L_LEAF, 0x5f8a3c, 0.0, 0.0).tile(1.0);
pub const BARK: Mat = mat(L_BARK, 0x8a7762, 0.0, 0.0);
pub const PVC: Mat = mat(L_FLAT, 0xcfcabd, 0.45, 0.0);
/// Sweets left in the sun: mint, custard, guava, bubble gum, cream, violet, caramel.
pub const PL: [u32; 12] = [0x6fa8a0, 0xdcb873, 0xc98a78, 0x7fa3bd, 0xa9c8b0, 0xb9775a, 0xe3d9c4, 0xa99bb8, 0xd9a3ae, 0x9cb083, 0xe8cf92, 0x8fbcc2];
pub const DOORS: [u32; 5] = [0x3d6f9c, 0x4d7a52, 0x8a4a32, 0x6b6f76, 0xd8d2c4];
pub const CARS: [u32; 6] = [0xd8d2c4, 0x9c2b22, 0x2d5c8a, 0xc9b06a, 0x3a3d40, 0x5a2a16];
pub fn cloth(hex: u32) -> Mat { mat(L_FABRIC, hex, 0.0, 0.0) }
pub fn paint(hex: u32) -> Mat { mat(L_PLASTER, hex, 0.0, 0.0) }
pub fn v3(x: f32, y: f32, z: f32) -> Vec3 { Vec3::new(x, y, z) }
pub fn v2(x: f32, z: f32) -> Vec2 { Vec2::new(x, z) }

// ───────────────────────── footprints ─────────────────────────
/// A four-sided footprint on the ground, corners in the order north-west, north-east, south-east, south-west. Side `k` runs from corner `k` to the next.
pub type Quad = [Vec2; 4];
/// Each side moved inward by `ins[k]` metres (outward if negative).
pub fn inset(q: &Quad, ins: [f32; 4]) -> Quad {
    let line = |k: usize| { let (a, b) = (q[k], q[(k + 1) % 4]); let d = (b - a).normalize_or_zero(); (a + v2(-d.y, d.x) * ins[k], d) };
    std::array::from_fn(|k| { let ((a, da), (b, db)) = (line((k + 3) % 4), line(k)); let den = da.perp_dot(db); if den.abs() < 1e-4 { return b; } a + da * ((b - a).perp_dot(db) / den) })
}
pub fn middle(q: &Quad) -> Vec2 { (q[0] + q[1] + q[2] + q[3]) * 0.25 }
/// Side `k` as a wall frame: its length, and a transform whose X runs along the wall, Y up, Z out into the open.
pub fn side(q: &Quad, k: usize) -> (f32, Mat4) { frame(q[(k + 1) % 4], q[k]) }
pub fn frame(a: Vec2, b: Vec2) -> (f32, Mat4) {
    let (d, m) = (b - a, (a + b) * 0.5); let l = d.length().max(1e-4); let d = d / l;
    (l, Mat4::from_cols(v3(d.x, 0.0, d.y).extend(0.0), Vec3::Y.extend(0.0), v3(-d.y, 0.0, d.x).extend(0.0), v3(m.x, 0.0, m.y).extend(1.0)))
}
/// Side of a wall running from `a` (left, seen from outside) to `b`, with X starting at `s0` so that bricks carry on round the corner.
pub fn along(a: Vec2, b: Vec2, s0: f32) -> (f32, Mat4) {
    let l = a.distance(b).max(1e-4); let d = (b - a) / l; let o = a - d * s0;
    (l, Mat4::from_cols(v3(d.x, 0.0, d.y).extend(0.0), Vec3::Y.extend(0.0), v3(-d.y, 0.0, d.x).extend(0.0), v3(o.x, 0.0, o.y).extend(1.0)))
}
/// Flat floor, seen from above, with the texture lying still in the world.
pub fn floor(k: &mut Kit, m: Mat, q: &Quad, y: f32) { k.quad4(m, [3, 2, 1, 0].map(|c: usize| v3(q[c].x, y, q[c].y)), [3, 2, 1, 0].map(|c: usize| q[c])); }
pub fn ceiling(k: &mut Kit, m: Mat, q: &Quad, y: f32) { k.quad4(m, [0, 1, 2, 3].map(|c: usize| v3(q[c].x, y, q[c].y)), q.map(|c| c)); }
/// A solid with the given footprint.
pub fn prism(k: &mut Kit, m: Mat, q: &Quad, y0: f32, y1: f32, under: bool) {
    for s in 0..4 { let (l, f) = side(q, s); let old = k.push(f); k.rect_xy(m, -l / 2.0, l / 2.0, y0, y1, 0.0); k.pop(old); }
    floor(k, m, q, y1); if under { ceiling(k, m, q, y0); }
}

/// A ring sector of flat ground with world-space UVs. Angles are measured from +Z.
pub fn fan(k: &mut Kit, mt: Mat, r0: f32, r1: f32, a0: f32, a1: f32, seg: u32, y: f32) {
    for i in 0..seg {
        let (ta, tb) = (a0 + (a1 - a0) * i as f32 / seg as f32, a0 + (a1 - a0) * (i + 1) as f32 / seg as f32);
        let p = |a: f32, r: f32| v3(a.sin() * r, y, a.cos() * r);
        let pts = [p(ta, r0), p(ta, r1), p(tb, r1), p(tb, r0)];
        k.quad4(mt, pts, pts.map(|q| Vec2::new(q.x, q.z)));
    }
}
/// A band standing proud of a wall: the edge of a floor slab, a cornice, a sill.
pub fn ledge(k: &mut Kit, m: Mat, x0: f32, x1: f32, y0: f32, y1: f32, out: f32) {
    k.rect_xy(m, x0 - out, x1 + out, y0, y1, out);
    k.quad(m, v3(x0 - out, y1, out), v3(x1 + out, y1, out), v3(x1 + out, y1, 0.0), v3(x0 - out, y1, 0.0));
    k.quad(m, v3(x0 - out, y0, 0.0), v3(x1 + out, y0, 0.0), v3(x1 + out, y0, out), v3(x0 - out, y0, out));
}

pub fn decal(dk: &mut Kit, r: Rect, cx: f32, cy: f32, z: f32, w: f32, h: f32, tint: u32, alpha: f32, rot: f32, rough: f32) {
    let m = Mat { layer: 0, color: [(tint >> 16) as u8, (tint >> 8) as u8, tint as u8, (alpha * 255.0) as u8], rough: (rough * 255.0) as u8, metal: 0, emissive: 0, tile: 1.0 };
    let (c, s) = (rot.cos(), rot.sin());
    let p = |x: f32, y: f32| v3(cx + x * c - y * s, cy + x * s + y * c, z);
    dk.quad4(m, [p(-w / 2.0, -h / 2.0), p(w / 2.0, -h / 2.0), p(w / 2.0, h / 2.0), p(-w / 2.0, h / 2.0)], [Vec2::new(r.u0, r.v1), Vec2::new(r.u1, r.v1), Vec2::new(r.u1, r.v0), Vec2::new(r.u0, r.v0)]);
}

// ───────────────────────── walls ─────────────────────────
#[derive(Clone, Copy, PartialEq)]
pub enum Op { Window, Door, Shop, Hole, Gap }
#[derive(Clone, Copy)]
pub struct Opening { pub x0: f32, pub x1: f32, pub y0: f32, pub y1: f32, pub kind: Op }
/// How a wall stands: the ground at its left and right end if it reaches down that far, and whether the roof is right on top of it.
#[derive(Clone, Copy)]
pub struct Stand { pub ground: Option<(f32, f32)>, pub roof: bool }
/// A wall in the local XY plane facing +Z with openings cut into it: recessed, framed, glazed, barred. Far from any street the frames are left out.
pub fn wall(k: &mut Kit, rng: &mut Rng, mt: Mat, band: Option<(Mat, f32)>, x0: f32, x1: f32, y0: f32, y1: f32, ops: &[Opening], bars: bool, near: bool) { wall_on(k, rng, mt, band, x0, x1, y0, y1, ops, bars, near, Stand { ground: Some((y0, y0)), roof: true }) }
pub fn wall_on(k: &mut Kit, rng: &mut Rng, mt: Mat, band: Option<(Mat, f32)>, x0: f32, x1: f32, y0: f32, y1: f32, ops: &[Opening], bars: bool, near: bool, st: Stand) {
    let head = if st.roof { 0.96 } else { 0.74 };
    let up = |x: f32, y: f32| match st.ground { Some((a, b)) => { let g = a + (b - a) * ((x - x0) / (x1 - x0)).clamp(0.0, 1.0); (y - g) / (y1 - g).max(0.6) * head } None => 0.3 + (y - y0) / (y1 - y0) * (head - 0.3) };
    let (mut xs, mut ys) = (vec![x0, x1], vec![y0, y1]);
    for o in ops { xs.push(o.x0); xs.push(o.x1); ys.push(o.y0); ys.push(o.y1); }
    if let Some((_, by)) = band { if by > y0 && by < y1 { ys.push(by); } }
    xs.sort_by(|a, b| a.total_cmp(b)); ys.sort_by(|a, b| a.total_cmp(b));
    for xi in 0..xs.len() - 1 { for yi in 0..ys.len() - 1 {
        let (xa, xb, ya, yb) = (xs[xi], xs[xi + 1], ys[yi], ys[yi + 1]);
        if xb - xa < 1e-4 || yb - ya < 1e-4 || xa < x0 - 1e-4 || xb > x1 + 1e-4 || ya < y0 - 1e-4 || yb > y1 + 1e-4 { continue; }
        let (cx, cy) = ((xa + xb) * 0.5, (ya + yb) * 0.5);
        if ops.iter().any(|o| cx > o.x0 && cx < o.x1 && cy > o.y0 && cy < o.y1) { continue; }
        let m = match band { Some((b, by)) if cy < by => b, _ => mt };
        let at = [(xa, ya), (xb, ya), (xb, yb), (xa, yb)]; k.quad4c(m, at.map(|(x, y)| v3(x, y, 0.0)), at.map(|(x, y)| v2(x, y)), at.map(|(x, y)| m.up(up(x, y)).color));
    } }
    let jamb = mt.shade(0.78);
    for o in ops {
        if o.kind == Op::Gap { continue; }
        let dp = match o.kind { Op::Window => 0.17, Op::Door => 0.11, Op::Shop => 0.14, _ => 0.2 };
        k.quad(jamb, v3(o.x0, o.y0, 0.0), v3(o.x0, o.y0, -dp), v3(o.x0, o.y1, -dp), v3(o.x0, o.y1, 0.0));
        k.quad(jamb, v3(o.x1, o.y0, -dp), v3(o.x1, o.y0, 0.0), v3(o.x1, o.y1, 0.0), v3(o.x1, o.y1, -dp));
        k.quad(jamb, v3(o.x0, o.y0, 0.0), v3(o.x1, o.y0, 0.0), v3(o.x1, o.y0, -dp), v3(o.x0, o.y0, -dp));
        k.quad(jamb, v3(o.x0, o.y1, -dp), v3(o.x1, o.y1, -dp), v3(o.x1, o.y1, 0.0), v3(o.x0, o.y1, 0.0));
        let (w, h, cx) = (o.x1 - o.x0, o.y1 - o.y0, (o.x0 + o.x1) * 0.5);
        match o.kind {
            Op::Hole | Op::Gap => {}
            Op::Window => {
                let lit = if rng.chance(0.5) { rng.r(0.5, 1.0) } else { 0.0 };
                k.rect_xy(GLASS.night(lit), o.x0, o.x1, o.y0, o.y1, -dp);
                if !near { continue; }
                let fz = -dp + 0.045; let mut bar = |a: f32, b: f32, c: f32, d: f32| k.rect_xy(FRAME, a, b, c, d, fz);
                bar(o.x0, o.x1, o.y0, o.y0 + 0.055); bar(o.x0, o.x1, o.y1 - 0.055, o.y1); bar(o.x0, o.x0 + 0.055, o.y0 + 0.055, o.y1 - 0.055); bar(o.x1 - 0.055, o.x1, o.y0 + 0.055, o.y1 - 0.055); bar(cx - 0.025, cx + 0.025, o.y0 + 0.055, o.y1 - 0.055);
                if rng.chance(0.5) { let c = rng.pick(&PL); k.rect_xy(cloth(c), o.x0 + 0.05, o.x0 + w * rng.r(0.3, 0.5), o.y0 + 0.05, o.y1 - 0.05, -dp + 0.012); }
                if bars { let n = (w / 0.17) as i32; for b in 1..n { let x = o.x0 + w * b as f32 / n as f32; k.rect_xy(BARS, x - 0.011, x + 0.011, o.y0, o.y1, -0.05); } for t in [0.12, 0.5, 0.88] { k.rect_xy(BARS, o.x0, o.x1, o.y0 + h * t - 0.011, o.y0 + h * t + 0.011, -0.045); } }
                ledge(k, SLAB, o.x0 - 0.05, o.x1 + 0.05, o.y0 - 0.06, o.y0, 0.08);
            }
            Op::Door => {
                let m = Mat { tile: 1.0, ..mat(L_DOOR, rng.pick(&DOORS), 0.0, 0.0) };
                k.quad4(m, [v3(o.x0, o.y0, -dp), v3(o.x1, o.y0, -dp), v3(o.x1, o.y1, -dp), v3(o.x0, o.y1, -dp)], [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)]);
                k.bx(SLAB, w + 0.3, 0.14, 0.34, cx, o.y0 + 0.07 - 0.14, 0.12);
            }
            Op::Shop => {
                if rng.chance(0.6) { k.rect_xy(mat(L_SHUTTER, rng.pick(&[0x9aa0a6, 0x6f8fae, 0xb8a06a]), 0.0, 0.6), o.x0, o.x1, o.y0, o.y1, -dp); }
                else { k.rect_xy(mat(L_FLAT, 0x0a0a0c, 0.9, 0.0).night(0.35), o.x0, o.x1, o.y0, o.y1, -0.9); k.bx(WOODP, w * 0.8, 0.9, 0.4, cx, o.y0 + 0.45, -0.3); }
            }
        }
    }
}

// ───────────────────────── things on walls and roofs ─────────────────────────
pub fn tank(k: &mut Kit, x: f32, y: f32, z: f32, r: f32, h: f32) {
    k.cyl(BLUE, r, r, v3(x, y, z), v3(x, y + h, z), 18, true);
    for t in [0.3, 0.62] { k.cyl(BLUE, r * 1.04, r * 1.04, v3(x, y + h * t, z), v3(x, y + h * t + 0.06, z), 18, true); }
    k.ellipsoid(BLUE, v3(r * 0.98, r * 0.22, r * 0.98), v3(x, y + h, z), 16, false).cyl(BLUE, r * 0.25, r * 0.25, v3(x, y + h, z), v3(x, y + h + r * 0.32, z), 10, true);
}
/// Rebar left standing at the corners for the floor that will be built one day.
pub fn rebar(k: &mut Kit, rng: &mut Rng, q: &Quad, y: f32) {
    for c in inset(q, [0.25; 4]) {
        for _ in 0..3 { let (dx, dz) = (rng.r(-0.1, 0.1), rng.r(-0.1, 0.1)); k.cyl(RUST, 0.014, 0.014, v3(c.x + dx, y - 0.1, c.y + dz), v3(c.x + dx * 1.6, y + rng.r(0.4, 1.0), c.y + dz * 1.6), 4, false); }
    }
}
pub fn dish(k: &mut Kit, x: f32, y: f32, z: f32) { k.cyl(GREY, 0.03, 0.03, v3(x, y, z), v3(x, y + 0.7, z), 6, false).ellipsoid(GREY, v3(0.42, 0.42, 0.1), v3(x, y + 0.85, z + 0.1), 12, false); }
/// A washing line with the week's laundry on it.
pub fn laundry(k: &mut Kit, rng: &mut Rng, a: Vec3, b: Vec3, posts: bool) {
    if posts { for p in [a, b] { k.cyl(GREY, 0.025, 0.025, p - Vec3::Y * 1.7, p, 5, false); } }
    k.cyl(WIRE, 0.008, 0.008, a, b, 4, false);
    let (l, d) = ((b - a).length(), (b - a).normalize_or_zero()); let mut t = 0.4;
    while t < l - 0.5 {
        let (w, h, c) = (rng.r(0.35, 0.6), rng.r(0.5, 0.85), rng.pick(&PL)); let (p, q) = (a + d * (t - w / 2.0), a + d * (t + w / 2.0));
        k.quad(cloth(c), p - Vec3::Y * h, q - Vec3::Y * h, q, p); t += w * 0.5 + rng.r(0.35, 0.6);
    }
}
/// A light on a bracket, sticking out of the wall in the wall's own frame.
pub fn wall_lamp(k: &mut Kit, x: f32, y: f32) -> Vec3 { k.cyl(GREY, 0.02, 0.02, v3(x, y, 0.0), v3(x, y + 0.12, 0.5), 5, false).bx(LAMP, 0.26, 0.09, 0.2, x, y + 0.08, 0.55); k.base.transform_point3(v3(x, y - 0.1, 0.6)) }
