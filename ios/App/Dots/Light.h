#pragma once
#include <metal_stdlib>
using namespace metal;
// What the galaxy and the light around the island have in common.

constant float REACH = 132; // the map covers this far from the middle, both ways
constexpr sampler flatmap(filter::linear, mip_filter::linear, address::clamp_to_zero), wrapped(filter::linear, address::repeat), smooth_(filter::linear, address::clamp_to_edge);
struct Sun { packed_half3 at; half power; uchar4 color; };
static inline float2 turned(float2 p, float a) { float c = cos(a), s = sin(a); return float2(p.x * c - p.y * s, p.x * s + p.y * c); }
static inline float dice(uint n) { n = (n << 13u) ^ n; n = n * (n * n * 15731u + 789221u) + 1376312589u; return float(n & 0x7fffffffu) / 2147483647.0; }
static inline float soft(float x) { x = saturate(x); return x * x * x * (x * (x * 6 - 15) + 10); }
/// Where a place in the galaxy is on its map.
static inline float2 place(float2 p) { return p / (REACH * 2) + 0.5; }
/// From light to picture: strong light bends softly towards white and keeps its color.
static inline float3 picture(float3 c, float color) {
    float top = max(c.r, max(c.g, c.b)), was = top; if (top > 1e-6) { top = 1 - exp(-top); c *= top / was; c = mix(c, float3(top), 0.42 * smoothstep(0.62, 1.0, top)); }
    float grey = dot(c, float3(0.25, 0.6, 0.15)); c = max(mix(float3(grey), c, 1.22 * color), 0); c = c * c / (c + 0.022); return pow(c, 1 / 2.2);
}
