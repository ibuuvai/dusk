//! A little evening landscape, drawn once in memory. No asset downloads.
const W: usize = 1504;
const H: usize = 368;
pub struct Sky(pub Vec<u32>);
fn noise(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846ca68b);
    n ^= n >> 16;
    n as f32 / 4294967296.
}
fn mix(a: u32, b: u32, u: f32) -> u32 {
    let f = u.clamp(0., 1.);
    let ch = |s: u32| {
        let l = ((a >> s) & 255) as f32;
        let r = ((b >> s) & 255) as f32;
        (l + (r - l) * f) as u32
    };
    0xff000000 | ch(16) << 16 | ch(8) << 8 | ch(0)
}
fn rough(x: f32) -> f32 {
    let y = x.floor() as u32;
    noise(y) + (noise(y + 1) - noise(y)) * x.fract()
}
fn ridge(x: f32, i: usize) -> f32 {
    let p = x + 230. * i as f32;
    let valley = (x - 532.).abs();
    88. + i as f32 * 16. - valley * (0.14 + i as f32 * 0.02)
        + 16. * rough(p / 43.)
        + 9. * rough(p / 19.)
        + 4. * rough(p / 6.)
        + 2. * rough(p / 1.6)
}
impl Sky {
    pub fn new() -> Self {
        let mut a = Self(vec![0; W * H]);
        for i in 0..W {
            let x = i as f32 / 2.;
            let dx = x - 538.;
            let hills = [ridge(x, 0), ridge(x, 1), ridge(x, 2), ridge(x, 3)];
            for j in 0..H {
                let y = j as f32 / 2.;
                let z = y - 132.;
                let r = dx.hypot(y - 81.);
                let mut col = if y < 70. {
                    mix(0x242047, 0xaf6182, y / 70.)
                } else {
                    mix(0xaf6182, 0xffab72, (y - 70.) / 54.)
                };
                col = mix(col, 0xff9458, 0.66 * (1. - r / 195.));
                col = mix(col, 0xffc480, 0.64 * (1. - r / 83.));
                if r < 35.5 {
                    col = mix(0xfff0be, 0xffbc79, (y - 48.) / 64.);
                }
                if z >= 0. {
                    let jitter = noise(j as u32) * 36. - 18.;
                    col = mix(0xd67476, 0x312750, z / 48.);
                    col = mix(col, 0xffbb79, 0.7 * (1. - (dx + jitter).abs() / 73.));
                    if (dx + jitter).abs() < 16. + noise(j as u32 + 33) * 26.
                        && noise(j as u32 + 75) > 0.53
                    {
                        col = mix(col, 0xffe4a4, noise(j as u32 + 923) * (1. - z / 58.));
                    }
                    col = mix(col, 0x211939, 0.25 * rough(x / 22. + j as f32 * 31.));
                }
                for (k, h) in hills.iter().enumerate() {
                    let end = [125., 129., 131., 136. + dx.abs() * 0.13][k];
                    if y >= *h && y <= end {
                        col = mix(
                            [0x995377, 0x643f69, 0x412d59, 0x251f40][k],
                            0xf68c79,
                            (1. - dx.abs() / 200.) * (0.4 - k as f32 * 0.08),
                        );
                        col = mix(col, 0xf08575, 0.12 * (y - h) / (end - h).max(1.));
                    }
                }
                let shore = 178. - (x - 535.).abs() * 0.32 + rough(x / 37.) * 14.;
                if y > shore {
                    col = 0x18162d
                }
                let grain = noise((j * W + i) as u32);
                if y < 56. && grain > 0.9993 {
                    col = mix(col, 0xffeeee, 0.8)
                }
                col = mix(col, 0x17152b, (1.1 - x / 433.).clamp(0., 0.98));
                col = mix(col, 0x131320, 0.42 * ((y - 126.) / 58.));
                a.0[j * W + i] = mix(
                    col,
                    if grain > 0.5 { 0xffffff } else { 0x000000 },
                    (grain - 0.5).abs() * 0.046,
                );
            }
        }
        for k in 0..125 {
            let x = noise(k + 10) * 750.;
            if x > 280. && x < 631. {
                continue;
            }
            let y = 178. - (x - 535.).abs() * 0.32 + rough(x / 37.) * 14.;
            a.pine(x, y + 6., 7. + noise(k + 134) * 24., 0x18162d, k);
        }
        for (k, x) in [650., 680., 707., 733., 745., 758., 387., 352., 321.]
            .into_iter()
            .enumerate()
        {
            a.pine(
                x,
                190. - (x - 535.0_f32).abs() * 0.15,
                [32., 50., 73., 104., 60., 133., 34., 63., 37.][k],
                0x101122,
                k as u32 + 555,
            );
        }
        for (x, y, size) in [
            (445., 67., 5.),
            (428., 56., 3.),
            (460., 52., 4.),
            (618., 76., 3.),
        ] {
            for i in -12..=12 {
                let d = (i as f32 / 12.).abs();
                let v = y - size * (d * 1.04 - d * d * 0.63);
                a.dot(x + size * i as f32 / 12., v, 0x312141);
                a.dot(x + size * i as f32 / 12., v + 0.5, 0x312141);
            }
        }
        for (x, y) in [(344, 25), (595, 27), (683, 45), (272, 53), (399, 39)] {
            for u in -4..=4 {
                a.dot(x as f32 + u as f32 * 0.5, y as f32, 0xffdfcb);
                a.dot(x as f32, y as f32 + u as f32 * 0.65, 0xffdfcb)
            }
        }
        a
    }
    fn dot(&mut self, x: f32, y: f32, c: u32) {
        let (i, j) = ((x * 2.) as i32, (y * 2.) as i32);
        if (0..W as i32).contains(&i) && (0..H as i32).contains(&j) {
            self.0[j as usize * W + i as usize] = 0xff000000 | c;
        }
    }
    fn pine(&mut self, x: f32, y: f32, h: f32, col: u32, seed: u32) {
        for k in 0..(h * 2.) as u32 {
            let a = k as f32 / (2. * h);
            let width = h * (0.01 + 0.18 * a) * (0.4 + 0.6 * noise(k / 3 + seed));
            for u in -(width * 2.) as i32..=(width * 2.) as i32 {
                let off = u as f32 / 2.;
                self.dot(x + off, y - h + k as f32 / 2. + off.abs() * 0.65, col);
            }
        }
    }
}
