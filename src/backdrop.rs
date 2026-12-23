//! Everything round the town: the waterfront, the bay, and the hills with the rest of the favela on them.
use crate::house::*;
use crate::mesh::{mat, Kit};
use crate::tex::*;
use crate::town::Town;
use crate::world::{Lamp, Rng, Solid, Statue, ARENA_R, BAY, SEABED, WATER_Y};
use glam::{Mat4, Vec3};
use std::f32::consts::TAU;

pub fn build(_t: &Town, _at: &Atlas, k: &mut Kit, _dk: &mut Kit, solids: &mut Vec<Solid>, _lamps: &mut Vec<Lamp>, statues: &mut Vec<Statue>) {
    let (mut rng, r) = (Rng(90210), ARENA_R);
    // the quay, the sea wall and the bay to the south
    fan(k, GROUND, 58.0, r + 0.5, -BAY - 0.06, BAY + 0.06, 32, -0.01);
    for i in 0..32 { let p = |n: i32, r: f32| { let a = (BAY + 0.06) * (n as f32 / 16.0 - 1.0); v2(a.sin() * r, a.cos() * r) }; solids.push(Solid::quad([p(i, 58.0), p(i + 1, 58.0), p(i + 1, r + 0.5), p(i, r + 0.5)], -10.0, 0.0, 0.0, true)); }
    k.quad(SAND, v3(-420.0, SEABED, r + 600.0), v3(420.0, SEABED, r + 600.0), v3(420.0, SEABED, r - 60.0), v3(-420.0, SEABED, r - 60.0));
    for i in 0..32 { let (a0, a1) = (-BAY + 2.0 * BAY * i as f32 / 32.0, -BAY + 2.0 * BAY * (i + 1) as f32 / 32.0); let p = |a: f32, y: f32| v3(a.sin() * (r + 0.5), y, a.cos() * (r + 0.5)); k.quad(CONC, p(a1, -5.4), p(a0, -5.4), p(a0, 0.0), p(a1, 0.0)); }
    for (a0, a1) in [(-BAY, -0.05), (0.05, BAY)] { for i in 0..24 { // sea wall with a gap for the boat ramp
        let (ta, tb) = (a0 + (a1 - a0) * i as f32 / 24.0, a0 + (a1 - a0) * (i + 1) as f32 / 24.0);
        let (pa, pb) = (v3(ta.sin() * r, 0.0, ta.cos() * r), v3(tb.sin() * r, 0.0, tb.cos() * r));
        let mid = (pa + pb) * 0.5;
        k.boxm(CONC, v3((pb - pa).length() + 0.05, 0.9, 0.35), Mat4::from_translation(mid + Vec3::Y * 0.45) * Mat4::from_rotation_y(-(pb.z - pa.z).atan2(pb.x - pa.x)));
    } }
    k.bxr(CONC, 8.4, 0.4, 17.0, 0.0, -1.72, r + 8.3, 0.2, 0.0, 0.0); // boat ramp
    k.bx(WOODP, 3.0, 0.25, 24.0, -20.0, 0.15, r + 11.0);
    let mut z = r + 1.0; while z < r + 23.0 { for x in [-21.3, -18.7] { k.cyl(WOODP, 0.16, 0.16, v3(x, -5.0, z), v3(x, 0.6, z), 6, true); } z += 4.0; }
    for (bx, bz, c) in [(-26.0, r + 14.0, 0x2f6fb0u32), (22.0, r + 26.0, 0xc8553a), (-9.0, r + 34.0, 0xe6dfd0)] { // fishing boats
        let old = k.push(Mat4::from_translation(v3(bx, WATER_Y, bz)) * Mat4::from_rotation_y(rng.r(0.0, TAU)));
        k.ellipsoid(mat(L_WOOD, c, 0.0, 0.0), v3(1.3, 0.7, 3.4), v3(0.0, 0.05, 0.0), 16, false).bx(paint(0xe6dfd0), 1.4, 1.1, 1.6, 0.0, 0.9, -0.8);
        k.pop(old);
    }
    // the land beyond, covered in more of the same
    let mut hills: Vec<(f32, f32, f32, f32)> = Vec::new();
    for i in 0..7 { let a = BAY + 0.35 + i as f32 / 6.0 * (TAU - 2.0 * BAY - 0.7); let d = rng.r(210.0, 290.0); hills.push((a.sin() * d, a.cos() * d, rng.r(80.0, 120.0), rng.r(62.0, 96.0))); }
    for &(hx, hz, hr, hh) in &hills { k.ellipsoid(GRASS, v3(hr, hh, hr), v3(hx, -1.0, hz), 28, true); }
    for i in 0..2200 {
        let (hx, hz, hr, hh) = hills[i % hills.len()];
        let (a, rr) = (rng.r(0.0, TAU), rng.f().sqrt() * hr * 0.93);
        let sy = rng.r(2.7, 3.3) * if rng.chance(0.35) { 2.0 } else { 1.0 };
        let c = if rng.chance(0.3) { 0xb5603a } else { rng.pick(&PL) };
        let pos = v3(hx + a.cos() * rr, hh * (1.0 - (rr / hr).powi(2)).max(0.0).sqrt() - 1.0 + sy / 2.0 - 0.6, hz + a.sin() * rr);
        k.boxm(mat(L_HILL, c, 0.0, 0.0).tile(1.0 / 3.0), v3(rng.r(3.5, 7.0), sy, rng.r(3.5, 7.0)), Mat4::from_translation(pos) * Mat4::from_rotation_y(rng.r(0.0, TAU)));
    }
    let top = *hills.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
    k.bx(CONC, 12.0, 8.0, 12.0, top.0, top.3 - 1.0, top.1);
    statues.push(Statue { pos: v3(top.0, top.3 + 3.0, top.1), scale: 13.0, yaw: (-top.0).atan2(-top.1), color: 0xff3b4e, pose: 1, crown: false });
    statues.push(Statue { pos: v3(17.0, WATER_Y + 0.9, r + 15.0), scale: 3.2, yaw: 0.6, color: 0xff5fb8, pose: 2, crown: false }); // the inflatable in the bay
}
