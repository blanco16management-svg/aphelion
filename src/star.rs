//! The light that runs around the address while a page loads: a falling star. It starts in the middle of the top, goes around once, and
//! ends where it began. Every pixel is worked out by itself, because lines on top of each other never look like light.
use crate::ui::R;

/// How far around the edge it shines, in points.
pub const SHINE: f64 = 9.0;
/// Back home it draws in its tail. This long after it got there all of it is in, and that is what you hear and feel.
pub const SNAP: f64 = 0.34;
/// How long it takes until it is gone.
pub const LAND: f64 = 1.1;
/// How hard it is pulled home, `t` seconds after the page was there: softly at first, so it falls faster and faster, and then it is caught.
pub fn pull(t: f64) -> f64 { 26.0 + 440.0 * soft(t / 0.42) }

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Star {
    /// How far around it is, 0 to 1. 0: there is none.
    pub head: f64,
    /// How fast, in rounds a second.
    pub speed: f64,
    /// The same a little later: its tail gets longer and shorter after it gets faster and slower.
    pub drag: f64,
    /// The time that its tail streams by. It stands still when the star does.
    pub flow: f64,
    /// Since when it is back.
    pub over: Option<f64>,
    /// Its color, for people on the Thanks page who like it.
    pub gold: bool,
}

fn soft(k: f64) -> f64 { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) }
/// Something uneven without steps, from -1 to 1.
fn noise(x: f64) -> f64 {
    let at = |i: f64| ((i * 127.1).sin() * 43758.547).rem_euclid(1.0) * 2.0 - 1.0;
    let i = x.floor();
    at(i) + (at(i + 1.0) - at(i)) * soft(x - i)
}
/// One place along the edge: how bright the line is there and how wide, the haze around it, and two strands beside it (how far off, how bright).
#[derive(Clone, Copy, Default)]
struct Spot { line: f32, thin: f32, haze: f32, strands: [(f32, f32); 2] }
/// Where on the edge something is, that far along it from the middle of its top, seen from the middle of the capsule.
fn place(along: f64, half: f64, round: f64) -> (f64, f64) {
    let bow = std::f64::consts::PI * round;
    let s = along.rem_euclid(4.0 * half + 2.0 * bow);
    if s < half { (s, -round) }
    else if s < half + bow { let k = (s - half) / round; (half + round * k.sin(), -round * k.cos()) }
    else if s < 3.0 * half + bow { (2.0 * half + bow - s, round) }
    else if s < 3.0 * half + 2.0 * bow { let k = (s - 3.0 * half - bow) / round; (-half - round * k.sin(), round * k.cos()) }
    else { (s - 4.0 * half - 2.0 * bow, -round) }
}
/// So many of them in a point.
const FINE: f64 = 3.0;

/// The picture of it, four bytes a pixel: red, green, blue, opacity, with the colors already multiplied by that. `edge`: the capsule it runs
/// around. `x`, `y`: the point where the picture begins, which is `w` times `h` pixels large with `scale` of them in a point.
pub fn picture(edge: &R, q: &Star, (x, y): (f64, f64), scale: f64, (w, h): (usize, usize), out: &mut Vec<u8>) {
    out.clear();
    out.resize(w * h * 4, 0);
    if q.head <= 0.0 { return }
    let (round, half) = (edge.h / 2.0, (edge.w - edge.h).max(0.0) / 2.0);
    let bow = std::f64::consts::PI * round;
    let all = 4.0 * half + 2.0 * bow;
    let head = q.head * all;
    let t = q.over.unwrap_or(0.0);
    // The faster it falls, the longer it gets.
    let long = 1.0 + (q.drag * 1.1).min(2.6);
    let home = q.over.is_some();
    // Back home: its tail runs into it, faster and faster, and it swells until all of it is in. Then it lets go of its light.
    let lost = if home { let k = (t / SNAP).min(1.0); k * k * (all + 40.0) } else { 0.0 };
    let after = t - SNAP;
    let burst = if home { (-(after / if after < 0.0 { 0.15 } else { 0.17 }).powi(2)).exp() } else { 0.0 };
    let gone = 1.0 - soft((t - 0.44) / (LAND - 0.46));
    // While it waits for a slow page it breathes, and every breath runs down its tail.
    let calm = if home { 0.0 } else { (-q.drag * 9.0).exp() * soft((q.flow - 0.8) / 0.8) };
    let beat = (q.flow * 0.42).fract();
    let breath = calm * (-((beat - 0.12) / 0.13).powi(2)).exp();
    // It lights up like a match, and never burns quite evenly.
    let born = soft(q.flow / 0.14) + 0.55 * (-((q.flow - 0.13) / 0.07).powi(2)).exp();
    let glow = (born * (1.0 + 0.07 * noise(q.flow * 9.0)) + 0.3 * breath + 0.95 * burst) * gone;
    // At rest it is round.
    let rest = if home { soft(t / SNAP) as f32 } else { 0.0 };
    let twinkle = burst * gone;

    // Along the edge first. Then a pixel only has to look up what is nearest to it.
    let spots: Vec<Spot> = (0..(all * FINE) as usize + 2).map(|i| {
        let s = i as f64 / FINE;
        // In front of the star it ends within a point or two, not at once.
        let (u, front) = ((head - s).max(0.0), (-((s - head).max(0.0) / 1.5).powi(2)).exp());
        if front < 0.01 { return Spot::default() }
        let there = front * soft(s / 18.0) * soft((s - lost + 40.0 * (home as u8 as f64)) / 40.0);
        if there <= 0.0 { return Spot::default() }
        let (near, mid, far) = ((-u / (8.0 * long)).exp(), (-u / (48.0 * long)).exp(), (-u / (0.45 * all)).exp());
        // What it leaves behind streams away from it, finer near the star.
        let grain = 0.6 * noise(u * 0.3 - q.flow * 26.0) + 0.45 * noise(u * 0.085 - q.flow * 7.0 + 40.0);
        let ripple = calm * 0.5 * (-((u - beat * 300.0) / 20.0).powi(2)).exp() * soft(beat / 0.1) * (1.0 - beat);
        let line = there * (ripple + 0.09 + 0.3 * far + 0.85 * mid + 1.3 * near) * (1.0 + 0.62 * grain * (1.0 - near));
        let strand = |side: f64, off: f64, k: f64| {
            let away = off * (1.0 - (-u / 42.0).exp()) * (1.0 + 0.3 * (u * 0.045 - q.flow * 3.1 + k).sin());
            let lit = there * 0.5 * soft((u - 4.0) / 16.0) * (-u / (46.0 * long)).exp() * (0.65 + 0.6 * noise(u * 0.16 - q.flow * 15.0 + k * 9.0));
            ((side * away) as f32, lit.max(0.0) as f32)
        };
        Spot { line: line as f32, thin: (0.42 + 0.22 * mid + 0.5 * near) as f32, haze: (there * (1.0 - (-u / 9.0).exp()) * (0.025 * far + 0.17 * mid + 0.3 * near)) as f32, strands: [strand(1.0, 2.1, 0.0), strand(-1.0, 1.7, 2.0)] }
    }).collect();

    let (cx, cy) = (edge.x + edge.w / 2.0, edge.y + round);
    // Finer than a pixel is as wide as a pixel, and weaker for that.
    let least = (0.36 / scale) as f32;
    let ridge = |d: f32, wide: f32| { let real = (wide * wide + least * least).sqrt(); let k = d / real; if k.abs() > 3.4 { 0.0 } else { wide / real * (-k * k).exp() } };
    // The light it throws on the black around it, and on the rim. When it lets go, that runs over all of the address once.
    let (hx, hy) = place(head, half, round);
    let wide = 20.0 + if home { 330.0 * after.max(0.0) } else { 0.0 };
    let pool = 0.085 * glow + if home && after > 0.0 { 0.15 * soft(after / 0.05) * (-after * 5.5).exp() * gone } else { 0.0 };
    let (far, wide, pool) = ((wide * 5.0).powi(2), (1.0 / (wide * wide)) as f32, pool as f32);
    let (glow, twinkle, long) = (glow as f32, twinkle as f32, long as f32);
    let reach = SHINE + 0.4;
    let shade = |out: &mut Vec<u8>, i: usize, j: usize, v: f32, warm: f32| {
        if v < 0.0012 { return }
        // Bright light is white, and faint light a little blue.
        let (a, hot) = (1.0 - (-1.3 * v).exp(), 1.0 - (-1.7 * v).exp());
        let k = (warm / v).clamp(-1.0, 1.0) * (1.0 - hot);
        // Without this you would see steps where it gets dark.
        let blur = ((i * 7 + j * 13) as u32).wrapping_mul(2654435761).rotate_left(9).wrapping_mul(1597334677) >> 24;
        let byte = |k: f32| (k * a * 255.0 + blur as f32 / 256.0).min(255.0) as u8;
        let solid = byte(1.0);
        let c = if q.gold { [1.0, 0.76 + 0.24 * hot - 0.07 * k, 0.4 + 0.6 * hot - 0.12 * k.max(0.0)] } else { [0.72 + 0.28 * hot + 0.28 * k.max(0.0), 0.84 + 0.16 * hot + 0.03 * k, 1.0 - 0.24 * k.max(0.0)] };
        out[(j * w + i) * 4..][..4].copy_from_slice(&[byte(c[0]).min(solid), byte(c[1]).min(solid), byte(c[2]).min(solid), solid]);
    };
    for j in 0..h {
        let dy = y + (j as f64 + 0.5) / scale - cy;
        if dy.abs() > round + reach { continue }
        for i in 0..w {
            let dx = x + (i as f64 + 0.5) / scale - cx;
            let away = (dx - hx).powi(2) + (dy - hy).powi(2);
            let thrown = if away < far { let k = 1.0 + away as f32 * wide; pool / (k * k.sqrt()) } else { 0.0 };
            // Where along the edge the pixel is, and how far outside of it.
            let (s, d) = if dx.abs() <= half {
                if dy.abs() + reach < round { shade(out, i, j, thrown, 0.0); continue }
                if dy < 0.0 { (dx.rem_euclid(all), -dy - round) } else { (2.0 * half + bow - dx, dy - round) }
            } else {
                let side = dx - half.copysign(dx);
                let far = side.hypot(dy);
                if far > round + reach { continue }
                if far + reach < round { shade(out, i, j, thrown, 0.0); continue }
                (if dx > 0.0 { half + round * (dy.atan2(side) + std::f64::consts::FRAC_PI_2) } else { 3.0 * half + bow + round * (-side).atan2(dy) }, far - round)
            };
            let (d, inside) = (d as f32, 1.0 - (d / reach).powi(2));
            let k = s * FINE;
            let (n, part) = (k as usize, k.fract() as f32);
            // `warm`: what is warmer than the rest, or below 0 colder.
            let (mut v, mut warm) = (thrown * 5.0 * ridge(d, 0.45), 0.0f32);
            if let (Some(a), Some(b)) = (spots.get(n), spots.get(n + 1)) && a.line + b.line > 0.0 {
                let to = |a: f32, b: f32| a + (b - a) * part;
                v += to(a.line, b.line) * ridge(d, to(a.thin, b.thin)) + to(a.haze, b.haze) * (-d.abs() / 2.4).exp();
                for (k, (a, b)) in a.strands.iter().zip(&b.strands).enumerate() { let lit = to(a.1, b.1) * ridge(d - to(a.0, b.0), 0.26); v += lit; warm += if k == 0 { lit } else { -lit } }
            }
            // The star itself: a hard drop of light, round in front and long behind, and what it does to the air around it.
            let mut ahead = s - head;
            if ahead > all / 2.0 { ahead -= all } else if ahead < -all / 2.0 { ahead += all }
            let ahead = ahead as f32;
            if ahead.abs() < 60.0 {
                let along = if ahead > 0.0 { ahead / 1.15 } else { ahead / (1.3 + 1.7 * long + (1.15 - 1.3 - 1.7 * long) * rest) };
                let drop = along * along + (d / (1.02 - 0.26 * (-ahead / 8.0).clamp(0.0, 1.0))).powi(2);
                if drop < 12.0 { v += 2.5 * glow * (-drop).exp() }
                let air = if ahead > 0.0 { ahead / (1.35 - 0.35 * rest) } else { ahead / (0.7 + 0.9 * long + (0.3 - 0.9 * long) * rest) };
                v += 0.62 * glow * (1.0 + (air * air + d * d) / 3.4).powf(-1.55);
                if twinkle > 0.01 { v += twinkle * (ridge(ahead, 0.34) * (-d.abs() / 2.7).exp() + ridge(d, 0.34) * (-ahead.abs() / 6.5).exp()) }
            }
            // Inside the light lies on the black everywhere. Outside it ends softly where the picture does.
            let edge = (inside * inside) as f32;
            shade(out, i, j, v * edge + if d < 0.0 { thrown } else { thrown * edge }, warm);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How much light there is in every quarter of the picture, clockwise from the middle of the top, and the picture.
    fn seen(q: &Star) -> ([u32; 4], Vec<u8>) {
        let (edge, mut out) = (R { x: 10.0, y: 10.0, w: 200.0, h: 30.0 }, vec![]);
        picture(&edge, q, (0.0, 0.0), 2.0, (440, 100), &mut out);
        let mut sum = [0; 4];
        for (i, p) in out.chunks_exact(4).enumerate() {
            // More color than opacity would shine brighter than white.
            assert!(p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
            let (right, low) = (i % 440 >= 220, i / 440 >= 50);
            sum[match (right, low) { (true, false) => 0, (true, true) => 1, (false, true) => 2, _ => 3 }] += p[3] as u32;
        }
        (sum, out)
    }
    #[test]
    fn the_light_is_only_where_the_star_has_been() {
        let at = |head: f64, over: Option<f64>| seen(&Star { head, flow: 1.0, over, ..Default::default() }).0;
        assert_eq!(at(0.0, None), [0; 4]);
        // It throws a little light on the other side, but the star and its tail aren't there.
        let q = at(0.4, None);
        assert!(q[1] > q[0] && q[0] > 8 * (q[2] + q[3]), "{q:?}");
        // Back home its tail is still all the way around, and comes from one side.
        let q = at(1.0, Some(0.0));
        assert!(q.iter().all(|n| *n > 0) && q[3] as f64 > q[0] as f64 * 1.3, "{q:?}");
        // Once that is in there is only the star, the same on both sides, and in the end nothing.
        let q = at(1.0, Some(SNAP)).map(f64::from);
        assert!((q[0] / q[3] - 1.0).abs() < 0.03 && (q[1] / q[2] - 1.0).abs() < 0.03 && q[0] > 2.0 * q[1], "{q:?}");
        assert_eq!(at(1.0, Some(LAND)), [0; 4]);
    }
    #[test]
    fn it_is_drawn_where_it_is() {
        // Clockwise from the middle of the top, and back there.
        for (k, x, y) in [(0.0, 0.0, -15.0), (0.25, 100.0, 0.0), (0.5, 0.0, 15.0), (0.75, -100.0, 0.0), (1.0, 0.0, -15.0)] {
            let p = place(k * (340.0 + 30.0 * std::f64::consts::PI), 85.0, 15.0);
            assert!((p.0 - x).abs() < 0.01 && (p.1 - y).abs() < 0.01, "{k} {p:?}");
        }
    }
    #[test]
    fn the_smallest_and_the_widest_address_can_be_drawn() {
        for (w, h) in [(30.0, 30.0), (20.0, 30.0), (660.0, 32.0)] { for scale in [1.0, 1.25, 2.0, 3.0] {
            picture(&R { x: 9.0, y: 9.0, w, h }, &Star { head: 0.7, speed: 9.0, drag: 9.0, flow: 1.0, over: None, gold: w > 100.0 }, (0.0, 0.0), scale, (((w + 18.0) * scale) as usize, ((h + 18.0) * scale) as usize), &mut vec![]);
        } }
    }
}
