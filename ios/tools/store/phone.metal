// The phone in the store pictures: a real shape in space, found by walking along each line of sight. It stands in millimeters, and the galaxy behind it is the light it reflects.
struct Pose { float4 x, y, z; /* the phone's own right, up and front */ float4 at; /* where its middle is, w: how far away the camera is */ float4 view; /* w, h, focal, which moment */ float4 half_; /* half width, half height, half depth, corner */ float4 pic; /* where this picture lies in the galaxy: x from, x wide, island half width, light */ };
struct Hit { float d; int what; }; // 0 metal, 1 glass
static float flatBox(float2 p, float2 b, float r) { float2 q = abs(p) - b + r, m = max(q, 0.0); return pow(pow(m.x, 2.35) + pow(m.y, 2.35), 1 / 2.35) + min(max(q.x, q.y), 0.0) - r; }
static float solid(float flat, float z, float deep, float round) { float2 w = float2(flat + round, abs(z) - deep + round); return min(max(w.x, w.y), 0.0) + length(max(w, 0.0)) - round; }
static float knob(float3 p, float x, float y, float tall) { return length(max(abs(p - float3(x, y, 0)) - float3(0.45, tall - 0.9, 0.65), 0.0)) - 0.62; }
static float body(float3 p, constant Pose &o) {
    float d = solid(flatBox(p.xy, o.half_.xy, o.half_.w), p.z, o.half_.z, 2.3), x = o.half_.x - 0.20;
    d = min(d, min(knob(p, x, 21, 9.5), knob(p, x, -22, 8.5)));
    return min(d, min(knob(p, -x, 38, 4.2), min(knob(p, -x, 24.5, 6.2), knob(p, -x, 9.5, 6.2))));
}
/// What the phone sees around it: the galaxy behind, blurred as much as the metal is rough, and two long soft lamps in front.
static float3 around(float3 d, float rough, constant Pose &o, texture2d<float> sky, float2 uv) {
    constexpr sampler s(filter::linear, mip_filter::linear, address::clamp_to_edge);
    uint n = uint(o.view.w); float2 soft = (float2(fract(float(n) * 0.7548777), fract(float(n) * 0.5698403)) + float2(fract(float(n) * 0.3247), fract(float(n) * 0.6823)) - 1) * exp2(rough) * 1.6 / float2(sky.get_width(), sky.get_height()); // another place every time, so the blur is smooth
    float2 at = clamp(uv + float2(d.x * o.pic.y * 1.5, -d.y * 0.42) + soft, 0.0, 1.0); float3 far = pow(sky.sample(s, at, level(rough)).rgb, 2.2);
    float back = smoothstep(0.55, -0.35, d.z); float3 lamp = float3(0.86, 0.92, 1.0) * (exp(-pow((d.x + 0.62) / 0.17, 2.0)) * smoothstep(-0.7, 0.5, d.y) * 0.95) + float3(1.0, 0.93, 0.84) * (exp(-pow((d.x - 0.80) / 0.11, 2.0)) * smoothstep(0.8, -0.3, d.y) * 0.55) + float3(0.80, 0.88, 1.0) * exp(-pow((d.y - 0.80) / 0.16, 2.0)) * 0.55;
    return far * back * 4.2 + lamp * smoothstep(-0.35, 0.25, d.z) * o.pic.w + 0.012;
}
fragment float4 phone_draw(Skin in [[stage_in]], constant Pose &o [[buffer(0)]], texture2d<float> screen [[texture(0)]], texture2d<float> sky [[texture(1)]]) {
    uint n = uint(o.view.w); float2 jit = float2(fract(float(n) * 0.7548777 + 0.5), fract(float(n) * 0.5698403 + 0.5)); float2 px = float2(in.at.x + jit.x - 0.5 - o.view.x / 2, o.view.y / 2 - in.at.y - jit.y + 0.5);
    float3 dir = normalize(float3(px, -o.view.z)), eye = float3(0, 0, o.at.w) - o.at.xyz; float3 e = float3(dot(eye, o.x.xyz), dot(eye, o.y.xyz), dot(eye, o.z.xyz)), d = float3(dot(dir, o.x.xyz), dot(dir, o.y.xyz), dot(dir, o.z.xyz));
    float3 b = o.half_.xyz + 2, t0 = (-b - e) / d, t1 = (b - e) / d, lo = min(t0, t1), hi = max(t0, t1); float t = max(lo.x, max(lo.y, lo.z)), end = min(hi.x, min(hi.y, hi.z)); if (t > end) return 0;
    float dist = 1; for (int i = 0; i < 110 && t < end; i++) { dist = body(e + d * t, o); if (dist < 0.004) break; t += dist * 0.86; } if (dist > 0.03) return 0;
    float3 p = e + d * t; const float2 h = float2(0.02, 0); float3 k = normalize(float3(body(p + h.xyy, o) - body(p - h.xyy, o), body(p + h.yxy, o) - body(p - h.yxy, o), body(p + h.yyx, o) - body(p - h.yyx, o)));
    float flat = flatBox(p.xy, o.half_.xy, o.half_.w), front = step(o.half_.z - 0.35, p.z); float3 r = reflect(d, k), R = r.x * o.x.xyz + r.y * o.y.xyz + r.z * o.z.xyz; float2 uv = float2(o.pic.x + in.at.x / o.view.x * o.pic.y, in.at.y / o.view.y);
    float facing = saturate(-dot(d, k)), fresnel = pow(1 - facing, 5.0);
    if (front > 0 && flat < -1.05) { // glass
        float3 c = 0.0015; float edge = 1.75, inside = flatBox(p.xy, o.half_.xy - edge, o.half_.w - edge);
        if (inside < 0.02) {
            constexpr sampler s(filter::linear, address::clamp_to_edge); float2 q = p.xy / (o.half_.xy - edge) * float2(0.5, -0.5) + 0.5; c = screen.sample(s, q, level(0)).rgb * saturate(0.5 - inside / 0.03);
            float wide = (o.half_.x - edge) * 2, pt = wide / 402; float2 i = float2(p.x, o.half_.y - edge - p.y) / pt - float2(0, 32.5); float isle = length(float2(max(abs(i.x) - (o.pic.z - 18.5), 0.0), i.y)) - 18.5; c = mix(c, float3(0.0008), saturate(0.5 - isle / 0.35));
        }
        return float4(c + around(R, 5.0, o, sky, uv) * (0.004 + 0.5 * fresnel) * 0.5, 1); // only a breath of it: the app's blacks stay black
    }
    // Dark metal, brushed a little. A thin bright line where it meets the glass.
    float3 tone = mix(float3(0.62, 0.64, 0.67), float3(1), fresnel * 0.8); float3 c = around(R, 4.6, o, sky, uv) * tone * 1.15; float groove = smoothstep(0.30, 0.0, abs(flat + 1.05)) * front; c *= 1 - 0.75 * groove;
    return float4(c + 0.004, 1);
}
fragment float4 copy_draw(Skin in [[stage_in]], texture2d<float> pic [[texture(0)]], constant float4 &o [[buffer(0)]]) { return float4(pow(max(pic.read(uint2(in.at.xy) + uint2(uint(o.x), 0)).rgb, 0), 2.2), 1); }
fragment float4 seen_draw(Skin in [[stage_in]], texture2d<float> pic [[texture(0)]]) { // to the picture file. A little noise, so that dark skies have no steps.
    uint2 q = uint2(in.at.xy); float3 c = saturate(pic.read(q).rgb); c = select(1.055 * pow(c, 1 / 2.4) - 0.055, c * 12.92, c < 0.0031308); float n = hash(q.x + q.y * 4099) + hash(q.x * 3 + q.y * 5003 + 7919) - 1; return float4(c + n / 255 * 0.6, 1);
}
fragment float4 sum_draw(Skin in [[stage_in]], texture2d<float> pic [[texture(0)]], constant float &share [[buffer(0)]]) { return pic.read(uint2(in.at.xy)) * share; }

/// One part of the app's screen, without a phone and without its black. Behind it the galaxy holds back a little.
fragment float4 bare_draw(Skin in [[stage_in]], constant float4 *o [[buffer(0)]], texture2d<float> sky [[texture(0)]], texture2d<float> screen [[texture(1)]]) {
    constexpr sampler s(filter::linear, mip_filter::linear, address::clamp_to_edge); float2 at = in.at.xy; float3 far = pow(max(sky.read(uint2(at) + uint2(uint(o[0].x), 0)).rgb, 0), 2.2);
    float w = o[0].y * o[1].w, h = w * o[1].z; float2 uv = float2((at.x - o[0].y / 2) / w + 0.5, o[1].x + (at.y - o[0].w * o[0].z) / h); float3 c = screen.sample(s, uv).rgb;
    float in_ = step(o[1].x, uv.y) * step(uv.y, o[1].y) * step(0.0, uv.x) * step(uv.x, 1.0), l = max(c.r, max(c.g, c.b)), solid = smoothstep(0.014, 0.05, l) * in_;
    float2 mid = float2(0.5, (o[1].x + o[1].y) / 2), half_ = float2(0.62, (o[1].y - o[1].x) * 0.85), q = (uv - mid) / half_; float words = exp(-pow((at.y / o[0].z - 0.12) / 0.11, 2.0));
    float quiet = 1 - 0.80 * exp(-pow(dot(q, q), 1.3)) - 0.55 * words; return float4(mix(far * max(quiet, 0.12), c, solid), 1);
}
