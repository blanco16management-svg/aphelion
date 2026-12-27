//! The light that runs around the address while a page loads: a falling star. It starts in the middle of the top, goes around once, and
//! ends where it began. Every pixel is worked out by itself, because lines on top of each other never look like light.
use crate::ui::R;

/// How far around the edge it shines, in points.
pub const SHINE: f64 = 9.0;
/// How long it stays where it landed: first it draws in its tail, and then it goes out.
pub const LAND: f64 = 0.95;
/// How long the last part of the way takes.
pub fn falling(left: f64) -> f64 { 0.2 + 0.42 * left.max(0.0).sqrt() }
/// How much of that part is behind it. It falls faster and faster, and lands softly.
pub fn fallen(k: f64) -> f64 { 1.0 - (1.0 - k.clamp(0.0, 1.0).powf(1.7)).powf(1.7) }

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Star {
    /// How far around it is, 0 to 1. 0: there is none.
    pub head: f64,
    /// How fast, in rounds a second.
    pub speed: f64,
    /// The time that its tail streams by. It stands still when the star does.
    pub flow: f64,
    /// Since when it is back.
    pub over: Option<f64>,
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
    let long = 1.0 + (q.speed * 1.1).min(2.6);
    // Back home: its tail runs into it, it lights up, and goes out.
    let lost = if q.over.is_some() { let k = (t / 0.42).min(1.0); k * k * (all + 40.0) } else { 0.0 };
    let glow = (soft(q.flow / 0.1) * (1.0 + 0.1 * noise(q.flow * 9.0)) + if q.over.is_some() { 0.7 * (-t * 8.0).exp() + 0.55 * (-((t - 0.4) / 0.11).powi(2)).exp() } else { 0.0 }) * (1.0 - soft((t - 0.46) / (LAND - 0.48)));
    // At rest it is round.
    let rest = if q.over.is_some() { soft(t / 0.42) as f32 } else { 0.0 };
    let twinkle = if q.over.is_some() { (-((t - 0.42) / 0.12).powi(2)).exp() } else { 0.0 };

    // Along the edge first. Then a pixel only has to look up what is nearest to it.
    let spots: Vec<Spot> = (0..(all * FINE) as usize + 2).map(|i| {
        let s = i as f64 / FINE;
        // In front of the star it ends within a point or two, not at once.
        let (u, front) = ((head - s).max(0.0), (-((s - head).max(0.0) / 1.5).powi(2)).exp());
        if front < 0.01 { return Spot::default() }
        let there = front * soft(s / 18.0) * soft((s - lost + 40.0 * (q.over.is_some() as u8 as f64)) / 40.0);
        if there <= 0.0 { return Spot::default() }
        let (near, mid, far) = ((-u / (8.0 * long)).exp(), (-u / (48.0 * long)).exp(), (-u / (0.45 * all)).exp());
        // What it leaves behind streams away from it, finer near the star.
        let grain = 0.6 * noise(u * 0.3 - q.flow * 26.0) + 0.45 * noise(u * 0.085 - q.flow * 7.0 + 40.0);
        let line = there * (0.09 + 0.3 * far + 0.85 * mid + 1.3 * near) * (1.0 + 0.62 * grain * (1.0 - near));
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
    let (glow, twinkle, long) = (glow as f32, twinkle as f32, long as f32);
    let reach = SHINE + 0.4;
    for j in 0..h {
        let dy = y + (j as f64 + 0.5) / scale - cy;
        for i in 0..w {
            let dx = x + (i as f64 + 0.5) / scale - cx;
            // Where along the edge the pixel is, and how far outside of it.
            let (s, d) = if dx.abs() <= half {
                if dy.abs() + reach < round || dy.abs() > round + reach { continue }
                if dy < 0.0 { (dx.rem_euclid(all), -dy - round) } else { (2.0 * half + bow - dx, dy - round) }
            } else {
                let side = dx - half.copysign(dx);
                let far = side.hypot(dy);
                if (far - round).abs() > reach { continue }
                (if dx > 0.0 { half + round * (dy.atan2(side) + std::f64::consts::FRAC_PI_2) } else { 3.0 * half + bow + round * (-side).atan2(dy) }, far - round)
            };
            let (d, inside) = (d as f32, 1.0 - (d / reach).powi(2));
            let k = s * FINE;
            let (n, part) = (k as usize, k.fract() as f32);
            let mut v = 0.0f32;
            if let (Some(a), Some(b)) = (spots.get(n), spots.get(n + 1)) && a.line + b.line > 0.0 {
                let to = |a: f32, b: f32| a + (b - a) * part;
                v += to(a.line, b.line) * ridge(d, to(a.thin, b.thin)) + to(a.haze, b.haze) * (-d.abs() / 2.4).exp();
                for (a, b) in a.strands.iter().zip(&b.strands) { v += to(a.1, b.1) * ridge(d - to(a.0, b.0), 0.26) }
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
            v *= (inside * inside) as f32;
            if v < 0.003 { continue }
            // Bright light is white, and faint light a little blue.
            let (a, hot) = (1.0 - (-1.3 * v).exp(), 1.0 - (-1.7 * v).exp());
            // Without this you would see steps where it gets dark.
            let blur = ((i * 7 + j * 13) as u32).wrapping_mul(2654435761).rotate_left(9).wrapping_mul(1597334677) >> 24;
            let byte = |k: f32| (k * a * 255.0 + blur as f32 / 256.0).min(255.0) as u8;
            let solid = byte(1.0);
            out[(j * w + i) * 4..][..4].copy_from_slice(&[byte(0.7 + 0.3 * hot).min(solid), byte(0.83 + 0.17 * hot).min(solid), solid, solid]);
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
        let q = at(0.4, None);
        assert!(q[1] > q[0] && q[0] > 0 && q[2] == 0 && q[3] == 0, "{q:?}");
        // Back home its tail is still all the way around. Then there is only the star, and then nothing.
        assert!(at(1.0, Some(0.0)).iter().all(|n| *n > 0));
        let q = at(1.0, Some(0.45));
        assert!(q[1] == 0 && q[2] == 0 && q[0] > 0 && q[3] > 0, "{q:?}");
        assert_eq!(at(1.0, Some(LAND)), [0; 4]);
    }
    #[test]
    fn it_falls_faster_and_faster_and_lands_softly() {
        assert_eq!((fallen(0.0), fallen(1.0)), (0.0, 1.0));
        let step = |k: f64| fallen(k + 0.02) - fallen(k);
        assert!(step(0.0) < step(0.2) && step(0.2) < step(0.45) && step(0.45) > step(0.8) && step(0.8) > step(0.97));
    }
    #[test]
    fn the_smallest_and_the_widest_address_can_be_drawn() {
        for (w, h) in [(30.0, 30.0), (20.0, 30.0), (660.0, 32.0)] { for scale in [1.0, 1.25, 2.0, 3.0] {
            picture(&R { x: 9.0, y: 9.0, w, h }, &Star { head: 0.7, speed: 9.0, flow: 1.0, over: None }, (0.0, 0.0), scale, (((w + 18.0) * scale) as usize, ((h + 18.0) * scale) as usize), &mut vec![]);
        } }
    }
}
