//! A click sends a translucent crest and shadow across the main display.
//! Only the ring geometry is needed. No desktop pixels are captured.
use crate::overlay::Area;
use std::time::Instant;

const BOUNCE: f32 = 0.29;
const DURATION: f32 = 0.82;
pub struct Ripple {
    pub origin: (i32, i32),
    pub area: Area,
    radius: f32,
    start: Instant,
}
impl Ripple {
    pub fn new(origin: (i32, i32), area: Area) -> Self {
        let x = origin.0 - area.0;
        let y = origin.1 - area.1;
        let radius = (x.max(area.2 - x) as f32).hypot(y.max(area.3 - y) as f32) + 8.;
        Self {
            origin,
            area,
            radius,
            start: Instant::now(),
        }
    }
    pub fn finished(&self) -> bool {
        self.start.elapsed().as_secs_f32() >= DURATION
    }
    pub fn ring(&self) -> (f32, f32) {
        self.ring_at(self.start.elapsed().as_secs_f32() / DURATION)
    }
    fn ring_at(&self, t: f32) -> (f32, f32) {
        let t = t.clamp(0., 1.);
        let radius = 4. + self.radius * t * (1.28 - 0.28 * t);
        let opacity = 0.16 * (1. - t * t).sqrt();
        (radius, opacity)
    }
    pub fn bounce(&self) -> Option<(i32, i32)> {
        let t = self.start.elapsed().as_secs_f32() / BOUNCE;
        if t >= 1. {
            return None;
        }
        let y = if t < 0.10 {
            2. * (t * std::f32::consts::PI / 0.10).sin()
        } else {
            let (u, h) = if t < 0.66 {
                ((t - 0.10) / 0.56, 12.)
            } else {
                ((t - 0.66) / 0.34, 3.)
            };
            -4. * h * u * (1. - u)
        };
        Some((
            self.origin.0,
            self.origin.1 + if self.origin.1 < 16 { -y } else { y }.round() as i32,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ring_passes_the_farthest_corner_and_fades() {
        for p in [(0, 0), (960, 540), (1900, 90)] {
            let wave = Ripple::new(p, Area(0, 0, 1920, 1080));
            let mut prev = wave.ring_at(0.);
            assert!(prev.1 <= 0.16);
            for i in 1..=100 {
                let next = wave.ring_at(i as f32 / 100.);
                assert!(next.0 > prev.0 && next.1 <= prev.1);
                prev = next;
            }
            assert_eq!(prev.1, 0.);
            for (x, y) in [(0, 0), (1920, 0), (0, 1080), (1920, 1080)] {
                assert!(prev.0 > ((x - p.0) as f32).hypot((y - p.1) as f32));
            }
        }
    }
}
