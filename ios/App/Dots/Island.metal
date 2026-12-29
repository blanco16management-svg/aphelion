#include "Light.h"
// The light around the Dynamic Island, and the sky behind a page that you pull down. It is the same galaxy as on the home screen, seen from low
// above with the island as its middle. The further you pull, the more of its stars spiral in, until they run around the island as one line.

struct Halo {
    float4 size;   // width and height in points, pixels in a point, time
    float4 body;   // the black shape: middle and half size
    float4 space;  // how far down the sky reaches, nothing, how flat you see the galaxy, how large it is
    float4 now;    // how far the stars have gathered, how far they have become the line, how far everything has turned, their light
    float4 was;    // the same a moment ago, so what moves fast gets longer
    float4 line;   // its head (0 is the top, then like a clock), how long it is, its light, its flash
    float4 look;   // the corners of the black shape, color, how black it is, whether there is a real island
    float4 red, green, blue; // what the galaxy's own colors turn into
    float4 warm, rose, cold; // the line's, and with the first: whether it is even, and has no tail. With the second: how high the clock stands
    float4 rush;   // the stars in the island during a speed test: how far they have flown, the same a moment ago, their light
    float4 pill;   // the real island: middle and half size
};
constant float ROLL = -0.10;

static float3 tinted(float3 c, constant Halo &h) { return max(h.red.rgb * c.r + h.green.rgb * c.g + h.blue.rgb * c.b, 0); }
static float block(float2 p, float2 h, float r) { r = min(r, min(h.x, h.y)); float2 q = abs(p) - h + r; return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r; }
/// Fewer stars behind the clock and the battery, so you can read them.
static float calm(float2 p, constant Halo &h) { if (h.rose.w <= 0) return 1; float2 q = float2(abs(p.x - h.size.x / 2) - h.size.x * 0.33, p.y - h.rose.w) / float2(56, 19); return 1 - 0.74 * exp(-dot(q * q, q * q)); }
/// A place on the edge of the black shape, in turns from its right side and then like a clock, and which way is out.
static float2 rim(float a, float2 h, float r, thread float2 &n) {
    r = min(r, min(h.x, h.y)); float A = h.x - r, B = h.y - r, q = M_PI_2_F * r, part = A + B + q, s = fract(a) * 4 * part; int k = min(3, int(s / part)); float t = s - k * part; if (k & 1) t = part - t;
    float2 p; if (t < B) { p = float2(h.x, t); n = float2(1, 0); } else if (t < B + q) { float w = (t - B) / r; n = float2(cos(w), sin(w)); p = float2(A, B) + r * n; } else { p = float2(A - (t - B - q), h.y); n = float2(0, 1); }
    float2 way = float2(k == 0 || k == 3 ? 1 : -1, k < 2 ? 1 : -1); n *= way; return p * way;
}
/// The other way around: how far along the edge a place is, from the top in the middle. The second number is the whole way in points.
static float2 around(float2 p, float2 h, float r) {
    r = min(r, min(h.x, h.y)); float a = h.x - r, b = h.y - r, q = M_PI_2_F * r, all = 4 * (a + b + q); float2 c = float2(abs(p.x), p.y); float t;
    if (c.x <= a && c.y < 0) t = c.x;
    else if (c.y < -b) t = a + atan2(max(c.x - a, 0.0), max(-b - c.y, 1e-4)) * r;
    else if (c.y <= b) t = a + q + (c.y + b);
    else if (c.x > a) t = a + q + 2 * b + atan2(c.y - b, max(c.x - a, 1e-4)) * r;
    else t = a + 2 * q + 2 * b + (a - c.x);
    return float2((p.x < 0 ? all - t : t) / all, all);
}

struct Spot { float4 at [[position]]; float2 p; };
static Spot corner(uint i, float2 a, float2 b, constant Halo &h) { Spot o; o.p = mix(a, b, float2(i & 1, i >> 1)); o.at = float4(o.p.x / h.size.x * 2 - 1, 1 - o.p.y / h.size.y * 2, 0, 1); return o; }

// MARK: The sky

// Further down than the page is now, so nothing is missing when it moves on before the next picture is there.
vertex Spot halo_sky(uint i [[vertex_id]], constant Halo &h [[buffer(0)]]) { return corner(i, 0, float2(h.size.x, min(h.size.y, h.space.x + 90)), h); }
fragment half4 halo_gas(Spot in [[stage_in]], constant Halo &h [[buffer(0)]], texture2d<float> map [[texture(0)]]) {
    float g = h.now.x, off = max(block(in.p - h.body.xy, h.body.zw, h.look.x), 0.0); float2 d = turned(in.p - h.body.xy, -ROLL), q = float2(d.x, d.y / h.space.z) / h.space.w; float r = length(q);
    // The gas winds up and draws together with the stars.
    float4 m = map.sample(flatmap, place(turned(q * (1 + 0.9 * g * g), -h.now.z - 2.6 * g * g * exp(-r / 60))), level(1.6));
    float3 c = float3(0.16, 0.38, 1.00) * m.r * 1.15 + float3(1.00, 0.66, 0.34) * m.g * 0.26 + float3(1.00, 0.13, 0.30) * m.b * 1.5; c *= exp(-m.a * 1.5 * float3(0.60, 0.98, 1.50)) * (1 - 0.72 * g * g);
    // The middle of the galaxy lies behind the island, and shines past it. It gets brighter with every star that arrives.
    c += (float3(1.00, 0.70, 0.42) * exp(-off / 4.5) * (0.12 + 0.26 * g * g) * (1 - 0.72 * h.now.y) + float3(0.26, 0.42, 1.00) * exp(-off / 24) * (0.05 + 0.10 * g * g)); c *= 0.4 + 0.6 * calm(in.p, h);
    c = picture(tinted(c, h) * h.now.w, h.look.y); uint2 e = uint2(in.at.xy); c += (dice(e.x + e.y * 4099) - 0.5) / 255; // no steps in the dark
    return half4(half3(max(c, 0.0)), 1);
}

struct Star { float4 at [[position]]; float2 p; float2 q; half3 color; half length, wide; };
struct Seen { float2 at; float in, near; };
/// Where a star is. Those close to the middle leave first, and each one swings around on its way in.
static Seen seen(Sun s, uint i, float4 m, constant Halo &h) {
    float3 w = float3(s.at); float r = length(w.xz), h1 = dice(i * 5 + 7), h2 = dice(i * 5 + 9), h3 = dice(i * 5 + 10), flat = h.space.z, side = sqrt(1 - flat * flat);
    float f = soft((m.x - 0.03 - 0.38 * saturate(r / 115) - 0.16 * h1) / 0.43), a = atan2(w.z, w.x) + m.z + f * (1.0 + 1.5 * h2), far = r * (1 - 0.20 * m.x);
    float2 v = float2(cos(a), sin(a)) * far; float near = 1 / (1 - v.y * side * 0.0024); float2 disc = turned(float2(v.x, v.y * flat - w.y * side) * near, ROLL) * h.space.w, n, e = rim(a / 6.2831853, h.body.zw, h.look.x, n);
    // In the end nearly all of them are the line. A few keep running just outside it.
    e += n * (dice(i * 5 + 12) < 0.12 ? mix(2.0 + 15 * h3 * h3, 1.5 + 8 * h3 * h3, m.y) : mix(1.0 + 13 * h3 * h3 * h3, -2.0, m.y));
    return { h.body.xy + mix(disc, e, f), f, mix(near, 1.0f, f) };
}
vertex Star halo_star(uint v [[vertex_id]], uint i [[instance_id]], const device Sun *suns [[buffer(1)]], constant Halo &h [[buffer(0)]]) {
    Star o; o.at = float4(9, 9, 0, 1); o.p = 0; o.q = 0; o.color = 0; o.length = 0; o.wide = 1;
    Sun s = suns[i]; float h4 = dice(i * 5 + 11), power = s.power; Seen a, b; float light;
    if (i % 8 == 0) { // far behind it: they only stand there
        a = { float2(dice(i * 7 + 1) * h.size.x, dice(i * 7 + 2) * 330), 0, 0.8 }; b = a; light = 0.10 + 0.34 * h4 * h4; power = 0.3 + 0.5 * h4;
    } else {
        a = seen(s, i, h.now, h); b = seen(s, i, h.was, h);
        // Most of them become part of the line's light, so it never gets a white lump. And the faster they all run, the less each one shines.
        light = (0.30 + 0.62 * pow(power, 0.75)) * mix(1.0, h4 < 0.34 ? 0.80 : 0.0, a.in * (2 - a.in)) * (1 - 0.35 * h.now.y) * (1 - 0.5 * saturate(length(a.at - b.at) / 14) * exp(-max(block(a.at - h.body.xy, h.body.zw, h.look.x), 0.0) / 26)) * calm(a.at, h);
    }
    float2 m = b.at - a.at; float len = length(m), most = 46; if (len > most) { m *= most / len; len = most; }
    float wide = (0.42 + 0.50 * pow(power, 0.45)) * a.near; light *= pow(wide / (wide + len), 0.52) * (1 + 0.3 * sin(h.size.w * (0.7 + 1.9 * h4) + 40 * h4)) * h.now.w;
    if (light < 0.01) return o;
    float3 c = tinted(pow(float3(s.color.rgb) / 255, 2.2), h) * light * 2.1; o.color = half3(picture(c, h.look.y));
    float2 way = len > 0.01 ? m / len : float2(1, 0), side = float2(-way.y, way.x), k = float2(v & 1, v >> 1) * 2 - 1, size = float2(len / 2 + wide / 2 + 2.6, wide / 2 + 2.6);
    o.q = k * size; o.p = a.at + m / 2 + way * o.q.x + side * o.q.y; o.length = half(len / 2); o.wide = half(wide / 2); o.at = float4(o.p.x / h.size.x * 2 - 1, 1 - o.p.y / h.size.y * 2, 0, 1); return o;
}
fragment half4 halo_shine(Star in [[stage_in]], constant Halo &h [[buffer(0)]]) {
    // Bright where it is, and fading out where it was. Around it a little of its own light.
    float d = length(float2(max(abs(in.q.x) - float(in.length), 0.0), in.q.y)) - float(in.wide), tail = in.length > 0.4 ? saturate((in.q.x + float(in.length)) / (2 * float(in.length))) : 0;
    return half4(in.color * half((saturate(0.5 - d * h.size.z * 0.7) + 0.20 * exp(-max(d, 0.0) * 1.7)) * pow(1 - 0.94 * tail, 1.3)), 0);
}

// MARK: The island

vertex Spot halo_ring(uint i [[vertex_id]], constant Halo &h [[buffer(0)]]) { float2 s = h.body.zw + 34; return corner(i, h.body.xy - s, h.body.xy + s, h); }
fragment half4 halo_line(Spot in [[stage_in]], constant Halo &h [[buffer(0)]]) {
    float2 p = in.p - h.body.xy; float d = block(p, h.body.zw, h.look.x), px = h.size.z, inside = saturate(0.5 - d * px); float3 c = 0;
    if (h.line.z > 0.003 && h.line.y > 0.001) {
        // Behind the head: how far, in turns and in points.
        float2 t = around(p, h.body.zw, h.look.x); float L = h.line.y, b = fract(h.line.x - t.x), s = b * t.y, left = (L - b) * t.y, whole = smoothstep(0.88, 1.0, L), flash = h.line.w;
        // `past`: how far beyond its end. There its light rounds off, so it ends in a bright point.
        float even = h.warm.w, past = L > 0.999 ? 0 : b < L ? 0 : min((1 - b) * t.y, even > 0.5 ? (b - L) * t.y : 1e4), fade = b < L ? mix(pow(saturate(1 - b / L), 0.95), 1.0, max(whole, even)) : 1, head = max(exp(-s / 16), even * exp(-max(left, 0.0) / 16)); if (past > 0) head = 1; head *= 1 - (L > 0.999 ? 1 : whole * (1 - even));
        float3 w = pow(max(cos((b - float3(0, 0.3333, 0.6667)) * 6.2831853) * 0.5 + 0.5, 0.0), 1.6); float3 ink = (h.warm.rgb * w.x + h.rose.rgb * w.y + h.cold.rgb * w.z) / (w.x + w.y + w.z); ink /= max(ink.r, max(ink.g, ink.b));
        ink = mix(float3(dot(ink, float3(0.3, 0.5, 0.2))), ink, h.look.y); ink = mix(ink, float3(1), saturate(0.30 + 0.66 * head + 0.70 * flash));
        float light = h.line.z * fade, off = length(float2(past, d + 2.0)), thin = saturate(0.5 + (0.95 + 0.35 * flash - off) * px), round = exp(-past * past / 46);
        c = ink * light * (thin + (inside * exp(-off / 2.4) * (0.22 + 0.24 * flash) + (1 - inside) * exp(-max(d, 0.0) / (2.6 + 3.4 * flash)) * round * (0.15 + 0.20 * flash + 0.12 * head)) * (1 - thin));
    }
    return half4(half3(min(c, 1.0)), inside * h.look.z);
}

// MARK: A speed test

/// The path of one star: from the edge of the open shape down into the real island, swinging around a little. Nearly all of them come from below.
static float2 fall(float u, float a, constant Halo &h) {
    float w = (a * 1.24 - 0.12) * M_PI_F + 0.75 * (1 - u) * (1 - u) * (a < 0.5 ? -1 : 1) * 0.6, far = pow(max(u, 0.0), 0.66); float2 n, e = rim((a * 1.24 - 0.12) / 2, h.pill.zw, h.pill.w, n);
    float2 out = float2(cos(w), sin(w)) * float2(h.body.z * 1.12, (h.body.y + h.body.w - h.pill.y) * 1.25); return h.pill.xy + mix(e - n * 2, out, far);
}
/// Free space for the words, soft at its edges.
static float clear(float2 p, float2 at, float2 size) { float2 q = (p - at) / size; q *= q; return exp(-dot(q, q)); }
vertex Star halo_rush(uint v [[vertex_id]], uint i [[instance_id]], const device Sun *suns [[buffer(1)]], constant Halo &h [[buffer(0)]]) {
    Star o; o.at = float4(9, 9, 0, 1); o.p = 0; o.q = 0; o.color = 0; o.length = 0; o.wide = 1;
    // Near ones are few, bright and fast. Far ones are many, faint and slow.
    float a0 = dice(i * 3 + 101), s0 = dice(i * 3 + 102), k0 = dice(i * 3 + 103), near = k0 * k0 * k0, rate = 0.42 + 1.15 * near + 0.25 * k0, u = fract(s0 + h.rush.x * rate), b = clamp(u - (h.rush.x - h.rush.y) * rate * 1.5, 0.0, 1.2);
    float2 a = fall(u, a0, h), from = fall(b, a0, h), m = from - a; float len = length(m); if (len > 90) { m *= 90 / len; len = 90; }
    float light = saturate((1 - u) / 0.30) * saturate(u / 0.06) * (0.10 + 0.22 * k0 + 1.1 * near) * h.rush.z;
    light *= (1 - 0.94 * clear(a, float2(h.body.x, h.pill.y + 76), float2(88, 44))) * (1 - 0.80 * clear(a, float2(h.body.x - 122, h.pill.y + 60), float2(58, 34))) * (1 - 0.80 * clear(a, float2(h.body.x + 122, h.pill.y + 60), float2(58, 34)));
    light *= (1 - 0.85 * clear(a, float2(h.body.x - 122, h.pill.y), float2(48, 13))) * (1 - 0.85 * clear(a, float2(h.body.x + 122, h.pill.y), float2(30, 14)));
    float wide = 0.45 + 0.85 * near + 0.15 * k0; light *= pow(wide / (wide + len), 0.24); if (light < 0.012) return o;
    float3 c = tinted(pow(float3(suns[i * 5].color.rgb) / 255, 2.2), h); c = mix(c, float3(dot(c, float3(0.25, 0.6, 0.15))), 0.45) * light * 2.8; o.color = half3(picture(c, h.look.y));
    float2 way = len > 0.01 ? m / len : float2(1, 0), side = float2(-way.y, way.x), k = float2(v & 1, v >> 1) * 2 - 1, size = float2(len / 2 + wide / 2 + 2.6, wide / 2 + 2.6);
    o.q = k * size; o.p = a + m / 2 + way * o.q.x + side * o.q.y; o.length = half(len / 2); o.wide = half(wide / 2); o.at = float4(o.p.x / h.size.x * 2 - 1, 1 - o.p.y / h.size.y * 2, 0, 1); return o;
}
fragment half4 halo_spark(Star in [[stage_in]], constant Halo &h [[buffer(0)]]) {
    float d = length(float2(max(abs(in.q.x) - float(in.length), 0.0), in.q.y)) - float(in.wide), tail = in.length > 0.4 ? saturate((in.q.x + float(in.length)) / (2 * float(in.length))) : 0;
    float inside = smoothstep(-1.0, -9.0, block(in.p - h.body.xy, h.body.zw, h.look.x));
    return half4(in.color * half((saturate(0.5 - d * h.size.z * 0.7) + 0.18 * exp(-max(d, 0.0) * 1.7)) * pow(1 - 0.94 * tail, 1.3) * inside), 0);
}
