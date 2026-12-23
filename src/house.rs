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
pub const WOODP: Mat = mat(L_WOOD, 0xc8ab8c, 0.0, 0.0);
pub const SAND: Mat = mat(L_SAND, 0xf4e4c6, 0.0, 0.0).tile(0.4);
pub const RUST: Mat = mat(L_RUST, 0xffffff, 0.0, 0.4);
pub const GREY: Mat = mat(L_METAL, 0x8a8d92, 0.5, 0.6);
pub const BLUE: Mat = mat(L_FLAT, 0x1f5fbf, 0.42, 0.0);
pub const POLE: Mat = mat(L_CONC, 0x9a958c, 0.0, 0.0);
pub const WIRE: Mat = mat(L_FLAT, 0x0e0e0e, 0.7, 0.0);
pub const TIRE: Mat = mat(L_FLAT, 0x141414, 0.9, 0.0);
pub const GLASS: Mat = mat(L_FLAT, 0x18212a, 0.05, 0.0);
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
/// Every lorry load of bricks comes from another kiln.
const CLAY: [u32; 5] = [0xffffff, 0xf4e6de, 0xfff0da, 0xe6dcd8, 0xfae0d2];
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
/// How a wall stands: how high the ground is at its left and right end, whether the roof is right on top of it, which house it belongs to,
/// and whether the concrete frame of the house shows at its left and right end.
#[derive(Clone, Copy, Default)]
pub struct Stand { pub ground: (f32, f32), pub roof: bool, pub house: u32, pub pillar: (bool, bool) }

/// What people put in a hole to look out of.
#[derive(Clone, Copy, PartialEq)]
enum Pane { Sliding, Shutters, Tilting, Blocks, Bricked, Boarded }
/// Dice for one opening, always the same ones for the same place in the same house.
fn dice(house: u32, o: &Opening) -> Rng { Rng(house.wrapping_mul(0x9e3779b1) ^ ((o.x0 * 64.0) as i32 as u32).wrapping_mul(40503) ^ ((o.y0 * 64.0) as i32 as u32).wrapping_mul(9973)) }
/// A house mostly has one kind of window; the rest is what was left over from somewhere else.
fn pane(house: u32, o: &Opening) -> Pane {
    let mut r = dice(house, o); let mut own = Rng(house.wrapping_mul(77) ^ 0x51de); let f = if r.chance(0.72) { own.f() * 0.86 } else { r.f() };
    if f < 0.44 { Pane::Sliding } else if f < 0.7 { Pane::Shutters } else if f < 0.86 { Pane::Tilting } else if f < 0.9 { Pane::Blocks } else if f < 0.96 { Pane::Bricked } else { Pane::Boarded }
}
/// How far the open leaves of a window lie over the wall on either side of it; nothing else should hang there.
pub fn flaps(house: u32, o: &Opening) -> f32 { if o.kind == Op::Window && pane(house, o) == Pane::Shutters && dice(house ^ 5, o).chance(0.6) { (o.x1 - o.x0) * 0.5 + 0.03 } else { 0.0 } }

/// Flat strips along the inside of a rectangle, `t` wide.
fn rim(k: &mut Kit, m: Mat, x0: f32, x1: f32, y0: f32, y1: f32, t: f32, z: f32) {
    k.rect_xy(m, x0, x1, y0, y0 + t, z); k.rect_xy(m, x0, x1, y1 - t, y1, z); k.rect_xy(m, x0, x0 + t, y0 + t, y1 - t, z); k.rect_xy(m, x1 - t, x1, y0 + t, y1 - t, z);
}
/// A curtain in soft folds.
fn drape(k: &mut Kit, m: Mat, x0: f32, x1: f32, y0: f32, y1: f32, z: f32) {
    let n = ((x1 - x0) / 0.075).clamp(3.0, 8.0) as u32; let p = |i: u32| (x0 + (x1 - x0) * i as f32 / n as f32, z + if i % 2 == 0 { 0.0 } else { 0.022 });
    for i in 0..n { let ((a, za), (b, zb)) = (p(i), p(i + 1)); k.quad(m, v3(a, y0, za), v3(b, y0, zb), v3(b, y1, zb), v3(a, y1, za)); }
}
/// Fill a window: glass or no glass, frames, curtains, bars and the sill.
fn window(k: &mut Kit, rng: &mut Rng, house: u32, o: &Opening, dp: f32, bars: bool, near: bool) {
    let (w, h, cx) = (o.x1 - o.x0, o.y1 - o.y0, (o.x0 + o.x1) * 0.5); let lit = if rng.chance(0.5) { rng.r(0.5, 1.0) } else { 0.0 };
    let (kind, mut r, mut own) = (pane(house, o), dice(house ^ 9, o), Rng(house.wrapping_mul(131) ^ 0x7a)); let (white, tone) = (own.chance(0.6), own.pick(&DOORS));
    if kind == Pane::Bricked { k.rect_xy(BRICK.shade(0.94), o.x0, o.x1, o.y0, o.y1, -0.045); } else { k.rect_xy(GLASS.night(lit), o.x0, o.x1, o.y0, o.y1, -dp); }
    if !near { return; }
    let cloth_ = rng.chance(0.5).then(|| (rng.pick(&PL), rng.r(0.3, 0.5)));
    if let (Some((c, part)), true) = (cloth_, matches!(kind, Pane::Sliding | Pane::Shutters)) {
        let m = cloth(c).night(lit * 0.45); drape(k, m, o.x0 + 0.03, o.x0 + w * part, o.y0 + 0.05, o.y1 - 0.04, -dp + 0.012);
        if r.chance(0.5) { drape(k, m, o.x1 - w * part * 0.8, o.x1 - 0.03, o.y0 + 0.05, o.y1 - 0.04, -dp + 0.012); }
    }
    match kind {
        Pane::Sliding => {
            // two aluminium sashes in a frame, one perhaps pushed half across the other
            let (alu, t) = (if white { FRAME } else { mat(L_METAL, 0x9a9c9e, 0.45, 0.5) }, 0.034); let shove = if r.chance(0.45) { r.r(0.2, 0.9) * (w * 0.5 - 0.1) } else { 0.0 };
            rim(k, alu, o.x0, o.x1, o.y0, o.y1, t + 0.012, -dp + 0.085);
            rim(k, alu.shade(0.94), o.x0 + t, cx + t * 0.5, o.y0 + t, o.y1 - t, t, -dp + 0.062); rim(k, alu.shade(0.88), cx - t * 0.5 - shove, o.x1 - t - shove, o.y0 + t, o.y1 - t, t, -dp + 0.04);
        }
        Pane::Shutters => {
            // two louvred leaves on hinges: folded right back over the wall, or shut against the heat
            let (open, m) = (flaps(house, o) > 0.0, mat(L_SHUTTER, tone, 0.6, 0.0).tile(0.9)); rim(k, m.shade(0.85), o.x0, o.x1, o.y0, o.y1, 0.05, -dp + 0.05);
            for (hinge, dir, stuck) in [(o.x0, 1.0f32, false), (o.x1, -1.0, r.chance(0.2))] {
                let a = if !open || stuck { 0.0 } else { r.r(2.95, 3.08) }; let l = w * 0.5 - 0.008;
                let old = k.push(Mat4::from_translation(v3(hinge, 0.0, if a > 0.0 { 0.028 } else { -0.03 })) * Mat4::from_rotation_y(-dir * a));
                let ((xa, xb), (ya, yb), z, wood) = (if dir > 0.0 { (0.0, l) } else { (-l, 0.0) }, (o.y0 + 0.01, o.y1 - 0.01), if a > 0.0 { -0.016 } else { 0.016 }, mat(L_FLAT, tone, 0.6, 0.0).shade(0.92));
                k.rect_xy(m, xa, xb, ya, yb, z); rim(k, wood, xa, xb, ya, yb, 0.055, z * 1.25);
                if a > 0.0 {
                    for y in [ya, yb] { k.quad(wood.shade(0.9), v3(xa, y, -z), v3(xb, y, -z), v3(xb, y, z * 1.25), v3(xa, y, z * 1.25)); } let x = dir * l;
                    k.quad(wood.shade(0.9), v3(x, ya, -z), v3(x, ya, z * 1.25), v3(x, yb, z * 1.25), v3(x, yb, -z));
                }
                k.pop(old);
            }
        }
        Pane::Tilting => {
            // small panes in an iron frame, all worked by one lever
            let iron = mat(L_IRON, if white { 0xc9c6bc } else { tone }, 0.0, 0.0); let rows = (h / 0.27).round().max(2.0); let out = if r.chance(0.6) { r.r(0.025, 0.055) } else { 0.0 };
            let glass = mat(L_FLAT, 0x93a5a6, 0.16, 0.0).night(lit * 0.7);
            rim(k, iron, o.x0, o.x1, o.y0, o.y1, 0.04, -dp + 0.07); k.rect_xy(iron, cx - 0.018, cx + 0.018, o.y0, o.y1, -dp + 0.074);
            for n in 0..rows as i32 {
                let (a, b) = (o.y0 + 0.04 + (h - 0.08) * n as f32 / rows, o.y0 + 0.04 + (h - 0.08) * (n + 1) as f32 / rows);
                if n > 0 { k.rect_xy(iron, o.x0 + 0.04, o.x1 - 0.04, a - 0.012, a + 0.012, -dp + 0.072); }
                for (xa, xb) in [(o.x0 + 0.045, cx - 0.02), (cx + 0.02, o.x1 - 0.045)] {
                    k.quad(glass, v3(xa, a + 0.015, -dp + 0.05 + out), v3(xb, a + 0.015, -dp + 0.05 + out), v3(xb, b - 0.015, -dp + 0.05 - out * 0.3), v3(xa, b - 0.015, -dp + 0.05 - out * 0.3));
                }
            }
        }
        Pane::Blocks => {
            // breeze blocks: air, shade, and nobody looks in
            let m = CONC.shade(1.02); let (nx, ny) = ((w / 0.21).round().max(2.0), (h / 0.21).round().max(2.0)); let (sx, sy) = (w / nx, h / ny);
            let strip = |k: &mut Kit, a: Vec3, b: Vec3, side: Vec3| {
                k.quad(m, a - side, b - side, b + side, a + side);
                for s in [-1.0, 1.0] { let (a, b) = (a + side * s, b + side * s); k.quad(m.shade(0.85), a, b, b - Vec3::Z * 0.1, a - Vec3::Z * 0.1); }
            };
            for n in 0..=nx as i32 { let x = o.x0 + n as f32 * sx; strip(k, v3(x, o.y0, -0.03), v3(x, o.y1, -0.03), v3(0.018, 0.0, 0.0)); }
            for n in 0..=ny as i32 { let y = o.y0 + n as f32 * sy; strip(k, v3(o.x0, y, -0.034), v3(o.x1, y, -0.034), v3(0.0, 0.018, 0.0)); }
            for i in 0..(nx * ny) as i32 {
                let (a, b) = (i % nx as i32, i / nx as i32); let s = if (a + b) % 2 == 0 { 0.5 } else { -0.5 }; let c = v3(o.x0 + (a as f32 + 0.5) * sx, o.y0 + (b as f32 + 0.5) * sy, -0.05);
                let (d, e) = (v3(sx * s, sy * 0.5, 0.0), v3(-0.012 * s.signum(), 0.012, 0.0)); k.quad(m.shade(0.95), c - d - e, c + d - e, c + d + e, c - d + e);
            }
        }
        Pane::Bricked => {}
        Pane::Boarded => for n in 0..3 {
            k.bxr(CRATE.shade(r.r(0.6, 0.9)), w + 0.14, r.r(0.14, 0.2), 0.025, cx, o.y0 + h * (0.2 + n as f32 * 0.3) + r.r(-0.03, 0.03), 0.015 + n as f32 * 0.004, 0.0, 0.0, r.r(-0.09, 0.09));
        },
    }
    if bars && matches!(kind, Pane::Sliding | Pane::Tilting) || bars && kind == Pane::Shutters && flaps(house, o) > 0.0 {
        let n = (w / 0.15) as i32; for b in 1..n { let x = o.x0 + w * b as f32 / n as f32; k.rect_xy(BARS, x - 0.009, x + 0.009, o.y0, o.y1, -0.03); }
        for t in [0.12, 0.5, 0.88] { k.rect_xy(BARS, o.x0, o.x1, o.y0 + h * t - 0.012, o.y0 + h * t + 0.012, -0.025); }
    }
    ledge(k, SLAB, o.x0 - 0.05, o.x1 + 0.05, o.y0 - 0.06, o.y0, 0.07);
}
/// A front door, shut: panelled wood, ribbed iron, or an iron one with a barred light at the top.
fn door(k: &mut Kit, rng: &mut Rng, house: u32, o: &Opening, dp: f32) {
    let (c, mut r) = (rng.pick(&DOORS), dice(house ^ 3, o)); let (w, cx) = (o.x1 - o.x0, (o.x0 + o.x1) * 0.5);
    let leaf = |k: &mut Kit, m: Mat, y0: f32, y1: f32, uv: &dyn Fn(f32, f32) -> Vec2| {
        let p = [(o.x0, y0), (o.x1, y0), (o.x1, y1), (o.x0, y1)]; k.quad4(m, p.map(|(x, y)| v3(x, y, -dp)), p.map(|(x, y)| uv(x, y)));
    };
    let frame = match r.below(9) {
        0..=3 => { leaf(k, mat(L_DOOR, c, 0.0, 0.0).tile(1.0), o.y0, o.y1, &|x, y| v2((x - o.x0) / w, (y - o.y0) / (o.y1 - o.y0))); mat(L_FLAT, c, 0.55, 0.0).shade(0.85) }
        4..=5 => {
            leaf(k, mat(L_SHUTTER, c, 0.0, 0.2).shade(1.25), o.y0, o.y1, &|x, y| v2(y, x)); k.rect_xy(mat(L_IRON, c, 0.0, 0.0), o.x0, o.x1, o.y0 + 0.92, o.y0 + 1.04, -dp + 0.012);
            mat(L_IRON, c, 0.0, 0.0).shade(0.85)
        }
        6 => {
            leaf(k, mat(L_WOOD, c, 0.0, 0.0).shade(1.25), o.y0, o.y1, &|x, y| v2(y, x));
            for y in [0.35, 1.65] { k.rect_xy(WOODP, o.x0 + 0.03, o.x1 - 0.03, o.y0 + y - 0.06, o.y0 + y + 0.06, -dp + 0.02); } WOODP
        }
        _ => {
            let (iron, y) = (mat(L_IRON, c, 0.0, 0.0), o.y0 + 1.08); leaf(k, iron, o.y0, y, &v2); leaf(k, mat(L_FLAT, 0x8a9c9d, 0.18, 0.0).night(if r.chance(0.5) { 0.6 } else { 0.0 }), y, o.y1, &v2);
            rim(k, iron.shade(0.9), o.x0 + 0.06, o.x1 - 0.06, o.y0 + 0.12, y - 0.08, 0.045, -dp + 0.014); rim(k, iron, o.x0, o.x1, y, o.y1, 0.07, -dp + 0.02);
            for n in 1..5 { let x = o.x0 + w * n as f32 / 5.0; k.rect_xy(iron.shade(0.8), x - 0.01, x + 0.01, y + 0.07, o.y1 - 0.07, -dp + 0.035); } iron.shade(0.85)
        }
    };
    for (a, b, y0) in [(o.x0, o.x0 + 0.055, o.y0), (o.x1 - 0.055, o.x1, o.y0), (o.x0, o.x1, o.y1 - 0.055)] { k.rect_xy(frame, a, b, y0, o.y1, -dp + 0.05); }
    k.bx(GREY, 0.03, 0.13, 0.05, if r.chance(0.5) { o.x0 + 0.13 } else { o.x1 - 0.13 }, o.y0 + 1.0, -dp + 0.03).bx(SLAB, w + 0.3, 0.14, 0.34, cx, o.y0 - 0.07, 0.12);
}
/// A shop: the shutter down, half up or rolled away, and behind it shelves of sweets in the gloom.
fn shop(k: &mut Kit, rng: &mut Rng, house: u32, o: &Opening, dp: f32) {
    let (blind, mut r) = (rng.chance(0.6).then(|| rng.pick(&[0x9aa0a6, 0x6f8fae, 0xb8a06a])), dice(house ^ 7, o)); let (w, cx) = (o.x1 - o.x0, (o.x0 + o.x1) * 0.5);
    let m = mat(L_SHUTTER, blind.unwrap_or_else(|| r.pick(&[0x7f9a86, 0xa8604e, 0x9aa0a6])), 0.0, 0.3); let low = match blind { None => o.y1 - 0.3, Some(_) if r.chance(0.4) => o.y0 + r.r(1.0, 1.55), _ => o.y0 };
    k.rect_xy(m, o.x0, o.x1, low, o.y1, -dp); k.bx(m.tile(0.1), w, 0.06, 0.05, cx, low + 0.03, -dp + 0.02).bx(mat(L_IRON, 0x8d9092, 0.0, 0.3), w, 0.24, 0.14, cx, o.y1 - 0.12, -dp + 0.08);
    for x in [o.x0 + 0.035, o.x1 - 0.035] { k.bx(BARS, 0.07, o.y1 - o.y0, 0.06, x, (o.y0 + o.y1) * 0.5, -dp + 0.03); }
    if low <= o.y0 { return; }
    let (z, tint) = (-1.05, r.pick(&PL)); let inside = |k: f32| mat(L_FLAT, tint, 0.9, 0.0).shade(k).glow(0.012).night(0.5); let c = |x: f32, y: f32, z: f32| v3(x, y, z);
    k.rect_xy(inside(0.6), o.x0, o.x1, o.y0, o.y1, z); k.quad(SLAB.shade(0.7), c(o.x0, o.y0, -dp), c(o.x1, o.y0, -dp), c(o.x1, o.y0, z), c(o.x0, o.y0, z));
    k.quad(inside(0.5), c(o.x0, o.y1, z), c(o.x1, o.y1, z), c(o.x1, o.y1, -dp), c(o.x0, o.y1, -dp));
    for x in [o.x0, o.x1] { k.quad(inside(0.5), c(x, o.y0, z), c(x, o.y0, -dp), c(x, o.y1, -dp), c(x, o.y1, z)); }
    for s in 0..4 {
        let (y, d) = (o.y0 + 0.55 + s as f32 * 0.42, 0.26); k.rect_xy(WOODP, o.x0, o.x1, y - 0.03, y, z + d); k.quad(WOODP, c(o.x0, y, z + d), c(o.x1, y, z + d), c(o.x1, y, z), c(o.x0, y, z));
        let mut x = o.x0 + 0.1; while x < o.x1 - 0.16 {
            let (gw, gh, f) = (r.r(0.07, 0.15), r.r(0.12, 0.3), z + d - r.r(0.03, 0.08)); let box_ = |hex: u32| mat(L_FLAT, hex, 0.35, 0.0).glow(0.012).night(0.25);
            let (m, label) = (box_(r.pick(&SWEETS)), r.chance(0.6).then(|| box_(r.pick(&SWEETS))));
            for _ in 0..1 + r.below(3) {
                if x > o.x1 - 0.16 { break; }
                k.rect_xy(m, x, x + gw, y, y + gh, f); if let Some(l) = label { k.rect_xy(l, x + 0.012, x + gw - 0.012, y + gh * 0.36, y + gh * 0.7, f + 0.004); }
                k.quad(m.shade(0.7), c(x + gw, y, f), c(x + gw, y, z), c(x + gw, y + gh, z), c(x + gw, y + gh, f)); k.quad(m, c(x, y + gh, f), c(x + gw, y + gh, f), c(x + gw, y + gh, z), c(x, y + gh, z));
                x += gw + 0.015;
            }
            x += r.r(0.03, 0.14);
        }
    }
    let (top, front) = (o.y0 + 0.92, -dp - 0.12);
    k.bx(if r.chance(0.5) { TILES.tint(r.pick(&PL)) } else { WOODP }, w * 0.86, 0.9, 0.34, cx, o.y0 + 0.45, front - 0.17).bx(SLAB.shade(1.1), w * 0.9, 0.05, 0.42, cx, top, front - 0.17);
    if low > top + 0.5 {
        for n in 0..3 {    // jars on the counter
            let x = cx + (n as f32 - 1.0) * 0.21 + w * r.r(-0.03, 0.03);
            k.cyl(mat(L_FLAT, r.pick(&SWEETS), 0.12, 0.0).glow(0.012).night(0.2), 0.075, 0.07, c(x, top + 0.02, front - 0.2), c(x, top + 0.2, front - 0.2), 8, false);
            k.cyl(GREY, 0.055, 0.05, c(x, top + 0.2, front - 0.2), c(x, top + 0.235, front - 0.2), 8, true);
        }
    }
}
const SWEETS: [u32; 8] = [0xd9463c, 0xf0b63a, 0x4aa86a, 0x3f86c4, 0xe37da8, 0xf1ead8, 0x8a62b8, 0xe87f35];

/// A wall in the local XY plane facing +Z with openings cut into it, all recessed. Far from any street the frames are left out.
pub fn wall(k: &mut Kit, rng: &mut Rng, mt: Mat, band: Option<(Mat, f32)>, x0: f32, x1: f32, y0: f32, y1: f32, ops: &[Opening], bars: bool, near: bool, st: Stand) {
    let mut own = Rng(st.house.wrapping_mul(31) ^ 0x3c); let mt = if mt.layer == L_BRICK { mt.tint(own.pick(&CLAY)) } else { mt };
    // how far up a point is, for the damp from below and the streaks from above: 0 at the ground, and well clear of it on the floors higher up
    let (head, (ga, gb)) = (if st.roof { 0.96 } else { 0.74 }, st.ground);
    let up = |x: f32, y: f32| { let g = ga + (gb - ga) * ((x - x0) / (x1 - x0)).clamp(0.0, 1.0); let v = ((y0 - g) / (y1 - g).max(0.6) * head).min(0.3); v + (y - y0) / (y1 - y0) * (head - v) };
    let skin = |k: &mut Kit, m: Mat, p: [Vec3; 4], flat: bool| k.quad4c(m, p, p.map(|v| if flat { v2(v.x, v.y - v.z) } else { v2(v.x - v.z, v.y) }), p.map(|v| m.up(up(v.x, v.y)).color));
    let (mut xs, mut ys, wide) = (vec![x0, x1], vec![y0, y1], 0.2);
    let posts = [st.pillar.0.then_some(x0 + wide), st.pillar.1.then_some(x1 - wide)].map(|p| p.filter(|x| !ops.iter().any(|o| o.x0 < x + 0.02 && o.x1 > x - 0.02)));
    for o in ops { xs.push(o.x0); xs.push(o.x1); ys.push(o.y0); ys.push(o.y1); }
    xs.extend(posts.iter().flatten()); if let Some((_, by)) = band { if by > y0 && by < y1 { ys.push(by); } }
    xs.sort_by(|a, b| a.total_cmp(b)); ys.sort_by(|a, b| a.total_cmp(b));
    for xi in 0..xs.len() - 1 {
        let (xa, xb) = (xs[xi], xs[xi + 1]); let cx = (xa + xb) * 0.5; if xb - xa < 1e-4 || xa < x0 - 1e-4 || xb > x1 + 1e-4 { continue; }
        if posts[0].is_some_and(|x| cx < x) || posts[1].is_some_and(|x| cx > x) { skin(k, CONC.shade(0.94), [v3(xa, y0, 0.0), v3(xb, y0, 0.0), v3(xb, y1, 0.0), v3(xa, y1, 0.0)], false); continue; }
        for yi in 0..ys.len() - 1 {
            let (ya, yb) = (ys[yi], ys[yi + 1]); let cy = (ya + yb) * 0.5; if yb - ya < 1e-4 || ya < y0 - 1e-4 || yb > y1 + 1e-4 { continue; }
            if ops.iter().any(|o| cx > o.x0 && cx < o.x1 && cy > o.y0 && cy < o.y1) { continue; }
            skin(k, match band { Some((b, by)) if cy < by => b, _ => mt }, [v3(xa, ya, 0.0), v3(xb, ya, 0.0), v3(xb, yb, 0.0), v3(xa, yb, 0.0)], false);
        }
    }
    let bare = mt.layer != L_PLASTER; let trim = (!bare && own.chance(0.45)).then(|| if own.chance(0.6) { paint(0xe6dfd0) } else { paint(own.pick(&PL)).shade(0.9) });
    for o in ops {
        if o.kind == Op::Gap { continue; }
        let dp = match o.kind { Op::Window => 0.17, Op::Door => 0.11, Op::Shop => 0.14, _ => 0.2 }; let (a, b, c, d) = (o.x0, o.x1, o.y0, o.y1); let jamb = mt.shade(0.86);
        skin(k, jamb, [v3(a, c, 0.0), v3(a, c, -dp), v3(a, d, -dp), v3(a, d, 0.0)], false); skin(k, jamb, [v3(b, c, -dp), v3(b, c, 0.0), v3(b, d, 0.0), v3(b, d, -dp)], false);
        skin(k, jamb, [v3(a, c, 0.0), v3(b, c, 0.0), v3(b, c, -dp), v3(a, c, -dp)], true); skin(k, jamb, [v3(a, d, -dp), v3(b, d, -dp), v3(b, d, 0.0), v3(a, d, 0.0)], true);
        if near && o.kind != Op::Hole && d + 0.16 < y1 {
            // a painted border, or the bare concrete beam that carries the bricks above
            if let Some(m) = trim { let t = 0.09; k.rect_xy(m, a - t, a, c, d + t, 0.008); k.rect_xy(m, b, b + t, c, d + t, 0.008); k.rect_xy(m, a, b, d, d + t, 0.008); }
            else if bare { k.rect_xy(RENDER.shade(0.92), (a - 0.16).max(x0), (b + 0.16).min(x1), d, d + 0.14, 0.006); }
        }
        match o.kind { Op::Window => window(k, rng, st.house, o, dp, bars, near), Op::Door => door(k, rng, st.house, o, dp), Op::Shop => shop(k, rng, st.house, o, dp), Op::Hole | Op::Gap => {} }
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
