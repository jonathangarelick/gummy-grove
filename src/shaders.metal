#include <metal_stdlib>
using namespace metal;

// ───────────────────────── shared layouts (mirrored in gfx.rs) ─────────────────────────
struct Vertex { packed_float3 pos; packed_float3 nrm; packed_float2 uv; uint color; uint mat; };
struct Inst { float4x4 model; float4 tint; float4 misc; };   // misc: x emissive boost, y viewmodel flag
struct Light { float4 pos; float4 color; };                 // pos.w = range
struct Globals {
    float4x4 viewProj;       // jittered
    float4x4 invViewProj;
    float4x4 prevViewProj;   // previous frame, unjittered
    float4x4 vmViewProj;     // the weapon in your hands has its own lens
    float4x4 invVmViewProj;
    float4x4 curViewProj;    // this frame, unjittered
    float4 camPos;           // xyz, time
    float4 prevCam;          // xyz, near
    float4 sunDir;           // xyz, intensity
    float4 sunColor;         // rgb, night amount
    float4 skyTop;           // rgb, cloud cover
    float4 skyMid;           // horizon toward the sun, glow round the sun
    float4 skyFar;           // horizon away from it, size of the sun
    float4 skyBot;           // rgb, water height
    float4 shade;            // dark side of the clouds, haze
    float4 water;            // rgb, underwater flag
    float4 res;              // w, h, 1/w, 1/h
    float4 misc;             // frame, rt scale, exposure, bloom
    float4 post;             // saturation, rush, hurt, chromatic aberration
    float4 post2;            // vignette, history valid, taa blend, sun on the gun in your hands
    float4 counts;           // lights, spheres, which light is the first lamp, rooms
    float4 air;              // how much of the baked light is in, how far from the eye the lamps in the list will do
    float4 cool;             // tint for shadows
    float4 warm;             // tint for highlights
    float4 open[6];          // light from six sides in an open field
    float4 rooms[30];        // pairs: (corner xz, floor, height), (two rows that turn metres into 0..1 between the walls)
    Light lights[48];        // color.w: which map a lamp has
    float4 spheres[96];      // pairs: (centre, radius), (tint rgb)
};
struct Ray { packed_float3 origin; float minDistance; packed_float3 direction; float maxDistance; };

constexpr sampler sRep(filter::linear, mip_filter::linear, address::repeat, max_anisotropy(8));
constexpr sampler sLin(filter::linear, mip_filter::linear, address::clamp_to_edge);

// ───────────────────────── helpers ─────────────────────────
static float hash21(float2 p) { p = fract(p * float2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
// Its corners are drawn from whole numbers: worked out in fractions, fast math may round one corner two ways, and clouds and sea tear along the grid.
static float vnoise(float2 p) {
    float2 c = floor(p), f = p - c; f = f * f * (3.0 - 2.0 * f); const uint2 k = uint2(0x9E3779B1u, 0x85EBCA77u); uint2 a = uint2(int2(c)) * k, b = a + k;
    uint4 h = uint4(a.x, b.x, a.x, b.x) ^ uint4(a.y, a.y, b.y, b.y); h = (h ^ (h >> 15u)) * 0x2C1B3C6Du; h ^= h >> 12u; float4 v = float4(h >> 8u) * (1.0 / 16777216.0);
    return mix(mix(v.x, v.y, f.x), mix(v.z, v.w, f.x), f.y);
}
static float fbm(float2 p) { float s = 0.0, a = 0.5; for (int i = 0; i < 4; i++) { s += a * vnoise(p); p = p * 2.03 + 17.1; a *= 0.5; } return s / 0.9375; }
// Heaped clouds: a few big shapes with rounder and rounder bulges on them.
static float puff(float2 p) {
    p += (float2(vnoise(p * 1.1 + 7.3), vnoise(p * 1.1 + 31.9)) - 0.5) * 0.35; float s = vnoise(p * 0.62 + 3.0) * 0.62 + vnoise(p * 1.45 + 11.0) * 0.30, a = 0.16;
    p *= 3.1; for (int i = 0; i < 4; i++) { s += a * abs(vnoise(p) * 2.0 - 1.0); p = float2(p.x * 1.63 - p.y * 1.21, p.x * 1.21 + p.y * 1.63) + 9.7; a *= 0.52; }
    return s;
}
// (fast math would do away with isnan, so this looks at the bits)
static float3 clean(float3 c) { return select(min(c, float3(6e4)), float3(0.0), (as_type<uint3>(c) & 0x7fffffffu) >= 0x7f800000u); }
static float luma(float3 c) { return dot(c, float3(0.2126, 0.7152, 0.0722)); }
static float3 srgb2lin(float3 c) { return c * (c * (c * 0.305306011 + 0.682171111) + 0.012522878); }
static float2 ndcOf(float2 uv) { return float2(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0); }
static float2 uvOf(float2 ndc) { return float2(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5); }
// Depth is reversed (1 near, 0 far); the world lives in [0, 0.9] and the viewmodel in (0.9, 1].
static float3 worldPos(float2 uv, float d, constant Globals& G) {
    float2 ndc = ndcOf(uv);
    float4 p = d > 0.9 ? G.invVmViewProj * float4(ndc, (d - 0.9) / 0.1, 1.0) : G.invViewProj * float4(ndc, d / 0.9, 1.0);
    return p.xyz / p.w;
}
static float2 prevUv(float2 uv, float3 wp, constant Globals& G) { float4 a = G.prevViewProj * float4(wp, 1.0), b = G.curViewProj * float4(wp, 1.0); return uv + uvOf(a.xy / a.w) - uvOf(b.xy / b.w); }
static float3 rayRaw(float2 uv, constant Globals& G) { float4 p = G.invViewProj * float4(ndcOf(uv), 0.5, 1.0); return p.xyz / p.w - G.camPos.xyz; }
static float3 rayDir(float2 uv, constant Globals& G) { return normalize(rayRaw(uv, G)); }
// How far a neighbour at offset o counts as part of the same flat surface, seen from `dist` away.
static float coplanar(float3 o, float3 n, float dist) { float h = dot(o, n); return exp(-h * h / (0.05 * dot(o, o) + 2e-6 * dist * dist)); }

// Colour of the sky at the horizon: warm toward the sun, cool away from it.
static float3 horizon(float3 d, constant Globals& G) {
    float2 a = d.xz / max(length(d.xz), 1e-4), b = G.sunDir.xz / max(length(G.sunDir.xz), 1e-4);
    return mix(G.skyFar.rgb, G.skyMid.rgb, pow(saturate(0.5 + 0.5 * dot(a, b)), 1.5));
}
// The sky without its clouds.
static float3 clearSky(float3 d, constant Globals& G) {
    float3 mid = horizon(d, G); if (d.y < 0.0) return mix(mid, G.skyBot.rgb, saturate(-d.y * 4.0));
    float sd = saturate(dot(d, G.sunDir.xyz));
    return mix(mid, G.skyTop.rgb, sqrt(d.y)) + G.sunColor.rgb * G.sunDir.w * G.skyMid.w * (pow(sd, 6.0) * 0.12 + pow(sd, 48.0) * 0.5);
}
// The same with the clouds smeared evenly over it, for blurred reflections. Mirrors `sky` in probe.rs.
static float3 softSky(float3 d, constant Globals& G) { return mix(clearSky(d, G), G.shade.rgb + G.sunColor.rgb * G.sunDir.w * 0.09, G.skyTop.w * 0.8 * saturate(d.y * 7.0)); }
// The whole thing: clouds with form and lit edges drifting by, sun or moon, stars after dark.
static float3 sky(float3 d, constant Globals& G, bool disc) {
    float3 c = clearSky(d, G); if (d.y <= 0.0) return c;
    float3 sun = G.sunColor.rgb * G.sunDir.w; float sd = saturate(dot(d, G.sunDir.xyz)), night = G.sunColor.w, moon = saturate(night * 4.0 - 3.0);
    if (moon > 0.0) {   // stars: each sits somewhere in its own little square and has its own size and tint
        float2 sp = d.xz / (d.y + 0.5) * 95.0, id = floor(sp); float h = hash21(id + 3.1), big = smoothstep(0.93, 1.0, h);
        float2 off = float2(hash21(id + 17.7), hash21(id + 41.3)) * 0.6 + 0.2; float r = length(sp - id - off);
        c += moon * step(0.93, h) * (0.12 + big * big * 2.4) * (1.0 - smoothstep(0.0, 0.10 + 0.12 * big, r)) * mix(float3(1.0, 0.9, 0.78), float3(0.78, 0.88, 1.0), hash21(id + 9.2)) * saturate(d.y * 5.0) * 0.5;
    }
    float2 uv = d.xz / (d.y + 0.24) * 1.7 + float2(-31.5, 4.3) + G.camPos.w * float2(0.007, 0.003);
    float n = puff(uv), cut = 0.86 - G.skyTop.w * 0.56, thick = saturate((n - cut) * 3.4);
    float cl = smoothstep(0.0, 0.2, thick) * smoothstep(0.015, 0.12, d.y);
    if (cl > 0.0) {
        float lit = smoothstep(-0.08, 0.2, n - puff(uv + G.sunDir.xz * 0.14)) * exp(-thick * 1.2), rim = pow(sd, 10.0) * exp(-thick * 4.0);   // thinner toward the sun: that is the lit side
        float3 cc = G.shade.rgb * (1.15 - 0.6 * thick) + sun * (0.012 + 0.06 * (1.0 - thick) + 0.24 * lit + G.skyMid.w * 1.5 * rim);
        c = mix(c, mix(horizon(d, G), cc, smoothstep(0.02, 0.22, d.y)), cl * 0.96);
    }
    if (disc) {
        c += sun * (1.0 - moon) * (24.0 * smoothstep(0.99955, 0.99985, sd) + 0.6 * pow(sd, 900.0)) * (1.0 - cl);
        if (moon > 0.0 && sd > 0.999) {   // the moon, with its seas
            float3 t = normalize(cross(float3(0, 1, 0), G.sunDir.xyz)), b = cross(G.sunDir.xyz, t); float2 q = float2(dot(d, t), dot(d, b)) / 0.038;
            float r = length(q), seas = fbm(q * 2.2 + float2(50.2, -58.1)) * 0.7 + fbm(q * 6.0 + float2(-51.1, 54.7)) * 0.3;
            c = mix(c, float3(1.0, 0.97, 0.88) * (1.3 - 0.55 * smoothstep(0.38, 0.62, seas)) * (1.0 - 0.25 * r * r), moon * (1.0 - smoothstep(0.95, 1.0, r)) * (1.0 - cl * 0.85));
        }
    }
    return c;
}
// Air between the eye and what it looks at: far things take on the colour of the sky behind them, blue first, and toward the sun it glows. Much denser under water.
static float3 applyFog(float3 col, float3 ro, float3 rd, float dist, constant Globals& G) {
    if (G.water.w > 0.5) { float f = 1.0 - exp(-dist * 0.16); return mix(col, G.water.rgb * (G.shade.rgb * 2.0 + 0.1), f); }
    float b = 0.018, ry = abs(rd.y) < 1e-4 ? 1e-4 : rd.y;
    float amt = G.shade.w * exp(-max(ro.y, 0.0) * b) * (1.0 - exp(-dist * ry * b)) / (ry * b), sd = saturate(dot(rd, G.sunDir.xyz));
    float3 through = exp(-max(amt, 0.0) * float3(0.85, 1.0, 1.2));
    float3 air = horizon(rd, G) * 0.92 + G.sunColor.rgb * G.sunDir.w * G.skyMid.w * (0.03 + 0.25 * pow(sd, 8.0));
    return col * through + air * (1.0 - through);
}
static float D_GGX(float NoH, float a) { float a2 = a * a, d = NoH * NoH * (a2 - 1.0) + 1.0; return a2 / (M_PI_F * d * d + 1e-7); }
static float V_Smith(float NoV, float NoL, float a) { float a2 = a * a; return 0.5 / (NoL * sqrt(NoV * NoV * (1.0 - a2) + a2) + NoV * sqrt(NoL * NoL * (1.0 - a2) + a2) + 1e-5); }
static float3 F_Schlick(float3 f0, float c) { float f = pow(1.0 - c, 5.0); return f0 + (1.0 - f0) * f; }
static float3 shade(float3 N, float3 V, float3 L, float3 diff, float3 f0, float rough) {
    float NoL = saturate(dot(N, L)); if (NoL <= 0.0) return float3(0.0);
    float3 H = normalize(V + L); float NoV = max(dot(N, V), 1e-3), a = rough * rough;
    float3 spec = D_GGX(saturate(dot(N, H)), a) * V_Smith(NoV, NoL, a) * F_Schlick(f0, saturate(dot(V, H)));
    return (diff / M_PI_F + spec) * NoL;
}
static float sphShadow(float3 ro, float3 rd, float4 s, float k) {
    float3 oc = ro - s.xyz; float b = dot(oc, rd), c = dot(oc, oc) - s.w * s.w, h = b * b - c;
    float d = sqrt(max(0.0, s.w * s.w - h)) - s.w, t = -b - sqrt(max(h, 0.0));
    return t < 0.0 ? 1.0 : smoothstep(0.0, 1.0, 2.5 * k * d / t);
}

// ───────────────────────── bounced light (baked in probe.rs) ─────────────────────────
constexpr sampler sAir(filter::linear, address::clamp_to_edge);
constant float3 AIR_N = float3(94.0, 18.0, 94.0);
constant float3 AIR_ROOM = float3(6.0, 3.0, 6.0);
constant float AIR_BLOCK = 100.0;
static float lean(float z) { return z > 0.0 ? max(12.0 * (1.0 - z / 63.0), 0.0) : 12.0 - 0.27 * z; }
static float4 facing(constant float4* c, float3 n) { float3 w = n * n; return c[n.x < 0.0 ? 1 : 0] * w.x + c[n.y < 0.0 ? 3 : 2] * w.y + c[n.z < 0.0 ? 5 : 4] * w.z; }
// Light on a surface facing n, from the three sides it looks at. `q` is a place inside one block of the texture, `first` the block to begin with.
static float4 airAt(texture3d<float> air, float3 q, float3 n, float first) {
    float3 w = n * n; float2 uv = q.xy / AIR_N.xy; float d = 1.0 / (12.0 * AIR_BLOCK);
    return air.sample(sAir, float3(uv, (q.z + AIR_BLOCK * (first + (n.x < 0.0 ? 1.0 : 0.0))) * d)) * w.x + air.sample(sAir, float3(uv, (q.z + AIR_BLOCK * (first + (n.y < 0.0 ? 3.0 : 2.0))) * d)) * w.y
         + air.sample(sAir, float3(uv, (q.z + AIR_BLOCK * (first + (n.z < 0.0 ? 5.0 : 4.0))) * d)) * w.z;
}
// Where to look for the light at a point: a place in the big grid, one in a room's own grid, how much the room counts, and how far out in the open country it is.
struct Spot { float3 big; float3 small; float in; float out; };
static Spot spotOf(float3 p, float3 n, constant Globals& G) {
    Spot o; o.in = 0.0; o.small = float3(0.0); float3 r = p + n * 0.3; int rooms = int(G.counts.w);
    for (int i = 0; i < rooms; i++) {
        float4 a = G.rooms[2 * i]; if (r.y < a.z || r.y > a.z + a.w) continue;       // nearly every point is in none of them, so leave as early as can be
        float4 b = G.rooms[2 * i + 1]; float2 d = r.xz - a.xy; float3 s = float3(dot(d, b.xy), (r.y - a.z) / a.w, dot(d, b.zw)); if (min(s.x, s.z) <= 0.0 || max(s.x, s.z) >= 1.0) continue;
        float2 m = min(s.xz, 1.0 - s.xz) / float2(length(b.xy), length(b.zw)); float w = saturate((min(m.x, m.y) - 0.04) / 0.14);
        if (w > o.in) { o.in = w; o.small = saturate((s - 0.1) / 0.8) * (AIR_ROOM - 1.0) + 0.5 + float3(float(i) * AIR_ROOM.x, 0.0, AIR_N.z); }
    }
    float3 g = p + n * 0.9; o.big = (g - float3(-93.0, lean(g.z) - 8.0, -93.0)) / float3(2.0, 1.5, 2.0); o.big = clamp(o.big, float3(0.0), AIR_N - 1.0) + 0.5;
    o.out = saturate((max(abs(p.x), abs(p.z)) - 88.0) * 0.2); return o;
}
// The baked light counts probes inside walls for next to nothing: every texel is light times weight, and the weight.
static float3 weighed(float4 c) { return c.rgb / max(c.a, 1e-4); }
// How much of the sky something at that place sees that faces n, and the light that comes straight from the lamps (for places too far off to count those one by one).
static float4 airFar(texture3d<float> air, Spot s, float3 n, float weight, constant Globals& G) {
    float4 c = (s.in > 0.5 ? airAt(air, s.small, n, 6.0) : airAt(air, s.big, n, 6.0)) / max(weight, 1e-4); return mix(c, float4(0.0, 0.0, 0.0, facing(G.open, n).a), s.out);
}
// Baked light on something at that place that faces n; the fourth number is the weight `airFar` asks for. Until the first bake is in there is only the sky to go by.
static float4 airOn(texture3d<float> air, Spot s, float3 n, constant Globals& G) {
    float4 a = s.in < 1.0 ? airAt(air, s.big, n, 0.0) : float4(0.0), b = s.in > 0.0 ? airAt(air, s.small, n, 0.0) : float4(0.0); float3 field = facing(G.open, n).rgb;
    float w = s.in > 0.5 ? b.a : a.a; float3 c = mix(mix(weighed(a), weighed(b), s.in), field, s.out);
    if (G.air.x < 1.0) c = mix(field * (0.2 + 0.8 * saturate(airFar(air, s, n, w, G).a)), c, G.air.x);
    return float4(c, w);
}
// What a mirror shows that looks in direction r: the given sky as far as it can be seen that way, and everything else as a blur. `light` is the baked light from there.
static float3 mirrored(float3 sky, float3 r, float3 light, float sees, constant Globals& G) { float4 field = facing(G.open, r); float s = sees / max(field.a, 0.12); return sky * smoothstep(0.15, 0.85, s) + max(light - field.rgb * saturate(s), 0.0); }
// How much of a lamp gets as far as l in direction d: its map holds the mean distance the light travels, and the mean of its square.
static float lampSees(texture2d<float> sheet, float map, float3 d, float l) {
    d /= abs(d.x) + abs(d.y) + abs(d.z); float2 q = d.y >= 0.0 ? d.xz : (1.0 - abs(d.zx)) * float2(d.x >= 0.0 ? 1.0 : -1.0, d.z >= 0.0 ? 1.0 : -1.0);
    float row = floor(map / 16.0); float2 m = sheet.sample(sAir, (float2(map - row * 16.0, row) * 48.0 + 1.0 + (q * 0.5 + 0.5) * 46.0) / float2(768.0, 960.0)).rg;
    float over = l - 0.12 - m.x; if (over <= 0.0) return 1.0;
    float v = max(m.y - m.x * m.x, 0.015); return saturate((v / (v + over * over) - 0.2) / 0.8);
}
// How bright light i of the list is at a point: flashes fall off gently, lamps like real ones, and only as far as their map lets them. `near` fades the lamps out where the probes take over.
static float3 lightAt(int i, float3 p, float near, thread float3& L, texture2d<float> sheet, constant Globals& G) {
    float3 v = G.lights[i].pos.xyz - p; float l2 = dot(v, v), r2 = G.lights[i].pos.w * G.lights[i].pos.w; L = float3(0, 1, 0); if (l2 > r2) return float3(0.0);
    float l = sqrt(l2); L = v / max(l, 1e-3); float3 c = G.lights[i].color.rgb;
    if (float(i) < G.counts.z) { float w = 1.0 - l2 / r2; return c * (w * w / (1.0 + l2 * 0.03)); }
    float w = 1.0 - l2 * l2 / (r2 * r2); return near > 0.0 ? c * (w * w / (l2 + 1.0) * near * lampSees(sheet, G.lights[i].color.w, -L, l)) : float3(0.0);
}
static float lampsNear(float dist, constant Globals& G) { return G.air.x * (1.0 - smoothstep(G.air.y * 0.7, G.air.y, dist)); }

// ───────────────────────── fullscreen triangle ─────────────────────────
struct FsIn { float4 pos [[position]]; float2 uv; };
vertex FsIn fs_vs(uint vid [[vertex_id]]) {
    float2 p = float2((vid << 1) & 2, vid & 2);
    FsIn o; o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0); o.uv = float2(p.x, 1.0 - p.y); return o;
}

// ───────────────────────── G-buffer ─────────────────────────
struct GOut { float4 pos [[position]]; float3 wpos; float3 nrm; float2 uv; float4 color; float4 mat [[flat]]; float2 emis [[flat]]; };
vertex GOut g_vs(uint vid [[vertex_id]], uint iid [[instance_id]], const device Vertex* verts [[buffer(0)]], const device Inst* insts [[buffer(1)]], constant Globals& G [[buffer(2)]]) {
    Vertex v = verts[vid]; Inst I = insts[iid];
    float4 wp = I.model * float4(float3(v.pos), 1.0);
    GOut o; o.wpos = wp.xyz;
    if (I.misc.y > 0.5) { o.pos = G.vmViewProj * wp; o.pos.z = 0.9 * o.pos.w + 0.1 * o.pos.z; } else { o.pos = G.viewProj * wp; o.pos.z *= 0.9; }
    float3x3 m = float3x3(I.model[0].xyz, I.model[1].xyz, I.model[2].xyz);
    o.nrm = float3x3(cross(m[1], m[2]), cross(m[2], m[0]), cross(m[0], m[1])) * float3(v.nrm);
    o.uv = float2(v.uv);
    float4 c = unpack_unorm4x8_to_float(v.color);
    o.color = float4(srgb2lin(c.rgb) * I.tint.rgb, c.a);
    o.mat = unpack_unorm4x8_to_float(v.mat);
    o.emis = float2(o.mat.w * 6.0 + I.misc.x, max(1.0 - c.a, 0.0) * pow(max(G.sunColor.w, 0.0), 0.6) * 0.26);
    return o;
}
struct GFrag { float4 albedo [[color(0)]]; float4 normal [[color(1)]]; float4 emissive [[color(2)]]; };
// Texture layers the shader treats in a special way (numbered as in tex.rs).
constant uint PLASTER = 1u, BRICK = 2u, CONC = 3u, GROUND = 4u, CORR = 5u, SAND = 7u, RUSTY = 9u, HILL = 11u, DOOR = 12u, SHUTTER = 13u, BRICK2 = 14u, RENDER = 15u, SLAB = 16u, SETT = 17u, TILES = 18u, IRON = 22u, GRAIN = 23u, WEAR = 24u;
fragment GFrag g_fs(GOut in [[stage_in]], constant Globals& G [[buffer(2)]], texture2d_array<float> texA [[texture(0)]], texture2d_array<float> texN [[texture(1)]]) {
    uint layer = uint(in.mat.x * 255.0 + 0.5);
    float3 N = normalize(in.nrm + float3(0.0, 1e-6, 0.0)), toCam = G.camPos.xyz - in.wpos;
    float3 dp1 = dfdx(in.wpos), dp2 = dfdy(in.wpos); float2 du1 = dfdx(in.uv), du2 = dfdy(in.uv);
    float3 Ng = cross(dp1, dp2); if (dot(Ng, toCam) < 0.0) Ng = -Ng;
    if (dot(N, Ng) < 0.0) N = -N;                       // the back of a sheet or a leaf is lit from its own side
    if (layer == 0u) {
        float3 c = in.color.rgb; GFrag f;
        f.albedo = float4(c, in.mat.z); f.normal = float4(N, in.mat.y > 0.004 ? in.mat.y : 0.5);
        // what glows by day has a colour of its own by night
        f.emissive = float4(c * in.emis.x + float3(1.0, 0.7, 0.36) * (in.emis.x > 0.0 ? c : float3(1.0)) * in.emis.y * 3.2, 1.0); return f;
    }
    float3 p2 = cross(dp2, N), p1 = cross(N, dp1);
    float3 T = p2 * du1.x + p1 * du2.x, B = p2 * du1.y + p1 * du2.y;
    float inv = rsqrt(max(dot(T, T), dot(B, B)) + 1e-20), dist = length(toCam), px = max(length(dp1), length(dp2));   // px: metres to a pixel
    bool flat_ = abs(N.y) > 0.7, wall = layer == PLASTER || layer == BRICK || layer == CONC || layer == RENDER || layer == TILES;
    float2 wp = flat_ ? in.wpos.xz : float2(in.wpos.x + in.wpos.z, in.wpos.y), uv = in.uv;
    // slow and quick noise, lying still in the world: whatever is uneven about a surface comes from here, so it never repeats
    float4 far = texN.sample(sRep, wp * 0.041, WEAR), mid = texN.sample(sRep, wp * 0.23 + 0.37, WEAR);
    float3 tone = float3(1.0); uint lay = layer;
    if (layer == BRICK) {                               // every brick is dealt from one of two packs, and has a colour of its own
        float row = floor(uv.y * 10.0), r10 = row - 10.0 * floor(row * 0.1), col = floor(uv.x * 7.0 + 0.5 * (row - 2.0 * floor(row * 0.5)) + 0.1 * sin(r10 * 2.4));
        float h = hash21(float2(col, row) * 0.317 + 7.3), h2 = fract(h * 57.3); if (h > 1.04 - 0.42 * far.y * far.y) lay = BRICK2;
        tone = float3(0.92 + 0.15 * h2, 0.94 + 0.12 * h2, 0.95 + 0.1 * fract(h * 91.7));
    }
    if (layer == HILL) { uint m = uint(in.mat.z * 255.0 + 0.5); uv = uv * 0.25 + float2(float(m >> 6u), float((m >> 4u) & 3u)) * 0.25; tone *= 0.86 + 0.016 * float(m & 15u); du1 *= 0.25; du2 *= 0.25; }   // see `front` in backdrop.rs
    float4 a = texA.sample(sRep, uv, lay, gradient2d(du1, du2)), nr = texN.sample(sRep, uv, lay, gradient2d(du1, du2)); float2 t = nr.xy * 2.0 - 1.0;
    if (layer == GROUND || layer == SAND || layer == SLAB || layer == PLASTER || layer == RENDER) {   // fold in a second copy, turned and rescaled, so the pattern never lines up
        float2 uv2 = float2(0.8 * uv.x - 0.6 * uv.y, 0.6 * uv.x + 0.8 * uv.y) * 0.67 + float2(0.37, 0.11); float m = smoothstep(0.35, 0.65, far.y * 0.6 + mid.x * 0.4);
        float4 a2 = texA.sample(sRep, uv2, lay), n2 = texN.sample(sRep, uv2, lay); float2 t2 = n2.xy * 2.0 - 1.0; t2 = float2(0.8 * t2.x + 0.6 * t2.y, -0.6 * t2.x + 0.8 * t2.y);
        a = mix(a, a2, m); t = mix(t, t2, m); nr = mix(nr, n2, m);
    }
    float rough = in.mat.y > 0.004 ? in.mat.y : nr.z, metal = in.mat.z; float3 tint = in.color.rgb, alb = a.rgb * tint * tone;
    float glow = 0.0, grit = 0.25;
    if (layer == HILL) { alb = a.rgb * mix(max(mix(float3(luma(tint)), tint, 1.25), 0.0) * tone * 0.88, float3(1.0), saturate(a.a * 2.0)); glow = saturate(a.a * 2.0 - 1.0); metal = 0.0; }
    else if (layer == TILES) { alb = a.rgb * mix(tint, float3(1.0), a.a); }
    else if (layer == CORR || layer == SHUTTER || layer == IRON || layer == DOOR) {
        // old paint: chalky where the sun gets at it, gone where the damp does
        float cut = mix(0.985, 0.76, far.z * far.z), soft = clamp(px * 6.0, 0.02, 0.5), bare = saturate((a.a - cut) / soft + 0.5);
        alb = mix(alb, float3(luma(alb)) * 1.1 + 0.03, 0.22 * far.w);
        float3 under = layer == DOOR || (layer == SHUTTER && metal < 0.01) ? float3(0.24, 0.165, 0.1) * (0.7 + 0.6 * mid.y) : texA.sample(sRep, uv * 1.3, RUSTY, gradient2d(du1 * 1.3, du2 * 1.3)).rgb;
        float halo = saturate((a.a - cut + 0.07) / (soft + 0.07)); alb = mix(alb * mix(float3(1.0), float3(0.8, 0.68, 0.56), halo * 0.6), under, bare); rough = mix(rough, 0.92, bare); metal *= 1.0 - bare;
    }
    if (flat_ && layer == SLAB) {
        // poured a bit at a time by different people: every pour has its own colour, and a joint to the next
        float2 q = wp + (mid.xy - 0.5) * 0.1; float row = floor(q.y / 1.9); q.x += hash21(float2(row, 3.1)) * 2.3;
        float2 c = q / float2(2.7, 1.9), id = floor(c), f = c - id; float h = hash21(id * 0.731 + 1.7);
        float2 e = min(f, 1.0 - f) * float2(2.7, 1.9); float joint = (1.0 - smoothstep(0.004, 0.012 + px, min(e.x, e.y))) * saturate(0.016 / px);
        alb *= mix(float3(0.8, 0.78, 0.74), float3(1.1, 1.1, 1.09), h) * (1.0 - 0.45 * joint); rough = mix(rough, 0.62, 0.35 * fract(h * 17.0));
        float crack = a.a * smoothstep(0.35, 0.65, far.x); alb *= 1.0 - 0.4 * crack;
        float foul = smoothstep(0.5, 0.95, mid.z * 0.55 + far.w * 0.45); alb *= mix(float3(1.0), float3(0.62, 0.57, 0.5), foul * 0.7); grit = 0.5;
    }
    if (flat_ && layer == GROUND) {
        alb *= mix(float3(0.92, 0.92, 0.93), float3(1.05, 1.03, 0.99), far.x * 0.7 + mid.x * 0.3); grit = 0.8;
        float2 c = wp / float2(5.3, 4.1), id = floor(c), f = (c - id - 0.5) * float2(5.3, 4.1); float h = hash21(id * 0.913 + 4.1);   // squares cut out for some pipe and filled in again
        if (h > 0.72) {
            float2 hs = float2(0.7 + 1.5 * fract(h * 31.0), 0.45 + 1.1 * fract(h * 73.0)), o = f - (float2(fract(h * 11.0), fract(h * 17.0)) - 0.5) * (float2(5.0, 3.8) - 2.0 * hs);
            float d = max(abs(o.x) - hs.x, abs(o.y) - hs.y) + (mid.y - 0.5) * 0.06, in_ = 1.0 - smoothstep(-px, px, d), rim = (1.0 - smoothstep(0.0, 0.025 + px, abs(d))) * saturate(0.03 / px);
            alb *= mix(1.0, h > 0.88 ? 0.86 : 1.13, in_) * (1.0 - 0.3 * rim); rough = mix(rough, 0.86, in_);
        }
        float s = far.x * 0.6 + mid.z * 0.4, w = clamp(px * 0.5, 0.01, 0.2), open = saturate((s - 0.77) / w + 0.5);    // where the asphalt has gone, the old setts look out
        if (open > 0.0) {
            float4 g = texA.sample(sRep, wp * 0.5, SETT, gradient2d(dp1.xz * 0.5, dp2.xz * 0.5)), gn = texN.sample(sRep, wp * 0.5, SETT, gradient2d(dp1.xz * 0.5, dp2.xz * 0.5));
            float lip = saturate(1.0 - (s - 0.77) / 0.035); alb = mix(alb, g.rgb * tint * (1.0 - 0.5 * lip), open); t = mix(t, gn.xy * 2.0 - 1.0, open); rough = mix(rough, gn.z, open);
        }
        float dust = smoothstep(0.45, 0.95, mid.x * 0.5 + far.y * 0.5); alb = mix(alb, float3(0.3, 0.25, 0.18) * (0.8 + 0.4 * mid.w), dust * 0.35); alb *= 1.0 - 0.35 * a.a * (1.0 - open);
    }
    if (layer == SAND) { alb *= mix(float3(0.84, 0.8, 0.78), float3(1.12, 1.12, 1.1), far.x * 0.6 + mid.y * 0.4); grit = 0.7; }
    if (wall) {
        // the corners say how high up the wall we are: 0 at the ground, 1 under the roof; things that are not walls have no say in it
        float up = (in.color.a * 255.0 - 128.0) / 125.0, low = 0.0, top = 0.0; if (in.color.a < 0.99) { low = saturate(1.0 - up / 0.24); top = saturate((up - 0.68) / 0.28); }
        float3 w = texA.sample(sRep, uv * float2(0.5, 0.055) + float2(0.0, floor(in.wpos.y * 0.2) * 0.31), WEAR).rgb; float4 chip = texA.sample(sRep, uv * 0.61, WEAR);
        if (layer == PLASTER) { alb = mix(alb, float3(luma(alb)) * 1.12 + 0.02, 0.3 * far.z * (1.0 - low)); alb *= 0.92 + 0.16 * far.w; alb *= 1.0 - 0.5 * a.a * smoothstep(0.4, 0.7, far.y); }
        if (layer == PLASTER || (layer == RENDER && in.color.a < 0.99)) {    // paint comes off down to the render, render was never finished or has let go of the bricks
            bool raw = layer == RENDER; float s = far.x * 0.42 + mid.x * 0.3 + chip.b * 0.28, cut = raw ? 0.7 - 0.08 * low : 0.85 - 0.17 * low - 0.06 * top, step_ = raw ? 0.0 : 0.05;
            float aa = clamp(px * 0.7, 0.006, 0.12), gone = saturate((s - cut) / aa + 0.5), deep = saturate((s - cut - step_) / aa + 0.5);
            if (gone > 0.0) {
                float4 r = texA.sample(sRep, uv, RENDER, gradient2d(du1, du2)), rn = texN.sample(sRep, uv, RENDER, gradient2d(du1, du2)), b = texA.sample(sRep, uv, BRICK, gradient2d(du1, du2)), bn = texN.sample(sRep, uv, BRICK, gradient2d(du1, du2));
                float lip = saturate(1.0 - (s - cut) / 0.02), lip2 = saturate(1.0 - (s - cut - step_) / 0.03);
                float3 u = mix(r.rgb * (1.0 - 0.3 * lip), b.rgb * (1.0 - 0.4 * lip2), deep); alb = mix(alb, u, gone); t = mix(t, mix(rn.xy, bn.xy, deep) * 2.0 - 1.0, gone); rough = mix(rough, 0.93, gone);
            }
        }
        // rain washes the soot off the roof in streaks; damp and mud climb from the ground
        float run = smoothstep(0.0, 0.7, w.r + top * 1.15 - 1.12) * (0.7 + 0.3 * w.g); alb *= mix(float3(1.0), layer == TILES ? float3(0.8) : float3(0.5, 0.48, 0.44), run * (0.55 + 0.4 * far.y));
        float damp = smoothstep(0.35, 0.85, low * 1.15 + (mid.y - 0.5) * 0.5 + (chip.a - 0.5) * 0.25); alb *= mix(float3(1.0), float3(0.74, 0.68, 0.6), smoothstep(0.0, 0.5, low + (mid.y - 0.6) * 0.4));
        alb = mix(alb, float3(0.15, 0.125, 0.09) * (0.8 + 0.5 * mid.w), damp * 0.5);
        if (layer == BRICK || layer == CONC) {
            alb *= mix(float3(0.88, 0.89, 0.9), float3(1.1, 1.09, 1.08), far.x * 0.6 + mid.x * 0.4) * (1.0 - 0.25 * a.a);
            float moss = smoothstep(0.72, 0.95, chip.a * 0.5 + far.y * 0.35 + low * 0.3); alb = mix(alb, float3(0.09, 0.1, 0.05), moss * 0.4);
        }
        grit = layer == TILES ? 0.0 : layer == PLASTER ? 0.45 : 0.6;
    }
    float close = saturate(1.35 - dist / 9.0);          // sand and pores, where the texture itself runs out of pixels
    if (close > 0.0 && grit > 0.0) {
        float4 g = texN.sample(sRep, wp * 3.7, GRAIN, gradient2d(float2(px * 3.7, 0.0), float2(0.0, px * 3.7))); t += (g.xy * 2.0 - 1.0) * grit * close; alb *= 1.0 + (g.w - 0.5) * grit * 0.7 * close;
    }
    float3 n = normalize(T * inv * t.x + B * inv * t.y + N * sqrt(saturate(1.0 - dot(t, t))));
    GFrag o;
    o.albedo = float4(saturate(alb), metal);
    o.normal = float4(n, rough);
    o.emissive = float4(alb * in.emis.x + float3(1.0, 0.7, 0.36) * (wall ? 0.0 : in.emis.y) * 3.2 + float3(1.0, 0.66, 0.34) * glow * G.sunColor.w * 1.1, 1.0);
    return o;
}
// Decals blend into albedo, and either roughen (paint) or wet (puddles, goo) the surface.
struct DOut { float4 pos [[position]]; float3 nrm; float2 uv; float4 color; };
vertex DOut d_vs(uint vid [[vertex_id]], const device Vertex* verts [[buffer(0)]], constant Globals& G [[buffer(2)]]) {
    Vertex v = verts[vid]; DOut o;
    o.pos = G.viewProj * float4(float3(v.pos), 1.0); o.pos.z *= 0.9;
    o.nrm = float3(v.nrm); o.uv = float2(v.uv);
    float4 c = unpack_unorm4x8_to_float(v.color); o.color = float4(srgb2lin(c.rgb), c.a);
    return o;
}
struct DFrag { float4 albedo [[color(0)]]; float4 normal [[color(1)]]; };
fragment DFrag d_fs(DOut in [[stage_in]], constant Globals& G [[buffer(2)]], texture2d<float> atlas [[texture(0)]], texture2d_array<float> texN [[texture(1)]]) {
    float4 t = atlas.sample(sLin, in.uv) * in.color.a;
    // pictures wear with the wall they are on: chips and thin places lie still in the world
    float3 p = worldPos(in.pos.xy * G.res.zw, in.pos.z, G); float2 q = float2(p.x + p.z, p.y), dx = dfdx(q), dy = dfdy(q);
    if (abs(in.nrm.y) < 0.5) {
        float4 n = texN.sample(sRep, q * 0.31, WEAR, gradient2d(dx * 0.31, dy * 0.31)), m = texN.sample(sRep, q * 1.3, WEAR, gradient2d(dx * 1.3, dy * 1.3));
        t *= (1.0 - 0.85 * smoothstep(0.78, 0.8, n.y * 0.34 + m.z * 0.36 + m.w * 0.3)) * (0.88 + 0.12 * m.y); t.rgb *= 0.86 + 0.14 * n.z;
    }
    DFrag o; o.albedo = float4(t.rgb * in.color.rgb, t.a); o.normal = float4(normalize(in.nrm), t.a); return o;
}

// ───────────────────────── MPS ray tracing: generate and resolve ─────────────────────────
static float2 rnd2(uint2 p, uint frame, uint salt) {
    uint n = p.x * 1973u + p.y * 9277u + frame * 26699u + salt * 7919u; n = (n << 13u) ^ n; uint a = n * (n * n * 15731u + 789221u) + 1376312589u;
    uint b = a * 1664525u + 1013904223u; return float2(float(a & 0xffffffu), float(b & 0xffffffu)) / 16777216.0;
}
constant float AO_REACH = 1.4;   // only corners and gaps: the probes know about anything bigger
static void basis(float3 n, thread float3& t, thread float3& b) { float3 u = abs(n.y) > 0.99 ? float3(1, 0, 0) : float3(0, 1, 0); t = normalize(cross(u, n)); b = cross(n, t); }
static uint2 fullPx(uint2 gid, constant Globals& G) { uint s = uint(G.misc.y), f = uint(G.misc.x); return s == 1 ? gid : gid * 2 + uint2(f & 1u, (f >> 1u) & 1u); }
kernel void rt_gen(uint2 gid [[thread_position_in_grid]], constant Globals& G [[buffer(0)]], device Ray* rays [[buffer(1)]], depth2d<float, access::read> gD [[texture(0)]], texture2d<float, access::read> gN [[texture(1)]]) {
    uint w = uint(G.res.x) / uint(G.misc.y), h = uint(G.res.y) / uint(G.misc.y);
    if (gid.x >= w || gid.y >= h) return;
    uint idx = gid.y * w + gid.x, cnt = w * h;
    uint2 fp = min(fullPx(gid, G), uint2(uint(G.res.x) - 1, uint(G.res.y) - 1));
    float d = gD.read(fp);
    Ray sr, ar; sr.minDistance = 0.0; ar.minDistance = 0.0; sr.maxDistance = -1.0; ar.maxDistance = -1.0; sr.origin = float3(0); ar.origin = float3(0); sr.direction = float3(0, 1, 0); ar.direction = float3(0, 1, 0);
    if (d > 0.0) {
        float2 uv = (float2(fp) + 0.5) * G.res.zw;
        float3 wp = worldPos(uv, d, G), N = normalize(gN.read(fp).xyz);
        float dist = length(wp - G.camPos.xyz);
        float3 o = wp + N * (0.03 + dist * 0.002), t, b;
        float2 x1 = rnd2(gid, uint(G.misc.x), 1u), x2 = rnd2(gid, uint(G.misc.x), 2u);
        basis(G.sunDir.xyz, t, b);
        float r = sqrt(x1.x) * G.skyFar.w, ph = x1.y * 6.2831853;   // the sun has a size: shadows are crisp near what casts them and soften further off
        float3 L = normalize(G.sunDir.xyz + (t * cos(ph) + b * sin(ph)) * r);
        sr.origin = o; sr.direction = L; sr.maxDistance = dot(N, L) > 0.0 ? 600.0 : -1.0;
        basis(N, t, b);
        float r2 = sqrt(x2.x), p2 = x2.y * 6.2831853;
        ar.origin = o; ar.direction = normalize(t * (r2 * cos(p2)) + b * (r2 * sin(p2)) + N * sqrt(max(0.0, 1.0 - x2.x))); ar.maxDistance = AO_REACH;
    }
    rays[idx] = sr; rays[idx + cnt] = ar;
}
// Turn hit distances into shadow + ambient occlusion and fold them into the history.
kernel void rt_resolve(uint2 gid [[thread_position_in_grid]], constant Globals& G [[buffer(0)]], const device float* hits [[buffer(1)]], depth2d<float, access::read> gD [[texture(0)]], texture2d<float> hist [[texture(1)]], texture2d<float, access::write> outT [[texture(2)]], texture2d<float, access::read> gN [[texture(3)]]) {
    uint w = uint(G.res.x) / uint(G.misc.y), h = uint(G.res.y) / uint(G.misc.y);
    if (gid.x >= w || gid.y >= h) return;
    uint idx = gid.y * w + gid.x, cnt = w * h;
    uint2 fp = min(fullPx(gid, G), uint2(uint(G.res.x) - 1, uint(G.res.y) - 1));
    float d = gD.read(fp);
    if (d <= 0.0) { outT.write(float4(1.0, 1.0, 4000.0, 1.0), gid); return; }
    float2 uv = (float2(fp) + 0.5) * G.res.zw;
    float3 wp = worldPos(uv, d, G); float dist = length(wp - G.camPos.xyz);
    float hs = hits[idx], ha = hits[idx + cnt];
    float shadow = hs >= 0.0 || dot(gN.read(fp).xyz, G.sunDir.xyz) <= 0.0 ? 0.0 : 1.0;   // what faces away from the sun is dark too, or its edges would glow
    float ao = ha >= 0.0 ? saturate(ha / AO_REACH) * 0.8 : 1.0;
    float2 puv = d > 0.9 ? uv : prevUv(uv, wp, G);
    float n = 1.0; float2 acc = float2(shadow, ao);
    if (G.post2.y > 0.5 && all(puv > 0.0) && all(puv < 1.0)) {
        float4 hv = hist.sample(sLin, puv);
        float pd = d > 0.9 ? dist : length(wp - G.prevCam.xyz);
        if (abs(hv.z - pd) < 0.06 * pd + 0.05) { n = min(hv.w + 1.0, 14.0); acc = mix(hv.xy, acc, 1.0 / n); }
    }
    outT.write(float4(acc, dist, n), gid);
}
// Edge-aware blur: neighbours only count as far as they lie in the same plane, so nothing bleeds round corners.
kernel void rt_blur(uint2 gid [[thread_position_in_grid]], constant float4& P [[buffer(0)]], constant Globals& G [[buffer(1)]], texture2d<float, access::read> src [[texture(0)]], texture2d<float, access::write> dst [[texture(1)]], texture2d<float, access::read> gN [[texture(2)]]) {
    int w = int(src.get_width()), h = int(src.get_height());
    if (int(gid.x) >= w || int(gid.y) >= h) return;
    float4 c = src.read(gid); float2 sum = c.xy * 1.0; float ws = 1.0; int st = int(P.x);
    if (c.z > 3999.0) { dst.write(c, gid); return; }
    uint2 fp = min(fullPx(gid, G), uint2(uint(G.res.x) - 1, uint(G.res.y) - 1)); float3 N = normalize(gN.read(fp).xyz);
    float2 uv = (float2(fp) + 0.5) * G.res.zw, du = float(st) * G.misc.y * G.res.zw; float3 v0 = rayRaw(uv, G), vx = rayRaw(uv + float2(du.x, 0.0), G) - v0, vy = rayRaw(uv + float2(0.0, du.y), G) - v0, p0 = normalize(v0) * c.z;
    float spread = clamp(6.0 / c.w, 0.6, 3.0);   // lean harder on neighbours while the history is thin
    for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
        if ((x == 0 && y == 0) || (c.w > 9.0 && x * x + y * y > 2)) continue;      // a long history needs little help: the outer ring would weigh 7%
        int2 q = clamp(int2(gid) + int2(x, y) * st, int2(0), int2(w - 1, h - 1));
        float4 s = src.read(uint2(q)); float3 o = normalize(v0 + vx * float(x) + vy * float(y)) * s.z - p0;
        float wt = exp(-float(x * x + y * y) / (2.0 * spread)) * coplanar(o, N, c.z);
        sum += s.xy * wt; ws += wt;
    }
    dst.write(float4(sum / ws, c.z, c.w), gid);
}

// ───────────────────────── lighting ─────────────────────────
struct LOut { float4 color [[color(0)]]; float lin [[color(1)]]; };
fragment LOut light_fs(FsIn in [[stage_in]], constant Globals& G [[buffer(0)]], texture2d<float> gA [[texture(0)]], texture2d<float> gN [[texture(1)]], texture2d<float> gE [[texture(2)]], depth2d<float> gD [[texture(3)]], texture2d<float> rt [[texture(4)]], texture3d<float> air [[texture(5)]], texture2d<float> sheet [[texture(6)]]) {
    uint2 px = uint2(in.pos.xy);
    float d = gD.read(px);
    float3 cam = G.camPos.xyz, rd = rayDir(in.uv, G);
    LOut o;
    if (d <= 0.0) { o.color = float4(applyFog(sky(rd, G, true), cam, rd, G.water.w > 0.5 ? 60.0 : 0.0, G), 4000.0); o.lin = 4000.0; return o; }
    float3 wp = worldPos(in.uv, d, G);
    float dist = length(wp - cam); rd = (wp - cam) / dist;
    float4 a = gA.read(px), nr = gN.read(px);
    float3 N = normalize(nr.xyz), V = -rd, albedo = a.rgb;
    float metal = a.a, rough = clamp(nr.w, 0.035, 1.0);
    // ray-traced shadow + AO at half size: take the neighbours that lie on the same surface
    float2 sa = float2(1.0);
    {
        float2 rs = G.res.xy / G.misc.y; float2 p = in.uv * rs - 0.5; float2 b = floor(p), f = p - b; float ws = 0.0; float2 acc = float2(0.0);
        for (int j = 0; j < 2; j++) for (int i = 0; i < 2; i++) {
            float2 q = clamp(b + float2(i, j), float2(0.0), rs - 1.0); float4 s = rt.read(uint2(q));
            float3 at = rayDir((float2(fullPx(uint2(q), G)) + 0.5) * G.res.zw, G) * s.z;
            float wt = (i == 0 ? 1.0 - f.x : f.x) * (j == 0 ? 1.0 - f.y : f.y) * coplanar(at - (wp - cam), N, dist) + 1e-4;
            acc += s.xy * wt; ws += wt;
        }
        sa = acc / ws;
    }
    float shadow = sa.x, ao = sa.y;
    bool vm = d > 0.9;
    if (vm) { shadow = G.post2.w; ao = 1.0; }
    float3 Ls = G.sunDir.xyz, tint = float3(1.0);
    int ns = int(G.counts.y);
    for (int i = 0; i < ns; i++) {     // gummies cast soft, tinted shadows: light passes through them
        float4 s = G.spheres[2 * i]; float3 di = s.xyz - wp; float l2 = dot(di, di), r2 = s.w * s.w, along = dot(di, Ls), reach = s.w + 0.1 + max(along, 0.0) * 0.045;
        if (l2 < r2 * 144.0) ao *= 1.0 - saturate(dot(N, di) / sqrt(l2)) * max(r2 / l2 - 1.0 / 144.0, 0.0) * 0.75;      // beyond twelve radii it would be half a percent
        if (along < -0.1 || l2 - along * along > reach * reach) continue;                                               // the way to the sun misses it and its soft rim
        float sh = sphShadow(wp + N * 0.03, Ls, s, 9.0);
        float core = 1.0 - sh; core *= core * core;
        tint *= mix(G.spheres[2 * i + 1].rgb * (0.42 + 1.0 * core), float3(1.0), sh);   // dim at the rim, bright in the middle, like light focused through candy
    }
    float3 f0 = mix(float3(0.04), albedo, metal), diff = albedo * (1.0 - metal);
    if (vm) { diff = diff * 1.35 + 0.006; f0 = max(f0, float3(0.05)); }
    float3 sun = G.sunColor.rgb * G.sunDir.w;
    float3 col = mix(shade(N, V, Ls, diff, f0, rough), diff * saturate(dot(N, Ls)) / M_PI_F, G.sunColor.w * 0.65) * sun * shadow * tint;   // the moon lights more than it glints, or every damp patch would have a white rim
    // light from all round: sky, whatever the sun and the lamps have bounced off, and far away the lamps themselves
    Spot at = spotOf(vm ? cam : wp, vm ? N * 0.2 : N, G); float near = lampsNear(dist, G);
    float4 lit = airOn(air, at, N, G); float3 irr = lit.rgb; if (near < G.air.x && G.counts.x > G.counts.z) irr += airFar(air, at, N, lit.a, G).rgb * (G.air.x - near);
    col += diff * irr * ao;
    // what a surface mirrors: sharp sky only where the sky can be seen from here
    float3 env = irr;
    if (rough < 0.72) {
        float3 R = reflect(rd, N); float4 r = airOn(air, at, R, G), far = airFar(air, at, R, r.a, G); r.rgb += far.rgb * (G.air.x - near);
        float3 above = softSky(R, G); if (rough < 0.55) above = mix(sky(R, G, false), above, saturate(rough * 2.5 - 0.375));
        env = mix(mirrored(above, R, r.rgb, far.a, G), r.rgb, saturate(rough * 2.0 - 0.44));
    }
    float3 Fe = f0 + (max(float3(1.0 - rough), f0) - f0) * pow(1.0 - saturate(dot(N, V)), 5.0);
    col += env * Fe * ao;
    int nf = int(G.counts.z), nl = near > 0.0 ? int(G.counts.x) : nf;
    for (int i = 0; i < nl; i++) {
        if (i >= nf && distance(G.lights[i].pos.xyz, cam) - G.lights[i].pos.w > dist) break;     // the lamps come sorted by how near to the eye their light begins
        float3 L, c = lightAt(i, wp, near, L, sheet, G); if (c.x + c.y + c.z > 0.0) col += shade(N, V, L, diff, f0, rough) * c * mix(ao, 1.0, 0.4);
    }
    if (vm) {   // hero lighting on the weapon: a key over the right shoulder and a cool rim, scaled by how bright the surroundings are
        float3 fw = rayDir(float2(0.5), G), rgt = normalize(rayDir(float2(1.0, 0.5), G) - rayDir(float2(0.0, 0.5), G)), up = cross(rgt, fw);
        float3 round = airOn(air, at, float3(0.0, 1.0, 0.0), G).rgb; round = mix(float3(luma(round)), round, 0.4);
        float3 lvl = max(round * float3(1.04, 1.0, 0.95) + sun * (0.05 + 0.13 * shadow), float3(0.14 / G.misc.z));
        col += shade(N, V, normalize(rgt * 0.45 + up * 0.85 - fw * 0.3), diff, f0, rough) * lvl * 2.4;
        col += shade(N, V, normalize(-rgt * 0.9 + up * 0.25 + fw * 0.35), diff, f0, rough) * lvl * float3(0.9, 0.97, 1.1) * 1.5;
        // worn edges and grimy creases, read from how the normals bend across neighbouring pixels
        int2 ip = int2(px), mxp = int2(G.res.xy) - 1;
        float3 nb[4]; const int2 off[4] = { int2(-2, 0), int2(2, 0), int2(0, -2), int2(0, 2) };
        for (int i = 0; i < 4; i++) { uint2 q = uint2(clamp(ip + off[i], int2(0), mxp)); nb[i] = gD.read(q) > 0.9 ? normalize(gN.read(q).xyz) : N; }
        float curv = dot(nb[1] - nb[0], rgt) + dot(nb[2] - nb[3], up);
        col = col * (1.0 - saturate(-curv * 1.3) * 0.5) + saturate(curv * 1.3) * lvl * (0.07 + 0.6 * f0);
    }
    float3 glow = max(gE.read(px).rgb, float3(0.0)); col += glow * pow(glow / max(max(glow.r, max(glow.g, glow.b)), 1e-4), float3(0.7));   // film bleaches bright things, so what shines starts out purer
    col = applyFog(col, cam, rd, dist, G);
    o.color = float4(clean(col), dist); o.lin = dist; return o;   // the distance is for the gummies, nothing blends with this alpha
}

// ───────────────────────── water ─────────────────────────
static float swell(float2 q, float t) { return vnoise(q * 0.45 + t * float2(0.18, 0.11)) * 0.9 + vnoise(float2(q.x * 0.8 - q.y * 0.6, q.x * 0.6 + q.y * 0.8) * 1.15 - t * float2(0.22, 0.14)) * 0.42 + vnoise(q * 3.1 + t * float2(-0.35, 0.4)) * 0.12; }
fragment float4 water_fs(FsIn in [[stage_in]], constant Globals& G [[buffer(0)]], texture2d<float> lin [[texture(0)]]) {
    float3 cam = G.camPos.xyz, rd = rayDir(in.uv, G);
    float wy = G.skyBot.w;
    if (abs(rd.y) < 1e-4) { discard_fragment(); return float4(0.0); }   // discarding alone does not stop the work
    float t = (wy - cam.y) / rd.y;
    float sd = lin.read(uint2(in.pos.xy)).r;
    if (t <= 0.0 || t > sd) { discard_fragment(); return float4(0.0); }
    float3 p = cam + rd * t;
    float2 q = p.xz; float tm = G.camPos.w;
    float e = 0.10 + t * 0.002, calm = 1.0 / (1.0 + t * 0.012);          // ripples too small to draw are smoothed away with distance
    float h0 = swell(q, tm); float2 slope = float2(swell(q + float2(e, 0.0), tm) - h0, swell(q + float2(0.0, e), tm) - h0) / e * 0.24 * calm;
    float3 n = normalize(float3(-slope.x, 1.0, -slope.y));
    bool below = cam.y < wy; if (below) n = -n;
    float fres = 0.02 + 0.98 * pow(1.0 - saturate(dot(n, -rd)), 5.0);
    float3 sun = G.sunColor.rgb * G.sunDir.w, light = G.open[2].rgb + sun * 0.3 * saturate(G.sunDir.y);
    if (below) { float3 deep = G.water.rgb * light; return float4(mix(deep * 2.0 + sky(float3(rd.x, abs(rd.y), rd.z), G, true) * 0.5, deep, fres), 0.85); }
    float way = sd - t, depth = way * abs(rd.y);                           // how much water the eye looks through, and how deep it is there
    float3 body = G.water.rgb * mix(float3(0.55, 0.62, 0.72) * (0.75 + 0.5 * vnoise(q * 0.035 + 5.0)), float3(1.6, 2.0, 1.8), exp(-depth * 0.55)) * light;
    float3 R = reflect(rd, n); R.y = abs(R.y); float3 col = mix(body, sky(R, G, false), fres); float alpha = saturate(fres + 1.0 - exp(-way * 0.34));
    // the sun (or moon) breaks up into sparks on facets that happen to tilt the right way
    float3 H = normalize(G.sunDir.xyz - rd); float2 tilt = H.xz / max(H.y, 0.05) + slope * 0.6; float lobe = exp(-dot(tilt, tilt) * 26.0);
    float2 g = q * (5.0 / (1.0 + t * 0.03)); float spark = vnoise(g + tm * float2(0.9, 0.5)) * vnoise(g * 1.7 - tm * float2(0.6, 1.1)); spark = smoothstep(0.34, 0.62, spark) * 5.0 + 0.12;
    col += sun * lobe * spark * (0.12 + fres); alpha = max(alpha, saturate(lobe * spark * 0.4));
    // lamps on the shore draw long streaks
    int first = int(G.counts.z), last = int(G.counts.x);
    for (int i = first; i < last; i++) {
        float3 v = G.lights[i].pos.xyz - p; float l2 = dot(v, v); float3 h = normalize(v / sqrt(l2) - rd); float2 k = h.xz / max(h.y, 0.05) + slope * 0.7;
        col += G.lights[i].color.rgb * exp(-dot(k, k) * 70.0) * fres * G.air.x * 26.0 / (30.0 + l2);
    }
    // foam where the water runs up against something
    float lace = fbm(q * 1.9 + slope * 2.0 + tm * float2(0.10, -0.07)), edge = 1.0 - smoothstep(0.0, 0.42 + 0.14 * sin(tm * 0.7 + lace * 9.0), depth);
    float foam = edge * smoothstep(0.42, 0.68, lace + edge * 0.28) * saturate(1.2 - t * 0.008);
    col = mix(col, light * 0.62, foam); alpha = max(alpha, foam * 0.9);
    return float4(applyFog(col, cam, rd, t, G), alpha);
}

// ───────────────────────── gummies: ray-marched jelly ─────────────────────────
struct GummyU { float4x4 invModel; float4x4 model; float4 color; float4 params; float4 eyes[3]; float4 prims[32]; };   // params: prim count, sun visibility, glow, scale; the last two prims are the corners of the box around it
struct GumIn { float4 pos [[position]]; float3 wpos; };
vertex GumIn gum_vs(uint vid [[vertex_id]], constant Globals& G [[buffer(0)]], constant GummyU& U [[buffer(1)]]) {
    const uint8_t idx[36] = { 1,3,7, 1,7,5,  0,4,6, 0,6,2,  2,6,7, 2,7,3,  0,1,5, 0,5,4,  4,5,7, 4,7,6,  0,2,3, 0,3,1 };
    uint c = idx[vid];
    float3 lp = mix(U.prims[30].xyz, U.prims[31].xyz, float3(c & 1, (c >> 1) & 1, (c >> 2) & 1));
    float4 wp = U.model * float4(lp, 1.0);
    GumIn o; o.pos = G.viewProj * wp; o.pos.z *= 0.9; o.wpos = wp.xyz; return o;
}
static float sdEll(float3 p, float3 r) { float k0 = length(p / r), k1 = length(p / (r * r)); return k0 * (k0 - 1.0) / max(k1, 1e-5); }
static float sdCap(float3 p, float3 a, float3 b, float r) { float3 pa = p - a, ba = b - a; float h = saturate(dot(pa, ba) / dot(ba, ba)); return length(pa - ba * h) - r; }
static float smin(float a, float b, float k) { float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
// How far off the jelly is, going by the parts whose bits are set.
static float gmap(float3 p, uint parts, constant GummyU& U) {
    float d = 1e9; int n = int(U.params.x);
    for (int i = 0; i < n; i++) {
        if (((parts >> uint(i)) & 1u) == 0u) continue;
        float4 a = U.prims[2 * i], b = U.prims[2 * i + 1]; float di = a.w > 0.5 ? sdCap(p, a.xyz, b.xyz, b.w) : sdEll(p - a.xyz, b.xyz); d = smin(d, di, 0.1);
    }
    return d;
}
// The parts a ray comes near enough to for them to show or to melt into another. The rest of the body need not be looked at on the way.
static uint partsBy(float3 p, float3 dir, constant GummyU& U) {
    uint parts = 0u; int n = int(U.params.x);
    for (int i = 0; i < n; i++) {
        float4 a = U.prims[2 * i], b = U.prims[2 * i + 1]; bool cap = a.w > 0.5; float r = (cap ? length(b.xyz - a.xyz) * 0.5 + b.w : max(b.x, max(b.y, b.z))) + 0.15;
        float3 c = (cap ? (a.xyz + b.xyz) * 0.5 : a.xyz) - p; c -= dir * max(dot(c, dir), 0.0); if (dot(c, c) < r * r) parts |= 1u << uint(i);
    }
    return parts;
}
struct GumOut { float4 color [[color(0)]]; float lin [[color(1)]]; float depth [[depth(any)]]; };
fragment GumOut gum_fs(GumIn in [[stage_in]], constant Globals& G [[buffer(0)]], constant GummyU& U [[buffer(1)]], texture2d<float> scene [[texture(0)]], texture3d<float> air [[texture(1)]], texture2d<float> sheet [[texture(2)]]) {
    float3 cam = G.camPos.xyz, rdw = normalize(in.wpos - cam);
    float3 ro = (U.invModel * float4(cam, 1.0)).xyz, rd = (U.invModel * float4(rdw, 0.0)).xyz;
    float sc = length(rd); rd /= sc;
    float3 i0 = (U.prims[30].xyz - ro) / rd, i1 = (U.prims[31].xyz - ro) / rd, lo = min(i0, i1), hi = max(i0, i1);
    float tn = max(max(lo.x, lo.y), max(lo.z, 0.0)), tf = min(hi.x, min(hi.y, hi.z));
    GumOut o; o.color = float4(0.0); o.lin = 0.0; o.depth = 0.0;
    tf = min(tf, (scene.read(uint2(in.pos.xy)).a * 1.002 + 0.02) * sc);          // whatever stands behind a wall need not be marched
    uint parts = partsBy(ro, rd, U);
    if (parts == 0u || tn > tf || (tn <= 0.0 && gmap(ro, parts, U) < 0.0016)) { discard_fragment(); return o; }   // nothing there, or the eye is inside it
    float t = tn; bool hit = false;
    for (int i = 0; i < 64; i++) { float d = gmap(ro + rd * t, parts, U); if (d < 0.0016) { hit = true; break; } t += d; if (t > tf) break; }
    if (!hit) { discard_fragment(); return o; }
    float3 p = ro + rd * t;
    const float2 k = float2(1.0, -1.0); const float e = 0.0025;
    float3 nl = normalize(k.xyy * gmap(p + k.xyy * e, parts, U) + k.yyx * gmap(p + k.yyx * e, parts, U) + k.yxy * gmap(p + k.yxy * e, parts, U) + k.xxx * gmap(p + k.xxx * e, parts, U));
    float3 wp = (U.model * float4(p, 1.0)).xyz;
    float3 N = normalize((float4(nl, 0.0) * U.invModel).xyz);    // inverse-transpose
    float4 clip = G.viewProj * float4(wp, 1.0);
    o.depth = clip.z / clip.w * 0.9; o.lin = length(wp - cam);

    float scale = U.params.w;
    float3 V = -rdw, L = G.sunDir.xyz, base = U.color.rgb;
    float NoV = saturate(dot(N, V)), NoL = dot(N, L);
    // Jelly is mostly clear and only faintly cloudy: light goes in and through far more than it bounces back.
    // So the look comes from depth: thin parts stay pale and let the world show, thick parts go deep and dark.
    float3 ext = -log(clamp(base, 0.04, 0.96)) + 0.8;                     // what a unit of jelly soaks up per channel, plus the cloudiness
    float dens = scale;
    // the view ray bends on the way in; follow it to see how much jelly it has to cross
    float3 rin = refract(rd, nl, 1.0 / 1.38); if (dot(rin, rin) < 0.5) rin = rd;
    parts = partsBy(p, rin, U); float ti = 0.03; for (int i = 0; i < 16; i++) { float d = gmap(p + rin * ti, parts, U); if (d > 0.0) break; ti += max(-d, 0.02); }
    // sunlight scattered toward the eye from three depths along that ray, each dimmed by the jelly it crossed going in and coming out
    float3 ll = normalize((U.invModel * float4(L, 0.0)).xyz);
    float3 lit = float3(0.0), qm = p;
    const float fr[3] = { 0.15, 0.5, 0.9 };
    for (int s = 0; s < 3; s++) {
        float ts = ti * fr[s]; float3 q = p + rin * ts; if (s == 1) qm = q;
        parts = partsBy(q, ll, U); float tl = 0.02; for (int i = 0; i < 6; i++) { float d = gmap(q + ll * tl, parts, U); if (d > 0.0) break; tl += max(-d, 0.05); }
        lit += exp(-ext * (ts + tl) * dens);
    }
    lit /= 3.0;
    float3 sun = G.sunColor.rgb * G.sunDir.w * U.params.y;
    float fwd = pow(saturate(dot(rdw, L) * 0.5 + 0.5), 5.0);             // looking toward the sun through the body: it glows
    float wrap = saturate((NoL + 0.7) / 1.7);
    float strength = 1.0 - exp(-0.9 * dens * ti);                         // more jelly along the ray, more of it to light up
    float3 scat = mix(float3(1.0), base, 0.55) * sun * lit * (0.15 + 0.12 * wrap + 0.9 * fwd) * strength;
    // light from all round, and what comes through from the far side: in the shade that is what makes them glow
    Spot at = spotOf(wp, N * 0.35, G); float near = lampsNear(o.lin, G); float4 front = airOn(air, at, N, G); float3 back = airOn(air, at, -N, G).rgb, irr = front.rgb;
    if (near < G.air.x && G.counts.x > G.counts.z) irr += airFar(air, at, N, front.a, G).rgb * (G.air.x - near);
    float3 through = (irr + back) * 0.5;
    float3 deep = mix(base, base * base, saturate(ti * dens * 0.45));     // thick jelly runs deeper in colour
    float occ = saturate(0.4 + 0.6 * gmap(p + nl * 0.1, 0xffffu, U) / 0.1);        // creases: neck, armpits, between the feet
    float cloud = 0.88 + 0.24 * vnoise(qm.xy * 4.3 + qm.z * 2.9);         // it is never perfectly even inside
    // point lights: muzzle flashes, blasts, street lamps
    float3 spec = float3(0.0), local = float3(0.0);
    int nf = int(G.counts.z), nlights = near > 0.0 ? int(G.counts.x) : nf;
    for (int i = 0; i < nlights; i++) {
        if (i >= nf && distance(G.lights[i].pos.xyz, cam) - G.lights[i].pos.w > o.lin) break;
        float3 Lp, lc = lightAt(i, wp, near, Lp, sheet, G); if (lc.x + lc.y + lc.z <= 0.0) continue;
        local += lc * (0.07 + 0.2 * saturate((dot(N, Lp) + 0.7) / 1.7) + 0.2 * pow(saturate(-dot(N, Lp)), 2.0));
        spec += lc * D_GGX(saturate(dot(N, normalize(V + Lp))), 0.09) * 0.02 * saturate(dot(N, Lp));
    }
    // what is behind, bent through the body and smeared by it: sharper at the thin edges
    float3 we = (U.model * float4(p + rin * ti, 1.0)).xyz + normalize((U.model * float4(rin, 0.0)).xyz) * 0.5 * scale;
    float4 ce = G.viewProj * float4(we, 1.0);
    float2 suv = clamp(uvOf(ce.xy / ce.w), float2(0.002), float2(0.998));
    float br = clamp(ti * dens, 0.0, 1.6) * 0.017 * scale / max(o.lin * 0.14, 1.0);
    float ang = hash21(in.pos.xy + G.misc.x * 7.3) * 6.2831853;
    float2 asp = float2(G.res.y / G.res.x, 1.0);
    float3 behind = scene.sample(sLin, suv).rgb * 0.25;
    for (int i = 0; i < 6; i++) { float a = ang + float(i) * 1.0472; behind += scene.sample(sLin, clamp(suv + float2(cos(a), sin(a)) * asp * br * ((i & 1) == 0 ? 1.0 : 0.55), float2(0.002), float2(0.998))).rgb * 0.125; }
    float3 Tv = exp(-ext * ti * dens);
    float edge = pow(1.0 - NoV, 2.5);
    through += float3(luma(through)) * 0.3 + 0.02 / G.misc.z;              // jelly gathers light from everywhere, so it is never quite dark inside
    float3 body = (scat + (deep * mix(irr, through, 0.5) * 1.15 + base * local) * strength * occ + base * through * (0.26 + 0.34 * exp(-ti * dens * 1.5))) * cloud + behind * Tv + base * (irr * 0.5 + sun * 0.05) * edge;
    // the skin: a soft waxy sheen with a small wet glint on top, not a mirror
    float3 R = reflect(rdw, N);
    float4 r = airOn(air, at, R, G); float3 refl = mirrored(softSky(R, G) * 0.7, R, r.rgb, airFar(air, at, R, r.a, G).a, G);
    float fres = 0.03 + 0.6 * pow(1.0 - NoV, 5.0);
    float3 H = normalize(V + L); float NoH = saturate(dot(N, H));
    spec += sun * (D_GGX(NoH, 0.1) * 0.016 + D_GGX(NoH, 0.3) * 0.03) * saturate(NoL);
    body += base * G.sunColor.w * (0.03 + 0.1 * edge);                    // after dark they keep a faint glow of their own, so they still read
    float3 col = mix(body, refl, fres) + spec + base * U.params.z + U.color.w * (base * 2.6 + 0.25) * (0.45 + 0.9 * edge) / G.misc.z;   // hit: it lights up from inside, in its own colour
    for (int i = 0; i < 3; i++) if (length((p - U.eyes[i].xyz) / U.eyes[i].w) < 1.0) col = mix(float3(0.006), refl, fres * 0.6) + spec;
    col = applyFog(col, cam, rdw, o.lin, G);
    o.color = float4(col, 1.0); return o;
}

// ───────────────────────── sprites: sparks, smoke, tracers, beams ─────────────────────────
struct Sprite { packed_float3 pos; float size; float4 color; packed_float3 axis; float kind; };   // kind: 0 glow, 1 smoke, 2 streak along axis
struct SpOut { float4 pos [[position]]; float2 uv; float4 color [[flat]]; float kind [[flat]]; float dist; };
vertex SpOut sp_vs(uint vid [[vertex_id]], uint iid [[instance_id]], constant Globals& G [[buffer(0)]], const device Sprite* sprites [[buffer(1)]]) {
    Sprite s = sprites[iid];
    float2 c = float2(vid == 1 || vid == 2 || vid == 4 ? 1.0 : -1.0, vid == 2 || vid == 4 || vid == 5 ? 1.0 : -1.0);
    float3 cam = G.camPos.xyz, pos = float3(s.pos), toCam = normalize(cam - pos), wp;
    if (s.kind > 1.5) { float3 ax = float3(s.axis); float3 side = normalize(cross(ax, toCam)) * s.size; wp = pos + ax * (c.y * 0.5 + 0.5) + side * c.x; }
    else { float3 right = normalize(cross(float3(0, 1, 0), toCam)), up = cross(toCam, right); wp = pos + (right * c.x + up * c.y) * s.size; }
    SpOut o; o.pos = G.viewProj * float4(wp, 1.0); o.pos.z *= 0.9; o.uv = c; o.color = s.color; o.kind = s.kind; o.dist = length(wp - cam); return o;
}
fragment float4 sp_fs(SpOut in [[stage_in]], texture2d<float> lin [[texture(0)]]) {
    float soft = saturate((lin.read(uint2(in.pos.xy)).r - in.dist) * 2.5 + 0.2);
    if (in.kind > 1.5) { float a = (1.0 - abs(in.uv.x)); a *= a; float cap = smoothstep(1.0, 0.8, abs(in.uv.y)); return float4(in.color.rgb * a * cap * in.color.a * soft, 0.0); }
    float r = length(in.uv); if (r > 1.0) discard_fragment();
    if (in.kind > 0.5) { float a = (1.0 - r) * (1.0 - r) * in.color.a * soft; return float4(in.color.rgb * a, a); }
    float a = pow(1.0 - r, 2.2) * in.color.a * soft; return float4(in.color.rgb * a, 0.0);
}

// ───────────────────────── temporal anti-aliasing ─────────────────────────
fragment float4 taa_fs(FsIn in [[stage_in]], constant Globals& G [[buffer(0)]], texture2d<float> cur [[texture(0)]], texture2d<float> hist [[texture(1)]], texture2d<float> lin [[texture(2)]], depth2d<float> gD [[texture(3)]]) {
    int2 px = int2(in.pos.xy), mx = int2(G.res.xy) - 1;
    float3 c = clean(cur.read(uint2(px)).rgb), mn = c, mxc = c;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) { float3 s = clean(cur.read(uint2(clamp(px + int2(x, y), int2(0), mx))).rgb); mn = min(mn, s); mxc = max(mxc, s); }
    if (G.post2.y < 0.5) return float4(c, 1.0);
    float dist = lin.read(uint2(px)).r;
    float3 wp = G.camPos.xyz + rayDir(in.uv, G) * dist;
    float2 puv = gD.read(uint2(px)) > 0.9 ? in.uv : prevUv(in.uv, wp, G);
    if (any(puv < 0.0) || any(puv > 1.0)) return float4(c, 1.0);
    float3 h = clamp(hist.sample(sLin, puv).rgb, mn, mxc);
    float b = G.post2.z, wc = b / (1.0 + luma(c)), wh = (1.0 - b) / (1.0 + luma(h));
    return float4((c * wc + h * wh) / (wc + wh), 1.0);
}

// ───────────────────────── bloom, tone mapping, grade ─────────────────────────
fragment float4 down_fs(FsIn in [[stage_in]], constant float4& P [[buffer(0)]], texture2d<float> src [[texture(0)]]) {
    float2 t = 1.0 / float2(src.get_width(), src.get_height());
    float3 a = src.sample(sLin, in.uv + t * float2(-1, -1)).rgb, b = src.sample(sLin, in.uv + t * float2(1, -1)).rgb, c = src.sample(sLin, in.uv + t * float2(-1, 1)).rgb, d = src.sample(sLin, in.uv + t * float2(1, 1)).rgb;
    if (P.x > 0.5) {   // first step: keep only what is bright, and weigh down single hot pixels
        float wa = 1.0 / (1.0 + luma(a)), wb = 1.0 / (1.0 + luma(b)), wc = 1.0 / (1.0 + luma(c)), wd = 1.0 / (1.0 + luma(d));
        float3 m = (a * wa + b * wb + c * wc + d * wd) / (wa + wb + wc + wd);
        float l = luma(m); return float4(m * smoothstep(P.y, P.y * 2.2, l), 1.0);
    }
    return float4((a + b + c + d) * 0.25, 1.0);
}
// Film: a gentle toe that keeps shadows readable, a straight middle and a long shoulder. Half of it works on each channel alone, so bright colours go pale the way they do on film; half on the brightest one, which keeps them pure.
static float3 film(float3 c) {
    float m = max(c.r, max(c.g, c.b)), k = m * (1.71 * m + 0.197) / (m * (1.6 * m + 1.048) + 0.2103);
    return saturate(mix(c * (1.71 * c + 0.197) / (c * (1.6 * c + 1.048) + 0.2103), c * (k / max(m, 1e-4)), 0.45));
}
fragment float4 final_fs(FsIn in [[stage_in]], constant Globals& G [[buffer(0)]], texture2d<float> hdr [[texture(0)]], texture2d<float> b0 [[texture(1)]], texture2d<float> b1 [[texture(2)]], texture2d<float> b2 [[texture(3)]], texture2d<float> b3 [[texture(4)]]) {
    float tm = G.camPos.w, wob = G.water.w;
    float2 uv = in.uv + wob * 0.004 * float2(sin(in.uv.y * 38.0 + tm * 3.0), cos(in.uv.x * 34.0 + tm * 2.6));
    float2 dv = uv - 0.5; float r2 = dot(dv, dv);
    float2 off = dv * (G.post.w + wob * 0.004) * (0.4 + r2 * 6.0);
    float3 c = float3(hdr.sample(sLin, uv + off).r, hdr.sample(sLin, uv).g, hdr.sample(sLin, uv - off).b);
    {
        float2 t1 = 1.0 / G.res.xy; float3 ctr = hdr.sample(sLin, uv).rgb;
        float3 nb = (hdr.sample(sLin, uv + float2(t1.x, 0.0)).rgb + hdr.sample(sLin, uv - float2(t1.x, 0.0)).rgb + hdr.sample(sLin, uv + float2(0.0, t1.y)).rgb + hdr.sample(sLin, uv - float2(0.0, t1.y)).rgb) * 0.25;
        c = max(c + (ctr - nb) * 0.75 / (1.0 + max(luma(ctr), luma(nb))), float3(0.0));
    }
    float3 bloom = b0.sample(sLin, uv).rgb * 0.5 + b1.sample(sLin, uv).rgb * 0.3 + b2.sample(sLin, uv).rgb * 0.2 + b3.sample(sLin, uv).rgb * 0.12;
    c += bloom * G.misc.w;
    c *= G.misc.z;
    c = mix(c, c * float3(1.18, 0.86, 1.3) + float3(0.02, 0.0, 0.035), G.post.y * (0.35 + r2 * 1.6));   // sugar rush
    c = mix(c, c * float3(0.6, 0.95, 1.0), wob * 0.6);
    c = film(c);
    float l = luma(c);
    c = max(mix(float3(l), c, G.post.x), 0.0) * mix(G.cool.rgb, G.warm.rgb, smoothstep(0.0, 0.5, l));
    c *= 1.0 - (G.post2.x + wob * 0.3) * smoothstep(0.12, 0.62, r2);
    c = mix(c, float3(0.95, 0.04, 0.12) * (0.3 + l), saturate(G.post.z) * 0.8 * smoothstep(0.1, 0.55, r2));
    c = pow(saturate(c), float3(1.0 / 2.2)); c = mix(c, c * c * (3.0 - 2.0 * c), 0.32);
    c += (hash21(in.pos.xy + fract(tm) * 91.7) - 0.5) * (1.6 / 255.0);   // dither after encoding, so it never shows as grain in the dark
    return float4(saturate(c), 1.0);
}

// ───────────────────────── interface ─────────────────────────
struct UiVert { packed_float2 pos; packed_float2 uv; uint color; packed_float4 shape; };   // shape: half size xy, corner radius, mode (0 box, 1 text, 2 ring)
struct UiOut { float4 pos [[position]]; float2 uv; float4 color; float4 shape [[flat]]; };
vertex UiOut ui_vs(uint vid [[vertex_id]], const device UiVert* verts [[buffer(0)]], constant float4& screen [[buffer(1)]]) {
    UiVert v = verts[vid]; UiOut o;
    o.pos = float4(float2(v.pos) * screen.zw * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    o.uv = float2(v.uv); o.color = unpack_unorm4x8_to_float(v.color); o.shape = float4(v.shape); return o;
}
fragment float4 ui_fs(UiOut in [[stage_in]], texture2d<float> font [[texture(0)]]) {
    float4 c = in.color;
    if (in.shape.w > 0.5 && in.shape.w < 1.5) { c.a *= font.sample(sLin, in.uv).r; }
    else {
        float2 q = abs(in.uv) - in.shape.xy + in.shape.z;
        float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - in.shape.z;
        if (in.shape.w < -0.5) {   // five-pointed star of radius shape.x
            const float2 k1 = float2(0.809016994375, -0.587785252292), k2 = float2(-0.809016994375, -0.587785252292);
            float2 p = float2(abs(in.uv.x), -in.uv.y); float r = in.shape.x * 0.94;
            p -= 2.0 * max(dot(k1, p), 0.0) * k1; p -= 2.0 * max(dot(k2, p), 0.0) * k2;
            p.x = abs(p.x); p.y -= r;
            float2 ba = 0.47 * float2(-k1.y, k1.x) - float2(0.0, 1.0);
            float h = clamp(dot(p, ba) / dot(ba, ba), 0.0, r);
            d = length(p - ba * h) * sign(p.y * ba.x - p.x * ba.y) - in.shape.x * 0.05;
        }
        float aa = saturate(0.5 - d);
        if (in.shape.w > 1.5) aa *= saturate(d + (in.shape.w - 1.0) + 0.5);   // ring of the given thickness
        c.a *= aa;
    }
    return float4(c.rgb * c.a, c.a);
}
// plain copy, used when the internal image is already at window size
fragment float4 copy_fs(FsIn in [[stage_in]], texture2d<float> src [[texture(0)]]) { return src.sample(sLin, in.uv); }
