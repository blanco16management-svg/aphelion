#include "Light.h"
// The galaxy from the launch video, light enough for a phone: a map of gas, old stars, birth clouds and dust that each line of sight walks through,
// drawn small and soft, with sharp single stars on top. The film's own version is in tools/galaxy.

struct Sky {
    float4 eye, right, up, front;
    float4 view;   // width, height, focal length in pixels, pixels per point
    float4 at;     // where the middle of the look lies on the screen, in pixels from its middle; size of the stars; time
    float4 g;      // turned, opened, swirl, how far the wave has come
    float4 light;  // gas, stars, all of it, color
    float4 zone;   // a quiet place for words: middle and half size, in pixels from the middle of the screen
    float4 calm;   // how quiet, dust that shows speed, size of the box of dust, far stars
    float4 lens;   // out of focus, focus distance, strength of the wave, -
    float4 drift;  // how the camera moved since a moment ago
    float4 logo;   // how long ago the logo began to open, or below zero; its size in the galaxy; how it was turned; whether only a part of the galaxy is lit
    float4 ring;   // where the hole in the logo lies, from its middle
    float4 red, green, blue; // what the galaxy's own red, green and blue turn into
};

static float3 toned(float3 c, constant Sky &u) { return max(u.red.rgb * c.r + u.green.rgb * c.g + u.blue.rgb * c.b, 0); }
static float grain(int x, int y, uint k) { uint n = uint(x) * 374761393u + uint(y) * 668265263u + k * 2246822519u; n = (n ^ (n >> 13)) * 1274126177u; n ^= n >> 16; n *= 2654435769u; return float((n ^ (n >> 15)) & 0xffffff) / 16777215.0; }
static float noise(float2 p, uint k, int per = 0) {
    int2 i = int2(floor(p)); float2 f = p - floor(p); f = f * f * f * (f * (f * 6 - 15) + 10); int a = i.y, b = i.y + 1; if (per > 0) { a = ((a % per) + per) % per; b = ((b % per) + per) % per; }
    return mix(mix(grain(i.x, a, k), grain(i.x + 1, a, k), f.x), mix(grain(i.x, b, k), grain(i.x + 1, b, k), f.x), f.y);
}
static float cloud(float2 p, uint k, int n) { float s = 0, w = 0.5, t = 0; for (int i = 0; i < n; i++) { s += noise(p, k + i) * w; t += w; w *= 0.52; p = turned(p, 0.6) * 2.03; } return s / t; }
static float strand(float2 p, uint k, int per, int n) { float s = 0, w = 0.5, t = 0, was = 1; for (int i = 0; i < n; i++) { float r = 1 - abs(noise(p, k + i, per) * 2 - 1); r *= r; s += r * w * (0.35 + 0.65 * was); t += w; was = r; w *= 0.56; p *= 2; per *= 2; } return s / t; }

/// Made once, when the app starts.
kernel void sky_map(texture2d<float, access::write> to [[texture(0)]], uint2 g [[thread_position_in_grid]]) {
    float2 p = ((float2(g) + 0.5) / float(to.get_width()) * 2 - 1) * REACH; float r = length(p) + 1e-4;
    float2 q = turned(p, -1.85 * log(max(r, 2.5) / 8)); // unwound: the arms are straight spokes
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
kernel void sky_lump(texture3d<float, access::write> to [[texture(0)]], uint3 g [[thread_position_in_grid]]) { // noise that repeats, in three directions
    float s = 0, w = 0.5, t = 0; int n = int(to.get_width()), cell = n / 4;
    for (int o = 0; o < 4 && cell > 0; o++) { int3 per = n / cell; float3 p = float3(g) / float(cell), f = fract(p); int3 i = int3(p); f = f * f * (3 - 2 * f); float c[8];
        for (int k = 0; k < 8; k++) { int3 j = (i + int3(k & 1, (k >> 1) & 1, k >> 2)) % per; c[k] = grain(j.x + j.z * 97, j.y, 100 + o); }
        s += w * mix(mix(mix(c[0], c[1], f.x), mix(c[2], c[3], f.x), f.y), mix(mix(c[4], c[5], f.x), mix(c[6], c[7], f.x), f.y), f.z); t += w; w *= 0.55; cell /= 2; }
    to.write(float4(s / t), g);
}

struct Full { float4 at [[position]]; float2 uv; };
vertex Full sky_full(uint i [[vertex_id]]) { float2 k = float2((i << 1) & 2, i & 2); Full o; o.at = float4(k * 2 - 1, 0, 1); o.uv = float2(k.x, 1 - k.y); return o; }
/// Where a place in space was before the galaxy turned and opened.
static float2 before(float2 p, constant Sky &u) { float k = max(u.g.y, 0.02); return turned(p, -(u.g.x + u.g.z * (1 - k) * (1 - k))) / k; }
static float quiet(float2 px, constant Sky &u) { float2 q = abs(px - u.zone.xy) / max(u.zone.zw, 1.0); return 1 - u.calm.x * (1 - smoothstep(0.25, 1.9, length(q * q))); }

/// The soft part, drawn at a quarter of the size.
fragment half4 sky_gas(Full in [[stage_in]], constant Sky &u [[buffer(0)]], texture2d<float> map [[texture(0)]], texture3d<float> lump [[texture(1)]], texture2d<float> glow [[texture(2)]]) {
    float2 px = float2(in.at.x - u.view.x / 2, u.view.y / 2 - in.at.y) - u.at.xy; float3 d = normalize(u.right.xyz * px.x + u.up.xyz * px.y + u.front.xyz * u.view.z), o = u.eye.xyz;
    const float H = 9; float t0 = 0.05, t1 = 900; if (abs(d.y) > 1e-4) { float a = (-H - o.y) / d.y, b = (H - o.y) / d.y; t0 = max(t0, min(a, b)); t1 = min(t1, max(a, b)); } else if (abs(o.y) > H) return 0;
    float A = max(dot(d.xz, d.xz), 1e-5), M = dot(o.xz, d.xz), C = dot(o.xz, o.xz) - 122 * 122, D = M * M - A * C; if (D <= 0) return 0; float sq = sqrt(D); t0 = max(t0, (-M - sq) / A); t1 = min(t1, (-M + sq) / A); if (t1 <= t0) return 0;
    // Most steps close to the plane, where everything thin is.
    float a = abs(d.y) > 1e-4 ? saturate((-o.y / d.y - t0) / (t1 - t0)) : 0, mid = mix(t0, t1, a); const int N = 34; float jit = fract(52.9829189 * fract(dot(in.at.xy, float2(0.06711056, 0.00583715))));
    float3 col = 0, T = 1;
    for (int i = 0; i < N; i++) {
        float x = (i + jit) / N - a, t, dt; if (x > 0) { float k = x / max(1 - a, 1e-4); t = mid + (t1 - mid) * k * k; dt = (t1 - mid) * 2 * k / max(1 - a, 1e-4) / N; } else { float k = -x / max(a, 1e-4); t = mid - (mid - t0) * k * k; dt = (mid - t0) * 2 * k / max(a, 1e-4) / N; }
        float3 p = o + d * t; float2 q = before(p.xz, u); float r = length(q), y = abs(p.y), lod = log2(max(1.0, t / u.view.z / (REACH * 2 / float(map.get_width())) * 0.8));
        float n1 = lump.sample(wrapped, float3(q.x, p.y * 1.6, q.y) * 0.030).r, n2 = lump.sample(wrapped, float3(q.x, p.y * 1.3, q.y) * 0.135).r, rough = 0.25 + 1.5 * smoothstep(0.25, 0.75, n1 * 0.55 + n2 * 0.45);
        float4 m = map.sample(flatmap, place(q + (float2(n1, n2) - 0.5) * p.y * 1.5), level(lod));
        float bulge = exp(-sqrt(r * r + p.y * p.y * 2.4) / 4.6) * 1.25 + exp(-sqrt(r * r + p.y * p.y * 1.6) / 1.5) * 3.2;
        float3 lit = float3(0.16, 0.38, 1.00) * (m.r * 0.42 * exp(-y / 1.1) * rough) + float3(1.00, 0.66, 0.34) * (m.g * 0.046 * exp(-y / 2.1)) + float3(1.00, 0.13, 0.30) * (m.b * 0.85 * exp(-y / 0.9) * rough) + float3(1.00, 0.62, 0.29) * bulge * 0.085
            + (float3(0.42, 0.58, 1.00) * m.r * 0.20 * exp(-y / 0.9) + float3(1.00, 0.72, 0.46) * (m.g * 0.040 * exp(-y / 1.8) + bulge * 0.05) + float3(1.00, 0.36, 0.46) * m.b * 0.30 * exp(-y / 0.7)) * u.lens.w; // the many small stars that a phone doesn't draw one by one
        if (u.logo.w > 0.5) lit *= 0.012 + glow.sample(smooth_, place(q)).r * 1.3333;
        float thick = m.a * exp(-y / 0.75) * rough * 1.7; T *= exp(-thick * dt * float3(0.60, 0.98, 1.50)); col += T * lit * dt;
        if (max(T.r, T.g) < 0.01) break;
    }
    return half4(half3(min(toned(col, u) * u.light.x, 60.0)), 1);
}
fragment half4 sky_show(Full in [[stage_in]], constant Sky &u [[buffer(0)]], texture2d<float> gas [[texture(0)]]) {
    // A wide, round brush, so the small picture never shows its pixels.
    float2 s = float2(gas.get_width(), gas.get_height()), p = in.uv * s - 0.5, f = fract(p), i = floor(p) + 0.5; float2 a = f * f, b = a * f, w0 = (1 - f) * (1 - f) * (1 - f) / 6, w1 = (4 - 6 * a + 3 * b) / 6, w3 = b / 6, w2 = 1 - w0 - w1 - w3, g0 = w0 + w1, g1 = w2 + w3, h0 = (i - 1 + w1 / g0) / s, h1 = (i + 1 + w3 / g1) / s;
    float3 c = (gas.sample(smooth_, float2(h0.x, h0.y)).rgb * g0.x + gas.sample(smooth_, float2(h1.x, h0.y)).rgb * g1.x) * g0.y + (gas.sample(smooth_, float2(h0.x, h1.y)).rgb * g0.x + gas.sample(smooth_, float2(h1.x, h1.y)).rgb * g1.x) * g1.y;
    float2 px = float2(in.at.x - u.view.x / 2, u.view.y / 2 - in.at.y); float k = quiet(px, u); c = picture(c * u.light.z * k * k, u.light.w);
    uint2 q = uint2(in.at.xy); c += (dice(q.x + q.y * 4099) - 0.5) / 255; // no steps in the dark
    return half4(half3(max(c, 0)), 0);
}

struct Lit { float4 at [[position]]; float size [[point_size]]; half3 color; half wide; };
static float3 seen(float3 w, constant Sky &u) { w -= u.eye.xyz; return float3(dot(w, u.right.xyz), dot(w, u.up.xyz), dot(w, u.front.xyz)); }
static Lit nothing() { Lit l; l.at = float4(9, 9, 0, 1); l.size = 0; l.color = 0; l.wide = 1; return l; }
vertex Lit sky_suns(uint i [[vertex_id]], const device Sun *suns [[buffer(1)]], constant Sky &u [[buffer(0)]], constant float2 *logo [[buffer(2)]], texture2d<float> map [[texture(0)]], texture2d<float> glow [[texture(1)]]) {
    Sun s = suns[i]; float3 at = float3(s.at); float k = u.g.y, white = 0; float2 q = at.xz, xz = turned(q, u.g.x + u.g.z * (1 - k) * (1 - k)) * k; float high = at.y * k;
    if (u.logo.x >= 0) {
        // Every star first lies somewhere in the logo. Then it follows the spinning ring for a while, and pours out to its own place.
        float h = dice(i * 5 + 7), h2 = dice(i * 5 + 9), r = max(length(q), 0.15), a = atan2(q.y, q.x), wind = 0.5 * h2 - 1.55 * log(max(r, 6.0) / 6), f = soft((u.logo.x - 0.16 - 0.22 * h * h - 0.16 * (1 - saturate(r / 90))) / 0.94); // an arm lies rolled up in one place of the ring, and its end leaves first
        float t = fract((a + wind + u.logo.z) / 6.2831853) * 256; int j = int(t); float2 e = mix(logo[j & 255], logo[(j + 1) & 255], fract(t)); float in = e.x, out = e.y, from = sqrt(mix(in * in, out * out, h2)) * u.logo.y;
        float far = exp(mix(log(from), log(r), f)), to = a + wind * (1 - f) + u.g.x; xz = far * float2(cos(to), sin(to)) + u.ring.xy * (1 - f); high = at.y * f; white = pow(1 - f, 4);
    }
    float3 w = float3(xz.x, high, xz.y), p = seen(w, u); if (p.z < 0.3) return nothing();
    float2 c = p.xy / p.z * u.view.z + u.at.xy; if (abs(c.x) > u.view.x * 0.53 || abs(c.y) > u.view.y * 0.52) return nothing();
    // Dust between this star and us.
    float3 d = u.eye.xyz - w; float far = length(d); d /= far; float L = min(far, (2.2 + abs(w.y)) / max(abs(d.y), 0.03)), tau = 0;
    for (int j = 0; j < 4; j++) { float3 e = w + d * L * (float(j) + 0.5) / 4; tau += map.sample(flatmap, place(before(e.xz, u)), level(1)).a * exp(-abs(e.y) / 0.75) * L / 4; }
    float r = length(q), ring = exp(-pow((r - u.g.w) / 7, 2)) * u.lens.z, power = s.power;
    // In a small picture of the galaxy the same stars lie closer together, so each one gives less.
    float pt = u.view.w, near = 62 / (far + 14), size = u.at.z * pt * (0.95 + 1.25 * pow(power, 0.33)) * clamp(sqrt(near), 0.75, 1.9), coc = min(u.lens.x * u.view.z * abs(1 / p.z - 1 / u.lens.y), pt * 22), wide = size + coc;
    float glint = 1 + 0.35 * sin(u.at.w * (0.7 + 1.9 * dice(i * 3 + 1)) + 6.28 * dice(i * 3 + 2));
    float light = power * near * pow(size / wide, 2) * smoothstep(0.3, 3.0, p.z) * (1 + 1.8 * ring) * glint; if (white > 0) wide = mix(wide, 1.15 * pt, white); if (wide < 1.7) { light *= wide * wide / 2.89; wide = 1.7; }
    float3 own = toned(pow(float3(s.color.rgb) / 255, 2.2), u); if (u.logo.w > 0.5) { float g = glow.sample(smooth_, place(q), level(0)).r * 1.3333; own = mix(float3(dot(own, float3(0.3, 0.6, 0.1))) * 0.20, own, saturate(g)) * (1 + 1.2 * max(g - 1, 0.0)); }
    float3 color = own * light * exp(-tau * float3(0.60, 0.98, 1.50)) * u.light.y * u.light.z * pow(quiet(c, u), 2);
    if (max(color.r, color.b) < 0.004 && white < 0.01) return nothing();
    Lit l; l.at = float4(c * 2 / u.view.xy, 0, 1); l.size = wide + 1; l.wide = l.size; l.color = half3(mix(picture(color, u.light.w), float3(0.97), white)); return l;
}
fragment half4 sky_sun(Lit in [[stage_in]], float2 c [[point_coord]]) { half r = half(length(c - 0.5)) * in.wide, a = saturate(in.wide * 0.5h - r); return half4(in.color * a, 0); }

/// Far away stars that never come closer. And the few that live high above and far below the arms: they pass in front of it and behind it when it turns.
vertex Lit sky_far(uint i [[vertex_id]], constant Sky &u [[buffer(0)]]) {
    if (i >= 3800) {
        if (u.logo.w > 0.5) return nothing();
        float a = dice(i * 5 + 11) * 6.2832, b = dice(i * 5 + 12) * 2 - 1, e = dice(i * 5 + 13), h = dice(i * 5 + 14), r = 16 + 134 * e * sqrt(e), s = sqrt(1 - b * b);
        float2 q = turned(float2(cos(a), sin(a)) * s * r, u.g.x); float3 p = seen(float3(q.x, b * r * 0.72, q.y), u); if (p.z < 4) return nothing();
        float2 c = p.xy / p.z * u.view.z + u.at.xy; if (abs(c.x) > u.view.x * 0.51 || abs(c.y) > u.view.y * 0.51) return nothing();
        float near = clamp(120 / p.z, 0.45, 2.4), wide = (0.42 + 0.75 * h * h * h) * u.view.w * near, glint = 1 + 0.25 * sin(u.at.w * (0.5 + h) + 6.28 * e), light = (0.10 + 0.62 * h * h * h) * near * glint * u.light.y / 1.5 * u.light.z * quiet(c, u); if (wide < 1.6) { light *= wide * wide / 2.56; wide = 1.6; }
        Lit l; l.at = float4(c * 2 / u.view.xy, 0, 1); l.size = wide + 1; l.wide = l.size; l.color = half3(mix(float3(1), h < 0.6 ? float3(1, 0.87, 0.72) : float3(0.80, 0.89, 1), u.light.w) * min(light, 0.9)); return l;
    }
    float h1 = dice(i * 5 + 11), h2 = dice(i * 5 + 12), h3 = dice(i * 5 + 13), h4 = dice(i * 5 + 14), y = h1 * 2 - 1, r = sqrt(1 - y * y), q = h2 * 6.2832; float3 w = float3(r * cos(q), y, r * sin(q)), v = float3(dot(w, u.right.xyz), dot(w, u.up.xyz), dot(w, u.front.xyz));
    if (v.z < 0.05) return nothing(); float2 c = v.xy / v.z * u.view.z + u.at.xy; if (abs(c.x) > u.view.x * 0.51 || abs(c.y) > u.view.y * 0.51) return nothing();
    float wide = max((0.55 + 1.1 * h3 * h3 * h3) * u.view.w, 1.6), glint = 1 + 0.4 * sin(u.at.w * (0.5 + 1.5 * h3) + 6.28 * h4), light = (i < 2600 ? 0.06 + 0.42 * h4 * h4 : 0.05 + 0.07 * h4) * u.calm.w * glint * quiet(c, u);
    Lit l; l.at = float4(c * 2 / u.view.xy, 0, 1); l.size = wide + 1; l.wide = l.size; l.color = half3(mix(float3(1), h3 < 0.4 ? float3(0.75, 0.86, 1) : float3(1, 0.93, 0.84), u.light.w) * light); return l;
}
/// Dust close to the camera. It turns into lines when the camera moves, so you can see how fast it goes.
struct Speck { float4 at [[position]]; float2 p; half3 color; half wide, high; };
vertex Speck sky_dust(uint i [[vertex_id]], uint n [[instance_id]], constant Sky &u [[buffer(0)]]) {
    Speck o; o.at = float4(9, 9, 0, 1); o.p = 0; o.color = 0; o.wide = 1; o.high = 1; if (u.calm.y <= 0) return o;
    float h1 = dice(n * 7 + 1), h2 = dice(n * 7 + 2), h3 = dice(n * 7 + 3), h4 = dice(n * 7 + 4), L = u.calm.z; float3 w = fract((float3(h1, h2, h3) * L - u.eye.xyz) / L) * L - L / 2, b = w + u.drift.xyz;
    float3 v = float3(dot(w, u.right.xyz), dot(w, u.up.xyz), dot(w, u.front.xyz)), z = float3(dot(b, u.right.xyz), dot(b, u.up.xyz), dot(b, u.front.xyz)); if (v.z < L * 0.02 || z.z < L * 0.02) return o;
    float2 c = v.xy / v.z * u.view.z, e = z.xy / z.z * u.view.z, m = e - c; float len = length(m), most = u.view.y * 0.22; if (len > most) { m *= most / len; len = most; }
    float2 way = len > 0.01 ? m / len : float2(1, 0), side = float2(-way.y, way.x); float wide = clamp(u.view.z * L * 0.0011 / v.z, 0.55 * u.view.w, 2.6 * u.view.w), far = length(w);
    float2 k = float2(i & 1, i >> 1) * 2 - 1, half_ = float2(len / 2 + wide / 2 + 1, wide / 2 + 1), px = c + m / 2 + way * k.x * half_.x + side * k.y * half_.y + u.at.xy;
    float light = (0.2 + 0.8 * h4 * h4) * u.calm.y * (1 - smoothstep(L * 0.30, L * 0.48, far)) * smoothstep(L * 0.02, L * 0.09, v.z) * pow(wide / (wide + len), 0.45) * quiet(c + u.at.xy, u);
    o.at = float4(px * 2 / u.view.xy, 0, 1); o.p = k * half_; o.wide = half(len / 2); o.high = half(wide / 2); o.color = half3(mix(float3(1), h3 < 0.5 ? float3(0.66, 0.80, 1) : h3 < 0.8 ? float3(1, 0.84, 0.66) : float3(1, 0.62, 0.70), u.light.w) * light); return o;
}
fragment half4 sky_speck(Speck in [[stage_in]]) { float2 q = float2(max(abs(in.p.x) - float(in.wide), 0.0), in.p.y); half a = saturate(in.high + 0.5h - half(length(q))); return half4(in.color * a, 0); }
