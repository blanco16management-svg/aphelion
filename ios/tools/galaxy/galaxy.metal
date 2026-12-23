// The colored galaxy: a map of gas, old stars, birth clouds and dust, seen from the side by walking along each line of sight, with 1.8 million single stars in it.
// Everything here is in linear light and may be brighter than white; sky_draw brings it back.
constant float REACH = 132; // the map covers this far from the middle, both ways
static float2 rot(float2 p, float a) { float c = cos(a), s = sin(a); return float2(p.x * c - p.y * s, p.x * s + p.y * c); }
static float grain(int x, int y, uint k) { uint n = uint(x) * 374761393u + uint(y) * 668265263u + k * 2246822519u; n = (n ^ (n >> 13)) * 1274126177u; n ^= n >> 16; n *= 2654435769u; return float((n ^ (n >> 15)) & 0xffffff) / 16777215.0; }
static float noise(float2 p, uint k, int per = 0) { // per: repeats this often in y
    int2 i = int2(floor(p)); float2 f = p - floor(p); f = f * f * f * (f * (f * 6 - 15) + 10); int a = i.y, b = i.y + 1; if (per > 0) { a = ((a % per) + per) % per; b = ((b % per) + per) % per; }
    return mix(mix(grain(i.x, a, k), grain(i.x + 1, a, k), f.x), mix(grain(i.x, b, k), grain(i.x + 1, b, k), f.x), f.y);
}
static float cloud(float2 p, uint k, int n) { float s = 0, w = 0.5, t = 0; for (int i = 0; i < n; i++) { s += noise(p, k + i) * w; t += w; w *= 0.52; p = rot(p, 0.6) * 2.03; } return s / t; }
static float strand(float2 p, uint k, int per, int n) { float s = 0, w = 0.5, t = 0, was = 1; for (int i = 0; i < n; i++) { float r = 1 - abs(noise(p, k + i, per) * 2 - 1); r *= r; s += r * w * (0.35 + 0.65 * was); t += w; was = r; w *= 0.56; p *= 2; per *= 2; } return s / t; }
kernel void map_make(texture2d<float, access::write> to [[texture(0)]], uint2 g [[thread_position_in_grid]]) {
    float2 p = ((float2(g) + 0.5) / float(to.get_width()) * 2 - 1) * REACH; float r = length(p) + 1e-4;
    float2 q = rot(p, -1.85 * log(max(r, 2.5) / 8)); // unwound: the arms are straight spokes
    float2 bend = float2(cloud(q * 0.045 + 3.1, 1, 5), cloud(q * 0.045 + 27.7, 9, 5)) - 0.5; q += bend * (3 + r * 0.42);
    float th = atan2(q.y, q.x), u = log(max(r, 1.0)) * 3.2 + bend.x * 0.7, v = th / 6.2831853;
    float a4 = cos(4 * th), big = 0.62 + 0.38 * cos(2 * th), arm = exp((a4 - 1) * 1.7), core = exp((a4 - 1) * 5.0);
    float lump = cloud(q * 0.11, 21, 6), fine = cloud(q * 0.42 + 9, 33, 5), hair = strand(float2(u * 1.6, v * 14), 41, 14, 6), hair2 = strand(float2(u * 2.6 + v * 20, v * 22), 61, 22, 5);
    float edge = 1 - smoothstep(78.0, 122.0, r + bend.y * 40), in = smoothstep(5.0, 17.0, r);
    float young = big * (arm * (0.06 + 3.1 * pow(lump, 2.6)) * (0.22 + 1.7 * hair * hair + 0.35 * hair) + 0.035 * hair2 * lump) * exp(-r / 62) * in * edge;
    float old = exp(-r / 19) * (0.42 + 0.75 * arm) * (0.60 + 0.80 * lump) * edge;
    float spot = smoothstep(0.56, 0.80, fine) * smoothstep(0.38, 0.62, lump), pink = big * core * spot * (0.4 + hair) * 1.9 * exp(-r / 70) * in * edge;
    float lane = exp((cos(4 * (th + 0.21 + 0.08 * (lump - 0.5))) - 1) * 6.5), dust = (lane * (0.35 + 2.9 * hair * (0.4 + fine)) + 1.15 * pow(hair2, 2.2) * smoothstep(0.32, 0.68, lump) + 0.30 * hair * hair) * exp(-r / 74) * smoothstep(2.5, 9.0, r) * edge;
    to.write(float4(young, old, pink, dust), g);
}
kernel void lump_make(texture3d<float, access::write> to [[texture(0)]], uint3 g [[thread_position_in_grid]]) { // noise that repeats, in three directions
    float s = 0, w = 0.5, t = 0; int n = int(to.get_width()), cell = n / 4; for (int o = 0; o < 4; o++) { int3 per = n / cell; float3 p = float3(g) / float(cell), f = fract(p); int3 i = int3(p); f = f * f * (3 - 2 * f); float c[8];
        for (int k = 0; k < 8; k++) { int3 j = (i + int3(k & 1, (k >> 1) & 1, k >> 2)) % per; c[k] = grain(j.x + j.z * 97, j.y, 100 + o); }
        s += w * mix(mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.y), mix(mix(c[4], c[5], f.x), mix(c[6], c[7], f.x), f.y), f.z); t += w; w *= 0.55; cell /= 2; }
    to.write(float4(s / t), g);
}
constexpr sampler flatmap(filter::linear, mip_filter::linear, address::clamp_to_zero), wrapped(filter::linear, address::repeat);
// Where a place in space was before the galaxy turned and opened. g.x: how far it has turned, g.y: how far it has opened, g.z: how much it still swirls.
static float2 before(float2 p, constant U &u) { float k = max(u.g.y, 0.02); return rot(p, -(u.g.x + u.g.z * (1 - k) * (1 - k))) / k; }
static float2 place(float2 p) { return p / (REACH * 2) + 0.5; }
fragment float4 gas_draw(Skin in [[stage_in]], constant U &u [[buffer(2)]], texture2d<float> map [[texture(0)]], texture3d<float> lump [[texture(1)]]) {
    float2 px = float2(in.at.x - u.view.x / 2, u.view.y / 2 - in.at.y); float3 d = normalize(u.right.xyz * px.x + u.up.xyz * px.y + u.front.xyz * u.view.z), o = u.eye.xyz;
    const float H = 13; float t0 = 0.05, t1 = 420; if (abs(d.y) > 1e-4) { float a = (-H - o.y) / d.y, b = (H - o.y) / d.y; t0 = max(t0, min(a, b)); t1 = min(t1, max(a, b)); } else if (abs(o.y) > H) return 0;
    float A = max(dot(d.xz, d.xz), 1e-5), M = dot(o.xz, d.xz), C = dot(o.xz, o.xz) - 124 * 124, D = M * M - A * C; if (D <= 0) return 0; float sq = sqrt(D); t0 = max(t0, (-M - sq) / A); t1 = min(t1, (-M + sq) / A); if (t1 <= t0) return 0;
    // Most steps close to the plane, where everything thin is.
    float a = abs(d.y) > 1e-4 ? saturate((-o.y / d.y - t0) / (t1 - t0)) : 0, mid = mix(t0, t1, a); const int N = 40; float jit = hash(uint(in.at.x) + uint(in.at.y) * 4099 + uint(u.g.w) * 7919);
    float3 col = 0, T = 1; float lod = log2(max(1.0, 1.0 / 1.0));
    for (int i = 0; i < N; i++) {
        float x = (i + jit) / N - a, t, dt; if (x > 0) { float k = x / max(1 - a, 1e-4); t = mid + (t1 - mid) * k * k; dt = (t1 - mid) * 2 * k / max(1 - a, 1e-4) / N; } else { float k = -x / max(a, 1e-4); t = mid - (mid - t0) * k * k; dt = (mid - t0) * 2 * k / max(a, 1e-4) / N; }
        float3 p = o + d * t; float2 q = before(p.xz, u); float r = length(q), y = abs(p.y); lod = log2(max(1.0, t / u.view.z / (REACH * 2 / 4096) * 0.8));
        float n1 = lump.sample(wrapped, float3(q.x, p.y * 1.6, q.y) * 0.030).r, n2 = lump.sample(wrapped, float3(q.x, p.y * 1.3, q.y) * 0.135).r, rough = 0.25 + 1.5 * smoothstep(0.25, 0.75, n1 * 0.55 + n2 * 0.45);
        float4 m = map.sample(flatmap, place(q + (float2(n1, n2) - 0.5) * p.y * 1.5), level(lod));
        float bulge = exp(-sqrt(r * r + p.y * p.y * 2.4) / 4.6) * 1.25 + exp(-sqrt(r * r + p.y * p.y * 1.6) / 1.5) * 3.2;
        float3 lit = float3(0.16, 0.38, 1.00) * (m.r * 0.42 * exp(-y / 1.1) * rough) + float3(1.00, 0.66, 0.34) * (m.g * 0.046 * exp(-y / 2.1)) + float3(1.00, 0.13, 0.30) * (m.b * 0.85 * exp(-y / 0.9) * rough) + float3(1.00, 0.62, 0.29) * bulge * 0.085;
        float thick = m.a * exp(-y / 0.75) * rough * 1.7; T *= exp(-thick * dt * float3(0.60, 0.98, 1.50)); col += T * lit * dt;
    }
    return float4(col * u.g2.x, 0);
}
struct Star { packed_float3 at; uchar4 color; float power; };
struct Lit { float4 at [[position]]; float size [[point_size]]; float3 color; float wide; };
vertex Lit suns_place(uint i [[vertex_id]], const device Star *suns [[buffer(0)]], constant U &u [[buffer(2)]], texture2d<float> map [[texture(0)]]) {
    Star s = suns[i]; Lit l; l.at = float4(9, 9, 0, 1); l.size = 0; l.color = 0; l.wide = 1;
    float k = u.g.y; float2 q = float2(s.at[0], s.at[2]), xz = rot(q, u.g.x + u.g.z * (1 - k) * (1 - k)) * k; float3 w = float3(xz.x, s.at[1] * k, xz.y), p = seen(w, u); if (p.z < 0.3) return l;
    float2 c = p.xy / p.z * u.view.z; if (abs(c.x) > u.view.x * 0.53 || abs(c.y) > u.view.y * 0.55) return l;
    // Dust between this star and us.
    float3 d = u.eye.xyz - w; float far = length(d); d /= far; float L = min(far, (2.2 + abs(w.y)) / max(abs(d.y), 0.03)), tau = 0;
    for (int j = 0; j < 5; j++) { float3 e = w + d * L * (float(j) + 0.5) / 5; tau += map.sample(flatmap, place(before(e.xz, u)), level(1)).a * exp(-abs(e.y) / 0.75) * L / 5; }
    float r = length(q), age = u.clock.y, ring = exp(-pow((r - age * 96) / 7, 2)) * u.clock.z * exp(-age * 1.1);
    float px = u.g2.w, near = 62 / (far + 14), size = (0.95 + 1.25 * pow(s.power, 0.33)) * px * clamp(sqrt(near), 0.75, 1.9), coc = min(u.d.w * u.view.z * abs(1 / p.z - 1 / u.clock.w), px * 38), wide = size + coc;
    float light = s.power * near * pow(size / wide, 2) * smoothstep(0.3, 3.0, p.z) * (1 + 1.6 * ring); if (wide < 1.7) { light *= wide * wide / 2.89; wide = 1.7; }
    l.at = float4(c.x * 2 / u.view.x, c.y * 2 / u.view.y, 0, 1); l.size = wide + 1; l.wide = l.size; l.color = pow(float3(s.color.rgb) / 255, 2.2) * light * exp(-tau * float3(0.60, 0.98, 1.50) * 1.0) * u.g2.y; return l;
}
fragment float4 suns_draw(Lit in [[stage_in]], float2 c [[point_coord]]) { float r = length(c - 0.5) * in.wide, a = saturate(in.wide * 0.5 - r); return float4(in.color * a, 0); }
// From light to picture: strong light bends softly towards white and keeps its color. The words' quiet zone dims it.
fragment float4 sky_draw(Skin in [[stage_in]], constant U &u [[buffer(2)]], texture2d<float> sky [[texture(0)]]) {
    float3 c = max(sky.read(uint2(in.at.xy)).rgb, 0) * u.g2.z; float2 px = float2(in.at.x - u.view.x / 2, u.view.y / 2 - in.at.y), q = abs(px - u.zone.xy) / max(u.zone.zw, 1.0); c *= pow(1 - u.calm.x * (1 - smoothstep(0.25, 1.9, length(q * q))), 2.0);
    float top = max(c.r, max(c.g, c.b)), was = top; if (top > 1e-6) { top = 1 - exp(-top); c *= top / was; c = mix(c, float3(top), 0.42 * smoothstep(0.62, 1.0, top)); }
    float grey = dot(c, float3(0.25, 0.6, 0.15)); c = max(mix(float3(grey), c, 1.22), 0); c = c * c / (c + 0.022); return float4(pow(c, 1 / 2.2), 0);
}
// The code: letters lying in the arms of the galaxy. b.x: how far the change has come, from the middle and out, b.y: light.
struct Sign { packed_float3 at; float way, high, wide, u, v; packed_float3 color; float late; };
struct Ink { float4 at [[position]]; float2 uv; float3 color; };
vertex Ink sign_place(uint i [[vertex_id]], uint n [[instance_id]], const device Sign *signs [[buffer(0)]], constant U &u [[buffer(2)]]) {
    Sign s = signs[n]; Ink o; o.at = float4(9, 9, 0, 1); o.uv = 0; o.color = 0; float r = length(float2(s.at[0], s.at[2])), k = saturate((u.b.x * 1.35 - r / 110 - s.late * 0.10) / 0.24); if (k <= 0 || u.b.y <= 0) return o;
    float e = 1 - pow(1 - k, 3.0), c = cos(s.way), n1 = sin(s.way); float2 q = float2(i & 1, i >> 1) - 0.5; float3 w = float3(s.at) + (float3(c, 0, n1) * q.x * s.wide + float3(n1, 0, -c) * q.y * s.high) * e;
    float cs = cos(u.g.x), sn = sin(u.g.x); w = float3(w.x * cs - w.z * sn, w.y, w.x * sn + w.z * cs); float3 p = seen(w, u); if (p.z < 1) return o;
    float2 px = p.xy / p.z * u.view.z, z = abs(px - u.zone.xy) / max(u.zone.zw, 1.0); float quiet = 1 - u.calm.x * (1 - smoothstep(0.75, 1.45, length(z * z))), flash = 1.5 * exp(-pow((k - 0.45) / 0.22, 2.0));
    o.at = float4(px * 2 / u.view.xy, 0, 1); o.uv = (float2(s.u, s.v) + float2(i & 1, 1 - (i >> 1))) / float2(16, 6); o.color = min(float3(s.color) * (0.80 + flash), 1.0) * min(k * 3, 1.0) * u.b.y * quiet; return o;
}
fragment float4 sign_draw(Ink in [[stage_in]], texture2d<float> ink [[texture(0)]]) { constexpr sampler s(filter::linear, mip_filter::linear, address::clamp_to_zero, max_anisotropy(8), lod_clamp(0, 5)); float a = ink.sample(s, in.uv, bias(-0.6)).r; return float4(in.color * a, a * max(in.color.r, max(in.color.g, in.color.b))); }
