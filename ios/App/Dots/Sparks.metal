#include <metal_stdlib>
using namespace metal;
/// Single stars in front of the galaxy: your favorites on their way, the ring, and the stars around the island.
struct Spark { float x, y, size, glow, r, g, b, a; };
struct Out { float4 at [[position]]; float size [[point_size]]; float core, wide; half3 color; };
vertex Out spark_place(uint i [[vertex_id]], const device Spark *p [[buffer(0)]], constant float2 &screen [[buffer(1)]]) {
    Spark s = p[i]; float wide = s.size + s.glow * 2 + 1;
    return { float4(s.x / screen.x * 2 - 1, 1 - s.y / screen.y * 2, 0, 1), wide, s.size / 2, wide / 2, half3(s.r, s.g, s.b) * half(s.a) };
}
fragment half4 spark_draw(Out in [[stage_in]], float2 c [[point_coord]]) {
    float r = length(c - 0.5) * in.wide * 2, core = saturate(in.core + 0.5 - r), far = saturate(1 - r / in.wide), halo = far * far * far * 0.55;
    return half4(in.color * half(max(core, halo)), 0);
}
