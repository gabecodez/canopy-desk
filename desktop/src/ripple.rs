//! One expanding glass surface. Local displacement blends into translucent
//! shading over the live desktop. Only the patch at the click is sampled.
use crate::overlay::Area;
use std::time::Instant;

const HALF: i32 = 86;
const BOUNCE: f32 = 0.40;
pub const TILE: usize = 48;

pub struct Wave {
    pub area: Area,
    origin: (i32, i32),
    start: Instant,
    reach: f32,
}

struct Front {
    radius: f32,
    width: f32,
    strength: f32,
}

impl Wave {
    const TRAVEL: f32 = 0.98;

    pub fn new(origin: (i32, i32), area: Area) -> Self {
        let x = origin.0 - area.0;
        let y = origin.1 - area.1;
        let reach = (x.max(area.2 - x) as f32).hypot(y.max(area.3 - y) as f32) + 24.;
        Self {
            origin,
            area,
            start: Instant::now(),
            reach,
        }
    }
    pub fn finished(&self) -> bool {
        self.start.elapsed().as_secs_f32() >= Self::TRAVEL
    }
    fn front(&self, elapsed: f32) -> Front {
        let u = (elapsed / Self::TRAVEL).clamp(0., 1.);
        // Start with the small ripple's velocity. A continuous curve carries
        // the same crest past the corner, without a second launch.
        let lead = (290. * Self::TRAVEL).min(self.reach * 0.65);
        let distance = lead * u + (self.reach - 5. - lead) * u.powi(3) * (4. - 3. * u);
        Front {
            radius: 5. + distance,
            width: 13. + 7. * u,
            strength: (1. - 0.55 * u) * (1. - u.powi(5)).sqrt(),
        }
    }

    // Only shade and upload tiles touched by the band. An expanding wave
    // never reads back more desktop pixels.
    pub fn tiles(
        &self,
        sample: Option<&Ripple>,
        draw: impl FnMut(i32, i32, &mut [u8]) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        self.tiles_at(self.start.elapsed().as_secs_f32(), sample, draw)
    }
    fn tiles_at(
        &self,
        elapsed: f32,
        sample: Option<&Ripple>,
        mut draw: impl FnMut(i32, i32, &mut [u8]) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        let front = self.front(elapsed);
        let Area(left, top, w, h) = self.area;
        let (cx, cy) = (self.origin.0 - left, self.origin.1 - top);
        let mut tile = [0u8; TILE * TILE * 4];
        let size = TILE as i32;
        let inner = (front.radius - front.width).max(0.).powi(2);
        let outer = (front.radius + front.width).powi(2);
        let distances = |a: i32| {
            let b = a + size - 1;
            let near = 0i32.clamp(a, b);
            let far = a.abs().max(b.abs());
            ((near as f32).powi(2), (far as f32).powi(2))
        };
        for y in (0..h).step_by(TILE) {
            let (min_y, max_y) = distances(y - cy);
            if min_y > outer {
                continue;
            }
            for x in (0..w).step_by(TILE) {
                let (min_x, max_x) = distances(x - cx);
                if min_x + min_y > outer || max_x + max_y < inner {
                    continue;
                }
                tile.fill(0);
                for row in 0..size.min(h - y) {
                    let dy = (y + row - cy) as f32;
                    for col in 0..size.min(w - x) {
                        let dx = (x + col - cx) as f32;
                        let d2 = dx * dx + dy * dy;
                        if d2 <= inner || d2 >= outer {
                            continue;
                        }
                        let dst = ((row * size + col) * 4) as usize;
                        tile[dst..dst + 4].copy_from_slice(&front.glass(dx, dy, d2.sqrt(), sample));
                    }
                }
                draw(x, y, &mut tile)?;
            }
        }
        Ok(())
    }
}

impl Front {
    // Premultiplied color lets the desktop itself supply the background.
    // The tilted normal catches light on one side and shades the other.
    fn glass(&self, dx: f32, dy: f32, distance: f32, sample: Option<&Ripple>) -> [u8; 4] {
        let z = (distance - self.radius) / self.width;
        let crest = (1. - z * z).powi(2) * self.strength;
        let slope = 4. * z * crest;
        let shine = 0.52 * slope * (dx + dy) / distance.max(1.);
        let tint = crest * 0.43;
        let transmission = (1. - shine.abs()) * (1. - tint);
        let mut rgb = [144., 255., 217.].map(|c| 255. * shine.max(0.) * (1. - tint) + c * tint);
        let mut alpha = 1. - transmission;
        // Fade only the pixel displacement before reaching the sample edge.
        // Both the light and the tint stay continuous across that boundary.
        if let Some(patch) = sample.filter(|p| !p.pixels.is_empty() && distance < 78.) {
            let amount = ((78. - distance) / 22.).min(1.) * (slope.abs() * 4.).min(1.);
            let offset = 1. + 4.5 * slope / distance.max(1.);
            let Area(x, y, w, h) = patch.area;
            let sx = (patch.origin.0 - x + (dx * offset).round() as i32).clamp(0, w - 1);
            let sy = (patch.origin.1 - y + (dy * offset).round() as i32).clamp(0, h - 1);
            let src = ((sy * w + sx) * 4) as usize;
            for (c, v) in rgb.iter_mut().enumerate() {
                *v += patch.pixels[src + c] as f32 * transmission * amount;
            }
            alpha += transmission * amount;
        }
        [
            rgb[0] as u8,
            rgb[1] as u8,
            rgb[2] as u8,
            (alpha * 255.) as u8,
        ]
    }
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
    // The character and stamps settle while the wave continues outward.
    pub fn frame(&self, t: f32) -> Vec<u8> {
        let Area(_, _, w, h) = self.area;
        let mut out = vec![0; (w * h * 4) as usize];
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
    fn one_crest_reaches_every_corner_and_fades() {
        let screen = Area(-100, 50, 3840, 2160);
        for p in [screen.center(), (-100, 50), (3739, 2209), (320, 1024)] {
            let wave = Wave::new(p, screen);
            let mut prev = wave.front(0.);
            assert_eq!(prev.radius, 5.);
            for n in 1..=1000 {
                let next = wave.front(Wave::TRAVEL * n as f32 / 1000.);
                assert!(next.radius > prev.radius && next.strength <= prev.strength);
                prev = next;
            }
            for (x, y) in [(-100, 50), (-100, 2209), (3739, 50), (3739, 2209)] {
                assert!(prev.radius - prev.width > ((x - p.0) as f32).hypot((y - p.1) as f32));
            }
            assert_eq!(prev.strength, 0.);
        }
    }
    #[test]
    fn every_frame_has_one_unbroken_band_across_tile_boundaries() {
        let wave = Wave::new((0, 50), Area(0, 0, 801, 101));
        for elapsed in [0.08, 0.14, 0.2, 0.28, 0.42, 0.60, 0.78] {
            let mut row = [false; 801];
            wave.tiles_at(elapsed, None, |x, y, rgba| {
                if (y..y + TILE as i32).contains(&50) {
                    let start = (50 - y) as usize * TILE;
                    for (col, covered) in row[x as usize..].iter_mut().take(TILE).enumerate() {
                        *covered = rgba[4 * (start + col) + 3] > 0;
                    }
                }
                Ok(())
            })
            .unwrap();
            assert_eq!(row.windows(2).filter(|p| !p[0] && p[1]).count(), 1);
            assert_eq!(row.windows(2).filter(|p| p[0] && !p[1]).count(), 1);
            assert!(row[wave.front(elapsed).radius.round() as usize]);
        }
    }
    #[test]
    fn glass_keeps_highlights_and_shadows_at_every_radius() {
        let wave = Wave::new((0, 0), Area(0, 0, 1600, 900));
        for t in [0.10, 0.17, 0.30, 0.55, 0.8] {
            let f = wave.front(t);
            let a = f.radius + 0.45 * f.width;
            let b = f.radius - 0.45 * f.width;
            let light = f.glass(a, 0., a, None);
            let dark = f.glass(b, 0., b, None);
            assert!(light[0] > dark[0] && light[3] > 0 && dark[3] > 0);
            for d in [f.radius - f.width, f.radius + f.width] {
                assert_eq!(f.glass(d, 0., d, None)[3], 0);
            }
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
    fn near_the_click_refraction_is_clipped_to_the_screen() {
        let area = Ripple::bounds((0, 0), Area(0, 0, 100, 100));
        assert_eq!(area, Area(0, 0, 86, 86));
        let pixels = vec![100; 86 * 86 * 4];
        let wave = Ripple::new((0, 0), area, pixels);
        let front = Front {
            radius: 48.,
            width: 13.,
            strength: 1.,
        };
        let color = front.glass(53., 0., 53., Some(&wave));
        assert_eq!(color[3], 255);
        assert_ne!(color[1], 100);
        assert_eq!(
            Ripple::bounds((99, 99), Area(0, 0, 100, 100)),
            Area(13, 13, 87, 87)
        );
    }
}
