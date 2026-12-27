//! A local splash followed by a display-wide crest. Only the splash uses
//! a small sample around a real click. The sample lives
//! only in memory, outside the model and speech pipelines.
use crate::overlay::Area;
use std::time::Instant;
const HALF: i32 = 86;
// The wider wave carries no pixel data and can finish independently
// of the bounce, the return flight and the next command.
pub struct Wave {
    pub origin: (i32, i32),
    pub area: Area,
    start: Instant,
    reach: f32,
}
impl Wave {
    const DELAY: f32 = 0.12;
    const TRAVEL: f32 = 0.80;

    pub fn new(origin: (i32, i32), area: Area) -> Self {
        let x = origin.0 - area.0;
        let y = origin.1 - area.1;
        let reach = (x.max(area.2 - x) as f32).hypot(y.max(area.3 - y) as f32) + 8.;
        Self {
            origin,
            area,
            start: Instant::now(),
            reach,
        }
    }
    pub fn finished(&self) -> bool {
        self.start.elapsed().as_secs_f32() >= Self::DELAY + Self::TRAVEL
    }
    pub fn ring(&self) -> Option<(f32, f32)> {
        self.ring_at(self.start.elapsed().as_secs_f32())
    }
    fn ring_at(&self, elapsed: f32) -> Option<(f32, f32)> {
        let u = (elapsed - Self::DELAY) / Self::TRAVEL;
        if !(0.0..1.0).contains(&u) {
            return None;
        }
        // Leave the splash at its current radius. Ease the crest into
        // motion, then let it thin out as it clears the farthest corner.
        let start = splash_radius(Self::DELAY / BOUNCE);
        let progress = u * (0.16 + u * (2.28 - 1.44 * u));
        let radius = start + (self.reach - start) * progress;
        let alpha = 0.20 * (u * 12.).min(1.) * (1. - u * u).sqrt();
        Some((radius, alpha))
    }
}
const BOUNCE: f32 = 0.40;
fn splash_radius(t: f32) -> f32 {
    5. + 64. * (1. - (1. - t).powi(2))
}
pub struct Ripple {
    pub origin: (i32, i32),
    pub area: Area,
    pixels: Vec<u8>,
    start: Instant,
}
impl Ripple {
    pub fn bounds((x, y): (i32, i32), screen: Area) -> Area {
        let left = (x - HALF).max(screen.0);
        let top = (y - HALF).max(screen.1);
        Area(
            left,
            top,
            (x + HALF).min(screen.0 + screen.2) - left,
            (y + HALF).min(screen.1 + screen.3) - top,
        )
    }
    pub fn new(origin: (i32, i32), area: Area, pixels: Vec<u8>) -> Self {
        Self {
            origin,
            area,
            pixels,
            start: Instant::now(),
        }
    }
    pub fn land(mut self) -> Self {
        self.start = Instant::now();
        self
    }
    pub fn phase(&self) -> f32 {
        (self.start.elapsed().as_secs_f32() / BOUNCE).min(1.)
    }
    pub fn finished(&self) -> bool {
        self.phase() >= 1.
    }
    pub fn bounce(&self) -> (i32, i32) {
        let t = self.phase();
        // A short press, then two progressively smaller parabolic hops.
        let y = if t < 0.10 {
            3. * (t * std::f32::consts::PI / 0.10).sin()
        } else {
            let (u, h) = if t < 0.66 {
                ((t - 0.10) / 0.56, 16.)
            } else {
                ((t - 0.66) / 0.34, 5.)
            };
            -4. * h * u * (1. - u)
        };
        (
            self.origin.0,
            self.origin.1
                + if self.origin.1 - self.area.1 < 20 {
                    -y
                } else {
                    y
                }
                .round() as i32,
        )
    }
    // Return RGBA with a transparent center and rim. The radial slope
    // displaces the background and tilts the normal toward a soft key light.
    pub fn frame(&self, t: f32) -> Vec<u8> {
        let Area(x, y, w, h) = self.area;
        let mut out = vec![0; (w * h * 4) as usize];
        if t >= 1. {
            return out;
        }
        let radius = splash_radius(t);
        let fade = (1. - t).sqrt();
        for row in 0..h {
            for col in 0..w {
                let dx = (x + col - self.origin.0) as f32;
                let dy = (y + row - self.origin.1) as f32;
                let distance = (dx * dx + dy * dy).sqrt().max(1.);
                let z = (distance - radius) / 13.;
                if z.abs() >= 1. {
                    continue;
                }
                let crest = (1. - z * z).powi(2) * fade;
                let slope = 4. * z * crest;
                let offset = 4.5 * slope / distance;
                let sx = (col + (dx * offset).round() as i32).clamp(0, w - 1);
                let sy = (row + (dy * offset).round() as i32).clamp(0, h - 1);
                let src = ((sy * w + sx) * 4) as usize;
                let dst = ((row * w + col) * 4) as usize;
                let shine = 0.52 * slope * (dx + dy) / distance;
                let tint = [144., 255., 217.];
                if self.pixels.is_empty() {
                    if (distance - radius).abs() < 2. {
                        out[dst..dst + 4].copy_from_slice(&[129, 227, 178, 255]);
                    }
                    continue;
                }
                for c in 0..3 {
                    let color = self.pixels[src + c] as f32;
                    let lit = if shine > 0. {
                        color + (255. - color) * shine
                    } else {
                        color * (1. + shine)
                    };
                    out[dst + c] = (lit + (tint[c] - lit) * crest * 0.43) as u8;
                }
                out[dst + 3] = 255;
            }
        }
        self.confetti(&mut out, t);
        out
    }

    // Hand-drawn pixel stamps. Keep the center clear and aim the heart
    // into the display even when the target is in a corner.
    fn confetti(&self, out: &mut [u8], t: f32) {
        const HEART: [&str; 6] = [
            ".##.##.", "#######", "#######", ".#####.", "..###..", "...#...",
        ];
        const STAR: [&str; 7] = [
            "...#...", "...#...", "..###..", "#######", "..###..", "...#...", "...#...",
        ];
        let Area(left, top, w, h) = self.area;
        let (cx, cy) = (self.origin.0 - left, self.origin.1 - top);
        let side = if cx < 48 { 1. } else { -1. };
        let up = if cy < 62 { 1. } else { -1. };
        let stamps = [
            (
                HEART.as_slice(),
                side * 25.,
                up * 48.,
                0.03,
                2.2,
                [255, 139, 161, 255],
            ),
            (
                STAR.as_slice(),
                -side * 40.,
                up * 24.,
                0.10,
                1.5,
                [255, 218, 114, 255],
            ),
            (
                STAR.as_slice(),
                side * 36.,
                -up * 14.,
                0.19,
                1.2,
                [154, 243, 199, 255],
            ),
        ];
        for (art, dx, dy, delay, scale, color) in stamps {
            let u = ((t - delay) / (1. - delay)).clamp(0., 1.);
            let size = (scale * (u / 0.22).min(1.) * ((1. - u) / 0.40).min(1.) * 7.).round() as i32;
            if size < 3 {
                continue;
            }
            let travel = 1. - 0.78 * (1. - u).powi(3);
            let x0 = cx + (dx * travel).round() as i32 - size / 2;
            let y0 = cy + (dy * travel + 10. * u * (u - 1.)).round() as i32 - size / 2;
            let height = (size * art.len() as i32 + 3) / 7;
            let filled = |x: i32, y: i32| {
                (0..size).contains(&x)
                    && (0..height).contains(&y)
                    && art[(y * art.len() as i32 / height) as usize].as_bytes()
                        [(x * 7 / size) as usize]
                        == b'#'
            };
            for y in -1..=height {
                for x in -1..=size {
                    let (col, row) = (x0 + x, y0 + y);
                    if !(0..w).contains(&col) || !(0..h).contains(&row) {
                        continue;
                    }
                    let paint = if filled(x, y) {
                        color
                    } else if filled(x - 1, y)
                        || filled(x + 1, y)
                        || filled(x, y - 1)
                        || filled(x, y + 1)
                    {
                        [16, 60, 53, 255]
                    } else {
                        continue;
                    };
                    let dst = ((row * w + col) * 4) as usize;
                    out[dst..dst + 4].copy_from_slice(&paint);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crest_leaves_the_splash_and_reaches_every_corner() {
        let screen = Area(-100, 50, 3840, 2160);
        for p in [screen.center(), (-100, 50), (3739, 2209), (320, 1024)] {
            let wave = Wave::new(p, screen);
            assert!(wave.ring_at(0.).is_none());
            let mut prev = wave.ring_at(Wave::DELAY).unwrap();
            assert_eq!(prev, (splash_radius(Wave::DELAY / BOUNCE), 0.));
            for n in 1..1000 {
                let next = wave
                    .ring_at(Wave::DELAY + Wave::TRAVEL * n as f32 / 1000.)
                    .unwrap();
                assert!(next.0 > prev.0 && next.1 <= 0.20);
                prev = next;
            }
            for (x, y) in [(-100, 50), (-100, 2209), (3739, 50), (3739, 2209)] {
                assert!(prev.0 > ((x - p.0) as f32).hypot((y - p.1) as f32));
            }
            assert!(prev.1 < 0.01);
            assert!(wave.ring_at(1.).is_none());
        }
    }
    #[test]
    fn heart_stays_visible_at_the_edges_and_clears_on_landing() {
        let screen = Area(0, 0, 800, 600);
        for point in [(400, 300), (0, 0), (799, 0), (0, 599), (799, 599)] {
            let area = Ripple::bounds(point, screen);
            let wave = Ripple::new(point, area, vec![]);
            let middle = wave.frame(0.5);
            assert!(middle.as_chunks::<4>().0.contains(&[255, 139, 161, 255]));
            let index = ((point.1 - area.1) * area.2 + point.0 - area.0) as usize * 4;
            assert_eq!(middle[index + 3], 0);
            assert!(wave.frame(1.).iter().all(|v| *v == 0));
        }
    }
    #[test]
    fn only_the_wave_refracts_and_edges_are_clipped() {
        let area = Ripple::bounds((0, 0), Area(0, 0, 100, 100));
        assert_eq!(area, Area(0, 0, 86, 86));
        let pixels = vec![100; 86 * 86 * 4];
        let wave = Ripple::new((0, 0), area, pixels);
        let frame = wave.frame(0.5);
        assert_eq!(frame[3], 0);
        assert_eq!(frame[53 * 4 + 3], 255);
        assert_ne!(frame[53 * 4 + 1], 100);
        assert_eq!(frame[85 * 4 + 3], 0);
        assert_eq!(
            Ripple::bounds((99, 99), Area(0, 0, 100, 100)),
            Area(13, 13, 87, 87)
        );
    }
}
