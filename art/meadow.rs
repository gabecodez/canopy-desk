// A deterministic software renderer. Build with rustc -O meadow.rs
use std::{
    env,
    f32::consts::TAU,
    io::{self, Write},
    ops::{Add, Mul},
};
#[derive(Clone, Copy, Default)]
struct C(f32, f32, f32);
impl Add for C {
    type Output = C;
    fn add(self, r: C) -> C {
        C(self.0 + r.0, self.1 + r.1, self.2 + r.2)
    }
}
impl Mul<f32> for C {
    type Output = C;
    fn mul(self, t: f32) -> C {
        C(self.0 * t, self.1 * t, self.2 * t)
    }
}
fn sat(x: f32) -> f32 {
    x.clamp(0., 1.)
}
fn smooth(x: f32) -> f32 {
    let t = sat(x);
    t * t * (3. - 2. * t)
}
fn mix(a: C, b: C, t: f32) -> C {
    a * (1. - sat(t)) + b * sat(t)
}
fn hash(a: i32, b: i32) -> f32 {
    let mut n = (a as u32).wrapping_mul(1597334677) ^ (b as u32).wrapping_mul(3812015801);
    n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
    n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
    (n ^ (n >> 16)) as f32 / 4294967296.
}
fn noise(x: f32, y: f32) -> f32 {
    let i = x.floor() as i32;
    let j = y.floor() as i32;
    let u = smooth(x - i as f32);
    let v = smooth(y - j as f32);
    (hash(i, j) * (1. - u) + hash(i + 1, j) * u) * (1. - v)
        + (hash(i, j + 1) * (1. - u) + hash(i + 1, j + 1) * u) * v
}
fn fb(mut x: f32, mut y: f32) -> f32 {
    let (mut a, mut v) = (0.49, 0.);
    for _ in 0..7 {
        v += a * noise(x, y);
        (x, y) = (1.89 * x - 0.86 * y + 42., 0.86 * x + 1.89 * y + 14.);
        a *= 0.53;
    }
    v - 0.5
}
struct R(u32);
impl R {
    fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / 4294967296.
    }
}
#[derive(Clone)]
struct Frame {
    w: i32,
    h: i32,
    p: Vec<C>,
}
impl Frame {
    fn pixel(&mut self, x: i32, y: i32, c: C, a: f32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            let i = (x + y * self.w) as usize;
            self.p[i] = mix(self.p[i], c, a)
        }
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), w: f32, c: C, alpha: f32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let n = dx.abs().max(dy.abs()).ceil().max(1.);
        if a.1.min(b.1) > self.h as f32 + 5. {
            return;
        }
        for k in 0..n as i32 {
            let f = k as f32 / n;
            let (x, y) = (a.0 + f * dx, a.1 + f * dy);
            if dy.abs() >= dx.abs() {
                let i = x as i32;
                for ox in -(w as i32 / 2 + 1)..=(w as i32 / 2 + 1) {
                    let d = (i as f32 + ox as f32 - x).abs();
                    self.pixel(
                        i + ox,
                        y as i32,
                        c,
                        alpha * sat(w * 0.5 + 0.52 - d) * w.min(1.),
                    )
                }
            } else {
                let j = y as i32;
                for oy in -(w as i32 / 2 + 1)..=(w as i32 / 2 + 1) {
                    let d = (j as f32 + oy as f32 - y).abs();
                    self.pixel(
                        x as i32,
                        j + oy,
                        c,
                        alpha * sat(w * 0.5 + 0.52 - d) * w.min(1.),
                    )
                }
            }
        }
    }
    fn down(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity((self.h * self.w * 3 / 4) as usize);
        for y in (0..self.h).step_by(2) {
            for x in (0..self.w).step_by(2) {
                let i = (y * self.w + x) as usize;
                let j = i + self.w as usize;
                let c = (self.p[i] + self.p[j] + self.p[i + 1] + self.p[j + 1]) * 0.25;
                let d = (hash(x, y) - 0.5) * 2.6;
                out.extend_from_slice(&[(c.0 + d) as u8, (c.1 + d) as u8, (c.2 + d) as u8]);
            }
        }
        out
    }
}
const SX: f32 = 0.815;
const SY: f32 = 0.377;
// Stars are scattered in a mixture of open sky and denser dust clouds.
// The soft halo is additive so even the brightest stars keep a small core.
const MOON_X: f32 = 0.846;
const MOON_Y: f32 = 0.329;
fn starlight(f: &mut Frame, peaks: &[f32]) {
    let mut r = R(2513972);
    let (w, h) = (f.w as f32, f.h as f32);
    for i in 0..5350 {
        let y = r.f() * 0.59;
        let x = if i < 1630 {
            r.f()
        } else {
            0.28 - 0.49 * y + 0.14 * (r.f() + r.f() + r.f() - 1.5)
        };
        if !(0.0..1.0).contains(&x) || y >= peaks[(x * w) as usize] {
            continue;
        }
        let d = ((x - MOON_X) * w / h).hypot(y - MOON_Y);
        if d < 0.036 {
            continue;
        }
        let magnitude = r.f().powi(11);
        let strength =
            (0.18 + 0.82 * r.f()) * smooth((0.55 - y) * 4.) * if i < 1630 { 1. } else { 0.5 };
        let color = mix(C(141., 198., 255.), C(255., 232., 195.), r.f().powi(3));
        let intensity = color * strength;
        let radius = 0.56 + 1.23 * magnitude;
        let span = if magnitude > 0.72 { 16 } else { 4 };
        for j in -span..=span {
            for k in -span..=span {
                let px = (x * w) as i32 + k;
                let py = (y * h) as i32 + j;
                if px < 0 || py < 0 || px >= f.w || py >= f.h {
                    continue;
                }
                let u = px as f32 - x * w;
                let v = py as f32 - y * h;
                let dist = u * u + v * v;
                let mut brightness = 1.85 * (-dist / (radius * radius)).exp();
                if span > 4 {
                    brightness += magnitude
                        * (0.28 * (-dist / 47.).exp()
                            + 0.8 * (-dist / 29. - u.abs().min(v.abs()) * 2.).exp());
                }
                let index = (py * f.w + px) as usize;
                f.p[index] = f.p[index] + intensity * brightness;
            }
        }
    }
}

fn night_sky(x: f32, y: f32, aspect: f32) -> C {
    let dx = (x - MOON_X) * aspect;
    let dy = y - MOON_Y;
    let d = dx.hypot(dy);
    let cloud = fb(6. * x, 6. * y + 8.);
    let dust = fb(33. * x + cloud * 3., y * 26. + 7.);
    let offset = x - 0.28 + 0.49 * y + cloud * 0.075;
    let band = (-125. * offset * offset).exp();
    let galaxy = band * (0.5 + cloud + 1.25 * dust).max(0.) * (1. - smooth(y * 1.45));
    let t = smooth(y * 1.9 + 0.036 + 0.115 * cloud);
    let mut sky = mix(C(6., 12., 38.), C(50., 95., 162.), t * t);
    sky = sky
        + C(19., 9., 39.) * t
        + C(49., 69., 104.) * galaxy
        + C(36., 25., 51.) * band * sat(cloud + 0.35);
    sky = mix(sky, C(251., 148., 156.), smooth((y - 0.28) * 3.6) * 0.77);
    sky = sky + C(117., 184., 219.) * (0.44 * (-9. * d).exp() + 0.7 * (-37. * d).exp());
    if d < 0.035 {
        let cut = (dx - 0.014).hypot(dy + 0.01);
        sky = if cut > 0.032 {
            C(252., 253., 229.)
        } else {
            mix(sky, C(40., 59., 108.), 0.7)
        };
    }
    sky
}

fn background(w: i32, h: i32, night: bool) -> Frame {
    let mut f = Frame {
        w,
        h,
        p: vec![C::default(); (w * h) as usize],
    };
    let mut random = R(3682394);
    let mut peaks = Vec::new();
    for i in 0..w {
        let x = i as f32 / w as f32;
        let slopes = [
            0.464 + 0.055 * (8. * x + 3.3).cos() + 0.17 * fb(x * 11., 44.),
            0.542 + 0.068 * (x * 9. - 5.2).cos() + 0.13 * fb(15. + x * 7., 32.),
            0.578 + 0.11 * (x * 5.3 - 2.6).cos() + 0.120 * fb(x * 7., 10.),
            0.672 + 0.11 * (x * 5.4 - 2.1).cos() + 0.095 * fb(x * 6., 21.),
        ];
        peaks.push(slopes.iter().copied().fold(1.0, f32::min));
        let fog = sat(1. - (x - SX).abs() * 2.);
        for j in 0..h {
            let y = j as f32 / h as f32;
            let dx = (x - SX) * w as f32 / h as f32;
            let dy = y - SY;
            let d = (dx * dx + dy * dy).sqrt();
            let mut c = mix(
                C(89., 163., 207.),
                C(255., 223., 184.),
                smooth((y + 0.06 + 0.07 * fog) / 0.64),
            );
            if night && y < peaks[i as usize] {
                c = night_sky(x, y, w as f32 / h as f32);
            } else if !night && y < slopes[0] {
                let clouds =
                    fb(x * 4.6 + 1., y * 11. + 11. + x * 2.3) + 0.15 * fb(x * 18., y * 55.);
                let t = smooth((clouds - 0.022) * 4.) * (0.47 + 0.46 * fog) * smooth(1.5 - y * 2.5);
                c = mix(
                    c,
                    mix(
                        C(255., 250., 240.),
                        C(255., 189., 137.),
                        y * 1.9 - clouds * 2.,
                    ),
                    t,
                );
                c = mix(c, C(255., 235., 190.), 0.66 * (-d * 3.).exp());
                c = c + C(96., 83., 42.) * ((-d * 9.).exp() + 1.85 * (-d * 42.).exp());
                if d < 0.018 {
                    c = C(255., 255., 239.)
                }
            }
            for (l, &s) in slopes.iter().enumerate() {
                if y < s {
                    continue;
                }
                let q = y - s;
                let r = fb(x * 16. + y * 5., y * 10. + 12.);
                let ridge = fb(x * 61. + 8. * r + 14. * y, y * 9. + 3.);
                let light = sat((ridge + r) * 2.2 + 0.26);
                let haze = smooth((q + 0.014) * 4.);
                c = match l {
                    0 => {
                        let rock = mix(C(110., 138., 160.), C(233., 181., 144.), light);
                        mix(
                            rock,
                            C(254., 229., 204.),
                            smooth((0.421 - y + r * 0.145 + ridge * 0.032) * 90.)
                                * (0.2 + 0.8 * light),
                        )
                    }
                    1 => mix(
                        C(83., 117., 137.),
                        C(169., 160., 150.),
                        0.36 * light + 0.35 * r,
                    ),
                    2 => mix(
                        C(46., 97., 111.),
                        C(136., 164., 147.),
                        0.42 * light + 0.45 * r,
                    ),
                    _ => mix(C(32., 76., 77.), C(86., 128., 103.), light * 0.4 + r * 0.7),
                };
                c = mix(c, C(205., 211., 210.), 0.24 - l as f32 * 0.058 + haze * 0.6);
                c = mix(c, C(255., 190., 123.), fog.powf(2.5) * 0.62);
                c = c + C(63., 47., 21.) * (-d * 7.).exp();
                if night {
                    let tint = c.1 / 255.;
                    c = mix(C(4., 13., 37.), C(86., 119., 182.), tint * tint * 0.92);
                    c = c + C(51., 34., 57.) * ((3 - l) as f32 * 0.19) * smooth((y - 0.33) * 4.);
                }
            }
            f.p[(j * w + i) as usize] = c;
        }
    }
    if night {
        starlight(&mut f, &peaks);
    }
    // Pine silhouettes in staggered stands along the ridge.
    for row in 0..4 {
        for _ in 0..1300 {
            let x = random.f();
            let z = row as f32;
            let cluster = smooth((x - 0.72) * 6.) + 0.6 * smooth((0.22 - x) * 9.);
            if random.f() > cluster {
                continue;
            }
            let base = (0.754 + 0.085 * (x * 5.4 - 2.4).cos() + 0.12 * fb(x * 6., 21.) + 0.025 * z)
                * h as f32;
            let ht = (0.015 + (random.f().powi(3) * 0.095 + 0.024 * z) * cluster) * h as f32;
            let col = mix(
                C(14., 52., 40.),
                C(81., 116., 100.),
                (3. - z) * 0.24 + random.f() * 0.2,
            );
            let col = mix(
                col,
                C(251., 181., 82.),
                sat(1. - (x - SX).abs() * 6.).powi(3) * 0.46,
            );
            let col = if night {
                C(3., 12., 29.) + C(16., 32., 50.) * (col.1 / 180.)
            } else {
                col
            };
            for k in 0..ht as i32 {
                let t = k as f32 / ht;
                let len = (t + 0.02).powf(0.78) * ht * (0.052 + random.f() * 0.080);
                let xx = x * w as f32;
                let yy = base - ht + k as f32;
                f.line((xx - len, yy + len * 0.33), (xx, yy), 1.4, col, 1.);
                f.line(
                    (xx, yy),
                    (xx + len * 0.87, yy + len * 0.35),
                    1.3,
                    col * 1.09,
                    1.,
                );
            }
        }
    }
    f
}
// Perspective camera, positive z looks across the field. Each root and local
// wind phase is fixed in world space so the same meadow repeats seamlessly.
fn ground(x: f32, z: f32) -> f32 {
    0.57 * (x * 0.36 + z * 0.22).sin() + 0.23 * (x * 0.74 - z * 0.42).sin() - 0.055 * x
}
fn render(base: &Frame, t: f32, night: bool) -> Frame {
    let mut f = base.clone();
    let mut rng = R(1097832);
    let (w, h) = (base.w as f32, base.h as f32);
    let focus = 0.85 * h;
    let project =
        |x: f32, y: f32, z: f32| (0.5 * w + x * focus / z, h * 0.63 + (1.67 - y) * focus / z);
    let mut z = 42.;
    while z > 1.80 {
        let step = (z * 0.009f32).max(0.018);
        let count = (w * 0.38 / (1. + 6. / z)) as usize;
        for _ in 0..count {
            let z = z + rng.f() * step;
            let x = (rng.f() - 0.5) * (w / focus + 0.5) * z;
            let y = ground(x, z);
            let root = project(x, y, z);
            let kind = rng.f();
            let seed = kind < 0.009;
            let size = (0.15 + 0.32 * rng.f())
                * (if seed { 1.35 } else { 1. })
                * (0.72 + noise(x * 0.62, z * 0.55) * 0.62);
            let phase = x * 1.26 + z * 0.61 + noise(x, z) * 1.8;
            let pulse = (phase - t * 2.).sin() * 0.56
                + (x * 2.8 + z * 2.3 - t * 3.).sin() * 0.22
                + (x * 0.63 + z * 0.85 - t).cos() * 0.45;
            let bend = 0.26 + 0.30 * pulse + (rng.f() - 0.5) * 0.81;
            let bx = (rng.f() - 0.5) * 0.69;
            let bz = (rng.f() - 0.5) * 0.55;
            let pix = focus / z;
            let width = (pix
                * (if seed {
                    0.0035
                } else {
                    0.007 + rng.f() * 0.008
                }))
            .clamp(0.9, 5.);
            let facing = rng.f();
            let q = noise(x * 0.7, z * 0.6);
            let s = 0.83 + 0.24 * (x * 0.71 + z * 0.61).sin() + 0.23 * q;
            let light = sat((root.0 / w - SX).abs() * 2.6);
            let sun = (1. - light).powi(3);
            let tip = mix(
                C(45., 102., 41.),
                C(164., 192., 58.),
                q * 0.44 + facing * 0.69 + 0.15 * pulse,
            );
            let tip = mix(tip, C(255., 219., 80.), sun * 0.8 + 0.08);
            let shadow = mix(C(13., 48., 35.), C(95., 105., 23.), q * 0.65 + 0.15 * pulse);
            let fog = smooth(z / 50.);
            let mut last = root;
            let seg = if z > 9. { 2 } else { 5 };
            for i in 1..=seg {
                let u = i as f32 / seg as f32;
                let lean = bx * u + bend * u * u;
                let point = project(
                    x + size * lean,
                    y + size * u * (1. - 0.27 * lean * lean),
                    z + size * bz * u,
                );
                let mut c = mix(shadow, tip, u.powi(2) * 0.82 + 0.14) * s;
                if facing > 0.968 && u > 0.5 {
                    c = mix(c, C(255., 243., 146.), 0.57)
                }
                c = mix(c, C(185., 191., 108.), fog * 0.68);
                if night {
                    let l = c.1 / 255.;
                    c = C(3., 13., 30.)
                        + C(18., 74., 71.) * (l * l)
                        + C(43., 67., 99.) * (sun * l * l * l);
                }
                f.line(
                    last,
                    point,
                    width * (if seed { 1. } else { 1.36 - u * 0.79 }),
                    c,
                    1.,
                );
                last = point;
            }
            if seed {
                let silk = mix(C(210., 177., 78.), C(255., 247., 187.), facing * 0.9 + sun);
                let silk = if night {
                    C(62., 133., 148.) + C(95., 101., 95.) * (sun * 0.7 + facing * 0.36)
                } else {
                    silk
                };
                let tip = (
                    last.0 + pix * size * 0.185 * (bx + 1.8 * bend),
                    last.1 - pix * size * 0.165 * (1. - bend.abs() * 0.6),
                );
                f.line(last, tip, (pix * 0.009).max(1.4), silk, 0.96);
                if z < 6.2 {
                    for n in 1..10 {
                        let u = n as f32 * 0.1;
                        let mid = (last.0 + (tip.0 - last.0) * u, last.1 + (tip.1 - last.1) * u);
                        let dx = pix * 0.012 * (1. - u * 0.6);
                        for sign in [-1., 1.] {
                            f.line(
                                mid,
                                (mid.0 + dx * (sign + bx + bend), mid.1 - dx * 1.5),
                                0.9,
                                silk,
                                0.64,
                            );
                        }
                    }
                }
            }
        }
        z -= step;
    }
    if night {
        return f;
    }
    // Warm atmospheric bloom across the backlit blades.
    for j in 0..f.h {
        for i in 0..f.w {
            let dy = j as f32 / h - SY;
            let dx = (i as f32 - SX * w) / h;
            let d = dx * dx + dy * dy;
            let amount = 0.26 * (-6. * d).exp() * smooth((dy + 0.06) * 6.);
            let k = (j * f.w + i) as usize;
            f.p[k] = mix(f.p[k], C(255., 198., 101.), amount);
        }
    }
    f
}
// Output raw RGB24 frames to the video encoder.
fn main() {
    let args: Vec<_> = env::args().collect();
    let night = match args[1].as_str() {
        "night" => true,
        "day" => false,
        _ => panic!("Choose day or night"),
    };
    let n: usize = args[2].parse().unwrap();
    let w = 1024;
    let h = w * 9 / 16;
    let base = background(w * 2, h * 2, night);
    let mut out = io::stdout().lock();
    for batch in (0..n).step_by(3) {
        let frames = std::thread::scope(|scope| {
            let bg = &base;
            let work: Vec<_> = (batch..n.min(batch + 3))
                .map(|i| scope.spawn(move || render(bg, TAU * i as f32 / n as f32, night).down()))
                .collect();
            work.into_iter()
                .map(|w| w.join().unwrap())
                .collect::<Vec<_>>()
        });
        for rgb in frames {
            out.write_all(&rgb).unwrap();
        }
        if batch % 18 == 0 {
            eprintln!("{} {}/{}", args[1], batch, n);
        }
    }
}
