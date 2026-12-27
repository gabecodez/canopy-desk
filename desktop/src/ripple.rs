//! A small, short-lived refraction around a real click. The sample lives
//! only in memory, outside the model and speech pipelines.
use crate::overlay::Area;
use std::time::Instant;
const HALF: i32 = 86;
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
        (self.start.elapsed().as_secs_f32() / 0.46).min(1.)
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
            self.origin.1 + if self.origin.1 < 20 { -y } else { y }.round() as i32,
        )
    }
    // Return RGBA with a transparent center and rim. The radial slope
    // displaces the background and tilts the normal toward a soft key light.
    pub fn frame(&self, t: f32) -> Vec<u8> {
        let Area(x, y, w, h) = self.area;
        let mut out = vec![0; (w * h * 4) as usize];
        let radius = 5. + 64. * (1. - (1. - t).powi(2));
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
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
