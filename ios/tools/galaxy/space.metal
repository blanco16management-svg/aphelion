#include <metal_stdlib>
using namespace metal;
// Everything is drawn from white dots. The ball is Aphelion's own (ios/App/Dots/Ball.swift), put into space.
struct U { float4 eye, right, up, front; float4 view;  /* w, h, focal, pixels per point */ float4 clock; /* time, wave age, wave power, focus distance */ float4 a, b, c, d; float4 zone; /* middle and half size, in pixels */ float4 calm; /* how quiet */ float4 tint; /* color, and how much of it */ float4 g, g2; /* the galaxy: turned, opened, swirl, number; gas, stars, light */ };
struct Dot { packed_float3 at; float late, own; };
struct Orb { packed_float3 at; float radius, gather, hollow, light, turn, spin, lean, late, burst; packed_float3 color; };
struct Out { float4 at [[position]]; float size [[point_size]]; float wide; float alpha; float soft; float3 color; };
constant float NEAR = 0.02;
static float hash(uint n) { n = (n << 13u) ^ n; n = n * (n * n * 15731u + 789221u) + 1376312589u; return float(n & 0x7fffffffu) / 2147483647.0; }
static float3 seen(float3 w, constant U &u) { w -= u.eye.xyz; return float3(dot(w, u.right.xyz), dot(w, u.up.xyz), dot(w, u.front.xyz)); }
static Out gone() { Out o; o.at = float4(9, 9, 0, 1); o.size = 0; o.wide = 1; o.alpha = 0; o.soft = 1; o.color = 1; return o; }
// A dot at p (as the camera sees it), size in pixels. Smaller than a pixel turns into fainter; out of focus turns into wider and fainter.
static Out put(float3 p, float size, float alpha, constant U &u, float lens = 1) {
    if (p.z < NEAR * 2) return gone();
    float coc = min(lens * u.d.w * u.view.z * abs(1 / p.z - 1 / u.clock.w), u.view.y * 0.045), wide = size + coc;
    alpha *= pow(size / wide, 1.7) * smoothstep(NEAR * 2, 0.5, p.z);
    if (wide < 1.8) { alpha *= (wide * wide) / 3.24; wide = 1.8; }
    Out o; o.at = float4(p.x / p.z * u.view.z * 2 / u.view.x, p.y / p.z * u.view.z * 2 / u.view.y, 1 - NEAR / p.z, 1);
    float2 q = abs(float2(p.x, p.y) / p.z * u.view.z - u.zone.xy) / max(u.zone.zw, 1.0); alpha *= 1 - u.calm.x * (1 - smoothstep(0.75, 1.45, length(q * q)));
    if (alpha < 0.002 || abs(o.at.x) > 1.2 || abs(o.at.y) > 1.3) return gone();
    o.size = min(wide + 1, 500.0); o.wide = o.size; o.alpha = min(alpha, 1.0); o.soft = 1 + coc * 0.12; o.color = 1; return o;
}
fragment float4 dot_draw(Out in [[stage_in]], float2 c [[point_coord]]) {
    float r = length(c - 0.5) * in.wide, a = in.alpha * saturate((in.wide * 0.5 - r) / in.soft);
    return float4(in.color * a, a);
}
// a.x: how far the galaxy has opened, a.y: how much it still swirls. For lone orbs both are 1 and 0.
vertex Out orb_place(uint i [[vertex_id]], uint n [[instance_id]], const device Dot *dots [[buffer(0)]], const device Orb *orbs [[buffer(1)]], constant U &u [[buffer(2)]]) {
    Dot d = dots[i]; Orb o = orbs[n]; float time = u.clock.x;
    float3 at = float3(o.at); if (u.g.x != 0) { float cs = cos(u.g.x), sn = sin(u.g.x); at = float3(at.x * cs - at.z * sn, at.y, at.x * sn + at.z * cs); }
    if (u.a.x < 1) { float k = saturate(u.a.x * (1.25 - o.late * 0.25)), s = u.a.y * (1 - k) * (1 - k), cs = cos(s), sn = sin(s); at = float3(at.x * cs - at.z * sn, at.y, at.x * sn + at.z * cs) * k; }
    float3 mid = seen(at, u); if (u.a.x < 1) o.radius *= sqrt(saturate(u.a.x * 1.1));
    if (mid.z < -o.radius) return gone();
    float far = max(mid.z, 0.05), R = u.view.z * o.radius / far, Rpt = R / u.view.w;
    float q = o.turn + time * o.spin, c = cos(q), s = sin(q), up = 0.348 + o.lean, cy = cos(up), sy = sin(up);
    float f = saturate((o.gather - d.late * 0.45) / 0.55), e = f * f * (3 - 2 * f);
    float m = 1 + (1 - e) * (0.12 + d.late * 0.62) + (1 - e) * 0.05 * sin(time + d.own) + o.hollow * 0.012 * sin(time * 0.7 + d.own);
    float X = d.at[0] * c + d.at[2] * s, Z = d.at[2] * c - d.at[0] * s, Y = d.at[1] * cy - Z * sy, z = d.at[1] * sy + Z * cy, depth = (z + 1.7) / 2.7;
    float w = (1 - Y) / 2 - (u.clock.y * 1.55 - 0.12), lift = u.clock.z * exp(-u.clock.y * 1.5) * exp(-w * w * 34);
    m += lift * 0.13 + o.burst * (0.6 + d.late * 3.4);
    float3 p = mid + float3(X, -Y, -z) * m * o.radius;
    float edge = saturate((length(float2(X, Y)) - 0.30) / 0.62), ring = edge * edge * (3 - 2 * edge);
    float bright = (0.2 + e * 0.62) * (0.18 + depth * depth * 1.05), quiet = 0.78 * (0.10 + depth * depth * 0.90) * (0.30 + 0.70 * ring) * (0.35 + 0.65 * e);
    float size = sqrt(max(Rpt, 0.0) / 121) * (1.75 + depth * 2.5) * (1 - o.hollow * 0.22) * u.view.w * far / max(p.z, 0.05) * min(1.0, 0.30 + 0.70 * Rpt / 90);
    float alpha = (mix(bright, quiet, o.hollow) + lift * 0.5 * depth) * o.light * u.a.z;
    if (u.a.w > 0) alpha *= exp(-far * u.a.w);
    Out g = put(p, size, alpha, u); g.color = float3(o.color); return g;
}
// The small ones that follow you: b.xyz where, b.w how large that world is. c: how many are left (1 to 0), how much they rush at you, light, how many kinds of paths.
vertex Out swarm_place(uint i [[vertex_id]], constant U &u [[buffer(2)]]) {
    float h1 = hash(i * 7 + 1), h2 = hash(i * 7 + 2), h3 = hash(i * 7 + 3), h4 = hash(i * 7 + 4), h5 = hash(i * 7 + 5), time = u.clock.x;
    float a = 1.32 + 2.7 * pow(h1, 1.7), way = h2 * 6.2832 + time * 0.95 * pow(a, -1.5) * (h5 > 0.12 ? 1 : -1);
    uint band = uint(h3 * 5); float tip = float(band) * 0.62 + (h4 - 0.5) * 0.16, node = float(band) * 2.1 + (h5 - 0.5) * 0.12;
    float3 p = float3(cos(way), 0, sin(way)) * a; p.y += (h4 - 0.5) * 0.10 * a;
    p = float3(p.x, p.y * cos(tip) - p.z * sin(tip), p.y * sin(tip) + p.z * cos(tip)); p = float3(p.x * cos(node) - p.z * sin(node), p.y, p.x * sin(node) + p.z * cos(node));
    float left = smoothstep(0.0, 0.32, h5 * 0.68 + 0.32 - u.c.x), die = 1 - left;
    p *= u.b.w * (1 + die * die * 1.6);
    float3 w = u.b.xyz + p;
    float rush = saturate(u.c.y * 1.6 - h2 * 0.6); rush = rush * rush * (3 - 2 * rush);
    float3 want = u.eye.xyz + u.front.xyz * (0.9 + 1.9 * h1) + u.right.xyz * (h4 - 0.5) * 4.2 + u.up.xyz * (h5 - 0.5) * 2.5; w = mix(w, want, rush * 0.93);
    float3 v = seen(w, u);
    Out g = put(v, u.view.z * (0.0085 + 0.010 * h4) * u.b.w / max(v.z, 0.05), (0.22 + 0.62 * h1 * h4 + 0.2 * rush) * left * u.c.z, u); if (u.tint.w > 0) { uint k = uint(hash(i * 7 + 6) * 5.2); float3 c = k == 0 ? float3(0.93, 0.29, 0.24) : k == 1 ? float3(0.99, 0.76, 0.10) : k == 2 ? float3(0.24, 0.70, 0.36) : k == 3 ? float3(0.29, 0.55, 0.98) : float3(1); g.color = mix(float3(1), c, u.tint.w); } return g;
}
// A coin: two rims and two faces. b.xyz where, b.w how large, c.x how far it has turned, c.y its tilt, c.z light.
vertex Out coin_place(uint i [[vertex_id]], constant U &u [[buffer(2)]]) {
    float3 p; float side = (i & 1) ? 1 : -1, big = 1; uint k = i / 2;
    if (k < 110) { float q = float(k) / 110 * 6.2832; p = float3(cos(q), sin(q), side * 0.085); big = 1.25; }
    else if (k < 200) { float q = float(k - 110) / 90 * 6.2832; p = float3(cos(q) * 0.82, sin(q) * 0.82, side * 0.085); }
    else { float n = float(k - 200) + 0.5, r = sqrt(n / 240) * 0.70, q = n * 2.399963; p = float3(cos(q) * r, sin(q) * r, side * 0.085); big = 0.9; }
    float c = cos(u.c.x), s = sin(u.c.x); float3 n = float3(0, 0, side); n = float3(n.x * c + n.z * s, 0, n.z * c - n.x * s);
    p = float3(p.x * c + p.z * s, p.y, p.z * c - p.x * s); float ct = cos(u.c.y), st = sin(u.c.y); p = float3(p.x * ct - p.y * st, p.x * st + p.y * ct, p.z);
    float3 v = seen(u.b.xyz, u) + float3(p.x, p.y, -p.z) * u.b.w; float face = 0.35 + 0.65 * saturate(n.z);
    Out g = put(v, u.view.z * 0.026 * u.b.w * big / max(v.z, 0.05), face * u.c.z * 0.95, u); g.color = mix(float3(1), u.tint.rgb, u.tint.w); return g;
}
// Far away stars that never come closer, and dust near the camera that shows how fast it moves. b.x: how much of each, b.y: size of the box of dust.
vertex Out star_place(uint i [[vertex_id]], constant U &u [[buffer(2)]]) {
    float h1 = hash(i * 5 + 11), h2 = hash(i * 5 + 12), h3 = hash(i * 5 + 13), h4 = hash(i * 5 + 14);
    if (i < 5000) { float y = h1 * 2 - 1, r = sqrt(1 - y * y), q = h2 * 6.2832; float3 w = float3(r * cos(q), y, r * sin(q)) * 900;
        float3 v = float3(dot(w, u.right.xyz), dot(w, u.up.xyz), dot(w, u.front.xyz)); return put(v, (0.7 + 2.0 * h3 * h3 * h3) * u.g2.w, (0.10 + 0.55 * h4 * h4) * u.b.x, u, 0); }
    float L = u.b.y; float3 w = float3(h1, h2, h3) * L; w = fract((w - u.eye.xyz) / L) * L - L / 2; float3 v = float3(dot(w, u.right.xyz), dot(w, u.up.xyz), dot(w, u.front.xyz));
    return put(v, u.view.z * L * 0.00022 / max(v.z, 0.05), (0.15 + 0.5 * h4) * u.b.z * (1 - smoothstep(L * 0.3, L * 0.5, length(v))), u, 0);
}
// From a place in the galaxy to a place in the logo. b.x: how far they have come, b.y: distance of the logo, b.z: light, b.w how much the dots have grown together.
struct Way { packed_float3 from; float late; packed_float2 to; float own, size; };
vertex Out way_place(uint i [[vertex_id]], const device Way *ways [[buffer(0)]], constant U &u [[buffer(2)]]) {
    Way w = ways[i]; float k = saturate((u.b.x - w.late * 0.5) / 0.5), e = k * k * k * (k * (k * 6 - 15) + 10);
    float s = (1 - e) * 1.0, cs = cos(s), sn = sin(s); float3 a = seen(float3(w.from[0] * cs - w.from[2] * sn, w.from[1], w.from[0] * sn + w.from[2] * cs), u), b = float3(w.to[0], w.to[1], 0) * (u.view.y / 2160) / u.view.z * u.b.y; b.z = u.b.y;
    a.xy *= u.b.y / max(a.z, 1.0); a.z = u.b.y; float3 p = mix(a, b, e); p.xy += float2(sin(w.own * 3 + u.clock.x), cos(w.own * 5 + u.clock.x)) * 0.02 * u.b.y * e * (1 - e);
    Out g = put(p, mix(1.6 * u.view.y / 1080 * (0.6 + w.size), 2.2 * u.view.y / 1080 + u.b.w * 9 * u.view.y / 1080, e), mix(0.25 + 0.4 * w.size, 0.92, e) * u.b.z, u, 0); float far = length(float2(w.from[0], w.from[2])); float3 c = far < 20 ? float3(1.0, 0.80, 0.56) : w.own > 5.5 ? float3(1.0, 0.45, 0.55) : w.own > 3.6 ? float3(1.0, 0.88, 0.74) : float3(0.60, 0.77, 1.0); g.color = mix(c, float3(1), smoothstep(0.55, 1.0, e)); return g;
}
// Words breaking into dots at the drop. b.x: time since, b.y: light.
vertex Out break_place(uint i [[vertex_id]], const device packed_float2 *spots [[buffer(0)]], constant U &u [[buffer(2)]]) {
    float h1 = hash(i * 3 + 5), h2 = hash(i * 3 + 6), h3 = hash(i * 3 + 7), t = u.b.x; float2 s = float2(spots[i]); float D = 3, z = D / (1 + t * (1.5 + 7 * h1));
    float3 p = float3(s / u.view.z * D * (1 + t * (0.6 + 2 * h2)), z); p.xy += (float2(h2, h3) - 0.5) * t * 1.4;
    Out g = put(p, 2.6 * u.view.y / 1080 * D / z * 0.55, (0.9 - 0.4 * h3) * u.b.y * saturate(1.15 - t * 0.9), u, 0); float3 c = h2 < 0.4 ? float3(0.60, 0.77, 1.0) : h2 < 0.7 ? float3(1.0, 0.82, 0.60) : h2 < 0.82 ? float3(1.0, 0.45, 0.55) : float3(1); g.color = mix(float3(1), c, saturate(t * 4)); return g;
}
// Flat things in space: screens, bodies. And words, which stay flat on the picture.
struct Flat { float4x4 model; float4 box; /* half width, half height, corner, light */ float4 color; float4 uv; float4 kind; /* 1 picture, 0 color; hairline */ };
struct Skin { float4 at [[position]]; float2 p, uv; };
vertex Skin flat_place(uint i [[vertex_id]], constant Flat &f [[buffer(0)]], constant U &u [[buffer(2)]]) {
    float2 k = float2(i & 1, i >> 1) * 2 - 1, p = k * (f.box.xy + 0.01); float3 v = seen((f.model * float4(p, 0, 1)).xyz, u);
    Skin o; o.at = float4(v.x * u.view.z * 2 / u.view.x, v.y * u.view.z * 2 / u.view.y, v.z - NEAR, v.z); o.p = p; float2 t = p / f.box.xy * 0.5 + 0.5; o.uv = mix(f.uv.xy, f.uv.zw, float2(t.x, 1 - t.y)); return o;
}
fragment float4 flat_draw(Skin in [[stage_in]], constant Flat &f [[buffer(0)]], texture2d<float> pic [[texture(0)]]) {
    constexpr sampler s(filter::linear, mip_filter::linear, address::clamp_to_edge, max_anisotropy(8));
    float2 q = abs(in.p) - f.box.xy + f.box.z; float dist = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - f.box.z, w = max(fwidth(dist), 1e-6), a = saturate(0.5 - dist / w);
    float3 c = f.kind.x > 0.5 ? pic.sample(s, in.uv).rgb : f.color.rgb; if (f.kind.y > 0) c = mix(c, f.color.rgb, saturate(1.5 + (dist) / w) * f.kind.y);
    a *= f.box.w; if (a < 0.004) discard_fragment(); return float4(c * a, a);
}
struct Word { float4 rect; /* x, y, w, h in pixels from the middle */ float4 look; /* light, 0, 0, 0 */ };
vertex Skin word_place(uint i [[vertex_id]], constant Word &w [[buffer(0)]], constant U &u [[buffer(2)]]) {
    float2 k = float2(i & 1, i >> 1); Skin o; float2 p = w.rect.xy + k * w.rect.zw; o.at = float4(p.x * 2 / u.view.x, p.y * 2 / u.view.y, 0, 1); o.p = k; o.uv = float2(k.x, 1 - k.y); return o;
}
fragment float4 word_draw(Skin in [[stage_in]], constant Word &w [[buffer(0)]], texture2d<float> pic [[texture(0)]]) {
    constexpr sampler s(filter::linear, mip_filter::linear, address::clamp_to_zero); float a = pic.sample(s, in.uv).r * w.look.x; return float4(float3(0.969, 0.973, 0.973) * a, a);
}
// Adding up moments into one frame, in linear light, as a shutter does.
vertex Skin full_place(uint i [[vertex_id]]) { float2 k = float2((i << 1) & 2, i & 2); Skin o; o.at = float4(k * 2 - 1, 0, 1); o.uv = float2(k.x, 1 - k.y); o.p = k; return o; }
fragment float4 add_draw(Skin in [[stage_in]], texture2d<float> pic [[texture(0)]], constant float &share [[buffer(0)]]) { return float4(pow(max(pic.read(uint2(in.at.xy)).rgb, 0), 2.2) * share, share); }
fragment float4 end_draw(Skin in [[stage_in]], texture2d<float> pic [[texture(0)]], constant float2 &look [[buffer(0)]]) {
    uint2 q = uint2(in.at.xy); float3 c = pow(pic.read(q).rgb, 1 / 2.2) * look.x; float n = hash(q.x + q.y * 4099 + uint(look.y) * 7919) + hash(q.x * 3 + q.y * 5003 + uint(look.y) * 104729) - 1; return float4(c + n / 255 * 0.75, 1);
}
// A single dot. b: x and y in pixels from the middle, size in pixels, light.
vertex Out one_place(uint i [[vertex_id]], constant U &u [[buffer(2)]]) { Out o; o.at = float4(u.b.x * 2 / u.view.x, u.b.y * 2 / u.view.y, 0, 1); o.size = u.b.z + 1; o.wide = o.size; o.alpha = u.b.w; o.soft = 1; o.color = mix(float3(1), u.tint.rgb, u.tint.w); return o; }
